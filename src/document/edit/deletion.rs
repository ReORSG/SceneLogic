use super::{DocumentEditError, SceneDocument, edit_sound_references, show_reference};
use crate::edit::{AssetRef, Kind, deletion_set};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl SceneDocument {
    /// Deletes assets and their embedded descendants, compacting absolute layers.
    /// If deletion removes the active member of a group with multiple survivors,
    /// the caller supplies the replacement member's registration name.
    pub fn delete_assets(
        &self,
        selected: &BTreeSet<AssetRef>,
        initial_choices: &BTreeMap<String, String>,
    ) -> Result<Self, DocumentEditError> {
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        let removed = deletion_set(
            selected,
            layout
                .nodes
                .iter()
                .map(|(reference, node)| (reference, node.owner.as_ref())),
        )
        .map_err(DocumentEditError::Edit)?;
        let affected = removed
            .iter()
            .filter_map(|reference| {
                let node = &layout.nodes[reference];
                (reference.parts().0 == Kind::Toggle && node.owner.is_none())
                    .then(|| node.data["group"].as_str())
                    .flatten()
            })
            .collect::<BTreeSet<_>>();
        let layers: BTreeMap<_, _> = layout
            .layers
            .iter()
            .filter(|reference| !removed.contains(*reference))
            .enumerate()
            .map(|(layer, reference)| (reference.clone(), layer))
            .collect();
        let removed_refs: BTreeSet<_> = removed.iter().map(AssetRef::as_str).collect();
        let mut next = self.clone();
        for (kind, registry) in next.assets.registries_mut() {
            registry.retain(|name, asset| {
                if AssetRef::new(kind, name).is_some_and(|reference| removed.contains(&reference)) {
                    return false;
                }
                delete_in_asset(asset, kind, &removed, &removed_refs, &layers);
                true
            });
        }
        for list in [
            &mut next.asset_order,
            &mut next.critical,
            &mut next.prefetch,
        ] {
            list.retain(|reference| !removed_refs.contains(reference.as_str()));
        }
        for group in next.scroll_groups.values_mut() {
            if let Some(members) = group.get_mut("members").and_then(Value::as_array_mut) {
                members.retain(|member| {
                    !member
                        .as_str()
                        .is_some_and(|name| removed_refs.contains(name))
                });
            }
        }
        for group in affected {
            repair_toggle_group(&mut next.assets.ui.toggle, group, initial_choices)?;
        }
        Ok(next)
    }
}

fn delete_in_asset(
    asset: &mut Value,
    kind: Kind,
    removed: &BTreeSet<AssetRef>,
    removed_refs: &BTreeSet<&str>,
    layers: &BTreeMap<AssetRef, usize>,
) {
    edit_sound_references(asset, kind, |fields| {
        if fields
            .get("se")
            .and_then(Value::as_str)
            .and_then(|name| AssetRef::new(Kind::Se, name))
            .is_some_and(|reference| removed.contains(&reference))
        {
            fields.remove("se");
        }
    });
    for events in super::state_event_lists_mut(asset, kind) {
        events.retain_mut(|event| match event["type"].as_str() {
            Some("hide" | "show_existing") => !event["target"]
                .as_str()
                .is_some_and(|target| removed_refs.contains(target)),
            Some("show") => {
                let show = &mut event["asset"];
                if let Some(reference) = show_reference(show) {
                    if removed.contains(&reference) {
                        return false;
                    }
                    show["layer"] = layers[&reference].into();
                    delete_in_asset(
                        &mut show["data"],
                        reference.parts().0,
                        removed,
                        removed_refs,
                        layers,
                    );
                }
                true
            }
            _ => true,
        });
    }
}

pub(super) fn repair_toggle_group(
    toggles: &mut BTreeMap<String, Value>,
    group: &str,
    choices: &BTreeMap<String, String>,
) -> Result<(), DocumentEditError> {
    let mut members: Vec<_> = toggles
        .iter_mut()
        .filter(|(_, data)| data["group"] == group)
        .collect();
    match members.as_mut_slice() {
        [] => return Ok(()),
        [(_, data)] => {
            if let Some(fields) = data.as_object_mut() {
                fields.remove("group");
            }
            return Ok(());
        }
        _ => {}
    }
    let active = members
        .iter()
        .position(|(_, data)| data["default"] == "on")
        .or_else(|| {
            choices
                .get(group)
                .and_then(|choice| members.iter().position(|(name, _)| *name == choice))
        })
        .ok_or_else(|| DocumentEditError::InitialToggle(group.to_owned()))?;
    for (index, (_, data)) in members.into_iter().enumerate() {
        data["default"] = if index == active { "on" } else { "off" }.into();
    }
    Ok(())
}
