use scene_logic::uv::{TextureSize, UvRect};
use scene_logic::window::{Fill, OutputLimits, SliceMode, Window, WindowError};

const LIMITS: OutputLimits = OutputLimits {
    max_side: 8192,
    max_pixels: 16_777_216,
};

#[test]
fn cropped_three_slice_repeats_only_the_split_axis() {
    let texture = TextureSize::new(80, 32).unwrap();
    let uv = UvRect::new([0.125, 0.25, 0.925, 0.75]).unwrap();
    let horizontal = Window {
        size: [33, 16],
        scale: [1.5, 0.5],
        edges: [[8, 8], [0, 0]],
        mode: SliceMode::Horizontal,
        fill: Fill::Repeat,
    };
    let plan = horizontal.geometry(texture, uv, LIMITS).unwrap();
    assert_eq!(plan.size, [50, 8]);
    assert_eq!(plan.patches.len(), 3);
    assert_eq!(plan.patches[1].origin, [8, 0]);
    assert_eq!(plan.patches[1].size, [34, 8]);
    assert_eq!(plan.patches[1].repetitions, [34.0 / 48.0, 1.0]);
    assert_eq!(plan.patches[0].uv.edges(), [0.125, 0.25, 0.225, 0.75]);
    let vertical = Window {
        size: [16, 33],
        scale: [0.5, 1.5],
        edges: [[0, 0], [8, 8]],
        mode: SliceMode::Vertical,
        ..horizontal
    };
    let plan = vertical
        .geometry(TextureSize::new(16, 64).unwrap(), UvRect::FULL, LIMITS)
        .unwrap();
    assert_eq!(plan.patches[1].repetitions, [1.0, 34.0 / 48.0]);
}

#[test]
fn nine_slice_validates_output_limits_and_preserves_fixed_corners() {
    let window = Window {
        size: [16, 16],
        scale: [2.0, 2.0],
        edges: [[4, 4], [4, 4]],
        mode: SliceMode::Nine,
        fill: Fill::Stretch,
    };
    let texture = TextureSize::new(16, 16).unwrap();
    let plan = window.geometry(texture, UvRect::FULL, LIMITS).unwrap();
    assert_eq!(plan.patches.len(), 9);
    assert_eq!(plan.patches[0].size, [4, 4]);
    assert_eq!(plan.patches[4].size, [24, 24]);
    assert_eq!(plan.patches[4].repetitions, [1.0, 1.0]);
    assert_eq!(
        Window {
            scale: [0.5, 2.0],
            ..window
        }
        .output_size(LIMITS),
        Err(WindowError::InvalidOutput)
    );
    assert_eq!(
        window.geometry(TextureSize::new(8, 16).unwrap(), UvRect::FULL, LIMITS),
        Err(WindowError::InvalidCrop)
    );
    assert_eq!(
        window.output_size(OutputLimits {
            max_pixels: 1023,
            ..LIMITS
        }),
        Err(WindowError::OutputLimit)
    );
    assert_eq!(
        window.output_size(OutputLimits {
            max_side: 31,
            ..LIMITS
        }),
        Err(WindowError::OutputLimit)
    );
}
