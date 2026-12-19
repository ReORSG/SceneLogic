use super::{VisualError, button_appearance, image_source};
use crate::asset::{ImageSource, PathUse};
use crate::edit::Kind;
use serde_json::Value;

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
            let appearance = button_appearance(value, usage)?;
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

pub(in crate::document) fn toggle_sources(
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
