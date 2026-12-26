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
fn diagnostic_load_plan_keeps_valid_resources_with_incompatible_audio() {
    use scene_logic::document::DocumentLoadError;
    use scene_logic::loading::{Dependency, Priority, Role, Stage};
    use serde_json::json;
    use std::collections::BTreeSet;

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
fn prepared_scene_draw_and_hits_follow_layer_order_and_scroll_clip() {
    use scene_logic::document::{FrameAsset, FrameLabel, FrameState};
    use scene_logic::drawing::{DrawPatch, Rect, Surface};
    use scene_logic::geometry::Viewport;
    use scene_logic::input::{Context, HitSelection, Input, Target};
    use scene_logic::text::Raster;
    use scene_logic::window::OutputLimits;
    use std::collections::BTreeMap;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let source = serde_json::json!({"file":"./assets/ui/button.png",
        "uv":{"u0":0,"v0":0,"u1":1,"v1":1}});
    for name in ["back", "front"] {
        document.asset_order.push(format!("ui.button.{name}"));
        document.assets.ui.button.insert(
            name.into(),
            serde_json::json!({
                "px":0,"py":0,"sx":1,"sy":1,"rotate":0,"press_scale":0.5,
                "state":{"idle":source,"on push":source}
            }),
        );
    }
    document.asset_order.push("ui.image.cover".into());
    document.assets.ui.button.get_mut("front").unwrap()["flip_x"] = true.into();
    let label = serde_json::json!({"text":"Preview","offset_x":8,"offset_y":0,
        "font":"./assets/fonts/ui.ttf","font_size":24,"color":"#FFFFFFFF"});
    document.assets.ui.button.get_mut("front").unwrap()["texts"] =
        serde_json::json!([label, label]);
    document.assets.ui.image.insert(
        "cover".into(),
        serde_json::json!({
            "file":"./assets/ui/cover.png","px":35,"py":0,"sx":1,"sy":1,"rotate":0
        }),
    );
    document.scroll_groups.insert(
        "clip".into(),
        serde_json::json!({
            "px":0,"py":0,"width":20,"height":20,"scroll_x":false,"scroll_y":false,
            "members":["ui.button.front"]
        }),
    );
    let prepared = document
        .prepare(OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap();
    let bounds = Rect {
        origin: [-20.0, -20.0],
        size: [40.0, 40.0],
    };
    let patches = [DrawPatch {
        texture: 1,
        local: bounds,
        uv: UvRect::FULL,
        flip_x: false,
        repeat: None,
    }];
    let mut assets: BTreeMap<_, _> = prepared
        .layout
        .layers
        .iter()
        .cloned()
        .map(|reference| {
            (
                reference,
                FrameAsset {
                    local_bounds: bounds,
                    patches: &patches,
                    enabled: true,
                },
            )
        })
        .collect();
    let frame = prepared.frame(
        &assets,
        &FrameState {
            visible: &prepared.initial_visible,
            scroll_positions: &Default::default(),
            pressed: prepared.layout.layers.get(1),
        },
    );
    let view = Viewport::show_all([1280.0, 720.0], [0.0; 4]).unwrap();
    let surface = Surface {
        css: [1280.0, 720.0],
        framebuffer: [1280, 720],
    };
    let drawn = frame.draw(view, surface);
    assert_eq!(drawn[1].0.as_str(), "ui.button.front");
    assert_eq!(drawn[1].1.scissor, [630.0, 350.0, 20.0, 20.0]);
    let other_viewport =
        scene_logic::scroll::ScrollViewport::new([0.0; 2], [20.0; 2], [true; 2]).unwrap();
    let stale_scroll = BTreeMap::from([("clip", other_viewport.position([100.0, 100.0]).unwrap())]);
    let restored = prepared.frame(
        &assets,
        &FrameState {
            visible: &prepared.initial_visible,
            scroll_positions: &stale_scroll,
            pressed: prepared.layout.layers.get(1),
        },
    );
    assert_eq!(restored.draw(view, surface), drawn);
    assert_eq!(
        restored.hits(view, [640.0, 360.0]),
        frame.hits(view, [640.0, 360.0])
    );
    let labels = BTreeMap::from([(
        drawn[1].0.clone(),
        vec![
            None,
            Some(FrameLabel {
                raster: Raster::from_measured_bounds([0.0, 0.0, 12.0, 8.0]).unwrap(),
                texture: 2,
            }),
        ],
    )]);
    let with_labels = frame.draw_with_labels(view, surface, &labels);
    let plan = &with_labels[1].1;
    assert_eq!(plan.scissor, drawn[1].1.scissor);
    assert_eq!(plan.quads.len(), 2);
    let text = &plan.quads[1];
    assert_eq!(text.texture, 2);
    let [left, right] = [text.vertices[0][0], text.vertices[2][0]].map(|clip| (clip + 1.0) * 640.0);
    assert_eq!([left, right], [633.0, 639.0]);
    let overlap = frame.hits(view, [640.0, 360.0]);
    let context = Context {
        scene_instance: 1,
        layout_revision: 1,
    };
    let mut input = Input::default();
    assert!(
        input
            .press(context, 0, &overlap, None, HitSelection::Unique)
            .is_none()
    );
    let press = input
        .press(context, 0, &overlap, None, HitSelection::Frontmost)
        .unwrap();
    assert_eq!(press.target, Target::Button(drawn[1].0));
    assert_eq!(
        frame.hits(view, [655.0, 360.0])[0].target,
        Target::Button(drawn[0].0)
    );
    assert_eq!(
        frame.frontmost_visual_path(view, &[[640.0, 360.0], [650.0, 360.0]]),
        Some(drawn[1].0)
    );
    assert_eq!(
        frame.frontmost_visual_path(view, &[[655.0, 360.0]]),
        Some(drawn[2].0)
    );
    assert_eq!(
        frame.frontmost_visual_path(view, &[[640.0, 360.0], [655.0, 360.0], [640.0, 360.0]]),
        None
    );
    assert_eq!(frame.frontmost_visual_path(view, &[]), None);
    assert!(frame.captured_control_path(drawn[0].0, view, &[[640.0, 360.0], [655.0, 360.0]]));
    assert!(!frame.captured_control_path(drawn[1].0, view, &[[640.0, 360.0], [655.0, 360.0]]));
    assert!(!frame.captured_control_path(drawn[2].0, view, &[[655.0, 360.0]]));
    assert!(!frame.captured_control_path(drawn[0].0, view, &[]));

    let disabled = drawn[1].0.clone();
    assets.get_mut(&disabled).unwrap().enabled = false;
    let frame = prepared.frame(
        &assets,
        &FrameState {
            visible: &prepared.initial_visible,
            scroll_positions: &Default::default(),
            pressed: None,
        },
    );
    assert_eq!(frame.hits(view, [640.0, 360.0]).len(), 2);
    assert!(!frame.captured_control_path(&disabled, view, &[[640.0, 360.0]]));
}

#[test]
fn prepared_scene_composes_animation_parts_and_labels_under_the_same_clip() {
    use scene_logic::animation::{SpriteGeometry, particle::GravityEmitter};
    use scene_logic::document::{FrameAnimationPart, FrameAsset, FrameLabel, FrameState};
    use scene_logic::drawing::Surface;
    use scene_logic::edit::AssetRef;
    use scene_logic::geometry::{Affine, Viewport};
    use scene_logic::text::Raster;
    use scene_logic::window::OutputLimits;
    use std::collections::BTreeMap;

    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let reference = AssetRef::parse("animation.fx").unwrap();
    let background = AssetRef::parse("background.main").unwrap();
    document.assets.background.insert(
        "main".into(),
        serde_json::json!({"file":"./assets/back.png"}),
    );
    document.asset_order.push(reference.as_str().into());
    document.assets.animation.insert(
        "fx".into(),
        serde_json::json!({
            "file":"./assets/fx.ExportJson","key":"idle","px":10,"py":0,"sx":2,"sy":1,"rotate":0,
            "texts":[{"text":"Preview","offset_x":0,"offset_y":0,
                      "font":"./assets/fonts/ui.ttf","font_size":24,"color":"#FFFFFFFF"}]
        }),
    );
    document.scroll_groups.insert(
        "clip".into(),
        serde_json::json!({
            "px":0,"py":0,"width":80,"height":60,"scroll_x":true,"scroll_y":false,
            "members":[reference.as_str()]
        }),
    );
    let prepared = document
        .prepare(OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap();
    let group = prepared.scroll_groups["clip"].viewport;
    let backdrop = [scene_logic::drawing::DrawPatch {
        texture: 1,
        local: scene_logic::drawing::Rect {
            origin: [-640.0, -360.0],
            size: [1280.0, 720.0],
        },
        uv: scene_logic::uv::UvRect::FULL,
        flip_x: false,
        repeat: None,
    }];
    let assets = BTreeMap::from([
        (
            background.clone(),
            FrameAsset {
                local_bounds: backdrop[0].local,
                patches: &backdrop,
                enabled: false,
            },
        ),
        (
            reference.clone(),
            FrameAsset {
                local_bounds: group.rect,
                patches: &[],
                enabled: false,
            },
        ),
    ]);
    let positions = BTreeMap::from([("clip", group.position([3.0, 0.0]).unwrap())]);
    let frame = prepared.frame(
        &assets,
        &FrameState {
            visible: &prepared.initial_visible,
            scroll_positions: &positions,
            pressed: None,
        },
    );
    let mut geometry = SpriteGeometry::new(
        Affine([1.0, 0.0, 0.0, 1.0, 4.0, 0.0]),
        TextureSize::new(6, 4).unwrap(),
        [0.5; 2],
        1.0,
        8,
    )
    .unwrap()
    .unwrap();
    let tint = [0.5, 1.0, 0.25, 0.75];
    let blend = [770, 1];
    assert!(FrameAnimationPart::new(geometry, tint, [770, 776]).is_none());
    let first = FrameAnimationPart::new(geometry, tint, blend).unwrap();
    geometry.patch.texture = 3;
    let second = FrameAnimationPart::new(geometry, [1.0; 4], [770, 771]).unwrap();
    let emitter = GravityEmitter::from_json(&serde_json::json!({
        "emitterType":0,"maxParticles":1,"particleLifespan":2,"blendFuncDestination":1
    }))
    .unwrap();
    let export = scene_logic::export::ExportDocument::parse(
        br#"{
        "armature_data":[{"name":"test","bone_data":[{"name":"emitter","x":4,"display_index":0,
            "display_data":[{"name":"spark.plist","displayType":2}]}]}],
        "animation_data":[{"name":"test","mov_data":[{"name":"flash","dr":120,
            "mov_bone_data":[{"name":"emitter","frame_data":[{"fi":0,"dI":0,
                "color":{"r":128.5,"g":255,"b":63.5,"a":192}}]}]}]}]
    }"#,
        4096,
    )
    .unwrap();
    let pose = export
        .armature_movement(None, "flash")
        .unwrap()
        .render_pose(1.5)
        .unwrap();
    let [particle] = FrameAnimationPart::from_particle_display(
        pose.draw[0],
        &emitter,
        TextureSize::new(6, 4).unwrap(),
        9,
    )
    .unwrap()
    .try_into()
    .unwrap_or_else(|_| panic!("one live particle"));
    let order = BTreeMap::from([(reference.clone(), vec![first, second, particle])]);
    let rasters = BTreeMap::from([(
        reference,
        vec![Some(FrameLabel {
            raster: Raster::from_measured_bounds([0.0, 0.0, 12.0, 8.0]).unwrap(),
            texture: 5,
        })],
    )]);
    let view = Viewport::show_all([1280.0, 720.0], [0.0; 4]).unwrap();
    let surface = Surface {
        css: [1280.0, 720.0],
        framebuffer: [1280, 720],
    };
    let output = frame.draw_with_resources(view, surface, &rasters, &order);
    let [(first_ref, first_plan), (_, plan)] = output.as_slice() else {
        panic!("background and animation plans");
    };
    assert_eq!(*first_ref, &background);
    assert_eq!(first_plan.scissor, [0.0, 0.0, 1280.0, 720.0]);
    assert_eq!(first_plan.quads[0].texture, 1);
    assert_eq!(plan.scissor, [600.0, 330.0, 80.0, 60.0]);
    assert_eq!(
        plan.quads
            .iter()
            .map(|quad| quad.texture)
            .collect::<Vec<_>>(),
        [8, 3, 9, 5]
    );
    assert_eq!(plan.quads[0].tint, tint);
    assert_eq!(plan.quads[0].blend, blend);
    assert_eq!((plan.quads[0].vertices[0][0] + 1.0) * 640.0, 649.0);
    assert_eq!(plan.quads[2].vertices, plan.quads[0].vertices);
    assert_eq!(
        plan.quads[2].tint,
        [128.0, 255.0, 64.0, 192.0].map(|value| value / 255.0)
    );
    assert_eq!(plan.quads[2].blend, blend);
}

#[test]
fn released_button_applies_scroll_then_resolves_allowed_transition() {
    use scene_logic::bindings::{Handler, InteractiveKind};
    use scene_logic::document::{ActionOutcome, ActionTransitionError, ControlIntent};
    use scene_logic::input::{Context, Press, Release, Target};
    use scene_logic::window::OutputLimits;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let source = serde_json::json!({"file":"./assets/ui/button.png",
        "uv":{"u0":0,"v0":0,"u1":1,"v1":1}});
    document.asset_order.push("ui.button.start".into());
    document.assets.ui.button.insert(
        "start".into(),
        serde_json::json!({
            "px":0,"py":0,"sx":1,"sy":1,"rotate":0,
            "state":{"idle":source,"on push":source},
            "events":[{"type":"hide_scroll_group","group":"panel"},{"type":"show_scroll_group","group":"reveal"}],
            "transition":{"mode":"conditional","routes":[{"condition":"ready","scene":"home"}]}
        }),
    );
    document.scroll_groups.insert(
        "panel".into(),
        serde_json::json!({
            "px":0,"py":0,"width":20,"height":20,"scroll_x":false,"scroll_y":false,"members":[]
        }),
    );
    document
        .scroll_groups
        .insert("reveal".into(), document.scroll_groups["panel"].clone());
    let layout = document.layout().unwrap();
    let graph = document.visibility_graph(&layout).unwrap();
    let initial = graph.visibility(&graph.initial_on(), &Default::default());
    assert_eq!(initial.groups, [("panel", true), ("reveal", false)].into());
    let prepared = document
        .prepare(OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap();
    let handlers = [(
        "start_action",
        Handler {
            kind: InteractiveKind::Button,
            scenes: None,
            executable: true,
            same_scene: false,
        },
    )]
    .into();
    let bindings = prepared
        .bind_actions([("start", "start_action")], &handlers)
        .unwrap();
    let press = Press {
        pointer: 1,
        target: Target::Button(&prepared.layout.layers[0]),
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
    let Some(ControlIntent::Button(intent)) = bindings
        .intent(Release {
            press,
            activate: true,
        })
        .unwrap()
    else {
        panic!("expected a button intent")
    };
    let mut overrides = Default::default();
    intent
        .apply_scroll(&initial.groups, &mut overrides)
        .unwrap();
    assert_eq!(overrides.get("panel"), Some(&false));
    assert_eq!(overrides.get("reveal"), Some(&true));
    assert_eq!(intent.action, Some("start_action"));
    let mut delegated = intent.begin_action().unwrap();
    assert_eq!(delegated.delegate(), Ok(()));
    assert_eq!(
        delegated.delegate(),
        Err(ActionTransitionError::DelegationUnavailable)
    );
    assert_eq!(
        intent.next_scene(delegated.complete(true, false).unwrap(), |_| panic!()),
        Ok(None)
    );
    assert_eq!(
        intent.begin_action().unwrap().complete(true, false),
        Err(ActionTransitionError::PermissionRequired)
    );
    assert_eq!(
        intent.next_scene(
            intent
                .begin_action()
                .unwrap()
                .complete(false, true)
                .unwrap(),
            |_| panic!()
        ),
        Ok(None)
    );
    let allowed = intent.begin_action().unwrap().complete(true, true).unwrap();
    assert_eq!(allowed, ActionOutcome::AllowTransition);
    assert_eq!(
        intent.next_scene(allowed, |condition| Some(condition == "ready")),
        Ok(SceneName::new("home"))
    );
    let mut intent = intent;
    intent.transition = Some(scene_logic::transition::Transition::back());
    assert_eq!(
        intent.next_request(ActionOutcome::PreventTransition, |_| panic!()),
        Ok(None)
    );
    assert_eq!(
        intent.next_request(ActionOutcome::AllowTransition, |_| panic!()),
        Ok(Some(scene_logic::document::TransitionRequest::Back))
    );
}

#[test]
fn external_button_index_distinguishes_embedded_definitions_from_references() {
    use scene_logic::bindings::BindingError;
    use scene_logic::document::ControlIndexError;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    for name in ["already_here", "ambiguous"] {
        document
            .assets
            .ui
            .button
            .insert(name.into(), serde_json::json!({}));
    }
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "events": [
                {"type":"show_existing","target":"ui.button.already_here"},
                {"type":"show","asset":{"group":"button","name":"ambiguous","data":{}}},
                {"type":"show","asset":{"group":"button","name":"embedded","data":{}}}
            ]
        }),
    );
    let index = document.control_index().unwrap();
    let names = index.button_names();
    assert_eq!(names.unique, ["already_here", "embedded"]);
    assert_eq!(names.ambiguous, ["ambiguous"]);
    assert_eq!(
        index
            .external_mapping([("embedded", 42_u32)], |id| *id == 42)
            .unwrap()["embedded"],
        42
    );
    assert_eq!(
        index.external_mapping([("embedded", 41_u32)], |id| *id == 42),
        Err(BindingError::UnknownExternalTarget("embedded"))
    );
    assert_eq!(
        index.external_mapping([("ambiguous", 42_u32)], |_| true),
        Err(BindingError::AmbiguousControl("ambiguous"))
    );
    document
        .assets
        .ui
        .button
        .insert("bad\nname".into(), serde_json::json!({}));
    assert!(matches!(
        document.control_index(),
        Err(ControlIndexError::InvalidControl)
    ));
    document.assets.ui.button.remove("bad\nname");
    document.assets.ui.toggle.get_mut("menu").unwrap()["events"][2]["asset"]["name"] =
        serde_json::json!("bad\tname");
    assert!(matches!(
        document.control_index(),
        Err(ControlIndexError::InvalidControl)
    ));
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
fn inserting_root_registrations_preserves_layers_and_rejects_embedded_collisions() {
    use scene_logic::document::DocumentEditError;
    use scene_logic::edit::{AssetRef, EditError};
    use scene_logic::layout::LoadingFlags;
    use serde_json::json;

    let document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let toggle = AssetRef::new(Kind::Toggle, "details").unwrap();
    let child = AssetRef::new(Kind::Image, "panel").unwrap();
    let toggle_data = json!({"events":[{"type":"show","asset":{
        "group":"image","name":"panel","layer":0,"critical":false,"prefetch":false,"data":{}
    }}]});
    let with_toggle = document
        .insert_root(&toggle, toggle_data, LoadingFlags::default())
        .unwrap();
    assert_eq!(
        with_toggle.layout().unwrap().layers,
        [child.clone(), toggle.clone()]
    );
    assert_eq!(
        with_toggle.insert_root(&child, json!({}), LoadingFlags::default()),
        Err(DocumentEditError::Edit(EditError::NameCollision(
            child.clone()
        )))
    );

    let sound = AssetRef::new(Kind::Se, "tap").unwrap();
    let with_sound = with_toggle
        .insert_root(
            &sound,
            json!({"file":"./assets/tap.hca"}),
            LoadingFlags {
                critical: false,
                prefetch: true,
            },
        )
        .unwrap();
    let layout = with_sound.layout().unwrap();
    assert_eq!(layout.layers, [child, toggle]);
    assert!(layout.nodes[&sound].loading.prefetch);
    assert!(with_toggle.assets.se.is_empty());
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
fn editing_a_sound_updates_background_button_references() {
    use scene_logic::edit::AssetRef;

    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    document
        .assets
        .se
        .insert("tap".into(), serde_json::json!({}));
    document.assets.background.insert(
        "main".into(),
        serde_json::json!({"button": {"se": "tap"}, "metadata": {"se": "tap"}}),
    );
    let original = AssetRef::new(Kind::Se, "tap").unwrap();
    let renamed = document.rename_asset(&original, "confirm").unwrap();
    assert_eq!(renamed.assets.background["main"]["button"]["se"], "confirm");

    let selected = [AssetRef::new(Kind::Se, "confirm").unwrap()].into();
    let deleted = renamed
        .delete_assets(&selected, &Default::default())
        .unwrap();
    assert!(
        deleted.assets.background["main"]["button"]
            .get("se")
            .is_none()
    );
    assert_eq!(deleted.assets.background["main"]["metadata"]["se"], "tap");
}

#[test]
fn deleting_a_toggle_removes_its_child_and_compacts_remaining_layers() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    for (name, child, layer, default) in [("a", "first", 0, "on"), ("b", "second", 3, "off")] {
        document
            .asset_order
            .push(format!("ui.toggle button.{name}"));
        document.assets.ui.toggle.insert(
            name.into(),
            serde_json::json!({
                "default": default, "group": "tabs",
                "events": [{"type": "show", "asset": {
                    "group": "image", "name": child, "layer": layer,
                    "critical": false, "prefetch": false, "data": {}
                }}]
            }),
        );
    }
    document.critical.push("ui.toggle button.a".into());
    document.scroll_groups.insert(
        "panels".into(),
        serde_json::json!({
            "px": 0, "py": 0, "width": 100, "height": 90, "scroll_x": false, "scroll_y": true,
            "members": ["ui.image.first", "ui.image.second"]
        }),
    );
    let selected = [scene_logic::edit::AssetRef::parse("ui.toggle button.a").unwrap()].into();
    let next = document
        .delete_assets(&selected, &Default::default())
        .unwrap();
    assert!(next.critical.is_empty());
    assert_eq!(
        next.scroll_groups["panels"]["members"],
        serde_json::json!(["ui.image.second"])
    );
    let survivor = &next.assets.ui.toggle["b"];
    assert!(survivor.get("group").is_none());
    assert_eq!(survivor["default"], "off");
    assert_eq!(survivor["events"][0]["asset"]["layer"], 1);
    let layout = next.layout().unwrap();
    assert!(next.visibility_graph(&layout).is_ok());
}

#[test]
fn converts_image_to_toggle_and_back_without_leaving_child_references() {
    use scene_logic::document::ImageState;
    use scene_logic::edit::AssetRef;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let image = AssetRef::parse("ui.image.banner").unwrap();
    let toggle = AssetRef::parse("ui.toggle button.banner").unwrap();
    document.asset_order.push(image.as_str().into());
    document.prefetch.push(image.as_str().into());
    document.assets.ui.image.insert(
        "banner".into(),
        serde_json::json!({
            "file": "./assets/ui/banner.png", "px": 21, "py": 8, "sx": 2, "sy": 1, "rotate": 0
        }),
    );
    let mut next = document
        .convert_visual_asset(&image, Kind::Toggle, None, &Default::default())
        .unwrap();
    assert_eq!(next.prefetch, [toggle.as_str()]);
    let record = next.assets.ui.toggle.get_mut("banner").unwrap();
    assert_eq!(record["default"], "off");
    assert_eq!(record["state"]["on"]["uv"]["u1"], 1);
    record["state"]["on"]["file"] = "./assets/ui/active.png".into();
    record["events"] = serde_json::json!([{"type":"show", "asset":{
        "group":"image", "name":"child", "layer":1, "critical":false, "prefetch":false, "data":{}
    }}]);
    let next = next
        .convert_visual_asset(
            &toggle,
            Kind::Image,
            Some(ImageState::Pressed),
            &Default::default(),
        )
        .unwrap();
    assert_eq!(next.asset_order, [image.as_str()]);
    assert_eq!(next.prefetch, [image.as_str()]);
    assert_eq!(
        next.assets.ui.image["banner"]["file"],
        "./assets/ui/active.png"
    );
    assert_eq!(next.assets.ui.image["banner"]["sx"], 2);
    assert_eq!(next.layout().unwrap().nodes.len(), 1);
}

#[test]
fn duplicate_toggle_keeps_text_and_appends_a_distinct_show_subtree() {
    use scene_logic::edit::AssetRef;
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "px": 10, "py": 20, "sx": 1, "sy": 1, "rotate": 0, "group": "tabs",
            "texts": [{"text": "Label"}],
            "events": [{"type": "show", "asset": {
                "group": "image", "name": "panel", "layer": 0,
                "critical": false, "prefetch": false, "data": {}
            }}]
        }),
    );
    let root = AssetRef::parse("ui.toggle button.menu").unwrap();
    let child = AssetRef::parse("ui.image.panel").unwrap();
    assert!(
        document
            .duplicate_asset(&root, "copy", &Default::default())
            .is_err()
    );
    let next = document
        .duplicate_asset(&root, "copy", &[(child, "copy_panel".into())].into())
        .unwrap();
    let copy = &next.assets.ui.toggle["copy"];
    assert!(copy.get("group").is_none());
    assert_eq!(copy["px"].as_f64(), Some(42.0));
    assert_eq!(copy["py"].as_f64(), Some(-12.0));
    assert_eq!(copy["texts"], document.assets.ui.toggle["menu"]["texts"]);
    let layout = next.layout().unwrap();
    assert_eq!(
        layout
            .layers
            .iter()
            .map(AssetRef::as_str)
            .collect::<Vec<_>>(),
        [
            "ui.image.panel",
            "ui.toggle button.menu",
            "ui.image.copy_panel",
            "ui.toggle button.copy",
        ]
    );
}

