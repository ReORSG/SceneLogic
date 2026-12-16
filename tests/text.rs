use scene_logic::geometry::Affine;
use scene_logic::text::{FontRef, Label, Raster, RasterBudget, TextError, TextPlacement};

#[test]
fn text_controls_and_font_paths_follow_the_existing_editor_contract() {
    let font = FontRef::new("./assets/fonts/Scene.TTC").unwrap();
    assert_eq!(font.face(), 0);
    assert!(FontRef::new("./assets/fonts/../fallback.ttf").is_err());
    assert!(FontRef::new("./assets/.scene_generated/font.ttf").is_err());
    assert!(FontRef::new("./assets/fonts/no.woff").is_err());
    let label = Label::new("Scene\nLabel", [3.0, 4.0], font, 24, "#abcdEF80").unwrap();
    assert_eq!(label.line_spacing(), 4);
    assert_eq!(label.rgba(), [171, 205, 239, 128]);
    assert_eq!(
        Label::new("invalid\r\nline", [0.0; 2], font, 24, "#FFFFFFFF"),
        Err(TextError::Text)
    );
    assert_eq!(
        Label::new("label", [f64::NAN, 0.0], font, 24, "#FFFFFFFF"),
        Err(TextError::Offset)
    );
}

#[test]
fn shared_raster_keys_ignore_attachment_offsets_and_color_spelling() {
    let font = FontRef::new("./assets/fonts/Scene.TTC").unwrap();
    let label = |text, offset, size, color| Label::new(text, offset, font, size, color).unwrap();
    let first = label("配置\nラベル", [3.0, 4.0], 24, "#abcdef80").raster_key();
    let same = label("配置\nラベル", [7.0, 8.0], 24, "#ABCDEF80").raster_key();
    assert_eq!(first, same);
    assert_ne!(
        first,
        label("配置\nラベル", [3.0, 4.0], 24, "#ABCDEF81").raster_key()
    );
    assert_ne!(
        first,
        label("配置\nラベル", [3.0, 4.0], 25, "#ABCDEF80").raster_key()
    );
    assert_ne!(
        first,
        label("配置ラベル", [3.0, 4.0], 24, "#ABCDEF80").raster_key()
    );
}

#[test]
fn placement_reflects_the_attachment_but_preserves_glyph_direction() {
    let label = Label::new(
        "label",
        [3.0, 4.0],
        FontRef::new("./assets/fonts/font.ttf").unwrap(),
        24,
        "#FFFFFFFF",
    )
    .unwrap();
    let raster = Raster::from_measured_bounds([-1.25, 2.25, 20.1, 12.0]).unwrap();
    assert_eq!(raster.size, [23, 10]);
    assert_eq!(raster.draw_origin, [2.0, -2.0]);
    assert!(Raster::from_measured_bounds([0.0, 0.0, 8192.0, 8192.0]).is_err());
    let owner = Affine::placement([10.0, 20.0], [0.5; 2], 0.0, [true, false]);
    let placement = label.placement(owner, [true, false], raster);
    assert_eq!(placement.matrix.project([0.0; 2]), [8.5, 22.0]);
    assert_eq!(placement.matrix.project([2.0, 0.0]), [9.5, 22.0]);
    assert_eq!(placement.bounds.size, [23.0, 10.0]);
    assert_eq!(
        placement,
        TextPlacement::new(owner, [true, false], [3.0, 4.0], raster.size)
    );
}

#[test]
fn scene_raster_budget_can_still_be_used_after_an_oversized_reservation() {
    let full = Raster::from_measured_bounds([0.0, 0.0, 4096.0, 4096.0]).unwrap();
    let row = Raster::from_measured_bounds([0.0, 0.0, 4096.0, 1.0]).unwrap();
    let remainder = Raster::from_measured_bounds([0.0, 0.0, 4096.0, 4095.0]).unwrap();
    let mut budget = RasterBudget::default();
    for raster in [full, full, full, row] {
        budget.reserve(raster).unwrap();
    }
    assert_eq!(budget.reserve(full), Err(TextError::Bounds));
    let mut budget = RasterBudget::from_reserved_pixels(budget.reserved_pixels()).unwrap();
    budget.reserve(remainder).unwrap();
    assert_eq!(budget.reserve(row), Err(TextError::Bounds));
    assert!(RasterBudget::from_reserved_pixels(budget.reserved_pixels() + 1).is_err());
}
