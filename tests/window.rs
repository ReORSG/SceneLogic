use scene_logic::asset::PathUse;
use scene_logic::document::{WindowBinding, WindowBindingError, window_conversion_defaults};
use scene_logic::edit::AssetRef;
use scene_logic::transition::SceneName;
use scene_logic::uv::{TextureSize, UvRect};
use scene_logic::window::{Fill, OutputLimits, SliceMode, Window, WindowError};

const LIMITS: OutputLimits = OutputLimits {
    max_side: 8192,
    max_pixels: 16_777_216,
};

#[test]
fn cropped_three_slice_repeats_only_the_split_axis() {
    let texture = TextureSize::new(80, 32).unwrap();
    let mut data = serde_json::json!({
        "file": "./assets/ui/panel.png", "px": 12, "py": 8, "sx": 1.5, "sy": 0.5, "rotate": 0,
        "uv": {"u0": 0.125, "v0": 0.25, "u1": 0.925, "v1": 0.75},
        "size": {"width": 33, "height": 16},
        "slice": {"left": 8, "right": 8, "top": 0, "bottom": 0},
        "slice_mode": "horizontal", "fill": "repeat", "alpha": "source"
    });
    let binding = WindowBinding::parse(&data, PathUse::Runtime, LIMITS).unwrap();
    let plan = binding.geometry(texture, LIMITS).unwrap();
    assert_eq!(
        binding.placement.matrix(true).unwrap().0,
        [1.0, 0.0, 0.0, 1.0, 12.0, 8.0]
    );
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
        ..binding.window
    };
    let plan = vertical
        .geometry(TextureSize::new(16, 64).unwrap(), UvRect::FULL, LIMITS)
        .unwrap();
    assert_eq!(plan.patches[1].repetitions, [1.0, 34.0 / 48.0]);
    let mut overrides = data.clone();
    overrides["edge_files"] = serde_json::json!({"right":"./assets/ui/right.png"});
    assert!(WindowBinding::parse(&overrides, PathUse::Runtime, LIMITS).is_err());
    for key in ["file", "uv", "slice", "edge_files"] {
        overrides.as_object_mut().unwrap().remove(key);
    }
    overrides["slice_source_mode"] = "separate".into();
    overrides["slice_sources"] = serde_json::json!({"left":{"file":"./assets/ui/left.jpg"},"center":{"file":"./assets/ui/panel.png","uv":{"u0":0.25,"v0":0,"u1":0.75,"v1":1}},"right":{"file":"./assets/ui/right.png"}});
    let binding = WindowBinding::parse(&overrides, PathUse::Runtime, LIMITS).unwrap();
    let replacement = TextureSize::new(9, 11).unwrap();
    let layers = binding
        .layers(
            &[TextureSize::new(5, 7).unwrap(), texture, replacement],
            LIMITS,
        )
        .unwrap();
    assert_eq!(layers[0].0, 0);
    assert_eq!(layers[0].1.size, [5, 8]);
    assert_eq!(layers[1].1.repetitions, [36.0 / 40.0, 1.0]);
    assert_eq!(layers[2].0, 2);
    assert_eq!(layers[2].1.origin, [41, 0]);
    assert_eq!(layers[2].1.size, [9, 8]);
    assert_eq!(layers[2].1.uv, UvRect::FULL);
    assert_eq!(layers[2].1.repetitions, [1.0; 2]);
    assert!(
        binding
            .layers(&[texture, texture, texture], LIMITS)
            .is_err()
    );
    overrides["slice_mode"] = "vertical".into();
    overrides["size"] = serde_json::json!({"width":16,"height":33});
    overrides["sx"] = 0.5.into();
    overrides["sy"] = 1.5.into();
    assert!(WindowBinding::parse(&overrides, PathUse::Runtime, LIMITS).is_err());
    overrides["slice_sources"] = serde_json::json!({"top":{"file":"./assets/ui/top.png"},"center":{"file":"./assets/ui/panel.png"},"bottom":{"file":"./assets/ui/bottom.png"}});
    let binding = WindowBinding::parse(&overrides, PathUse::Runtime, LIMITS).unwrap();
    let layers = binding
        .layers(
            &[
                TextureSize::new(16, 8).unwrap(),
                TextureSize::new(16, 64).unwrap(),
                replacement,
            ],
            LIMITS,
        )
        .unwrap();
    assert_eq!(layers[0].1.size, [8, 8]);
    assert_eq!(layers[1].1.repetitions, [1.0, 31.0 / 64.0]);
    assert_eq!(layers[2].1.origin, [0, 39]);
    overrides["slice_sources"] = serde_json::json!({});
    assert!(WindowBinding::parse(&overrides, PathUse::Runtime, LIMITS).is_err());
    data["slice"]["top"] = 1.into();
    assert_eq!(
        WindowBinding::parse(&data, PathUse::Runtime, LIMITS),
        Err(WindowBindingError::Geometry(WindowError::InvalidEdges))
    );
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
    let large = Window {
        size: [8192, 8192],
        scale: [32.0, 32.0],
        ..window
    };
    assert_eq!(large.output_size(LIMITS), Err(WindowError::OutputLimit));
    let plan = large
        .geometry(texture, UvRect::FULL, OutputLimits::UNBOUNDED)
        .unwrap();
    assert_eq!(plan.size, [262_144, 262_144]);
    assert_eq!(plan.patches[0].size, [4, 4]);
}

#[test]
fn conversion_uses_cropped_dimensions_and_rewrites_the_root_reference() {
    let mut document = resolved_scene(
        r#"{
        "version":2,"scene":"title","assets":{"bgm":{},"se":{},"background":{},"animation":{},
        "ui":{"image":{},"button":{},"toggle button":{},"window":{}}},
        "asset_order":["ui.image.strip"],"critical":["ui.image.strip"],"prefetch":[]
    }"#,
        SceneName::new("title").unwrap(),
    )
    .unwrap();
    let image = serde_json::json!({
        "file":"./assets/ui/strip.png","px":10,"py":15,"sx":1,"sy":1,"rotate":0,
        "uv":{"u0":0,"v0":0,"u1":0.5,"v1":1},"isometric":true
    });
    let texture = TextureSize::new(20, 2).unwrap();
    let settings = window_conversion_defaults(&image, texture).unwrap();
    assert_eq!(settings.mode, SliceMode::Horizontal);
    assert_eq!(settings.size, [10, 2]);
    assert_eq!(settings.edges, [[2, 2], [0, 0]]);
    document.assets.ui.image.insert("strip".into(), image);
    let source = AssetRef::parse("ui.image.strip").unwrap();
    let next = document
        .convert_image_to_window(&source, texture, settings, LIMITS)
        .unwrap();
    assert_eq!(next.critical, ["ui.window.strip"]);
    assert_eq!(next.layout().unwrap().layers[0].as_str(), "ui.window.strip");
    let saved = &next.assets.ui.window["strip"];
    assert!(saved.get("isometric").is_none());
    assert_eq!(saved["px"], 10);
    assert_eq!(saved["uv"]["u1"], 0.5);
    assert!(
        document
            .convert_image_to_window(
                &source,
                texture,
                Window {
                    size: [4, 2],
                    ..settings
                },
                LIMITS
            )
            .is_err()
    );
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
