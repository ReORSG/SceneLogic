use scene_logic::edit::{AssetRef, Kind};
use scene_logic::migration::{
    Candidate, Identity, MigrationError, SceneHeader, Source, choose_source, source_identity,
    upgrade_document,
};
use scene_logic::uv::{TextureSize, UvRect};

#[test]
fn upgrades_only_v1_missing_arrays_and_keeps_explicit_order() {
    let root = AssetRef::new(Kind::Image, "root").unwrap();
    let mut header = SceneHeader {
        version: 1,
        asset_order: Some(vec![root]),
        critical: None,
        prefetch: None,
    };
    assert_eq!(
        header.upgrade(|| panic!("explicit order must survive")),
        Ok(true)
    );
    assert_eq!(
        header.asset_order.as_ref().unwrap()[0].as_str(),
        "ui.image.root"
    );
    assert_eq!(header.critical, Some(vec![]));
    assert_eq!(header.prefetch, Some(vec![]));
    assert_eq!(
        header.upgrade(|| panic!("v2 needs no migration")),
        Ok(false)
    );
}

#[test]
fn v1_json_upgrade_recovers_layer_order_from_original_object_keys() {
    let legacy = r#"{
        "version":1, "scene":"title",
        "assets":{"animation":{"walk":{}}, "ui":{"button":{"start":{}},
                  "image":{"zebra":{},"alpha":{}}}}
    }"#;
    let (wire, changed) = upgrade_document(legacy).unwrap();
    assert!(changed);
    assert_eq!(
        wire["asset_order"],
        serde_json::json!([
            "ui.image.zebra",
            "ui.image.alpha",
            "ui.button.start",
            "animation.walk"
        ])
    );
    assert_eq!(wire["assets"]["ui"]["toggle button"], serde_json::json!({}));
    assert_eq!(wire["critical"], serde_json::json!([]));
    assert_eq!(upgrade_document(&wire.to_string()).unwrap(), (wire, false));
}

#[test]
fn generated_png_needs_a_full_crop_and_exact_candidate() {
    let size = TextureSize::new(12, 8).unwrap();
    let path = "./assets/.scene_generated/01010101010101010101010101010101.PNG";
    let pixel_id = source_identity(path, None, Some((size, [4; 32]))).unwrap();
    let legacy = source_identity(path, None, None).unwrap();
    assert_eq!(legacy, Identity::LegacyFilename([1; 16]));
    let partial = UvRect::new([0.0, 0.0, 0.5, 1.0]).unwrap();
    assert_eq!(
        source_identity(path, Some(partial), None),
        Err(MigrationError::PartialUv)
    );
    assert_eq!(
        source_identity(path, Some(partial), Some((size, [4; 32]))),
        Err(MigrationError::PartialUv)
    );
    let a = Source {
        plist: "./assets/a.plist",
        sprite: "A",
        embedded: true,
    };
    let b = Source { sprite: "B", ..a };
    let c = Candidate {
        source: a,
        restored_size: size,
        rgba_sha256: [4; 32],
        legacy_identifier: [1; 16],
    };
    assert_eq!(choose_source(pixel_id, &[c], None), Ok(a));
    assert_eq!(
        choose_source(legacy, &[c, Candidate { source: b, ..c }], None),
        Err(MigrationError::AmbiguousCandidate)
    );
    assert_eq!(
        choose_source(legacy, &[c, Candidate { source: b, ..c }], Some(b)),
        Ok(b)
    );
    assert_eq!(
        choose_source(pixel_id, &[c], Some(b)),
        Err(MigrationError::InvalidChoice)
    );
}
