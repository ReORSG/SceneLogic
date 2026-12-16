use scene_logic::button::{
    ButtonError, ButtonGeometry, ButtonVisual, Edges, Part, TextureRole, pressed_transform,
};
use scene_logic::geometry::Affine;
use scene_logic::uv::{TextureSize, UvRect};

#[test]
fn variable_button_preserves_edges_and_reports_partial_final_tile() {
    let texture = TextureSize::new(16, 16).unwrap();
    let part = |uv| Part {
        texture,
        uv: UvRect::new(uv).unwrap(),
    };
    let edge = part([0.0, 0.0, 0.5, 0.5]);
    let tile = part([0.0, 0.0, 0.375, 0.5]);
    let right = part([0.5, 0.5, 1.0, 1.0]);
    for (layout, flips) in [(Edges::Left, [false, true]), (Edges::Right, [true, false])] {
        let [left, middle, right] = ButtonGeometry::compose(29, edge, tile, layout)
            .unwrap()
            .patches;
        assert_eq!([left.flip_x, right.flip_x], flips);
        assert_eq!([left.width, middle.width, right.width], [8, 13, 8]);
        assert_eq!(middle.repeat_x, 13.0 / 6.0);
    }
    let [left, _, right_patch] = ButtonGeometry::compose(29, edge, tile, Edges::Separate { right })
        .unwrap()
        .patches;
    assert_eq!(right_patch.texture, TextureRole::Right);
    assert_eq!(right_patch.uv, right.uv);
    assert_ne!(left.uv, right_patch.uv);
    let [left, middle, right] =
        ButtonGeometry::compose(9, edge, tile, Edges::Both { left: 3, right: 5 })
            .unwrap()
            .patches;
    assert_eq!(left.uv.edges(), [0.0, 0.0, 0.1875, 0.5]);
    assert_eq!(right.uv.edges(), [0.1875, 0.0, 0.5, 0.5]);
    assert_eq!(middle.width, 1);
    assert_eq!(
        ButtonGeometry::compose(16, edge, tile, Edges::Left),
        Err(ButtonError::EmptyMiddle)
    );
    assert_eq!(
        ButtonGeometry::compose(
            29,
            edge,
            Part {
                texture,
                uv: UvRect::FULL
            },
            Edges::Left
        ),
        Err(ButtonError::HeightMismatch)
    );
    assert_eq!(
        ButtonGeometry::compose(29, edge, tile, Edges::Both { left: 4, right: 5 }),
        Err(ButtonError::Edges)
    );
}

#[test]
fn press_scale_preserves_the_sprite_origin() {
    let idle = Affine::placement([32.0, -16.0], [2.0, 1.0], 0.0, [true, false]);
    let resting = ButtonVisual::select(false, Some(0.5));
    let image = ButtonVisual::select(true, None);
    let scaled = ButtonVisual::select(true, Some(0.5));
    assert_eq!(resting, ButtonVisual::Idle);
    assert_eq!(image, ButtonVisual::PressedImage);
    assert_eq!(resting.draw_transform(idle), Some(idle));
    assert_eq!(image.draw_transform(idle), Some(idle));
    assert_eq!(scaled, ButtonVisual::ScaledIdle(0.5));
    let pressed = scaled.draw_transform(idle).unwrap();
    assert_eq!(pressed.project([0.0, 0.0]), idle.project([0.0, 0.0]));
    assert_eq!(pressed.project([2.0, 2.0]), idle.project([1.0, 1.0]));
    assert!(pressed_transform(idle, 0.0).is_none());
}
