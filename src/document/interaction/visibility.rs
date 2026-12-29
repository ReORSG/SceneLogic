use crate::document::{SceneDocument, ScrollGroupBinding, ScrollGroupError};
use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::scroll::{MemberError, membership_index};
use crate::visibility::{Graph, GraphError, Node, Toggle, ToggleEvent};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentVisibilityError<'a> {
    ScrollGroup(ScrollGroupError<'a>),
    InvalidToggle(&'a str),
    InvalidEvent(&'a str),
    Membership(MemberError<'a>),
    Graph(GraphError<'a>),
}

impl SceneDocument {
    pub fn visibility_graph<'a>(
        &'a self,
        layout: &'a SceneLayout<'_, Value>,
    ) -> Result<Graph<'a>, DocumentVisibilityError<'a>> {
        self.visibility_graph_with_cycles(layout, &BTreeMap::new())
    }

    pub fn visibility_graph_with_cycles<'a>(
        &'a self,
        layout: &'a SceneLayout<'_, Value>,
        choices: &BTreeMap<String, String>,
    ) -> Result<Graph<'a>, DocumentVisibilityError<'a>> {
        let groups = self
            .scroll_group_bindings()
            .map_err(DocumentVisibilityError::ScrollGroup)?;
        visibility_graph_with_choices(layout, &groups, choices)
    }
}

pub(in crate::document) fn visibility_graph_with_bindings<'a>(
    layout: &'a SceneLayout<'_, Value>,
    groups: &BTreeMap<&'a str, ScrollGroupBinding<'a>>,
) -> Result<Graph<'a>, DocumentVisibilityError<'a>> {
    visibility_graph_with_choices(layout, groups, &BTreeMap::new())
}

fn visibility_graph_with_choices<'a>(
    layout: &'a SceneLayout<'_, Value>,
    groups: &BTreeMap<&'a str, ScrollGroupBinding<'a>>,
    choices: &BTreeMap<String, String>,
) -> Result<Graph<'a>, DocumentVisibilityError<'a>> {
    let membership = if groups.is_empty() {
        BTreeMap::new()
    } else {
        let available = layout.layers.iter().map(AssetRef::as_str).collect();
        membership_index(
            &available,
            groups
                .iter()
                .map(|(&name, group)| (name, group.members.as_slice())),
        )
        .map_err(DocumentVisibilityError::Membership)?
    };
    let mut nodes = BTreeMap::new();
    let mut events = BTreeMap::new();
    let mut cycles = Vec::new();
    for (reference, node) in &layout.nodes {
        let (kind, _) = reference.parts();
        if matches!(kind, Kind::Bgm | Kind::Se) {
            continue;
        }
        let name = reference.as_str();
        let toggle = if kind == Kind::Toggle {
            let (toggle, actions) = toggle_fields(name, node.data)?;
            events.insert(name, actions);
            Some(toggle)
        } else if kind == Kind::Cycle {
            let states = crate::document::bindings::cycle_state_entries(node.data)
                .map_err(|_| DocumentVisibilityError::InvalidToggle(name))?;
            let active = choices
                .get(name)
                .and_then(|name| {
                    states
                        .iter()
                        .position(|(candidate, _, _)| candidate == name)
                })
                .unwrap_or(0);
            cycles.push((name, states, active));
            Some(Toggle {
                initial_on: true,
                exclusive_group: None,
                events: &[],
            })
        } else {
            None
        };
        nodes.insert(
            name,
            Node {
                owner: node.owner.as_ref().map(AssetRef::as_str),
                scroll_group: membership.get(name).copied(),
                toggle,
                background: kind == Kind::Background,
            },
        );
    }
    let mut restrictions = Vec::new();
    for (name, states, active) in cycles {
        let mut managed_targets = std::collections::BTreeSet::new();
        let mut managed_groups = std::collections::BTreeSet::new();
        let mut children = std::collections::BTreeSet::new();
        for (index, (_, _, state_events)) in states.into_iter().enumerate() {
            let raw = state_events
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice);
            let actions = event_fields(name, raw)?;
            let mut shown = std::collections::BTreeSet::new();
            for action in &actions {
                match *action {
                    ToggleEvent::ShowExisting(target) | ToggleEvent::Hide(target) => {
                        let show = matches!(action, ToggleEvent::ShowExisting(_));
                        if target == name
                            || nodes.get(target).is_none_or(|target| {
                                target.owner.is_some() || (show && target.background)
                            })
                        {
                            return Err(DocumentVisibilityError::InvalidEvent(name));
                        }
                        if show && !shown.insert(target) {
                            return Err(DocumentVisibilityError::InvalidEvent(name));
                        }
                        if show {
                            managed_targets.insert(target);
                        }
                    }
                    ToggleEvent::ShowGroup(group) => {
                        if !groups.contains_key(group)
                            || membership.get(name).copied() == Some(group)
                        {
                            return Err(DocumentVisibilityError::InvalidEvent(name));
                        }
                        managed_groups.insert(group);
                    }
                }
            }
            if index == active {
                for show in raw.iter().filter(|event| event["type"] == "show") {
                    let reference =
                        crate::document::assembly::embedded::show_reference(&show["asset"])
                            .ok_or(DocumentVisibilityError::InvalidEvent(name))?;
                    let (reference, _) = layout
                        .nodes
                        .get_key_value(&reference)
                        .ok_or(DocumentVisibilityError::InvalidEvent(name))?;
                    children.insert(reference.as_str());
                }
                events.insert(name, actions);
            }
        }
        restrictions.push((name, children, managed_targets, managed_groups));
    }
    let mut graph = Graph::with_events(nodes, groups.keys().copied().collect(), |name, _| {
        events.remove(name).unwrap_or_default()
    })
    .map_err(DocumentVisibilityError::Graph)?;
    for (owner, children, targets, groups) in restrictions {
        graph.restrict_cycle_effects(owner, &children, &targets, &groups);
    }
    graph.close_button_opened_groups(
        layout
            .nodes
            .iter()
            .filter(|(reference, _)| reference.parts().0 == Kind::Button)
            .flat_map(|(_, node)| super::scroll::button_opened_groups(node.data)),
    );
    Ok(graph)
}

