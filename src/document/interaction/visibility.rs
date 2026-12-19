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
        let groups = self
            .scroll_group_bindings()
            .map_err(DocumentVisibilityError::ScrollGroup)?;
        visibility_graph_with_bindings(layout, &groups)
    }
}

pub(in crate::document) fn visibility_graph_with_bindings<'a>(
    layout: &'a SceneLayout<'_, Value>,
    groups: &BTreeMap<&'a str, ScrollGroupBinding<'a>>,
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
    let mut graph = Graph::with_events(nodes, groups.keys().copied().collect(), |name, _| {
        events.remove(name).unwrap_or_default()
    })
    .map_err(DocumentVisibilityError::Graph)?;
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
    Ok((
        Toggle {
            initial_on,
            exclusive_group,
            events: &[],
        },
        actions,
    ))
}
