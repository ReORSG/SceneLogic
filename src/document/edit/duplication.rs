use super::{DocumentEditError, SceneDocument, show_reference};
use crate::document::IsometricBinding;
use crate::edit::{AssetRef, EditError, Kind, deletion_set};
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
        if child_names.contains_key(source) {
            return Err(DocumentEditError::InvalidCopy);
        }
        let mut names = child_names.clone();
        names.insert(source.clone(), name.to_owned());
        // Duplicate positions shift 32 Scene units right and down.
        self.copy_roots_with_policy(
            self,
            &BTreeSet::from([source.clone()]),
            &names,
            [32.0, -32.0],
            false,
        )
    }

    /// Copy root snapshots and their descendants as one edit.
    ///
    /// Names must be supplied for all copied nodes. The relative source layer
    /// order is preserved as a block after the destination's existing layers.
    /// References to assets absent from the resulting layout are removed from the copies.
    pub fn copy_roots(
        &self,
        source: &Self,
        roots: &BTreeSet<AssetRef>,
        new_names: &BTreeMap<AssetRef, String>,
        offset: [f64; 2],
    ) -> Result<Self, DocumentEditError> {
        self.copy_roots_with_policy(source, roots, new_names, offset, true)
    }

    fn copy_roots_with_policy(
        &self,
        source: &Self,
        roots: &BTreeSet<AssetRef>,
        new_names: &BTreeMap<AssetRef, String>,
        offset: [f64; 2],
        prune_missing_targets: bool,
    ) -> Result<Self, DocumentEditError> {
        let layout = source.layout().map_err(DocumentEditError::Layout)?;
        let destination = self.layout().map_err(DocumentEditError::Layout)?;
        for reference in roots {
            let node = layout.nodes.get(reference).ok_or_else(|| {
                DocumentEditError::Edit(EditError::UnknownAsset(reference.clone()))
            })?;
            if node.owner.is_some() || !layout.layers.contains(reference) {
                return Err(DocumentEditError::InvalidCopy);
            }
        }
        let subtree = deletion_set(
            roots,
            layout
                .nodes
                .iter()
                .map(|(reference, node)| (reference, node.owner.as_ref())),
        )
        .map_err(DocumentEditError::Edit)?;
        if roots.is_empty() || new_names.len() != subtree.len() {
            return Err(DocumentEditError::InvalidCopy);
        }
        let mut names = BTreeMap::new();
        let mut destinations = BTreeSet::new();
        for reference in &subtree {
            let new_name = new_names
                .get(reference)
                .ok_or(DocumentEditError::InvalidCopy)?;
            let copied = AssetRef::new(reference.parts().0, new_name)
                .ok_or(DocumentEditError::InvalidName)?;
            if destination.nodes.contains_key(&copied) || !destinations.insert(copied.clone()) {
                return Err(DocumentEditError::Edit(EditError::NameCollision(copied)));
            }
            names.insert(reference.as_str(), copied);
        }
        // The appended subtree retains its original relative draw order.
        let layers: BTreeMap<_, _> = layout
            .layers
            .iter()
            .filter(|reference| subtree.contains(*reference))
            .enumerate()
            .map(|(index, reference)| (reference.as_str(), destination.layers.len() + index))
            .collect();
        let mut next = self.clone();
        let mut copied_sounds = BTreeMap::new();
        let targets = destination
            .layers
            .iter()
            .chain(&destinations)
            .map(AssetRef::as_str)
            .collect();
        for reference in layout
            .layers
            .iter()
            .filter(|reference| roots.contains(*reference))
        {
            let mut copy = layout.nodes[reference].data.clone();
            offset_copy(&mut copy, offset)?;
            let copied = &names[reference.as_str()];
            let (kind, name) = copied.parts();
            if kind == Kind::Toggle {
                copy.as_object_mut()
                    .ok_or(DocumentEditError::InvalidCopy)?
                    .remove("group");
            }
            if matches!(kind, Kind::Toggle | Kind::Cycle) {
                rename_copy_events(&mut copy, &names, &layers)?;
            }
            if prune_missing_targets {
                retain_copy_targets(&mut copy, &targets);
            }
            if source.scene != self.scene {
                copy_sound_references(
                    &mut copy,
                    &source.assets.se,
                    &mut next.assets.se,
                    &mut copied_sounds,
                )?;
            }
            next.assets.registry_mut(kind).insert(name.to_owned(), copy);
            next.asset_order.push(copied.as_str().to_owned());
            for (name, group) in &source.scroll_groups {
                let was_member = group["members"].as_array().is_some_and(|members| {
                    members.iter().any(|member| member == reference.as_str())
                });
                if was_member
                    && let Some(members) = next
                        .scroll_groups
                        .get_mut(name)
                        .and_then(|group| group["members"].as_array_mut())
                {
                    members.push(copied.as_str().into());
                }
            }
        }
        next.layout().map_err(DocumentEditError::Layout)?;
        Ok(next)
    }
}

