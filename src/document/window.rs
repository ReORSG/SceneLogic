use super::{VisualError, image_source, placement};
use crate::asset::{ImageSource, PathUse};
use crate::scene::Placement;
use crate::uv::{TextureSize, UvRect};
use crate::window::{
    Fill, MAX_BASE_SIDE, OutputLimits, SliceMode, Window, WindowError, WindowGeometry,
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowBindingError {
    Field(&'static str),
    Visual(VisualError),
    Geometry(WindowError),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowBinding<'a> {
    pub placement: Placement,
    pub window: Window,
    sources: WindowSources<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum WindowSources<'a> {
    Single(ImageSource<'a>),
    Separate([ImageSource<'a>; 3]),
}

impl<'a> WindowBinding<'a> {
    pub fn parse(
        value: &'a Value,
        usage: PathUse,
        limits: OutputLimits,
    ) -> Result<Self, WindowBindingError> {
        if value["alpha"] != "source" {
            return Err(WindowBindingError::Field("alpha"));
        }
        for field in ["source", "edge_files"] {
            if value.get(field).is_some() {
                return Err(WindowBindingError::Field(field));
            }
        }
        let placement = placement(value).map_err(WindowBindingError::Visual)?;
        let mode = match value.get("slice_mode").map(Value::as_str) {
            None | Some(Some("nine")) => SliceMode::Nine,
            Some(Some("horizontal")) => SliceMode::Horizontal,
            Some(Some("vertical")) => SliceMode::Vertical,
            _ => return Err(WindowBindingError::Field("slice_mode")),
        };
        let fill = match value["fill"].as_str() {
            Some("repeat") => Fill::Repeat,
            Some("stretch") => Fill::Stretch,
            _ => return Err(WindowBindingError::Field("fill")),
        };
        let sources = window_sources(value, mode, usage)?;
        let size = &value["size"];
        let edges = match sources {
            WindowSources::Single(_) => {
                let slice = &value["slice"];
                [
                    [extent(slice, "left")?, extent(slice, "right")?],
                    [extent(slice, "top")?, extent(slice, "bottom")?],
                ]
            }
            // Before the textures are resolved each independent end requires at least one pixel.
            WindowSources::Separate(_) => match mode {
                SliceMode::Horizontal => [[1, 1], [0, 0]],
                SliceMode::Vertical => [[0, 0], [1, 1]],
                SliceMode::Nine => return Err(WindowBindingError::Field("slice_source_mode")),
            },
        };
        let window = Window {
            size: [extent(size, "width")?, extent(size, "height")?],
            scale: placement.scale,
            edges,
            mode,
            fill,
        };
        window
            .output_size(limits)
            .map_err(WindowBindingError::Geometry)?;
        Ok(Self {
            placement,
            window,
            sources,
        })
    }

    pub fn geometry(
        self,
        texture: TextureSize,
        limits: OutputLimits,
    ) -> Result<WindowGeometry, WindowError> {
        match self.sources {
            WindowSources::Single(source) => {
                self.window.geometry(texture, source_uv(source), limits)
            }
            WindowSources::Separate(_) => Err(WindowError::InvalidCrop),
        }
    }

    pub fn image_parts(self) -> Vec<ImageSource<'a>> {
        match self.sources {
            WindowSources::Single(source) => vec![source],
            WindowSources::Separate(sources) => sources.to_vec(),
        }
    }

    pub fn layers(
        self,
        textures: &[TextureSize],
        limits: OutputLimits,
    ) -> Result<Vec<(usize, crate::window::Patch)>, WindowError> {
        match (self.sources, textures) {
            (WindowSources::Single(_), [texture]) => Ok(self
                .geometry(*texture, limits)?
                .patches
                .into_iter()
                .map(|patch| (0, patch))
                .collect()),
            (WindowSources::Separate(sources), [near, center, far]) => {
                let dimensions = [*near, *center, *far];
                let inputs =
                    std::array::from_fn(|index| (dimensions[index], source_uv(sources[index])));
                Ok(self
                    .window
                    .separate_geometry(inputs, limits)?
                    .patches
                    .into_iter()
                    .enumerate()
                    .collect())
            }
            _ => Err(WindowError::InvalidCrop),
        }
    }
}

fn window_sources(
    value: &Value,
    mode: SliceMode,
    usage: PathUse,
) -> Result<WindowSources<'_>, WindowBindingError> {
    let error = WindowBindingError::Field("slice_source_mode");
    match value.get("slice_source_mode").map(Value::as_str) {
        None | Some(Some("single")) => {
            if value.get("slice_sources").is_some()
                || mode == SliceMode::Nine && value.get("slice_source_mode").is_some()
            {
                return Err(error);
            }
            Ok(WindowSources::Single(file_source(value, usage)?))
        }
        Some(Some("separate")) => {
            if ["file", "uv", "slice"]
                .into_iter()
                .any(|key| value.get(key).is_some())
            {
                return Err(error);
            }
            let keys = slice_source_keys(mode).ok_or(error)?;
            let error = WindowBindingError::Field("slice_sources");
            let parts = value["slice_sources"]
                .as_object()
                .filter(|fields| fields.len() == 3)
                .ok_or(error)?;
            let part = |key: &str| {
                let record = parts.get(key).ok_or(error)?;
                if record.as_object().is_none_or(|fields| {
                    fields
                        .keys()
                        .any(|key| !matches!(key.as_str(), "file" | "uv"))
                }) {
                    return Err(error);
                }
                file_source(record, usage)
            };
            Ok(WindowSources::Separate([
                part(keys[0])?,
                part(keys[1])?,
                part(keys[2])?,
            ]))
        }
        _ => Err(error),
    }
}

pub fn slice_source_keys(mode: SliceMode) -> Option<[&'static str; 3]> {
    match mode {
        SliceMode::Horizontal => Some(["left", "center", "right"]),
        SliceMode::Vertical => Some(["top", "center", "bottom"]),
        SliceMode::Nine => None,
    }
}

fn file_source(value: &Value, usage: PathUse) -> Result<ImageSource<'_>, WindowBindingError> {
    let source = image_source(value, usage, false).map_err(WindowBindingError::Visual)?;
    if !matches!(source, ImageSource::File { path, .. } if path.is_one_of(&["png", "jpg"])) {
        return Err(WindowBindingError::Field("file"));
    }
    Ok(source)
}

fn source_uv(source: ImageSource<'_>) -> UvRect {
    match source {
        ImageSource::File { uv, .. } => uv.unwrap_or(UvRect::FULL),
        _ => unreachable!("Validated window file"),
    }
}

pub fn window_render_sources(value: &Value) -> Result<Vec<Value>, WindowBindingError> {
    let binding = WindowBinding::parse(value, PathUse::Runtime, OutputLimits::UNBOUNDED)?;
    Ok(match binding.sources {
        WindowSources::Single(_) => vec![value.clone()],
        WindowSources::Separate(_) => slice_source_keys(binding.window.mode)
            .unwrap()
            .into_iter()
            .map(|key| value["slice_sources"][key].clone())
            .collect(),
    })
}

fn extent(value: &Value, field: &'static str) -> Result<u32, WindowBindingError> {
    value[field]
        .as_f64()
        .filter(|number| (0.0..=f64::from(MAX_BASE_SIDE)).contains(number) && number.fract() == 0.0)
        .map(|number| number as u32)
        .ok_or(WindowBindingError::Field(field))
}
