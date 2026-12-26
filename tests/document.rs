use scene_logic::{
    asset::{ImageSource, PathUse},
    button::{Part, TextureRole},
    document::{
        ButtonState, SceneDocument, VisualError, VisualSources, button_appearance, placement,
        visual_sources,
    },
    edit::Kind,
    json,
    loading::{Priority, Stage},
    transition::{Controller, Identity, SceneName},
    uv::{TextureSize, UvRect},
};

#[path = "document/animation.rs"]
mod animation;
#[path = "document/editing.rs"]
mod editing;
#[path = "document/layers.rs"]
mod layers;
#[path = "document/navigation.rs"]
mod navigation;
#[path = "document/resources.rs"]
mod resources;
#[path = "document/visuals.rs"]
mod visuals;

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
    let document = resolved_scene(SCENE, title).unwrap();
    assert_eq!(
        resolved_scene(&serde_json::to_string(&document).unwrap(), title).unwrap(),
        document
    );
    assert!(resolved_scene(SCENE, SceneName::new("home").unwrap()).is_err());
    assert!(resolved_scene(&SCENE.replace("\"version\": 2", "\"version\": 1"), title).is_err());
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
    let mut document = resolved_scene(SCENE, title).unwrap();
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
    let renamed = document.rename_asset(child, "panel.2").unwrap();
    let renamed_layout = renamed.layout().unwrap();
    assert_eq!(renamed_layout.layers[0].as_str(), "ui.image.panel.2");
    assert_eq!(renamed_layout.layers[1], *owner);
    document.critical.push("ui.image.panel".into());
    assert!(document.layout().is_err());
}

#[test]
fn overlay_resolution_preserves_order_and_reports_reference_chain() {
    use scene_logic::document::resolve_overlays;
    let make = |name: &str, overlays: &[&str]| {
        let mut value: serde_json::Value = serde_json::from_str(SCENE).unwrap();
        value["scene"] = serde_json::json!(name);
        value["overlays"] = serde_json::json!(overlays);
        SceneDocument::from_resolved_value(value, None)
    };
    let mut root = make("base", &["hud", "picker"]).unwrap();
    let load = |name: SceneName<'_>| match name.as_str() {
        "hud" => make("hud", &["badge"]),
        "badge" => make("badge", &[]),
        "picker" => make("picker", &["badge"]),
        _ => Err("missing Scene".into()),
    };
    let names = |layers: Vec<SceneDocument>| {
        layers
            .into_iter()
            .map(|layer| layer.scene)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(resolve_overlays(&root, load).unwrap()),
        ["hud", "badge", "picker", "badge"]
    );
    root.overlays.swap(0, 1);
    assert_eq!(
        names(resolve_overlays(&root, load).unwrap()),
        ["picker", "badge", "hud", "badge"]
    );
    assert!(make("base", &["hud", "hud"]).is_err());
    assert!(make("base", &["../hud"]).is_err());
    let error = resolve_overlays(&root, |name| make(name.as_str(), &["base"])).unwrap_err();
    assert_eq!(error.path, ["base", "picker", "base"]);
    assert!(
        resolve_overlays(&root, |_| Err("missing Scene".into()))
            .unwrap_err()
            .to_string()
            .contains("base -> picker")
    );
}

#[test]
fn retired_scene_versions_and_generated_sources_are_rejected() {
    let mut value: serde_json::Value = serde_json::from_str(SCENE).unwrap();
    for version in [1, 3] {
        value["version"] = serde_json::json!(version);
        assert!(SceneDocument::from_resolved_value(value.clone(), None).is_err());
    }
    value["version"] = serde_json::json!(2);
    value["assets"]["ui"]["image"]["legacy"] = serde_json::json!({"file":"./assets/.scene_generated/old.png","px":0,"py":0,"sx":1,"sy":1,"rotate":0});
    value["asset_order"] = serde_json::json!(["ui.image.legacy"]);
    let references: Vec<_> = scene_logic::migration::generated_references(&value).collect();
    assert_eq!(
        references,
        [(
            "/assets/ui/image/legacy/file".into(),
            "./assets/.scene_generated/old.png"
        )]
    );
    let scene = SceneDocument::from_resolved_value(value, None).unwrap();
    assert!(
        scene
            .prepare(scene_logic::window::OutputLimits::UNBOUNDED)
            .is_err()
    );
}

#[test]
fn formal_scene_accepts_background_button_and_attached_text() {
    let mut scene = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    scene.assets.background.insert("main".into(), serde_json::json!({"file":"./assets/bg.png","button":{"transition":{"mode":"normal","scene":"next"}}}));
    assert!(scene.validate_formal_fields().is_ok());
    assert!(
        scene
            .prepare(scene_logic::window::OutputLimits::UNBOUNDED)
            .unwrap()
            .transitions
            .keys()
            .any(|reference| reference.as_str() == "background.main")
    );
    scene.assets.ui.image.insert("label".into(), serde_json::json!({"file":"./assets/ui.png","px":0,"py":0,"sx":1,"sy":1,"rotate":0,"texts":[{"text":"Preview","offset_x":0,"offset_y":0,"font":"./assets/fonts/ui.ttf","font_size":24,"color":"#FFFFFFFF"}]}));
    scene.asset_order.push("ui.image.label".into());
    assert!(
        scene
            .prepare(scene_logic::window::OutputLimits::UNBOUNDED)
            .is_ok()
    );
    assert!(scene.validate_formal_fields().is_ok());
    scene.assets.ui.image.get_mut("label").unwrap()["texts"][0]["font_size"] = serde_json::json!(0);
    assert!(scene.validate_formal_fields().is_err());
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
