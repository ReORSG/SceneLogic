use super::*;

use scene_logic::document::{FrameAsset, FrameLabel, FrameState};
use scene_logic::drawing::{DrawPatch, Rect, Surface};
use scene_logic::geometry::Viewport;
use scene_logic::input::{Context, HitSelection, Input, Target};
use scene_logic::text::Raster;
use scene_logic::window::OutputLimits;
use std::collections::BTreeMap;

fn layered_scene() -> SceneDocument {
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
    document
}

fn button_assets(
    prepared: &scene_logic::document::PreparedDocument<'_>,
) -> BTreeMap<scene_logic::edit::AssetRef, FrameAsset<'static>> {
    const BOUNDS: Rect = Rect {
        origin: [-20.0, -20.0],
        size: [40.0, 40.0],
    };
    const PATCHES: [DrawPatch; 1] = [DrawPatch {
        texture: 1,
        local: BOUNDS,
        uv: UvRect::FULL,
        flip_x: false,
        repeat: None,
    }];
    prepared
        .layout
        .layers
        .iter()
        .cloned()
        .map(|reference| {
            (
                reference,
                FrameAsset {
                    local_bounds: BOUNDS,
                    patches: &PATCHES,
                    enabled: true,
                },
            )
        })
        .collect()
}

fn prepare(document: &SceneDocument) -> scene_logic::document::PreparedDocument<'_> {
    document
        .prepare(OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap()
}

fn pressed_frame<'a>(
    prepared: &'a scene_logic::document::PreparedDocument<'_>,
    assets: &'a BTreeMap<scene_logic::edit::AssetRef, FrameAsset<'static>>,
) -> (scene_logic::document::SceneFrame<'a>, Viewport, Surface) {
    let frame = prepared.frame(
        assets,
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
    (frame, view, surface)
}

#[test]
fn layer_clip_applies_to_labels_and_ignores_stale_scroll_positions() {
    let document = layered_scene();
    let prepared = prepare(&document);
    let assets = button_assets(&prepared);
    let (frame, view, surface) = pressed_frame(&prepared, &assets);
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
}

#[test]
fn hits_respect_layer_order_scroll_clip_and_disabled_controls() {
    let document = layered_scene();
    let prepared = prepare(&document);
    let mut assets = button_assets(&prepared);
    let (frame, view, surface) = pressed_frame(&prepared, &assets);
    let drawn = frame.draw(view, surface);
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
