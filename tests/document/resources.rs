use super::*;

#[test]
fn dictionary_declarations_keep_nested_parts_and_unresolved_paths() {
    let name = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, name).unwrap();
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "state":{"off":{"file":"./assets/menu.png"},"on":{"file":"./assets/menu.png"}},
            "events":[{"type":"show","asset":{"group":"button","name":"child","layer":1,
                "critical":false,"prefetch":false,"data":{"state":{"idle":{
                    "file":"./assets/Cap.PNG","repeat":{"file":"./assets/tile.png"},
                    "edge_layout":{"right":{"source":{"plist":"./assets/right.plist"}}}
                }}}}}]
        }),
    );
    document.assets.animation.insert(
        "effect".into(),
        serde_json::json!({"file":"./assets/Effect.ExportJson","embedded_textures":[
            {"plist":"./assets/.scene_generated/rejected.plist"}
        ]}),
    );
    document.assets.ui.window.insert("panel".into(), serde_json::json!({
        "slice_source_mode":"separate","slice_sources":{"left":{"file":"./assets/panel_left.png"},"center":{"file":"./assets/panel.png"},"right":{"file":"./assets/panel_right.jpg"}},
        "slice_mode":"horizontal","size":{"width":40,"height":20},
        "px":0,"py":0,"sx":1,"sy":1,"rotate":0,"fill":"repeat","alpha":"source"
    }));
    document.asset_order = vec![
        "ui.toggle button.menu".into(),
        "animation.effect".into(),
        "ui.window.panel".into(),
    ];
    assert_eq!(
        document.declared_dictionary_paths().unwrap(),
        [
            "./assets/.scene_generated/rejected.plist",
            "./assets/Cap.PNG",
            "./assets/Effect.ExportJson",
            "./assets/menu.png",
            "./assets/panel.png",
            "./assets/panel_left.png",
            "./assets/panel_right.jpg",
            "./assets/right.plist",
            "./assets/tile.png",
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn background_button_audio_is_shared_by_runtime_and_editor() {
    use scene_logic::document::{DocumentLoadError, asset_dependencies};
    use std::collections::BTreeSet;

    let name = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, name).unwrap();
    document.assets.background.insert(
        "main".into(),
        serde_json::json!({"file":"./assets/back.png","button":{"se":"tap"}}),
    );
    document
        .assets
        .se
        .insert("tap".into(), serde_json::json!({"file":"./assets/tap.hca"}));
    document.critical.push("background.main".into());
    let ticket = Controller::default()
        .begin(
            name,
            Identity {
                build: "test",
                dictionary_generation: 0,
            },
        )
        .unwrap();
    let inspect = |document: &SceneDocument, sound_exists| {
        let layout = document.layout().unwrap();
        let plan = document
            .diagnostic_load_plan(
                &layout,
                &ticket,
                Stage::Initial,
                &BTreeSet::new(),
                &BTreeSet::new(),
                None,
            )
            .unwrap();
        if sound_exists {
            let effect = &plan.resources()["tap.hca"];
            assert_eq!(effect.priority(), Priority::Required);
            assert!(
                effect
                    .uses
                    .iter()
                    .any(|usage| usage.reference == "background.main")
            );
            let reference = scene_logic::edit::AssetRef::parse("background.main").unwrap();
            let background = &asset_dependencies(&layout).unwrap()[&reference];
            assert!(
                background
                    .iter()
                    .any(|dependency| dependency.path == "tap.hca")
            );
            assert!(plan.issues.is_empty());
        } else {
            assert!(
                matches!(&plan.issues[..], [DocumentLoadError::Sound(reference)] if reference.as_str() == "background.main")
            );
        }
    };
    inspect(&document, true);
    let prepared = document
        .prepare(scene_logic::window::OutputLimits::UNBOUNDED)
        .unwrap();
    let reference = scene_logic::edit::AssetRef::parse("background.main").unwrap();
    let bindings = prepared.bind_actions([], &Default::default()).unwrap();
    use scene_logic::document::ControlIntent;
    use scene_logic::input::{Context, Press, Release, Target};
    let press = Press {
        pointer: 1,
        target: Target::Background(&reference),
        context: Context {
            scene_instance: 1,
            layout_revision: 1,
        },
    };
    assert!(
        bindings
            .intent(Release {
                press,
                activate: false
            })
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        bindings
            .intent(Release {
                press,
                activate: true
            })
            .unwrap(),
        Some(ControlIntent::Background {
            se: Some("tap"),
            ..
        })
    ));
    document.assets.background.get_mut("main").unwrap()["button"]["se"] =
        serde_json::json!("missing");
    inspect(&document, false);
}

