use crate::asset::{AssetPath, ImageSource, PathError, PathUse, TextureStorage};
use crate::edit::Kind;
use crate::scene::Placement;
use crate::uv::UvRect;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualError {
    Field(&'static str),
    MixedSource,
    Path(PathError),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisualSources<'a> {
    Image(ImageSource<'a>),
    Button {
        idle: ImageSource<'a>,
        pressed: ImageSource<'a>,
    },
    Toggle {
        off: ImageSource<'a>,
        on: ImageSource<'a>,
    },
}

/// Decodes the primary image states of a layout node.
pub fn visual_sources(
    kind: Kind,
    value: &Value,
    usage: PathUse,
) -> Result<Option<VisualSources<'_>>, VisualError> {
    Ok(match kind {
        Kind::Image => Some(VisualSources::Image(image_source(value, usage, false)?)),
        Kind::Button => {
            let appearance = super::button_appearance(value, usage)?;
            Some(VisualSources::Button {
                idle: appearance.idle.primary(),
                pressed: appearance.pressed.primary(),
            })
        }
        Kind::Toggle => {
            let [off, on] = toggle_sources(value, usage)?;
            Some(VisualSources::Toggle { off, on })
        }
        Kind::Window | Kind::Animation | Kind::Background | Kind::Bgm | Kind::Se => None,
    })
}

pub(super) fn toggle_sources(
    value: &Value,
    usage: PathUse,
) -> Result<[ImageSource<'_>; 2], VisualError> {
    let states = value["state"]
        .as_object()
        .filter(|states| states.len() == 2)
        .ok_or(VisualError::Field("state"))?;
    let off = states.get("off").ok_or(VisualError::Field("state"))?;
    let on = states.get("on").ok_or(VisualError::Field("state"))?;
    Ok([
        image_source(off, usage, true)?,
        image_source(on, usage, true)?,
    ])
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
        let texture = match source.get("texture") {
            None => None,
            Some(value) if value == "embedded" => Some(TextureStorage::Embedded),
            Some(value) if value == "external" => Some(TextureStorage::External),
            _ => return Err(VisualError::Field("source.texture")),
        };
        let path = path(&source["plist"], "source.plist", usage)?;
        let sprite = source["sprite"]
            .as_str()
            .ok_or(VisualError::Field("source.sprite"))?;
        return ImageSource::plist(path, sprite, texture).map_err(VisualError::Path);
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

pub(crate) fn uv_rect(value: &Value) -> Result<UvRect, VisualError> {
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
