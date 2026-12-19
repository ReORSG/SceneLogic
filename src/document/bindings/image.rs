use crate::asset::{AssetPath, ImageSource, PathError, PathUse};
use crate::scene::Placement;
use crate::uv::UvRect;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualError {
    Field(&'static str),
    MixedSource,
    Path(PathError),
}

/// Decodes the shared image fields on an image, button state or repeat part.
pub fn image_source(
    value: &Value,
    usage: PathUse,
    require_file_uv: bool,
) -> Result<ImageSource<'_>, VisualError> {
    if let Some(source) = value.get("source") {
        if value.get("file").is_some() || value.get("uv").is_some() {
            return Err(VisualError::MixedSource);
        }
        if source["type"] != "plist_sprite" {
            return Err(VisualError::Field("source.type"));
        }
        if source.get("texture").is_some() {
            return Err(VisualError::Field("source.texture"));
        }
        if source.as_object().is_none_or(|fields| fields.len() != 3) {
            return Err(VisualError::Field("source"));
        }
        let path = path(&source["plist"], "source.plist", usage)?;
        let sprite = source["sprite"]
            .as_str()
            .ok_or(VisualError::Field("source.sprite"))?;
        return ImageSource::plist(path, sprite, None).map_err(VisualError::Path);
    }

    let path = path(&value["file"], "file", usage)?;
    let uv = match value.get("uv") {
        Some(value) => Some(uv_rect(value)?),
        None if require_file_uv => return Err(VisualError::Field("uv")),
        None => None,
    };
    ImageSource::file(path, uv, usage).map_err(VisualError::Path)
}

fn path<'a>(
    value: &'a Value,
    field: &'static str,
    usage: PathUse,
) -> Result<AssetPath<'a>, VisualError> {
    AssetPath::new(value.as_str().ok_or(VisualError::Field(field))?, usage)
        .map_err(VisualError::Path)
}

fn uv_rect(value: &Value) -> Result<UvRect, VisualError> {
    let invalid = VisualError::Field("uv");
    if value.as_object().is_none_or(|entries| entries.len() != 4) {
        return Err(invalid);
    }
    let [Some(u0), Some(v0), Some(u1), Some(v1)] =
        ["u0", "v0", "u1", "v1"].map(|key| value[key].as_f64())
    else {
        return Err(invalid);
    };
    UvRect::new([u0, v0, u1, v1]).ok_or(invalid)
}

pub fn placement(value: &Value) -> Result<Placement, VisualError> {
    let number = |field| {
        value[field]
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or(VisualError::Field(field))
    };
    let flip = |field| match value.get(field) {
        None => Ok(false),
        Some(value) => value.as_bool().ok_or(VisualError::Field(field)),
    };
    Ok(Placement {
        position: [number("px")?, number("py")?],
        scale: [number("sx")?, number("sy")?],
        radians: number("rotate")?,
        flip: [flip("flip_x")?, flip("flip_y")?],
    })
}
