use crate::document::SceneDocument;
use crate::scroll::{GroupCommand, ScrollViewport, valid_group_registry};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct ScrollGroupBinding<'a> {
    pub viewport: ScrollViewport,
    pub members: Vec<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollGroupError<'a> {
    Registry,
    InvalidGroup(&'a str),
    InvalidMembers(&'a str),
}

impl SceneDocument {
    pub fn scroll_group_bindings(
        &self,
    ) -> Result<BTreeMap<&str, ScrollGroupBinding<'_>>, ScrollGroupError<'_>> {
        if !valid_group_registry(self.scroll_groups.keys().map(String::as_str)) {
            return Err(ScrollGroupError::Registry);
        }
        self.scroll_groups
            .iter()
            .map(|(name, data)| Ok((name.as_str(), parse_group(name, data)?)))
            .collect()
    }
}

fn parse_group<'a>(
    name: &'a str,
    data: &'a Value,
) -> Result<ScrollGroupBinding<'a>, ScrollGroupError<'a>> {
    let invalid = ScrollGroupError::InvalidGroup(name);
    if data.as_object().is_none_or(|fields| fields.len() != 7) {
        return Err(invalid);
    }
    let number = |key| data[key].as_f64().ok_or(invalid);
    let flag = |key| data[key].as_bool().ok_or(invalid);
    let viewport = ScrollViewport::new(
        [number("px")?, number("py")?],
        [number("width")?, number("height")?],
        [flag("scroll_x")?, flag("scroll_y")?],
    )
    .ok_or(invalid)?;
    let members = data["members"]
        .as_array()
        .and_then(|entries| entries.iter().map(Value::as_str).collect())
        .ok_or(ScrollGroupError::InvalidMembers(name))?;
    Ok(ScrollGroupBinding { viewport, members })
}

pub fn scroll_commands(data: &Value) -> Result<Vec<(&str, GroupCommand)>, &'static str> {
    let Some(events) = data.get("events") else {
        return Ok(Vec::new());
    };
    events
        .as_array()
        .ok_or("Invalid button scroll events")?
        .iter()
        .filter_map(|event| match crate::document::overlay_command(event) {
            Ok(Some(_)) => None,
            Ok(None) => Some(scroll_event(event)),
            Err(error) => Some(Err(error)),
        })
        .collect()
}

pub fn button_opened_groups(data: &Value) -> impl Iterator<Item = &str> {
    data["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|event| match scroll_event(event).ok()? {
            (group, GroupCommand::Show | GroupCommand::Toggle) => Some(group),
            (_, GroupCommand::Hide) => None,
        })
}

/// Decodes one authored scroll command without requiring the surrounding asset.
pub(crate) fn scroll_event(event: &Value) -> Result<(&str, GroupCommand), &'static str> {
    let group = event["group"]
        .as_str()
        .ok_or("Invalid button scroll group")?;
    let command = match event["type"].as_str() {
        Some("show_scroll_group") => GroupCommand::Show,
        Some("hide_scroll_group") => GroupCommand::Hide,
        Some("toggle_scroll_group") => GroupCommand::Toggle,
        _ => return Err("Invalid button scroll event"),
    };
    Ok((group, command))
}

/// Returns the event slots affected by renaming or deleting a scroll group.
pub fn scroll_group_event_slots(events: &[Value], name: &str) -> impl Iterator<Item = usize> {
    events
        .iter()
        .enumerate()
        .filter_map(move |(index, event)| targets_scroll_group(event, name).then_some(index))
}

pub(in crate::document) fn targets_scroll_group(event: &Value, name: &str) -> bool {
    scroll_event(event).is_ok_and(|(group, _)| group == name)
}
