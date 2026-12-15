use super::{DocumentEditError, SceneDocument};
use crate::asset::{ImageSource, PathUse};
use crate::document::{WindowBinding, WindowBindingError, image_source, placement};
use crate::edit::{AssetRef, EditError, Kind};
use crate::uv::{TextureSize, UvRect};
use crate::window::{Fill, MAX_BASE_SIDE, OutputLimits, SliceMode, Window, WindowError};
use serde_json::{Value, json};

pub fn window_conversion_defaults(
    data: &Value,
    texture: TextureSize,
) -> Result<Window, DocumentEditError> {
    let scale = source_scale(data)?;
    let uv = source_uv(data)?;
    let cropped =
        uv.pixels(texture)
            .ok_or(DocumentEditError::Window(WindowBindingError::Geometry(
                WindowError::InvalidCrop,
            )))?;
    let source = cropped.size();
    let mode = match source.map(|side| side >= 3) {
        [true, true] => SliceMode::Nine,
        [true, false] => SliceMode::Horizontal,
        [false, true] => SliceMode::Vertical,
        [false, false] => return Err(DocumentEditError::InvalidConversion),
    };
    let size = source.map(|side| side.min(MAX_BASE_SIDE));
    let edges = std::array::from_fn(|axis| {
        if source[axis] < 3 {
            return [0; 2];
        }
        // Border = max(1, min(floor(source / 5), floor((min(source, base, output) - 1) / 2))).
        let output = (f64::from(size[axis]) * scale[axis]).round_ties_even();
        let extent = f64::from(size[axis]).min(output);
        let cap = ((extent - 1.0) / 2.0).floor().max(1.0) as u32;
        [(source[axis] / 5).min(cap).max(1); 2]
    });
    Ok(Window {
        size,
        scale,
        edges,
        mode,
        fill: Fill::Repeat,
    })
}

impl SceneDocument {
    pub fn convert_image_to_window(
        &self,
        source: &AssetRef,
        texture: TextureSize,
        settings: Window,
        limits: OutputLimits,
    ) -> Result<Self, DocumentEditError> {
        let (kind, name) = source.parts();
        if kind != Kind::Image {
            return Err(DocumentEditError::InvalidConversion);
        }
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        let node = layout
            .nodes
            .get(source)
            .ok_or_else(|| DocumentEditError::Edit(EditError::UnknownAsset(source.clone())))?;
        if node.owner.is_some() || source_scale(node.data)? != settings.scale {
            return Err(DocumentEditError::InvalidConversion);
        }
        source_uv(node.data)?;
        let destination =
            AssetRef::new(Kind::Window, name).ok_or(DocumentEditError::InvalidName)?;
        if layout.nodes.contains_key(&destination) {
            return Err(DocumentEditError::Edit(EditError::NameCollision(
                destination,
            )));
        }
        let record = window_record(node.data, settings)?;
        let binding = WindowBinding::parse(&record, PathUse::Authoring, limits)
            .map_err(DocumentEditError::Window)?;
        binding
            .geometry(texture, limits)
            .map_err(|error| DocumentEditError::Window(WindowBindingError::Geometry(error)))?;
        let mut next = self.clone();
        next.assets.ui.image.remove(name);
        next.assets.ui.window.insert(name.to_owned(), record);
        next.rename_references(source, &destination);
        Ok(next)
    }
}

fn source_scale(data: &Value) -> Result<[f64; 2], DocumentEditError> {
    placement(data)
        .map(|placement| placement.scale)
        .map_err(|error| DocumentEditError::Window(WindowBindingError::Visual(error)))
}

fn source_uv(data: &Value) -> Result<UvRect, DocumentEditError> {
    let image = image_source(data, PathUse::Authoring, false)
        .map_err(|error| DocumentEditError::Window(WindowBindingError::Visual(error)))?;
    match image {
        ImageSource::File { path, uv } if path.is_one_of(&["png", "jpg"]) => {
            Ok(uv.unwrap_or(UvRect::FULL))
        }
        _ => Err(DocumentEditError::InvalidConversion),
    }
}

fn window_record(data: &Value, settings: Window) -> Result<Value, DocumentEditError> {
    let mut record = data
        .as_object()
        .ok_or(DocumentEditError::InvalidConversion)?
        .clone();
    let [width, height] = settings.size;
    let [[left, right], [top, bottom]] = settings.edges;
    record.remove("isometric");
    record.remove("slice_mode");
    let mode = match settings.mode {
        SliceMode::Nine => None,
        SliceMode::Horizontal => Some("horizontal"),
        SliceMode::Vertical => Some("vertical"),
    };
    if let Some(mode) = mode {
        record.insert("slice_mode".into(), mode.into());
    }
    record.insert("size".into(), json!({ "width": width, "height": height }));
    record.insert(
        "slice".into(),
        json!({ "left": left, "right": right, "top": top, "bottom": bottom }),
    );
    record.insert(
        "fill".into(),
        match settings.fill {
            Fill::Repeat => "repeat",
            Fill::Stretch => "stretch",
        }
        .into(),
    );
    record.insert("alpha".into(), "source".into());
    Ok(Value::Object(record))
}
