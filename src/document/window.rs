use super::{VisualError, image_source, placement};
use crate::asset::{AssetPath, ImageSource, PathUse};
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
    pub path: AssetPath<'a>,
    pub uv: UvRect,
    pub placement: Placement,
    pub window: Window,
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
        if value.get("source").is_some() {
            return Err(WindowBindingError::Field("source"));
        }
        let ImageSource::File { path, uv } =
            image_source(value, usage, false).map_err(WindowBindingError::Visual)?
        else {
            return Err(WindowBindingError::Field("file"));
        };
        if !path.is_one_of(&["png", "jpg"]) {
            return Err(WindowBindingError::Field("file"));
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
        let size = &value["size"];
        let slice = &value["slice"];
        let window = Window {
            size: [extent(size, "width")?, extent(size, "height")?],
            scale: placement.scale,
            edges: [
                [extent(slice, "left")?, extent(slice, "right")?],
                [extent(slice, "top")?, extent(slice, "bottom")?],
            ],
            mode,
            fill,
        };
        window
            .output_size(limits)
            .map_err(WindowBindingError::Geometry)?;
        Ok(Self {
            path,
            uv: uv.unwrap_or(UvRect::FULL),
            placement,
            window,
        })
    }

    pub fn geometry(
        self,
        texture: TextureSize,
        limits: OutputLimits,
    ) -> Result<WindowGeometry, WindowError> {
        self.window.geometry(texture, self.uv, limits)
    }
}

fn extent(value: &Value, field: &'static str) -> Result<u32, WindowBindingError> {
    value[field]
        .as_f64()
        .filter(|number| (0.0..=f64::from(MAX_BASE_SIDE)).contains(number) && number.fract() == 0.0)
        .map(|number| number as u32)
        .ok_or(WindowBindingError::Field(field))
}
