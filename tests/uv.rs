use scene_logic::uv::{PixelRect, TextureSize, UvRect};

#[test]
fn restores_half_open_edges_and_rejects_subpixel_collapse() {
    let texture = TextureSize::new(8, 8).unwrap();
    let uv = UvRect::new([0.0625, 0.1875, 0.5625, 0.6875]).unwrap();
    let pixels = uv.pixels(texture).unwrap();
    assert_eq!(pixels.origin(), [0, 2]);
    assert_eq!(pixels.size(), [4, 4]);
    assert!(
        UvRect::new([0.01, 0.0, 0.02, 1.0])
            .unwrap()
            .pixels(texture)
            .is_none()
    );
    assert!(UvRect::new([f64::NAN, 0.0, 1.0, 1.0]).is_none());
    assert!(PixelRect::new([u32::MAX, 0], [1, 1], texture).is_none());
}

#[test]
fn pixel_authored_uv_round_trips_and_background_covers_the_scene() {
    let texture = TextureSize::new(3, 7).unwrap();
    let pixels = PixelRect::new([1, 2], [1, 3], texture).unwrap();
    let uv = pixels.authored_uv(texture).unwrap();
    assert_eq!(
        uv.edges(),
        [0.3333333333, 0.2857142857, 0.6666666667, 0.7142857143]
    );
    assert_eq!(uv.pixels(texture), Some(pixels));
    assert_eq!(
        UvRect::background_cover(TextureSize::new(1024, 576).unwrap()),
        UvRect::FULL
    );
    assert_eq!(
        UvRect::background_cover(TextureSize::new(2560, 720).unwrap()).edges(),
        [0.25, 0.0, 0.75, 1.0]
    );
}

#[test]
fn scene_json_preserves_uv_at_a_pixel_half_tie() {
    let edges = scene_logic::json::parse("[0.19499999999999998, 0, 0.85, 1]").unwrap();
    let texture = TextureSize::new(100, 5).unwrap();
    let crop = UvRect::new(edges).unwrap().pixels(texture).unwrap();
    assert_eq!(crop.origin(), [19, 0]);
}
