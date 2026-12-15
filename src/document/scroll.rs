use super::SceneDocument;
use crate::scene::MAX_SCROLL_GROUPS;
use crate::scroll::{GroupCommand, ScrollViewport};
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
        if self.scroll_groups.len() > MAX_SCROLL_GROUPS || self.scroll_groups.contains_key("") {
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
        .map(|event| {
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
        })
        .collect()
}