fn copy_sound_references(
    data: &mut Value,
    source: &BTreeMap<String, Value>,
    destination: &mut BTreeMap<String, Value>,
    copied: &mut BTreeMap<String, String>,
) -> Result<(), DocumentEditError> {
    if let Some(name) = data["se"].as_str()
        && let Some(record) = source.get(name)
    {
        let target = if let Some(target) = copied.get(name) {
            target.clone()
        } else {
            let target = std::iter::once(name.to_owned())
                .chain((2..=10_000).map(|index| format!("{name}_{index}")))
                .find(|candidate| {
                    destination
                        .get(candidate)
                        .is_none_or(|existing| existing == record)
                })
                .ok_or(DocumentEditError::InvalidCopy)?;
            destination
                .entry(target.clone())
                .or_insert_with(|| record.clone());
            copied.insert(name.to_owned(), target.clone());
            target
        };
        data["se"] = Value::String(target);
    }
    if let Some(events) = data.get_mut("events").and_then(Value::as_array_mut) {
        for event in events {
            if event["type"] == "show"
                && let Some(child) = event
                    .get_mut("asset")
                    .and_then(|asset| asset.get_mut("data"))
            {
                copy_sound_references(child, source, destination, copied)?;
            }
        }
    }
    Ok(())
}

fn retain_copy_targets(data: &mut Value, targets: &BTreeSet<&str>) {
    if let Some(states) = data.get_mut("states").and_then(Value::as_array_mut) {
        for state in states {
            retain_copy_targets(state, targets);
        }
    }
    let Some(events) = data.get_mut("events").and_then(Value::as_array_mut) else {
        return;
    };
    events.retain_mut(|event| match event["type"].as_str() {
        Some("hide" | "show_existing") => event["target"]
            .as_str()
            .is_some_and(|reference| targets.contains(reference)),
        Some("show") => {
            if let Some(child) = event
                .get_mut("asset")
                .and_then(|asset| asset.get_mut("data"))
            {
                retain_copy_targets(child, targets);
            }
            true
        }
        _ => true,
    });
}

fn rename_copy_events(
    data: &mut Value,
    names: &BTreeMap<&str, AssetRef>,
    layers: &BTreeMap<&str, usize>,
) -> Result<(), DocumentEditError> {
    if let Some(states) = data.get_mut("states").and_then(Value::as_array_mut) {
        for state in states {
            rename_copy_events(state, names, layers)?;
        }
    }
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
                if matches!(reference.parts().0, Kind::Toggle | Kind::Cycle) {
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

fn offset_copy(data: &mut Value, offset: [f64; 2]) -> Result<(), DocumentEditError> {
    let position = crate::document::placement(data)
        .map_err(|_| DocumentEditError::InvalidCopy)?
        .position;
    // The copied position is the source position plus the requested displacement.
    let position = std::array::from_fn(|axis| position[axis] + offset[axis]);
    if !position.into_iter().all(f64::is_finite) {
        return Err(DocumentEditError::InvalidCopy);
    }
    if let Some(binding) = IsometricBinding::parse(data).map_err(DocumentEditError::Isometric)? {
        return binding
            .move_to(position)
            .and_then(|updated| updated.write(data))
            .map_err(DocumentEditError::Isometric);
    }
    data["px"] = position[0].into();
    data["py"] = position[1].into();
    Ok(())
}
