use scene_logic::fingerprint::{
    AssetRevision, DerivedInput, DerivedKind, FingerprintError, Incompatibility, ModelIdentity,
    RevisionImpact, StructurePart, structure_size, write_structure, write_structure_parts,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn structure_framing_preserves_the_client_wire_bytes_and_validates_first() {
    let mut bytes = Vec::new();
    write_structure("a", &[("x", b"raw")], |part| bytes.extend_from_slice(part)).unwrap();
    let expected = [
        b"structure-model-v1".as_slice(),
        &1_u64.to_be_bytes(),
        b"a",
        &1_u32.to_be_bytes(),
        &1_u64.to_be_bytes(),
        b"x",
        &3_u64.to_be_bytes(),
        b"raw",
    ]
    .concat();
    assert_eq!(bytes, expected);
    assert_eq!(
        write_structure("a", &[("x", b"a"), ("x", b"b")], |_| panic!(
            "invalid input must not write"
        )),
        Err(FingerprintError::InvalidLabel)
    );
    let preimage = |inputs: &[(&str, &[u8])]| {
        let mut out = Vec::new();
        write_structure("a", inputs, |part| out.extend_from_slice(part)).unwrap();
        out
    };
    assert_ne!(
        preimage(&[("x", b"a"), ("y", b"b")]),
        preimage(&[("y", b"b"), ("x", b"a")])
    );
}

#[test]
fn opaque_payload_is_emitted_after_the_same_structure_headers() {
    let mut expected = Vec::new();
    write_structure("a", &[("first", b"abc"), ("second", b"d")], |bytes| {
        expected.extend_from_slice(bytes);
    })
    .unwrap();
    let mut framed = Vec::new();
    let mut payload_handles = Vec::new();
    let payloads = [b"abc".as_slice(), b"d".as_slice()];
    write_structure_parts(
        "a",
        [("first", 3, 0), ("second", 1, 1)].into_iter(),
        |part| match part {
            StructurePart::Header(bytes) => framed.extend_from_slice(bytes),
            StructurePart::Payload(handle) => {
                payload_handles.push(handle);
                framed.extend_from_slice(payloads[handle]);
            }
        },
    )
    .unwrap();
    assert_eq!(framed, expected);
    assert_eq!(payload_handles, [0, 1]);
    assert_eq!(
        structure_size("a", [(5, 3), (6, 1)].into_iter()),
        Ok(framed.len())
    );
    assert_eq!(
        structure_size("a", [(5, usize::MAX)].into_iter()),
        Err(FingerprintError::TooLarge)
    );
    assert_eq!(
        structure_size("a", std::iter::empty()),
        Err(FingerprintError::MissingInput)
    );
}

#[test]
fn revision_comparison_distinguishes_structure_and_material_changes() {
    let structure = ModelIdentity {
        fingerprint: [2; 32],
        structure_sha256: [3; 32],
    };
    let old = BTreeMap::from([
        ("retained", [1; 32]),
        ("changed", [2; 32]),
        ("removed", [3; 32]),
    ]);
    let new = BTreeMap::from([
        ("retained", [1; 32]),
        ("changed", [8; 32]),
        ("added", [4; 32]),
    ]);
    let before = AssetRevision {
        structure,
        materials: &old,
    };
    assert_eq!(before.compare(&before), RevisionImpact::Unchanged);
    assert_eq!(
        before.compare(&AssetRevision {
            structure,
            materials: &new
        }),
        RevisionImpact::MaterialsChanged(BTreeSet::from(["changed", "removed", "added"]))
    );
    let replaced = ModelIdentity {
        structure_sha256: [0; 32],
        ..structure
    };
    assert_eq!(
        before.compare(&AssetRevision {
            structure: replaced,
            materials: &old
        }),
        RevisionImpact::StructureChanged
    );
    assert_eq!(
        structure.check(structure, "missing", &BTreeSet::from(["idle"])),
        Err(Incompatibility::ArmatureMissing)
    );
    let hash_input = |kind, parameters: &[u8], dependencies| {
        let mut bytes = Vec::new();
        DerivedInput {
            kind,
            algorithm_version: 1,
            source: [0; 32],
            dependencies,
            parameters,
        }
        .write_preimage(|part| bytes.extend_from_slice(part))
        .unwrap();
        bytes
    };
    assert_ne!(
        hash_input(DerivedKind::Pose, b"1", &old),
        hash_input(DerivedKind::Atlas, b"1", &old)
    );
    assert_ne!(
        hash_input(DerivedKind::Pose, b"1", &old),
        hash_input(DerivedKind::Pose, b"2", &old)
    );
    assert_ne!(
        hash_input(DerivedKind::Pose, b"1", &old),
        hash_input(DerivedKind::Pose, b"1", &new)
    );
}
#[test]
fn scene_content_identity_sorts_objects_and_preserves_layer_order() {
    use scene_logic::transition::SceneName;

    let first = r#"{"version":2,"scene":"home","assets":{"bgm":{},"se":{},"background":{},"animation":{},
        "ui":{"image":{"a":{"px":0,"py":1},"b":{"file":"./assets/b.png"}},"button":{},"toggle button":{},"window":{}}},
        "asset_order":["ui.image.a","ui.image.b"],"critical":[],"prefetch":[]}"#;
    let reordered = r#"{"scene":"home", "version":2,"assets":{"bgm":{},"se":{},"background":{},"animation":{},
        "ui":{"image":{"b":{"file":"./assets/b.png"},"a":{"py":1,"px":0}},"button":{},"toggle button":{},"window":{}}},
        "asset_order":["ui.image.a","ui.image.b"],"critical":[],"prefetch":[],"scroll_groups":{}}"#;
    let canonical = |text: &str| {
        resolved_scene(text, SceneName::new("home").unwrap())
            .unwrap()
            .canonical_bytes(&[])
            .unwrap()
    };
    let bytes = canonical(first);
    assert_eq!(bytes, canonical(reordered));
    assert_ne!(
        bytes,
        canonical(&first.replace(
            r#"["ui.image.a","ui.image.b"]"#,
            r#"["ui.image.b","ui.image.a"]"#,
        ))
    );
    assert_ne!(
        bytes,
        canonical(&first.replace("./assets/b.png", "./assets/d.png"))
    );
    let mut document = resolved_scene(first, SceneName::new("home").unwrap()).unwrap();
    let group = serde_json::json!({"px":0,"py":0,"width":100,"height":100,
        "scroll_x":true,"scroll_y":true,"members":[]});
    document.scroll_groups.insert("a".into(), group.clone());
    document.scroll_groups.insert("b".into(), group);
    assert_ne!(
        document.canonical_bytes(&["a", "b"]).unwrap(),
        document.canonical_bytes(&["b", "a"]).unwrap()
    );
    assert!(document.canonical_bytes(&["a"]).is_err());
    assert!(document.canonical_bytes(&["a", "a"]).is_err());
}

fn resolved_scene(
    text: &str,
    name: scene_logic::transition::SceneName<'_>,
) -> Result<scene_logic::document::SceneDocument, String> {
    scene_logic::document::SceneDocument::from_resolved_value(
        scene_logic::json::parse_value(text)?,
        Some(name.as_str()),
    )
}
