use super::{DocumentEditError, SceneDocument, show_reference};
use crate::edit::{AssetRef, EditError, Kind, deletion_set};
use crate::isometric::Isometric;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl SceneDocument {
    /// Duplicates a root at the front of the draw order. Each embedded child
    /// must have an explicitly supplied name in the duplicate.
    pub fn duplicate_asset(
        &self,
        source: &AssetRef,
        name: &str,
        child_names: &BTreeMap<AssetRef, String>,
    ) -> Result<Self, DocumentEditError> {
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        let node = layout
            .nodes
            .get(source)
            .ok_or_else(|| DocumentEditError::Edit(EditError::UnknownAsset(source.clone())))?;
        if node.owner.is_some() || !layout.layers.contains(source) {
            return Err(DocumentEditError::InvalidCopy);
        }
        let subtree = deletion_set(
            &BTreeSet::from([source.clone()]),
            layout
                .nodes
                .iter()
                .map(|(reference, node)| (reference, node.owner.as_ref())),
        )
        .map_err(DocumentEditError::Edit)?;
        if child_names.len() + 1 != subtree.len() {
            return Err(DocumentEditError::InvalidCopy);
        }
        let mut names = BTreeMap::new();
        let mut destinations = BTreeSet::new();
        for reference in &subtree {
            let new_name = if reference == source {
                name
            } else {
                child_names
                    .get(reference)
                    .ok_or(DocumentEditError::InvalidCopy)?
            };
            let destination = AssetRef::new(reference.parts().0, new_name)
                .ok_or(DocumentEditError::InvalidName)?;
            if layout.nodes.contains_key(&destination) || !destinations.insert(destination.clone())
            {
                return Err(DocumentEditError::Edit(EditError::NameCollision(
                    destination,
                )));
            }
            names.insert(reference.as_str(), destination);
        }
        // The appended subtree retains its original relative draw order.
        let layers: BTreeMap<_, _> = layout
            .layers
            .iter()
            .filter(|reference| subtree.contains(*reference))
            .enumerate()
            .map(|(index, reference)| (reference.as_str(), layout.layers.len() + index))
            .collect();
        let mut copy = node.data.clone();
        offset_copy(&mut copy)?;
        let kind = source.parts().0;
        if kind == Kind::Toggle {
            copy.as_object_mut()
                .ok_or(DocumentEditError::InvalidCopy)?
                .remove("group");
            rename_copy_events(&mut copy, &names, &layers)?;
        }
        let mut next = self.clone();
        next.assets.registry_mut(kind).insert(name.to_owned(), copy);
        let reference = names[source.as_str()].as_str();
        next.asset_order.push(reference.to_owned());
        for group in next.scroll_groups.values_mut() {
            if let Some(members) = group.get_mut("members").and_then(Value::as_array_mut)
                && members.iter().any(|member| member == source.as_str())
            {
                members.push(reference.into());
            }
        }
        next.layout().map_err(DocumentEditError::Layout)?;
        Ok(next)
    }
}

fn rename_copy_events(
    data: &mut Value,
    names: &BTreeMap<&str, AssetRef>,
    layers: &BTreeMap<&str, usize>,
) -> Result<(), DocumentEditError> {
    let Some(events) = data.get_mut("events").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    for event in events {
        match event["type"].as_str() {
            Some("show") => {
                let show = &mut event["asset"];
                let reference = show_reference(show).ok_or(DocumentEditError::InvalidCopy)?;
                let renamed = names
                    .get(reference.as_str())
                    .ok_or(DocumentEditError::InvalidCopy)?;
                show["name"] = renamed.parts().1.into();
                show["layer"] = layers[reference.as_str()].into();
                if reference.parts().0 == Kind::Toggle {
                    rename_copy_events(&mut show["data"], names, layers)?;
                }
            }
            Some("hide" | "show_existing") => {
                if let Some(target) = event["target"].as_str().and_then(|name| names.get(name)) {
                    event["target"] = target.as_str().into();
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn offset_copy(data: &mut Value) -> Result<(), DocumentEditError> {
    let position = crate::document::placement(data)
        .map_err(|_| DocumentEditError::InvalidCopy)?
        .position;
    // The editor's duplicate offset is 32 Scene units right and down.
    let mut position = [position[0] + 32.0, position[1] - 32.0];
    if let Some(settings) = data.get_mut("isometric") {
        let number = |key| settings[key].as_f64().ok_or(DocumentEditError::InvalidCopy);
        let iso = Isometric::new(
            [number("x")?, number("y")?, number("z")?],
            [number("tile_width")?, number("tile_height")?],
            settings["snap"]
                .as_bool()
                .ok_or(DocumentEditError::InvalidCopy)?,
        )
        .map_err(DocumentEditError::Isometric)?;
        let (updated, snapped) = iso
            .update_from_world(position)
            .map_err(DocumentEditError::Isometric)?;
        let [x, y, _] = updated.grid();
        settings["x"] = x.into();
        settings["y"] = y.into();
        position = snapped;
    }
    data["px"] = position[0].into();
    data["py"] = position[1].into();
    Ok(())
}
