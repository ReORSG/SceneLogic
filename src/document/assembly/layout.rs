use super::embedded::{show_events, show_fields};
use crate::document::SceneDocument;
use crate::edit::{AssetRef, Kind};
use crate::layout::{Definition, LayoutError, MAX_EMBEDDED_DEPTH, SceneLayout, Show};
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
            (Kind::Cycle, &self.assets.ui.cycle),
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
    let event_lists: Vec<_> = if reference.parts().0 == Kind::Cycle {
        crate::document::cycle_states(data, crate::asset::PathUse::Runtime)
            .map_err(|_| DocumentLayoutError::InvalidAsset(reference.clone()))?
            .into_iter()
            .filter_map(|state| state.events)
            .collect()
    } else {
        vec![&data["events"]]
    };
    let shows = event_lists
        .into_iter()
        .flat_map(show_events)
        .map(|(_, show)| {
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
