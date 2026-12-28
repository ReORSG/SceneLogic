use super::{Assets, DocumentLayoutError, SceneDocument, assembly::show_reference};
use crate::edit::{AssetRef, EditError, Kind};
use crate::layout::LoadingFlags;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod conversion;
mod deletion;
mod duplication;
mod groups;
mod window;
pub use conversion::ImageState;
pub use groups::ToggleGrouping;
pub use window::window_conversion_defaults;

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentEditError {
    Layout(DocumentLayoutError),
    Edit(EditError),
    InvalidName,
    InitialToggle(String),
    InvalidConversion,
    InvalidCopy,
    Isometric(super::IsometricBindingError),
    Window(super::WindowBindingError),
    Group(String),
}

impl SceneDocument {
    /// Adds a root registration. Visual roots append to authored order;
    /// nested show records retain their explicitly supplied absolute layers.
    pub fn insert_root(
        &self,
        reference: &AssetRef,
        data: Value,
        flags: LoadingFlags,
    ) -> Result<Self, DocumentEditError> {
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        if layout.nodes.contains_key(reference) {
            return Err(DocumentEditError::Edit(EditError::NameCollision(
                reference.clone(),
            )));
        }
        let mut next = self.clone();
        let (kind, name) = reference.parts();
        next.assets.registry_mut(kind).insert(name.to_owned(), data);
        if !matches!(kind, Kind::Bgm | Kind::Se | Kind::Background) {
            next.asset_order.push(reference.as_str().to_owned());
        }
        if flags.critical {
            next.critical.push(reference.as_str().to_owned());
        }
        if flags.prefetch {
            next.prefetch.push(reference.as_str().to_owned());
        }
        next.layout().map_err(DocumentEditError::Layout)?;
        Ok(next)
    }

    /// Renames a registry key or an embedded asset while keeping its kind and layer.
    pub fn rename_asset(&self, source: &AssetRef, name: &str) -> Result<Self, DocumentEditError> {
        let (kind, old_name) = source.parts();
        let destination = AssetRef::new(kind, name).ok_or(DocumentEditError::InvalidName)?;
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        let node = layout
            .nodes
            .get(source)
            .ok_or_else(|| DocumentEditError::Edit(EditError::UnknownAsset(source.clone())))?;
        if *source == destination {
            return Ok(self.clone());
        }
        if layout.nodes.contains_key(&destination) {
            return Err(DocumentEditError::Edit(EditError::NameCollision(
                destination,
            )));
        }
        let mut next = self.clone();
        if node.owner.is_none() {
            let registry = next.assets.registry_mut(kind);
            let asset = registry
                .remove(old_name)
                .ok_or_else(|| DocumentEditError::Edit(EditError::UnknownAsset(source.clone())))?;
            registry.insert(name.to_owned(), asset);
        }
        next.rename_references(source, &destination);
        Ok(next)
    }

    fn rename_references(&mut self, source: &AssetRef, destination: &AssetRef) {
        for list in [
            &mut self.asset_order,
            &mut self.critical,
            &mut self.prefetch,
        ] {
            for reference in list {
                if reference == source.as_str() {
                    *reference = destination.as_str().to_owned();
                }
            }
        }
        for group in self.scroll_groups.values_mut() {
            if let Some(members) = group.get_mut("members").and_then(Value::as_array_mut) {
                for target in members {
                    rename_reference(target, source, destination);
                }
            }
        }
        for (registry_kind, registry) in self.assets.registries_mut() {
            for asset in registry.values_mut() {
                rename_in_asset(asset, registry_kind, source, destination);
            }
        }
    }
}

impl Assets {
    fn registries_mut(&mut self) -> [(Kind, &mut BTreeMap<String, Value>); 9] {
        [
            (Kind::Bgm, &mut self.bgm),
            (Kind::Se, &mut self.se),
            (Kind::Background, &mut self.background),
            (Kind::Image, &mut self.ui.image),
            (Kind::Button, &mut self.ui.button),
            (Kind::Toggle, &mut self.ui.toggle),
            (Kind::Cycle, &mut self.ui.cycle),
            (Kind::Window, &mut self.ui.window),
            (Kind::Animation, &mut self.animation),
        ]
    }

    fn registry_mut(&mut self, kind: Kind) -> &mut BTreeMap<String, Value> {
        self.registries_mut()
            .into_iter()
            .find_map(|(candidate, registry)| (candidate == kind).then_some(registry))
            .expect("all asset registries are included")
    }
}

fn edit_sound_references(
    asset: &mut Value,
    kind: Kind,
    mut edit: impl FnMut(&mut Map<String, Value>),
) {
    if let Some(fields) = asset.as_object_mut() {
        edit(fields);
        if kind == Kind::Background
            && let Some(button) = fields.get_mut("button").and_then(Value::as_object_mut)
        {
            edit(button);
        }
    }
}

fn rename_in_asset(asset: &mut Value, kind: Kind, source: &AssetRef, destination: &AssetRef) {
    let (source_kind, old_name) = source.parts();
    let (_, name) = destination.parts();
    if source_kind == Kind::Se {
        edit_sound_references(asset, kind, |fields| {
            if let Some(sound) = fields.get_mut("se")
                && *sound == old_name
            {
                *sound = Value::String(name.to_owned());
            }
        });
    }
    for event in state_event_lists_mut(asset, kind).flatten() {
        match event["type"].as_str() {
            Some("hide" | "show_existing") => {
                if let Some(target) = event.get_mut("target") {
                    rename_reference(target, source, destination);
                }
            }
            Some("show") => {
                let show = &mut event["asset"];
                if let Some(reference) = show_reference(show) {
                    if reference == *source {
                        show["name"] = Value::String(name.to_owned());
                    }
                    rename_in_asset(&mut show["data"], reference.parts().0, source, destination);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn state_event_lists_mut(
    asset: &mut Value,
    kind: Kind,
) -> impl Iterator<Item = &mut Vec<Value>> {
    let containers = match kind {
        Kind::Cycle => asset
            .get_mut("states")
            .and_then(Value::as_array_mut)
            .map_or(&mut [][..], Vec::as_mut_slice),
        Kind::Toggle | Kind::Button => std::slice::from_mut(asset),
        _ => &mut [],
    };
    containers
        .iter_mut()
        .filter_map(|container| container.get_mut("events").and_then(Value::as_array_mut))
}

fn rename_reference(value: &mut Value, source: &AssetRef, destination: &AssetRef) {
    if *value == source.as_str() {
        *value = Value::String(destination.as_str().to_owned());
    }
}
