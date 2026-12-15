use super::{DocumentEditError, SceneDocument, deletion::repair_toggle_group};
use crate::asset::PathUse;
use crate::document::image_source;
use crate::edit::{AssetRef, EditError, Kind};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageState {
    Idle,
    Pressed,
}

impl SceneDocument {
    /// Converts a root image or button. The caller confirms removal of child
    /// assets and supplies any required replacement initial toggle choice.
    pub fn convert_visual_asset(
        &self,
        source: &AssetRef,
        destination_kind: Kind,
        selected_state: Option<ImageState>,
        initial_choices: &BTreeMap<String, String>,
    ) -> Result<Self, DocumentEditError> {
        let (kind, name) = source.parts();
        let allowed = |kind| matches!(kind, Kind::Image | Kind::Button | Kind::Toggle);
        if !allowed(kind) || !allowed(destination_kind) || kind == destination_kind {
            return Err(DocumentEditError::InvalidConversion);
        }
        let layout = self.layout().map_err(DocumentEditError::Layout)?;
        let node = layout
            .nodes
            .get(source)
            .ok_or_else(|| DocumentEditError::Edit(EditError::UnknownAsset(source.clone())))?;
        if node.owner.is_some() {
            return Err(DocumentEditError::InvalidConversion);
        }
        let destination =
            AssetRef::new(destination_kind, name).ok_or(DocumentEditError::InvalidName)?;
        let record = convert_record(node.data, kind, destination_kind, selected_state)?;
        let children: BTreeSet<_> = layout
            .nodes
            .iter()
            .filter(|(_, node)| node.owner.as_ref() == Some(source))
            .map(|(reference, _)| reference.clone())
            .collect();
        let mut next = if children.is_empty() {
            self.clone()
        } else {
            self.delete_assets(&children, initial_choices)?
        };
        if next
            .layout()
            .map_err(DocumentEditError::Layout)?
            .nodes
            .contains_key(&destination)
        {
            return Err(DocumentEditError::Edit(EditError::NameCollision(
                destination,
            )));
        }
        next.assets.registry_mut(kind).remove(name);
        next.assets
            .registry_mut(destination_kind)
            .insert(name.to_owned(), record);
        next.rename_references(source, &destination);
        if kind == Kind::Toggle
            && let Some(group) = node.data["group"].as_str()
        {
            repair_toggle_group(&mut next.assets.ui.toggle, group, initial_choices)?;
        }
        Ok(next)
    }
}

fn convert_record(
    data: &Value,
    from: Kind,
    to: Kind,
    selected: Option<ImageState>,
) -> Result<Value, DocumentEditError> {
    let mut record = data
        .as_object()
        .ok_or(DocumentEditError::InvalidConversion)?
        .clone();
    if from == Kind::Button && record.contains_key("repeat_width") {
        return Err(DocumentEditError::InvalidConversion);
    }
    record.remove("press_scale");
    if from == Kind::Image {
        let source = image_fields(data, true)?;
        let [idle, active] = states(to);
        record.insert("state".into(), json!({idle: source, active: source}));
        for field in ["file", "uv", "source", "isometric"] {
            record.remove(field);
        }
    } else if to == Kind::Image {
        let [idle, active] = states(from);
        let key = match selected.ok_or(DocumentEditError::InvalidConversion)? {
            ImageState::Idle => idle,
            ImageState::Pressed => active,
        };
        for field in ["state", "events", "transition", "group", "default", "se"] {
            record.remove(field);
        }
        record.extend(image_fields(&data["state"][key], false)?);
    } else {
        let [old_idle, old_active] = states(from);
        let [idle, active] = states(to);
        let idle_ref = image_fields(&data["state"][old_idle], true)?;
        let active_ref = image_fields(&data["state"][old_active], true)?;
        record.insert("state".into(), json!({idle: idle_ref, active: active_ref}));
        record.remove("transition");
        if to == Kind::Toggle {
            if let Some(events) = record.get_mut("events").and_then(Value::as_array_mut) {
                events.retain(|event| event["type"] == "show_scroll_group");
                if events.is_empty() {
                    record.remove("events");
                }
            }
        } else {
            for field in ["events", "group", "default"] {
                record.remove(field);
            }
        }
    }
    if to == Kind::Toggle {
        record.insert("default".into(), "off".into());
        record.remove("group");
    }
    Ok(Value::Object(record))
}

fn states(kind: Kind) -> [&'static str; 2] {
    if kind == Kind::Toggle {
        ["off", "on"]
    } else {
        ["idle", "on push"]
    }
}

fn image_fields(data: &Value, full_uv: bool) -> Result<Map<String, Value>, DocumentEditError> {
    image_source(data, PathUse::Authoring, false)
        .map_err(|_| DocumentEditError::InvalidConversion)?;
    let mut fields: Map<_, _> = ["file", "uv", "source"]
        .into_iter()
        .filter_map(|key| data.get(key).map(|value| (key.to_owned(), value.clone())))
        .collect();
    if full_uv && fields.contains_key("file") && !fields.contains_key("uv") {
        fields.insert("uv".into(), json!({"u0": 0, "v0": 0, "u1": 1, "v1": 1}));
    }
    Ok(fields)
}
