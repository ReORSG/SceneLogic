use scene_logic::{
    asset::{ImageSource, PathUse, TextureStorage},
    document::{SceneDocument, VisualError, VisualSources, placement, visual_sources},
    edit::Kind,
    json,
    transition::SceneName,
};

const SCENE: &str = r#"{
    "version": 2,
    "scene": "title",
    "assets": {
        "bgm": {}, "se": {}, "background": {}, "animation": {},
        "ui": {"image": {}, "button": {}, "toggle button": {}, "window": {}}
    },
    "asset_order": [], "critical": [], "prefetch": []
}"#;

#[test]
fn scene_envelope_round_trips_and_checks_identity() {
    let title = SceneName::new("title").unwrap();
    let document = SceneDocument::parse(SCENE, title).unwrap();
    assert_eq!(
        SceneDocument::parse(&serde_json::to_string(&document).unwrap(), title).unwrap(),
        document
    );
    assert!(SceneDocument::parse(SCENE, SceneName::new("home").unwrap()).is_err());
    assert!(
        SceneDocument::parse(&SCENE.replace("\"version\": 2", "\"version\": 1"), title).is_err()
    );
}

#[test]
fn json_rejects_duplicate_nested_keys_and_oversized_input() {
    let error = json::parse_value(r#"{"parent":[{"a":1,"\u0061":2}]}"#).unwrap_err();
    assert!(error.contains("duplicate JSON key"));
    let oversized = " ".repeat(json::MAX_JSON_BYTES + 1);
    assert_eq!(
        json::parse_value(&oversized).unwrap_err(),
        "JSON size limit exceeded"
    );
}

#[test]
fn wire_layout_reuses_shared_layer_and_loading_validation() {
    let title = SceneName::new("title").unwrap();
    let mut document = SceneDocument::parse(SCENE, title).unwrap();
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({"events": [{"type": "show", "asset": {
            "group": "image", "name": "panel", "layer": 0,
            "critical": true, "prefetch": false, "data": {}
        }}]}),
    );
    let layout = document.layout().unwrap();
    let [child, owner] = layout.layers.as_slice() else {
        panic!("expected embedded image followed by root toggle");
    };
    assert_eq!(child.as_str(), "ui.image.panel");
    assert_eq!(layout.nodes[child].owner.as_ref(), Some(owner));
    assert!(layout.nodes[child].loading.critical);
    document.critical.push("ui.image.panel".into());
    assert!(document.layout().is_err());
}

#[test]
fn button_wire_states_keep_explicit_atlas_storage_and_validate_uv() {
    let mut button = serde_json::json!({
        "px": 12, "py": 13, "sx": 2, "sy": 1, "rotate": 0, "flip_x": true,
        "state": {
            "idle": {"file": "./assets/ui/idle.png",
                "uv": {"u0": 0, "v0": 0, "u1": 0.5, "v1": 1}},
            "on push": {"source": {"type": "plist_sprite", "plist": "./assets/ui/atlas.plist",
                "sprite": "active.png", "texture": "external"}}
        }
    });
    let Some(VisualSources::Button { idle, pressed }) =
        visual_sources(Kind::Button, &button, PathUse::Runtime).unwrap()
    else {
        panic!("expected two button states");
    };
    assert_eq!(idle.dependency().relative(), "ui/idle.png");
    assert!(matches!(
        pressed,
        ImageSource::PlistSprite {
            texture: Some(TextureStorage::External),
            ..
        }
    ));
    assert_eq!(placement(&button).unwrap().flip, [true, false]);
    button["state"]["idle"]["uv"]["u1"] = 0.into();
    assert_eq!(
        visual_sources(Kind::Button, &button, PathUse::Runtime),
        Err(VisualError::Field("uv"))
    );
}