fn toggle_fields<'a>(
    name: &'a str,
    data: &'a Value,
) -> Result<(Toggle<'a>, Vec<ToggleEvent<'a>>), DocumentVisibilityError<'a>> {
    let initial_on = match data["default"].as_str() {
        Some("on") => true,
        Some("off") => false,
        _ => return Err(DocumentVisibilityError::InvalidToggle(name)),
    };
    let exclusive_group = data
        .get("group")
        .map(|group| {
            group
                .as_str()
                .ok_or(DocumentVisibilityError::InvalidToggle(name))
        })
        .transpose()?;
    let events = match data.get("events") {
        None => &[][..],
        Some(events) => events
            .as_array()
            .ok_or(DocumentVisibilityError::InvalidEvent(name))?,
    };
    Ok((
        Toggle {
            initial_on,
            exclusive_group,
            events: &[],
        },
        event_fields(name, events)?,
    ))
}

fn event_fields<'a>(
    name: &'a str,
    events: &'a [Value],
) -> Result<Vec<ToggleEvent<'a>>, DocumentVisibilityError<'a>> {
    let mut actions = Vec::new();
    for event in events {
        let action = match event["type"].as_str() {
            // The layout already validated and registered embedded show assets.
            Some("show") => continue,
            Some("show_existing") if event.as_object().is_some_and(|fields| fields.len() == 2) => {
                event["target"].as_str().map(ToggleEvent::ShowExisting)
            }
            Some("hide") => event["target"].as_str().map(ToggleEvent::Hide),
            Some("show_scroll_group") => event["group"].as_str().map(ToggleEvent::ShowGroup),
            _ => None,
        };
        actions.push(action.ok_or(DocumentVisibilityError::InvalidEvent(name))?);
    }
    Ok(actions)
}