#[test]
fn copying_roots_from_a_snapshot_preserves_layer_order_and_remaps_targets() {
    use scene_logic::edit::AssetRef;
    use serde_json::json;

    let title = SceneName::new("title").unwrap();
    let mut destination = resolved_scene(SCENE, title).unwrap();
    let place = json!({"px": 5, "py": 11, "sx": 1, "sy": 1, "rotate": 0});
    destination
        .assets
        .ui
        .image
        .insert("shared".into(), place.clone());
    destination.asset_order.push("ui.image.shared".into());
    let mut source = destination.clone();
    source.scene = "source".into();
    source
        .assets
        .se
        .insert("tap".into(), json!({"file":"./assets/source.hca"}));
    destination
        .assets
        .se
        .insert("tap".into(), json!({"file":"./assets/destination.hca"}));
    source.assets.ui.image.insert("panel".into(), place.clone());
    source
        .assets
        .ui
        .image
        .insert("source_only".into(), place.clone());
    source.assets.ui.toggle.insert(
        "menu".into(),
        json!({
            "px": 5, "py": 11, "sx": 1, "sy": 1, "rotate": 0, "group": "tabs", "se":"tap",
            "events": [
                {"type": "show_existing", "target": "ui.image.panel"},
                {"type": "hide", "target": "ui.image.source_only"},
                {"type": "show_existing", "target": "ui.image.shared"},
                {"type": "show", "asset": {"group":"image", "name":"inner", "layer": 1,
                    "critical": false, "prefetch": false, "data": place}}
            ],
        }),
    );
    source.asset_order = [
        "ui.toggle button.menu",
        "ui.image.panel",
        "ui.image.shared",
        "ui.image.source_only",
    ]
    .map(str::to_owned)
    .into();
    let menu = AssetRef::parse("ui.toggle button.menu").unwrap();
    let panel = AssetRef::parse("ui.image.panel").unwrap();
    let inner = AssetRef::parse("ui.image.inner").unwrap();
    let roots = [panel.clone(), menu.clone()].into();
    let names = [
        (panel, "panel_2".into()),
        (menu, "menu_2".into()),
        (inner, "inner_2".into()),
    ]
    .into();
    let next = destination
        .copy_roots(&source, &roots, &names, [64.0, -64.0])
        .unwrap();
    assert_eq!(destination.asset_order, ["ui.image.shared"]);
    assert_eq!(
        next.asset_order,
        [
            "ui.image.shared",
            "ui.toggle button.menu_2",
            "ui.image.panel_2"
        ]
    );
    let copied = &next.assets.ui.toggle["menu_2"];
    assert_eq!(copied["se"], "tap_2");
    assert_eq!(next.assets.se["tap_2"], source.assets.se["tap"]);
    assert_eq!(copied["events"][0]["target"], "ui.image.panel_2");
    assert_eq!(copied["events"].as_array().unwrap().len(), 3);
    assert_eq!(copied["events"][1]["target"], "ui.image.shared");
    assert_eq!(copied["events"][2]["asset"]["name"], "inner_2");
    assert_eq!(copied["events"][2]["asset"]["layer"], 2);
    assert_eq!(copied["px"], 69.0);
    assert_eq!(copied["py"], -53.0);
    assert!(next.copy_roots(&source, &roots, &names, [0.0; 2]).is_err());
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

#[test]
fn embedded_button_transition_reads_conditions_in_wire_order() {
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "events": [{"type": "show", "asset": {
                "group": "button", "name": "start", "layer": 1,
                "critical": false, "prefetch": false, "data": {
                    "transition": {"mode": "conditional", "routes": [
                        {"condition": "ready", "scene": "home"},
                        {"condition": "fallback", "scene": "setup"}
                    ]}
                }
            }}]
        }),
    );
    let layout = document.layout().unwrap();
    let transitions = scene_logic::document::button_transitions(&layout).unwrap();
    let (reference, binding) = transitions.first_key_value().unwrap();
    assert_eq!(reference.as_str(), "ui.button.start");
    let mut evaluated = Vec::new();
    let destination = binding
        .as_transition()
        .resolve(|condition| {
            evaluated.push(condition.to_owned());
            Some(true)
        })
        .unwrap();
    assert_eq!(destination, SceneName::new("home"));
    assert_eq!(evaluated, ["ready"]);
}