#[test]
fn animation_dependencies_validate_and_include_embedded_particle_plists() {
    use scene_logic::document::asset_dependencies;
    use scene_logic::edit::AssetRef;
    use scene_logic::loading::{Dependency, Role};

    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let reference = AssetRef::parse("animation.spark").unwrap();
    document.asset_order.push(reference.as_str().to_owned());
    let annotation = serde_json::json!({
        "type":"plist_embedded", "plist":"./assets/effects/spark.plist", "field":"textureImageData"
    });
    for (textures, valid) in [
        (serde_json::json!([annotation]), true),
        (serde_json::json!([annotation, annotation]), false),
        (
            serde_json::json!([{"type":"plist_embedded","plist":"./assets/effects/spark.plist","field":"other"}]),
            false,
        ),
        (
            serde_json::json!([{"type":"plist_embedded","plist":"./assets/effects/spark.png","field":"textureImageData"}]),
            false,
        ),
    ] {
        document.assets.animation.insert("spark".into(), serde_json::json!({
            "file":"./assets/effects/spark.ExportJson", "key":"idle", "embedded_textures":textures
        }));
        let layout = document.layout().unwrap();
        let result = asset_dependencies(&layout);
        if valid {
            assert_eq!(
                result.unwrap()[&reference],
                [
                    Dependency {
                        path: "effects/spark.ExportJson",
                        role: Role::Animation
                    },
                    Dependency {
                        path: "effects/spark.plist",
                        role: Role::Plist
                    },
                ]
            );
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn attached_text_on_an_embedded_asset_registers_the_original_font() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let source = serde_json::json!({"file": "./assets/ui/tab.png", "uv": {
        "u0": 0, "v0": 0, "u1": 1, "v1": 1
    }});
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "state": {"off": source, "on": source},
            "events": [{"type": "show", "asset": {
                "group": "image", "name": "panel", "layer": 1,
                "critical": true, "prefetch": false, "data": {
                    "file": "./assets/ui/panel.png",
                    "texts": [{
                        "text": "First\nSecond", "offset_x": 12, "offset_y": 4,
                        "font": "./assets/font/ui.ttf", "font_size": 24, "color": "#9933FF80"
                    }]
                }
            }}]
        }),
    );
    let layout = document.layout().unwrap();
    let labels = scene_logic::document::attached_text(&layout).unwrap();
    let panel = scene_logic::edit::AssetRef::parse("ui.image.panel").unwrap();
    assert_eq!(labels[&panel][0].line_spacing(), 4);
    assert_eq!(labels[&panel][0].rgba(), [153, 51, 255, 128]);
    let dependencies = scene_logic::document::asset_dependencies(&layout).unwrap();
    assert!(
        dependencies[&panel].contains(&scene_logic::loading::Dependency {
            path: "font/ui.ttf",
            role: scene_logic::loading::Role::Font,
        })
    );
}

#[test]
fn wire_audio_selection_preserves_registration_and_category_loop_rules() {
    use scene_logic::audio::{BgmSelection, Volume};
    use scene_logic::document::{AudioBindings, AudioSelection, EffectBindingError};

    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    let music = serde_json::json!({"file": "./assets/sound/theme.hca"});
    document.assets.bgm.insert("main".into(), music.clone());
    document
        .assets
        .bgm
        .insert("alternate".into(), music.clone());
    document.assets.se.insert("confirm".into(), music);
    let layout = document.layout().unwrap();
    let audio = AudioBindings::from_layout(&layout).unwrap();
    assert_eq!(
        audio.select_bgm(BgmSelection::Automatic),
        Ok(AudioSelection::Keep)
    );
    let name = String::from("alternate");
    let AudioSelection::Play(track) = audio.select_bgm(BgmSelection::Named(&name)).unwrap() else {
        panic!("expected named BGM");
    };
    let effect = audio.effect("confirm").unwrap();
    let volume = Volume::percent(80).unwrap();
    assert_eq!(track.reference, "bgm.alternate");
    assert_eq!(track.path, effect.path);
    assert!(track.track("verified-content", volume).looped);
    assert!(!effect.track("verified-content", volume).looped);
    assert!(audio.effect("se.confirm").is_none());
    assert_eq!(
        audio.attached_effect(&serde_json::json!({"se":"confirm"})),
        Ok(Some(effect))
    );
    assert_eq!(audio.attached_effect(&serde_json::json!({})), Ok(None));
    for invalid in [
        serde_json::Value::Null,
        serde_json::json!(false),
        serde_json::json!(""),
    ] {
        assert_eq!(
            audio.attached_effect(&serde_json::json!({"se":invalid})),
            Err(EffectBindingError::InvalidName)
        );
    }
    assert_eq!(
        audio.attached_effect(&serde_json::json!({"se":"se.confirm"})),
        Err(EffectBindingError::UnknownName("se.confirm"))
    );
}

