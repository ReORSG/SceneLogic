use scene_logic::{document::SceneDocument, json, transition::SceneName};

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
