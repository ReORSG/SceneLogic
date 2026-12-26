use super::*;

use scene_logic::animation::{SpriteGeometry, particle::GravityEmitter};
use scene_logic::document::{FrameAnimationPart, FrameAsset, FrameLabel, FrameState};
use scene_logic::drawing::Surface;
use scene_logic::edit::AssetRef;
use scene_logic::geometry::{Affine, Viewport};
use scene_logic::text::Raster;
use scene_logic::window::OutputLimits;
use std::collections::BTreeMap;

fn animation_scene(reference: &AssetRef) -> SceneDocument {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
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
    document
}

fn live_particle() -> FrameAnimationPart {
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
    particle
}

fn sprite_geometry() -> SpriteGeometry {
    SpriteGeometry::new(
        Affine([1.0, 0.0, 0.0, 1.0, 4.0, 0.0]),
        TextureSize::new(6, 4).unwrap(),
        [0.5; 2],
        1.0,
        8,
    )
    .unwrap()
    .unwrap()
}

#[test]
fn animation_part_rejects_unsupported_blend_factors() {
    assert!(
        FrameAnimationPart::new(sprite_geometry(), [0.5, 1.0, 0.25, 0.75], [770, 776]).is_none()
    );
}

#[test]
fn prepared_scene_composes_animation_parts_and_labels_under_the_same_clip() {
    let reference = AssetRef::parse("animation.fx").unwrap();
    let background = AssetRef::parse("background.main").unwrap();
    let document = animation_scene(&reference);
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
    let mut geometry = sprite_geometry();
    let tint = [0.5, 1.0, 0.25, 0.75];
    let blend = [770, 1];
    let first = FrameAnimationPart::new(geometry, tint, blend).unwrap();
    geometry.patch.texture = 3;
    let second = FrameAnimationPart::new(geometry, [1.0; 4], [770, 771]).unwrap();
    let particle = live_particle();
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
