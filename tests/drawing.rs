use scene_logic::button::pressed_transform;
use scene_logic::drawing::{DrawPatch, Placement, Rect, Surface};
use scene_logic::geometry::{Affine, Viewport};
use scene_logic::uv::UvRect;

#[test]
fn surface_rounds_backing_axes_independently() {
    let surface = Surface::from_css([101.0, 99.0], 1.5).unwrap();
    assert_eq!(surface.framebuffer, [152, 149]);
    let clip = Rect {
        origin: [1.0, 1.0],
        size: [1.0, 1.0],
    };
    assert_eq!(surface.scissor(clip), Some([2.0, 146.0, 1.0, 1.0]));
    let collapsed = Surface::from_css([0.25, 99.0], 1.5).unwrap();
    assert_eq!(collapsed.framebuffer, [0, 149]);
    assert_eq!(collapsed.scissor(clip), None);
    assert!(Surface::from_css([1.0, 1.0], 0.0).is_none());
    assert!(Surface::from_css([f64::NAN, 1.0], 1.0).is_none());
    assert!(Surface::from_css([f64::from(u32::MAX), 1.0], 2.0).is_none());
}

#[test]
fn clipping_and_pointer_projection_share_the_runtime_viewport() {
    let view = Viewport::show_all([1280.0, 720.0], [0.0; 4]).unwrap();
    let surface = Surface {
        css: [1280.0, 720.0],
        framebuffer: [2560, 1440],
    };
    let rect = Rect {
        origin: [-20.0, -10.0],
        size: [40.0, 20.0],
    };
    let mut placement = Placement {
        draw: pressed_transform(Affine::IDENTITY, 0.5).unwrap(),
        input: Affine::IDENTITY,
        local_bounds: rect,
        scroll_clip: Some(Rect {
            origin: [-10.0, -10.0],
            size: [30.0, 20.0],
        }),
        visible: true,
        enabled: true,
    };
    let plan = placement
        .draw_plan(
            view,
            surface,
            &[DrawPatch {
                texture: 3,
                local: rect,
                uv: UvRect::FULL,
                flip_x: true,
                repeat: None,
            }],
        )
        .unwrap();
    let (canvas_transform, canvas_clip) = placement.draw_on_surface(view).unwrap();
    assert_eq!(surface.scissor(canvas_clip), Some(plan.scissor));
    assert_eq!(canvas_transform.project([-20.0, 10.0]), [630.0, 355.0]);
    assert_eq!(plan.scissor, [1260.0, 700.0, 60.0, 40.0]);
    assert_eq!(plan.quads[0].texture, 3);
    assert_eq!(
        plan.quads[0].vertices[0],
        [
            2.0 * 630.0 / 1280.0 - 1.0,
            1.0 - 2.0 * 355.0 / 720.0,
            1.0,
            0.0
        ]
    );
    assert!(placement.hit(view, [660.0, 370.0]));
    assert!(!placement.hit(view, [629.0, 360.0]));
    placement.enabled = false;
    assert!(!placement.hit(view, [640.0, 360.0]));
    assert!(placement.draw_plan(view, surface, &[]).is_some());
    placement.draw = Affine::placement([0.0; 2], [0.0, 1.0], 0.0, [false; 2]);
    assert!(placement.draw_on_surface(view).is_none());
    assert!(placement.draw_plan(view, surface, &[]).is_none());
}

#[test]
fn empty_or_invalid_viewports_produce_no_clip_or_draw_plan() {
    let view = Viewport::show_all([1280.0, 720.0], [0.0; 4]).unwrap();
    let surface = Surface {
        css: [1280.0, 720.0],
        framebuffer: [1280, 720],
    };
    let mut placement = Placement {
        draw: Affine::IDENTITY,
        input: Affine::IDENTITY,
        local_bounds: Rect {
            origin: [-10.0; 2],
            size: [20.0; 2],
        },
        scroll_clip: None,
        visible: true,
        enabled: true,
    };
    for invalid in [
        Viewport {
            size: [0.0, 720.0],
            ..view
        },
        Viewport { scale: 0.0, ..view },
        Viewport {
            center: [f64::NAN, 360.0],
            ..view
        },
    ] {
        assert!(invalid.surface_clip(None).is_none());
        assert!(placement.draw_plan(invalid, surface, &[]).is_none());
        assert!(!placement.hit(invalid, [640.0, 360.0]));
        placement.scroll_clip = Some(placement.local_bounds);
        assert!(placement.draw_plan(invalid, surface, &[]).is_none());
        placement.scroll_clip = None;
    }
}
