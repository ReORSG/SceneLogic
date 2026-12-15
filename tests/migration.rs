use scene_logic::edit::{AssetRef, Kind};
use scene_logic::migration::{
    Candidate, DocumentUpgradeError, Identity, MigrationError, SceneHeader, Source,
    SourceRewriteIssue, choose_source, rewrite_generated_sources, source_identity,
    upgrade_document, upgrade_document_with_limit,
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
fn rewrites_nested_button_parts_and_blocks_unsupported_legacy_references() {
    let file = "./assets/.scene_generated/01010101010101010101010101010101.png";
    let mut document = serde_json::json!({"assets": {"ui": {
        "toggle button": {"menu/~": {"events": [{"type": "show", "asset": {
            "group": "button", "data": {"state": {"idle": {
                "repeat": {"file": file, "uv": {"u0": 0, "v0": 0, "u1": 1, "v1": 1}}
            }}}
        }}]}}
    }}});
    let key = "/assets/ui/toggle button/menu~1~0/events/0/asset/data/state/idle/repeat";
    let records = scene_logic::migration::generated_images(&document).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].pointer, key);
    assert_eq!(records[0].record["file"], file);
    let candidate = Source {
        plist: "./assets/ui/atlas.plist",
        sprite: "tile.png",
        embedded: true,
    };
    let resolve = |pointer: &str, input: &str, uv| {
        assert_eq!(pointer, key);
        assert_eq!(input, file);
        assert_eq!(
            source_identity(input, uv, None)?,
            Identity::LegacyFilename([1; 16])
        );
        Ok(candidate)
    };
    let rewritten = rewrite_generated_sources(&document, resolve).unwrap();
    assert_eq!(document.pointer(key).unwrap()["file"], file);
    assert_eq!(
        rewritten.pointer(key).unwrap(),
        &serde_json::json!({"source": {
            "type": "plist_sprite", "plist": candidate.plist, "sprite": candidate.sprite,
            "texture": "embedded"
        }})
    );
    document["assets"]["ui"]["window"] = serde_json::json!({"legacy": {"file": file}});
    assert_eq!(
        scene_logic::migration::generated_images(&document)
            .unwrap()
            .len(),
        1
    );
    let error = rewrite_generated_sources(&document, resolve).unwrap_err();
    assert_eq!(error.issue, SourceRewriteIssue::Unconverted);
    assert_eq!(error.pointer, "/assets/ui/window/legacy/file");
}

#[test]
fn v1_json_upgrade_recovers_layer_order_from_original_object_keys() {
    let legacy = r#"{
        "version":1, "scene":"title",
        "assets":{"animation":{"walk":{}}, "ui":{"button":{"start":{}},
                  "image":{"zebra":{},"alpha":{}}}}
    }"#;
    let (wire, changed) = upgrade_document(legacy).unwrap();
    assert_eq!(
        upgrade_document_with_limit(legacy, legacy.len() - 1),
        Err(DocumentUpgradeError::Json(
            "JSON size limit exceeded".into()
        ))
    );
    assert_eq!(
        upgrade_document_with_limit(legacy, legacy.len()).unwrap(),
        (wire.clone(), changed)
    );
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
        legacy_identifier: Some([1; 16]),
    };
    assert_eq!(choose_source(pixel_id, &[c], None), Ok(a));
    let without_legacy = Candidate {
        legacy_identifier: None,
        ..c
    };
    assert_eq!(choose_source(pixel_id, &[without_legacy], None), Ok(a));
    assert_eq!(
        choose_source(Identity::LegacyFilename([0; 16]), &[without_legacy], None),
        Err(MigrationError::NoCandidate)
    );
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

#[test]
fn migration_hashes_restored_rgba_and_only_falls_back_when_png_is_missing() {
    use scene_logic::migration::{Rgba, SourceRewriteIssue, rewrite_matching_sources};
    let pixels = [4_u8, 3, 2, 1];
    let size = TextureSize::new(1, 1).unwrap();
    let rgba = Rgba::new(size, &pixels).unwrap();
    assert_eq!(
        Rgba::new(size, &pixels[..3]),
        Err(MigrationError::InvalidPixels)
    );
    let hash = |parts: &[&[u8]]| match parts {
        [bytes] if *bytes == pixels => [7; 32],
        [prefix, bytes] if *prefix == b"1x1:" && *bytes == pixels => [8; 32],
        _ => panic!("unexpected preimage: {parts:?}"),
    };
    let source = Source {
        plist: "./assets/ui/atlas.plist",
        sprite: "icon.png",
        embedded: false,
    };
    let candidate = rgba.candidate(source, hash);
    assert_eq!(candidate.rgba_sha256, [7; 32]);
    assert_eq!(candidate.legacy_identifier, Some([8; 16]));
    let scene = serde_json::json!({"assets":{"ui":{"image":{"logo":{
        "file":"./assets/.scene_generated/08080808080808080808080808080808.png"
    }}}}});
    let via_pixels =
        rewrite_matching_sources(&scene, &[candidate], |_| Ok(Some(rgba)), |_, _| None, hash)
            .unwrap();
    let via_filename =
        rewrite_matching_sources(&scene, &[candidate], |_| Ok(None), |_, _| None, hash).unwrap();
    assert_eq!(via_pixels, via_filename);
    let error = rewrite_matching_sources(
        &scene,
        &[candidate],
        |_| Err(MigrationError::InvalidPixels),
        |_, _| None,
        hash,
    )
    .unwrap_err();
    assert_eq!(
        error.issue,
        SourceRewriteIssue::Resolve(MigrationError::InvalidPixels)
    );
}
