use super::{DocumentEditError, SceneDocument, deletion::repair_toggle_group};
use crate::document::scroll_commands;
use crate::edit::Kind;
use crate::scroll::apply_group_commands;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub enum ToggleGrouping<'a> {
    Independent,
    Exclusive { group: &'a str, initial: &'a str },
}

impl SceneDocument {
    pub fn configure_toggle_group(
        &self,
        members: &BTreeSet<&str>,
        grouping: ToggleGrouping<'_>,
        initial_choices: &BTreeMap<String, String>,
    ) -> Result<Self, DocumentEditError> {
        if members.is_empty()
            || members
                .iter()
                .any(|name| !self.assets.ui.toggle.contains_key(*name))
        {
            return Err(DocumentEditError::Group("invalid toggle members".into()));
        }
        let destination = match grouping {
            ToggleGrouping::Independent => None,
            ToggleGrouping::Exclusive { group, initial } => {
                validate_name(group)?;
                if members.len() < 2 || !members.contains(initial) {
                    return Err(DocumentEditError::InitialToggle(group.to_owned()));
                }
                Some((group, initial))
            }
        };
        let mut next = self.clone();
        let mut affected = BTreeSet::new();
        for (name, data) in &mut next.assets.ui.toggle {
            let fields = data
                .as_object_mut()
                .ok_or_else(|| DocumentEditError::Group(name.clone()))?;
            let old = fields.get("group").and_then(Value::as_str);
            if members.contains(name.as_str()) {
                if let Some(old) = old
                    && destination.is_none_or(|(group, _)| old != group)
                {
                    affected.insert(old.to_owned());
                }
                if let Some((group, initial)) = destination {
                    fields.insert("group".into(), group.into());
                    fields.insert(
                        "default".into(),
                        if name == initial { "on" } else { "off" }.into(),
                    );
                } else {
                    fields.remove("group");
                }
            } else if destination.is_some_and(|(group, _)| old == Some(group)) {
                fields.remove("group");
            }
        }
        for group in affected {
            repair_toggle_group(&mut next.assets.ui.toggle, &group, initial_choices)?;
        }
        validate_groups(&next)?;
        Ok(next)
    }

    pub fn set_scroll_group(
        &self,
        previous: Option<&str>,
        name: &str,
        settings: Value,
    ) -> Result<Self, DocumentEditError> {
        validate_name(name)?;
        if previous != Some(name) && self.scroll_groups.contains_key(name) {
            return Err(DocumentEditError::Group(name.to_owned()));
        }
        let mut next = self.clone();
        if let Some(previous) = previous {
            next.take_scroll_group(previous, Some(name))?;
        }
        next.scroll_groups.insert(name.to_owned(), settings);
        validate_groups(&next)?;
        Ok(next)
    }

    pub fn remove_scroll_group(&self, name: &str) -> Result<Self, DocumentEditError> {
        let mut next = self.clone();
        next.take_scroll_group(name, None)?;
        validate_groups(&next)?;
        Ok(next)
    }

    fn take_scroll_group(
        &mut self,
        name: &str,
        replacement: Option<&str>,
    ) -> Result<(), DocumentEditError> {
        if self.scroll_groups.remove(name).is_none() {
            return Err(DocumentEditError::Group(name.to_owned()));
        }
        for (_, registry) in self.assets.registries_mut() {
            for data in registry.values_mut() {
                rewrite_scroll_events(data, name, replacement);
            }
        }
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<(), DocumentEditError> {
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err(DocumentEditError::InvalidName);
    }
    Ok(())
}

fn validate_groups(document: &SceneDocument) -> Result<(), DocumentEditError> {
    let layout = document.layout().map_err(DocumentEditError::Layout)?;
    let graph = document
        .visibility_graph(&layout)
        .map_err(|error| DocumentEditError::Group(format!("{error:?}")))?;
    let groups = document
        .scroll_group_bindings()
        .map_err(|error| DocumentEditError::Group(format!("{error:?}")))?;
    let visibility = graph.visibility(&graph.initial_on(), &BTreeMap::new());
    for (reference, node) in &layout.nodes {
        if reference.parts().0 != Kind::Button {
            continue;
        }
        let commands =
            scroll_commands(node.data).map_err(|error| DocumentEditError::Group(error.into()))?;
        let membership = groups
            .iter()
            .find_map(|(&name, group)| group.members.contains(&reference.as_str()).then_some(name));
        apply_group_commands(
            &visibility.groups,
            &mut BTreeMap::new(),
            membership,
            &commands,
        )
        .map_err(|error| DocumentEditError::Group(format!("{error:?}")))?;
    }
    Ok(())
}

fn rewrite_scroll_events(data: &mut Value, name: &str, replacement: Option<&str>) {
    let Some(events) = data.get_mut("events").and_then(Value::as_array_mut) else {
        return;
    };
    events.retain_mut(|event| match event["type"].as_str() {
        Some("show") => {
            if let Some(child) = event
                .get_mut("asset")
                .and_then(|asset| asset.get_mut("data"))
            {
                rewrite_scroll_events(child, name, replacement);
            }
            true
        }
        Some("show_scroll_group" | "hide_scroll_group" | "toggle_scroll_group")
            if event["group"] == name =>
        {
            if let Some(replacement) = replacement {
                event["group"] = replacement.into();
                true
            } else {
                false
            }
        }
        _ => true,
    });
}