#[test]
fn wire_toggle_switches_exclusive_group_and_existing_assets() {
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.scroll_groups.insert(
        "panels".into(),
        serde_json::json!({
            "px": 12, "py": 8, "width": 40, "height": 20,
            "scroll_x": false, "scroll_y": false,
            "members": ["ui.image.first", "ui.image.second"]
        }),
    );
    for (toggle, panel, default) in [("a", "first", "on"), ("b", "second", "off")] {
        let target = format!("ui.image.{panel}");
        document
            .asset_order
            .extend([format!("ui.toggle button.{toggle}"), target.clone()]);
        document
            .assets
            .ui
            .image
            .insert(panel.into(), serde_json::json!({}));
        document.assets.ui.toggle.insert(
            toggle.into(),
            serde_json::json!({
                "default": default,
                "group": "tabs",
                "events": [{"type": "show_existing", "target": target}]
            }),
        );
    }
    let layout = document.layout().unwrap();
    let graph = document.visibility_graph(&layout).unwrap();
    let initial = graph.initial_on();
    let visible = graph.visibility(&initial, &Default::default());
    assert!(visible.nodes.contains("ui.image.first"));
    assert!(!visible.nodes.contains("ui.image.second"));
    let next = graph
        .propose_toggle("ui.toggle button.b", true, &initial, &visible)
        .unwrap();
    let visible = graph.visibility(&next, &Default::default());
    assert!(!visible.nodes.contains("ui.image.first"));
    assert!(visible.nodes.contains("ui.image.second"));
    let groups = document.scroll_group_bindings().unwrap();
    assert_eq!(groups["panels"].viewport.rect.origin, [-8.0, -2.0]);
    assert_eq!(groups["panels"].viewport.axes, [false, false]);
    let mut renamed_group = document.clone();
    let viewport = renamed_group.scroll_groups.remove("panels").unwrap();
    renamed_group
        .scroll_groups
        .insert("枠".repeat(128), viewport.clone());
    assert!(renamed_group.scroll_group_bindings().is_ok());
    renamed_group
        .scroll_groups
        .insert("枠".repeat(129), viewport);
    assert_eq!(
        renamed_group.scroll_group_bindings(),
        Err(scene_logic::document::ScrollGroupError::Registry)
    );
    let button = serde_json::json!({"events": [{"type": "hide_scroll_group", "group": "panels"}]});
    let commands = scene_logic::document::scroll_commands(&button).unwrap();
    let mut overrides = Default::default();
    scene_logic::scroll::apply_group_commands(&visible.groups, &mut overrides, None, &commands)
        .unwrap();
    assert!(
        !graph
            .visibility(&next, &overrides)
            .nodes
            .contains("ui.image.second")
    );
    let source = scene_logic::edit::AssetRef::parse("ui.image.second").unwrap();
    let renamed = document.rename_asset(&source, "second_panel").unwrap();
    assert!(
        renamed
            .asset_order
            .contains(&"ui.image.second_panel".into())
    );
    assert_eq!(
        renamed.scroll_groups["panels"]["members"][1],
        "ui.image.second_panel"
    );
    assert_eq!(
        renamed.assets.ui.toggle["b"]["events"][0]["target"],
        "ui.image.second_panel"
    );
    let layout = renamed.layout().unwrap();
    assert!(renamed.visibility_graph(&layout).is_ok());
    let members = ["a"].into();
    let regrouped = renamed
        .configure_toggle_group(
            &members,
            scene_logic::document::ToggleGrouping::Independent,
            &Default::default(),
        )
        .unwrap();
    assert!(
        regrouped
            .assets
            .ui
            .toggle
            .values()
            .all(|toggle| toggle.get("group").is_none())
    );
    assert_eq!(regrouped.assets.ui.toggle["a"]["default"], "on");
}