fn incompatible_audio_scene() -> SceneDocument {
    use serde_json::json;
    let name = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, name).unwrap();
    document
        .assets
        .bgm
        .insert("edit".into(), json!({"file":"./assets/edit.wav"}));
    document
        .assets
        .ui
        .image
        .insert("panel".into(), json!({"file":"./assets/panel.png"}));
    document.asset_order.push("ui.image.panel".into());
    document.critical.push("ui.image.panel".into());
    document
        .assets
        .ui
        .image
        .insert("preview".into(), json!({"file":"./assets/preview.png"}));
    document.asset_order.push("ui.image.preview".into());
    document.prefetch.push("ui.image.preview".into());
    document
}

#[test]
fn diagnostic_load_plan_keeps_valid_resources_with_incompatible_audio() {
    use scene_logic::document::DocumentLoadError;
    use scene_logic::loading::{Dependency, Priority, Role, Stage};
    use std::collections::BTreeSet;
    let document = incompatible_audio_scene();
    let name = SceneName::new("title").unwrap();
    let ticket = Controller::default()
        .begin(
            name,
            Identity {
                build: "test",
                dictionary_generation: 0,
            },
        )
        .unwrap();
    let layout = document.layout().unwrap();
    let visible = BTreeSet::from(["ui.image.panel"]);
    let mut diagnostics = document
        .diagnostic_load_plan(
            &layout,
            &ticket,
            Stage::Entry,
            &visible,
            &BTreeSet::new(),
            None,
        )
        .unwrap();
    assert!(
        matches!(&diagnostics.issues[..], [DocumentLoadError::Audio(error)] if error.reference.as_str() == "bgm.edit")
    );
    assert_eq!(
        diagnostics.resources()["panel.png"].priority(),
        Priority::Required
    );
    assert!(!diagnostics.resources().contains_key("edit.wav"));
    let next_path = |plan: &scene_logic::document::LoadDiagnostics<'_>| {
        plan.next_check().map(|(path, _)| path.to_owned())
    };
    assert_eq!(next_path(&diagnostics).as_deref(), Some("panel.png"));
    diagnostics
        .complete_check(
            &ticket,
            "panel.png",
            Ok(&[Dependency {
                path: "texture.png",
                role: Role::Texture,
            }]),
        )
        .unwrap();
    assert_eq!(next_path(&diagnostics).as_deref(), Some("texture.png"));
    diagnostics
        .complete_check(&ticket, "texture.png", Err(()))
        .unwrap();
    assert_eq!(next_path(&diagnostics).as_deref(), Some("preview.png"));
    diagnostics
        .complete_check(&ticket, "preview.png", Ok(&[]))
        .unwrap();
    assert!(diagnostics.next_check().is_none());
    assert!(matches!(
        document.load_plan(
            &layout,
            &ticket,
            Stage::Entry,
            &visible,
            &BTreeSet::new(),
            None
        ),
        Err(DocumentLoadError::Audio(_))
    ));
}

#[test]
fn invalid_label_is_reported_alongside_audio_without_loading_its_font() {
    use scene_logic::document::DocumentLoadError;
    use serde_json::json;
    use std::collections::BTreeSet;

    let name = SceneName::new("title").unwrap();
    let mut document = incompatible_audio_scene();
    let ticket = Controller::default()
        .begin(
            name,
            Identity {
                build: "test",
                dictionary_generation: 0,
            },
        )
        .unwrap();
    let visible = BTreeSet::from(["ui.image.panel"]);
    let panel = document.assets.ui.image.get_mut("panel").unwrap();
    panel["texts"] = json!([
        {"text":"", "offset_x":0, "offset_y":0, "font":"./assets/unused.ttf", "font_size":16, "color":"#FFFFFFFF"},
        {"text":"Label", "offset_x":0, "offset_y":0, "font":"./assets/used.ttf", "font_size":16, "color":"#FFFFFFFF"}
    ]);
    let layout = document.layout().unwrap();
    let diagnostics = document
        .diagnostic_load_plan(
            &layout,
            &ticket,
            Stage::Entry,
            &visible,
            &BTreeSet::new(),
            None,
        )
        .unwrap();
    assert_eq!(
        diagnostics.resources()["used.ttf"].priority(),
        Priority::Required
    );
    assert!(!diagnostics.resources().contains_key("unused.ttf"));
    assert!(matches!(
        &diagnostics.issues[..],
        [
            DocumentLoadError::Text(scene_logic::document::DocumentTextError::InvalidLabel {
                index: 0,
                ..
            }),
            DocumentLoadError::Audio(_)
        ]
    ));
}
