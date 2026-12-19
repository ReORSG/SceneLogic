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
    pub edge_files: [Option<AssetPath<'a>>; 2],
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
        let edge_files = edge_files(value, mode, usage)?;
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
            edge_files,
        })
    }

    pub fn geometry(
        self,
        texture: TextureSize,
        limits: OutputLimits,
    ) -> Result<WindowGeometry, WindowError> {
        self.window.geometry(texture, self.uv, limits)
    }

    pub fn image_parts(self) -> Vec<ImageSource<'a>> {
        std::iter::once(ImageSource::File {
            path: self.path,
            uv: Some(self.uv),
        })
        .chain(
            self.edge_files
                .into_iter()
                .flatten()
                .map(|path| ImageSource::File { path, uv: None }),
        )
        .collect()
    }

    pub fn layers(
        self,
        textures: &[TextureSize],
        limits: OutputLimits,
    ) -> Result<Vec<(usize, crate::window::Patch)>, WindowError> {
        let [texture, edges @ ..] = textures else {
            return Err(WindowError::InvalidCrop);
        };
        if edges.len() != self.edge_files.iter().flatten().count() {
            return Err(WindowError::InvalidCrop);
        }
        let mut layers = self
            .geometry(*texture, limits)?
            .patches
            .into_iter()
            .map(|patch| (0, patch))
            .collect::<Vec<_>>();
        let last = layers.len() - 1;
        let mut index = 1;
        for (position, file) in [0, last].into_iter().zip(self.edge_files) {
            if file.is_some() {
                let (source, patch) = &mut layers[position];
                *source = index;
                patch.uv = UvRect::FULL;
                patch.repetitions = [1.0; 2];
                index += 1;
            }
        }
        Ok(layers)
    }
}

fn edge_files(
    value: &Value,
    mode: SliceMode,
    usage: PathUse,
) -> Result<[Option<AssetPath<'_>>; 2], WindowBindingError> {
    let Some(files) = value.get("edge_files") else {
        return Ok([None; 2]);
    };
    let error = WindowBindingError::Field("edge_files");
    let keys = match mode {
        SliceMode::Horizontal => ["left", "right"],
        SliceMode::Vertical => ["top", "bottom"],
        SliceMode::Nine => return Err(error),
    };
    let files = files
        .as_object()
        .filter(|fields| {
            !fields.is_empty() && fields.keys().all(|key| keys.contains(&key.as_str()))
        })
        .ok_or(error)?;
    let mut paths = [None; 2];
    for (index, key) in keys.into_iter().enumerate() {
        if let Some(file) = files.get(key) {
            let path = AssetPath::new(file.as_str().ok_or(error)?, usage)
                .map_err(|e| WindowBindingError::Visual(VisualError::Path(e)))?;
            if !path.is_one_of(&["png", "jpg"]) {
                return Err(error);
            }
            paths[index] = Some(path);
        }
    }
    Ok(paths)
}

pub fn window_render_sources(value: &Value) -> Result<Vec<Value>, WindowBindingError> {
    let binding = WindowBinding::parse(value, PathUse::Runtime, OutputLimits::UNBOUNDED)?;
    Ok(std::iter::once(value.clone())
        .chain(
            binding
                .edge_files
                .into_iter()
                .flatten()
                .map(|path| serde_json::json!({"file":format!("./assets/{}",path.relative())})),
        )
        .collect())
}

fn extent(value: &Value, field: &'static str) -> Result<u32, WindowBindingError> {
    value[field]
        .as_f64()
        .filter(|number| (0.0..=f64::from(MAX_BASE_SIDE)).contains(number) && number.fract() == 0.0)
        .map(|number| number as u32)
        .ok_or(WindowBindingError::Field(field))
}
