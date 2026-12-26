use super::*;

#[test]
fn editor_preparation_retains_layout_when_visual_sources_are_invalid() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    for (name, file) in [
        ("valid", "./assets/panel.png"),
        ("broken", "../missing.png"),
    ] {
        document.assets.ui.image.insert(
            name.into(),
            serde_json::json!({"file":file,"px":10,"py":20,"sx":1,"sy":1,"rotate":0}),
        );
        document.asset_order.push(format!("ui.image.{name}"));
    }
    document.assets.ui.image.insert(
        "invalid_transform".into(),
        serde_json::json!({"file":"./assets/panel.png","px":10,"py":20,"sx":null,"sy":2,"rotate":1}),
    );
    document
        .asset_order
        .push("ui.image.invalid_transform".into());
    let limits = scene_logic::window::OutputLimits::UNBOUNDED;
    assert!(document.prepare(limits).is_err());
    let (prepared, diagnostics) = document.prepare_editor(limits).unwrap();
    assert_eq!(prepared.matrices.len(), 3);
    assert_eq!(prepared.layout.layers.len(), 3);
    let invalid = scene_logic::edit::AssetRef::parse("ui.image.invalid_transform").unwrap();
    assert_eq!(
        prepared.matrices[&invalid],
        scene_logic::geometry::Affine::placement([10.0, 20.0], [1.0; 2], 0.0, [false; 2])
    );
    assert!(
        diagnostics
            .iter()
            .any(|error| format!("{error:?}").contains("ui.image.broken"))
    );
}

#[test]
fn toggle_images_require_exactly_off_and_on() {
    let mut toggle = serde_json::json!({"state": {
        "off": {"file": "./assets/off.png", "uv": {"u0":0,"v0":0,"u1":1,"v1":1}},
        "on": {"source": {"type":"plist_sprite","plist":"./assets/ui.plist","sprite":"on.png"}}
    }});
    assert!(matches!(
        visual_sources(Kind::Toggle, &toggle, PathUse::Runtime),
        Ok(Some(VisualSources::Toggle { .. }))
    ));
    toggle["state"]["extra"] = toggle["state"]["off"].clone();
    assert_eq!(
        visual_sources(Kind::Toggle, &toggle, PathUse::Runtime),
        Err(VisualError::Field("state"))
    );
    toggle["state"].as_object_mut().unwrap().remove("off");
    assert_eq!(
        visual_sources(Kind::Toggle, &toggle, PathUse::Runtime),
        Err(VisualError::Field("state"))
    );
}

#[test]
fn repeat_button_wire_state_composes_independent_right_edge() {
    let state = serde_json::json!({
        "file": "./assets/ui/left.png",
        "repeat": {"file": "./assets/ui/tile.png"},
        "edge_layout": {"mode": "separate", "right": {"file": "./assets/ui/right.png"}}
    });
    let mut wire = serde_json::json!({
        "repeat_width": 20, "press_scale": 0.8, "state": {"idle": state, "on push": state},
        "px": 12, "py": 13, "sx": 1, "sy": 1, "rotate": 0
    });
    let appearance = button_appearance(&wire, PathUse::Runtime).unwrap();
    let [idle, pressed] = scene_logic::document::button_render_sources(&wire).unwrap();
    assert_eq!(
        idle.map(|part| part.unwrap()["file"].as_str().unwrap()),
        [
            "./assets/ui/left.png",
            "./assets/ui/tile.png",
            "./assets/ui/right.png"
        ]
    );
    assert_eq!(pressed, idle);
    assert_eq!(appearance.press_scale, Some(0.8));
    let ButtonState::Repeated(state) = appearance.idle else {
        panic!("expected repeating button");
    };
    let geometry = state
        .compose(|source| {
            let width = match source.dependency().relative() {
                "ui/left.png" => 3,
                "ui/tile.png" => 4,
                "ui/right.png" => 5,
                path => panic!("unexpected source: {path}"),
            };
            Ok(Part {
                texture: TextureSize::new(width, 6).unwrap(),
                uv: UvRect::FULL,
            })
        })
        .unwrap();
    assert_eq!(geometry.size, [20, 6]);
    assert_eq!(geometry.patches.map(|part| part.width), [3, 12, 5]);
    assert_eq!(geometry.patches[2].texture, TextureRole::Right);
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document
        .assets
        .ui
        .button
        .insert("start".into(), wire.clone());
    document.asset_order.push("ui.button.start".into());
    document.critical.push("ui.button.start".into());
    let prepared = document
        .prepare(scene_logic::window::OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap();
    let start = scene_logic::edit::AssetRef::parse("ui.button.start").unwrap();
    assert_eq!(prepared.matrices[&start].project([0.0, 0.0]), [12.0, 13.0]);
    assert!(prepared.initial_visible.contains(start.as_str()));
    let ticket = Controller::default()
        .begin(
            title,
            Identity {
                build: "test",
                dictionary_generation: 1,
            },
        )
        .unwrap();
    let empty = Default::default();
    let plan = prepared
        .load_plan(&ticket, Stage::Entry, &empty, &empty, None)
        .unwrap();
    assert_eq!(plan.resources().len(), 3);
    for path in ["ui/left.png", "ui/tile.png", "ui/right.png"] {
        assert_eq!(plan.resources()[path].priority(), Priority::Required);
    }
    wire["state"]["idle"]["edge_layout"]["extra"] = true.into();
    assert_eq!(
        button_appearance(&wire, PathUse::Runtime),
        Err(VisualError::Field("edge_layout"))
    );
}

#[test]
fn single_button_wire_state_rejects_an_extra_state() {
    let image = serde_json::json!({"file":"./assets/ui/start.png",
        "uv":{"u0":0,"v0":0,"u1":1,"v1":1}});
    let mut wire = serde_json::json!({"state":{"idle":image,"on push":image}});
    assert!(button_appearance(&wire, PathUse::Runtime).is_ok());
    wire["state"]["hover"] = image;
    assert_eq!(
        button_appearance(&wire, PathUse::Runtime),
        Err(VisualError::Field("state"))
    );
}

#[test]
fn button_wire_states_reject_retired_atlas_storage_and_validate_uv() {
    let mut button = serde_json::json!({
        "px": 12, "py": 13, "sx": 2, "sy": 1, "rotate": 0, "flip_x": true,
        "state": {
            "idle": {"file": "./assets/ui/idle.png",
                "uv": {"u0": 0, "v0": 0, "u1": 0.5, "v1": 1}},
            "on push": {"source": {"type": "plist_sprite", "plist": "./assets/ui/atlas.plist",
                "sprite": "active.png"}}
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
        ImageSource::PlistSprite { texture: None, .. }
    ));
    assert_eq!(placement(&button).unwrap().flip, [true, false]);
    button["state"]["on push"]["source"]["texture"] = "external".into();
    assert_eq!(
        visual_sources(Kind::Button, &button, PathUse::Runtime),
        Err(VisualError::Field("source.texture"))
    );
    button["state"]["on push"]["source"]
        .as_object_mut()
        .unwrap()
        .remove("texture");
    button["state"]["idle"]["uv"]["u1"] = 0.into();
    assert_eq!(
        visual_sources(Kind::Button, &button, PathUse::Runtime),
        Err(VisualError::Field("uv"))
    );
}
