use scene_logic::plist::{Value, binary, xml_tree};
use std::rc::Rc;

fn document(objects: &[&[u8]]) -> Vec<u8> {
    let mut bytes = b"bplist00".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(u8::try_from(bytes.len()).unwrap());
        bytes.extend_from_slice(object);
    }
    let table = bytes.len();
    bytes.extend(offsets);
    let trailer = bytes.len();
    bytes.resize(trailer + 32, 0);
    bytes[trailer + 6] = 1;
    bytes[trailer + 7] = 1;
    bytes[trailer + 15] = u8::try_from(objects.len()).unwrap();
    bytes[trailer + 24..].copy_from_slice(&(table as u64).to_be_bytes());
    bytes
}

#[test]
fn binary_plist_preserves_scalars_and_shared_references() {
    let bytes = document(&[
        &[0xd3, 1, 2, 3, 4, 5, 4],
        b"\x51a",
        b"\x51b",
        b"\x51c",
        &[0x42, 0x01, 0xff],
        &[0x22, 0x3f, 0xc0, 0, 0],
    ]);
    let value = binary(&bytes).unwrap();
    let Value::Object(fields) = value.as_ref() else {
        panic!("expected a dictionary")
    };
    assert_eq!(fields["a"].as_ref(), &Value::Data(vec![1, 255]));
    assert_eq!(fields["b"].as_ref(), &Value::Real(1.5));
    assert!(Rc::ptr_eq(&fields["a"], &fields["c"]));
    let leaf = |tag, text| serde_json::json!({"tag":tag,"text":text,"children":[]});
    let mut xml = serde_json::json!({"tag":"dict","children":[
        leaf("key", "a"), leaf("data", "Af8=\n"),
        leaf("key", "b"), leaf("real", "1.5"),
        leaf("key", "c"), leaf("data", "Af8=")
    ]});
    assert_eq!(xml_tree(&xml).unwrap(), value);
    xml["children"][4]["text"] = "a".into();
    assert_eq!(xml_tree(&xml), Err("Invalid plist key"));
    let negative = document(&[&[0x13, 255, 255, 255, 255, 255, 255, 255, 255]]);
    assert_eq!(binary(&negative).unwrap().as_ref(), &Value::Integer(-1));
    let wide = document(&[&[0x61, 0x30, 0x42]]);
    assert_eq!(
        binary(&wide).unwrap().as_ref(),
        &Value::String("\u{3042}".to_owned())
    );
}

#[test]
fn binary_plist_rejects_cycles_truncation_and_duplicate_dictionary_keys() {
    assert!(binary(&document(&[&[0xa1, 0]])).is_err());
    assert!(binary(&document(&[&[0x5f, 0x1f]])).is_err());
    assert!(binary(&document(&[&[0xd2, 1, 1, 2, 2], b"\x51a", &[0x09]])).is_err());
    let bytes = document(&[&[0x09]]);
    assert!(binary(&bytes[..bytes.len() - 1]).is_err());
}
