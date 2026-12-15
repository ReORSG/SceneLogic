use super::SceneDocument;
use crate::edit::{AssetRef, Kind};
use crate::layout::{Definition, LayoutError, LoadingFlags, MAX_EMBEDDED_DEPTH, SceneLayout, Show};
use serde_json::Value;

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentLayoutError {
    InvalidReference(String),
    InvalidAsset(AssetRef),
    InvalidShow(AssetRef),
    Layout(LayoutError),
}

impl SceneDocument {
    pub fn layout(&self) -> Result<SceneLayout<'_, Value>, DocumentLayoutError> {
        let registries = [
            (Kind::Bgm, &self.assets.bgm),
            (Kind::Se, &self.assets.se),
            (Kind::Background, &self.assets.background),
            (Kind::Image, &self.assets.ui.image),
            (Kind::Button, &self.assets.ui.button),
            (Kind::Toggle, &self.assets.ui.toggle),
            (Kind::Window, &self.assets.ui.window),
            (Kind::Animation, &self.assets.animation),
        ];
        let roots = registries
            .into_iter()
            .flat_map(|(kind, registry)| {
                registry.iter().map(move |(name, data)| (kind, name, data))
            })
            .map(|(kind, name, data)| {
                let reference = AssetRef::new(kind, name)
                    .ok_or_else(|| DocumentLayoutError::InvalidReference(name.clone()))?;
                definition(reference, data, 0)
            })
            .collect::<Result<Vec<_>, _>>()?;
        SceneLayout::build(
            &roots,
            &references(&self.asset_order)?,
            &references(&self.critical)?,
            &references(&self.prefetch)?,
        )
        .map_err(DocumentLayoutError::Layout)
    }
}

fn references(list: &[String]) -> Result<Vec<AssetRef>, DocumentLayoutError> {
    list.iter()
        .map(|entry| {
            AssetRef::parse(entry)
                .ok_or_else(|| DocumentLayoutError::InvalidReference(entry.clone()))
        })
        .collect()
}

fn definition(
    reference: AssetRef,
    data: &Value,
    depth: usize,
) -> Result<Definition<'_, Value>, DocumentLayoutError> {
    if depth > MAX_EMBEDDED_DEPTH {
        return Err(DocumentLayoutError::Layout(LayoutError::TooDeep));
    }
    if !data.is_object() {
        return Err(DocumentLayoutError::InvalidAsset(reference));
    }
    let shows = data["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|event| event["type"] == "show")
        .map(|event| {
            let show = &event["asset"];
            let (child, layer, loading) = show_fields(show)
                .ok_or_else(|| DocumentLayoutError::InvalidShow(reference.clone()))?;
            Ok(Show {
                definition: definition(child, &show["data"], depth + 1)?,
                layer,
                loading,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Definition {
        reference,
        data,
        shows,
    })
}

pub(super) fn show_reference(show: &Value) -> Option<AssetRef> {
    let kind = match show["group"].as_str()? {
        "image" => Kind::Image,
        "button" => Kind::Button,
        "toggle button" => Kind::Toggle,
        "window" => Kind::Window,
        "animation" => Kind::Animation,
        _ => return None,
    };
    AssetRef::new(kind, show["name"].as_str()?)
}

fn show_fields(show: &Value) -> Option<(AssetRef, usize, LoadingFlags)> {
    Some((
        show_reference(show)?,
        usize::try_from(show["layer"].as_u64()?).ok()?,
        LoadingFlags {
            critical: show["critical"].as_bool()?,
            prefetch: show["prefetch"].as_bool()?,
        },
    ))
}
