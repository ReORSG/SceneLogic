use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::text::{FontRef, Label, MAX_OWNER_LABELS, MAX_SCENE_LABELS, TextError};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentTextError {
    InvalidOwner(AssetRef),
    InvalidList(AssetRef),
    InvalidLabel {
        owner: AssetRef,
        index: usize,
        error: LabelError,
    },
    SceneLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelError {
    Fields,
    Value(TextError),
}

pub fn attached_text<'a>(
    layout: &SceneLayout<'a, Value>,
) -> Result<BTreeMap<AssetRef, Vec<Label<'a>>>, DocumentTextError> {
    let (labels, errors) = inspect_attached_text(layout);
    match errors.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(labels),
    }
}

pub(in crate::document) fn inspect_attached_text<'a>(
    layout: &SceneLayout<'a, Value>,
) -> (BTreeMap<AssetRef, Vec<Label<'a>>>, Vec<DocumentTextError>) {
    let mut result = BTreeMap::new();
    let mut errors = Vec::new();
    let mut count = 0;
    for (reference, node) in &layout.nodes {
        let Some(value) = node.data.get("texts") else {
            continue;
        };
        if matches!(reference.parts().0, Kind::Background | Kind::Bgm | Kind::Se) {
            errors.push(DocumentTextError::InvalidOwner(reference.clone()));
            continue;
        }
        let Some(labels) = value
            .as_array()
            .filter(|labels| labels.len() <= MAX_OWNER_LABELS)
        else {
            errors.push(DocumentTextError::InvalidList(reference.clone()));
            continue;
        };
        count += labels.len();
        if count > MAX_SCENE_LABELS {
            errors.push(DocumentTextError::SceneLimit);
            break;
        }
        let labels = labels
            .iter()
            .enumerate()
            .filter_map(|(index, value)| match label(value) {
                Ok(label) => Some(label),
                Err(error) => {
                    errors.push(DocumentTextError::InvalidLabel {
                        owner: reference.clone(),
                        index,
                        error,
                    });
                    None
                }
            })
            .collect::<Vec<_>>();
        result.insert(reference.clone(), labels);
    }
    (result, errors)
}

fn label(value: &Value) -> Result<Label<'_>, LabelError> {
    if value.as_object().is_none_or(|fields| fields.len() != 6) {
        return Err(LabelError::Fields);
    }
    let string = |key| value[key].as_str().ok_or(LabelError::Fields);
    let number = |key| value[key].as_f64().ok_or(LabelError::Fields);
    let size = value["font_size"]
        .as_u64()
        .and_then(|size| u16::try_from(size).ok())
        .ok_or(LabelError::Value(TextError::FontSize))?;
    let font = FontRef::new(string("font")?).map_err(LabelError::Value)?;
    Label::new(
        string("text")?,
        [number("offset_x")?, number("offset_y")?],
        font,
        size,
        string("color")?,
    )
    .map_err(LabelError::Value)
}