#[test]
fn scroll_group_renaming_and_deletion_update_button_commands() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    document.asset_order.push("ui.button.open".into());
    document.assets.ui.button.insert(
        "open".into(),
        serde_json::json!({
            "events": [{"type": "toggle_scroll_group", "group": "old"}]
        }),
    );
    let settings = serde_json::json!({
        "px": 0, "py": 0, "width": 100, "height": 90,
        "scroll_x": false, "scroll_y": true, "members": []
    });
    let document = document
        .set_scroll_group(None, "old", settings.clone())
        .unwrap();
    let renamed = document
        .set_scroll_group(Some("old"), "new", settings)
        .unwrap();
    assert_eq!(
        renamed.assets.ui.button["open"]["events"][0]["group"],
        "new"
    );
    let removed = renamed.remove_scroll_group("new").unwrap();
    assert!(
        removed.assets.ui.button["open"]["events"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        serde_json::to_value(removed)
            .unwrap()
            .get("scroll_groups")
            .is_none()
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
#[test]
fn draft_root_order_preserves_unplaced_registry_entries() {
    let roots = ["ui.image.a", "ui.image.b", "ui.image.c", "ui.image.d"].map(String::from);
    let order = serde_json::json!(["ui.image.d", null, "ui.image.b", "ui.image.d"]);
    let sorted = scene_logic::document::draft_root_order(&roots, order.as_array().unwrap());
    assert_eq!(sorted, [1, 3, 0, 2]);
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
fn overlay_options_and_button_commands_are_validated_together() {
    use scene_logic::document::{
        OverlayCommand, OverlayOptions, button_overlay_commands, scroll_commands,
    };
    let mut value: serde_json::Value = serde_json::from_str(SCENE).unwrap();
    value["overlays"] = serde_json::json!(["picker"]);
    value["overlay_options"] = serde_json::json!({"close_on_outside_tap":true,
        "window_bounds":{"px":0,"py":0,"width":640,"height":400},"dim_below":false});
    value["assets"]["ui"]["button"]["open"] = serde_json::json!({"px":0,"py":0,"sx":1,"sy":1,"rotate":0,
        "state":{"idle":{"file":"./assets/a.png"},"on push":{"file":"./assets/a.png"}}});
    value["asset_order"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("ui.button.open"));
    let button = &mut value["assets"]["ui"]["button"]["open"];
    button["events"] =
        serde_json::json!([{"type":"open_overlay","scene":"picker"},{"type":"close_overlay"}]);
    let parsed = SceneDocument::from_resolved_value(value.clone(), None).unwrap();
    let options = parsed.overlay_options.unwrap();
    assert!(!options.dim_below);
    assert!(!options.outside([320., 200.]));
    assert!(options.outside([321., 0.]));
    assert!(OverlayOptions::default().dim_below);
    let button = parsed.assets.ui.button.values().next().unwrap();
    assert_eq!(
        button_overlay_commands(button).unwrap(),
        [
            OverlayCommand::Open(SceneName::new("picker").unwrap()),
            OverlayCommand::Close
        ]
    );
    assert!(scroll_commands(button).unwrap().is_empty());
    let mut invalid = value.clone();
    invalid["overlays"] = serde_json::json!([]);
    assert!(
        SceneDocument::from_resolved_value(invalid, None)
            .unwrap_err()
            .contains("unregistered open_overlay")
    );
    value["overlay_options"] = serde_json::json!({"close_on_outside_tap":true});
    assert!(SceneDocument::from_resolved_value(value, None).is_err());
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
