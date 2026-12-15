use scene_logic::atlas::{AtlasError, Frame, Rotation, Trim, select_texture};
use scene_logic::uv::{PixelRect, TextureSize, UvRect};

#[test]
fn packed_rotation_and_trim_restore_into_original_sprite_coordinates() {
    let atlas = TextureSize::new(32, 32).unwrap();
    let frame = Frame {
        packed: PixelRect::new([6, 9], [4, 6], atlas).unwrap(),
        rotation: Rotation::Clockwise,
        original: TextureSize::new(10, 10).unwrap(),
        trim: Trim::CenterOffset([1.0, 2.0]),
    };
    let full = frame.restore(atlas, UvRect::FULL).unwrap();
    assert_eq!(full.output, [10, 10]);
    assert_eq!(full.copy.unwrap().origin, [3, 1]);
    let crop = UvRect::new([0.4, 0.2, 0.7, 0.4]).unwrap();
    let plan = frame.restore(atlas, crop).unwrap();
    assert_eq!(plan.output, [3, 2]);
    let copy = plan.copy.unwrap();
    assert_eq!(copy.packed.origin(), [7, 10]);
    assert_eq!(copy.packed.size(), [2, 3]);
    assert_eq!(copy.origin, [0, 0]);
    let opposite = Frame {
        rotation: Rotation::Counterclockwise,
        ..frame
    }
    .restore(atlas, crop)
    .unwrap();
    assert_eq!(opposite.copy.unwrap().packed.origin(), [7, 11]);
    assert!(
        frame
            .restore(atlas, UvRect::new([0.0, 0.8, 1.0, 1.0]).unwrap())
            .unwrap()
            .copy
            .is_none()
    );
}

#[test]
fn invalid_frame_bounds_and_ambiguous_textures_are_distinct() {
    let atlas = TextureSize::new(16, 16).unwrap();
    let frame = Frame {
        packed: PixelRect::new([8, 4], [4, 4], atlas).unwrap(),
        rotation: Rotation::None,
        original: TextureSize::new(4, 4).unwrap(),
        trim: Trim::TopLeft([1, 0]),
    };
    assert_eq!(
        frame.restore(atlas, UvRect::FULL),
        Err(AtlasError::InvalidTrim)
    );
    assert_eq!(
        frame.restore(TextureSize::new(8, 8).unwrap(), UvRect::FULL),
        Err(AtlasError::InvalidPackedRect)
    );
    assert_eq!(select_texture([]), Err(AtlasError::TextureMissing));
    assert_eq!(select_texture(["a.png", "a.png"]), Ok("a.png"));
    assert_eq!(
        select_texture(["a.png", "b.png"]),
        Err(AtlasError::TextureAmbiguous)
    );
}
