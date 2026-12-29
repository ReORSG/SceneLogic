use crate::bindings::{BindingError, Control, Controls, Handler, InteractiveKind};
use crate::document::{
    OverlayCommand, PreparedDocument, SceneDocument, button_overlay_commands, scroll_commands,
};
use crate::edit::{AssetRef, Kind};
use crate::input::{Release, Target};
use crate::layout::MAX_EMBEDDED_DEPTH;
use crate::migration::CURRENT_SCENE_VERSION;
use crate::scroll::{CommandError, GroupCommand, apply_group_commands};
use crate::transition::{RouteError, SceneName, Transition};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    NoAction,
    AllowTransition,
    PreventTransition,
    DelegatedTransition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionRequest<'a> {
    Scene(SceneName<'a>),
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionTransitionError {
    DelegationUnavailable,
    PermissionRequired,
}

pub struct ActionTransition {
    has_transition: bool,
    delegated: bool,
}

impl ActionTransition {
    pub fn new(has_transition: bool) -> Self {
        Self {
            has_transition,
            delegated: false,
        }
    }

    pub fn delegate(&mut self) -> Result<(), ActionTransitionError> {
        if !self.has_transition || self.delegated {
            return Err(ActionTransitionError::DelegationUnavailable);
        }
        self.delegated = true;
        Ok(())
    }

    pub fn complete(
        self,
        succeeded: bool,
        permits_transition: bool,
    ) -> Result<ActionOutcome, ActionTransitionError> {
        match (
            succeeded,
            self.has_transition,
            self.delegated,
            permits_transition,
        ) {
            (false, _, _, _) | (_, false, _, _) => Ok(ActionOutcome::PreventTransition),
            (_, _, true, _) => Ok(ActionOutcome::DelegatedTransition),
            (_, _, _, true) => Ok(ActionOutcome::AllowTransition),
            _ => Err(ActionTransitionError::PermissionRequired),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum IntentError<'a> {
    UnknownControl,
    InvalidScrollCommand,
    Scroll(CommandError<'a>),
    InvalidActionOutcome,
    Route(RouteError<'a>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ControlIndexError {
    Identity,
    InvalidControl,
    InvalidEvent,
    TooDeep,
}

impl SceneDocument {
    /// Indexes control names before asset layout or resource loading. Embedded
    /// definitions affect ambiguity; references to existing assets do not.
    pub fn control_index(&self) -> Result<Controls<'_>, ControlIndexError> {
        if self.version != CURRENT_SCENE_VERSION || SceneName::new(&self.scene).is_none() {
            return Err(ControlIndexError::Identity);
        }
        let ui = &self.assets.ui;
        index_controls(&ui.button, &ui.toggle, ui.cycle.iter())
    }
}

/// Control-only projection of assets.ui for tools that inspect partial Scene documents.
#[derive(serde::Deserialize)]
pub struct WireControls {
    button: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "toggle button")]
    toggle: BTreeMap<String, serde_json::Value>,
    #[serde(default, rename = "cycle button")]
    cycle: BTreeMap<String, serde_json::Value>,
}

impl WireControls {
    pub fn control_index(&self) -> Result<Controls<'_>, ControlIndexError> {
        index_controls(&self.button, &self.toggle, self.cycle.iter())
    }
}

/// Indexes controls from a pair of wire registries after the caller checks Scene identity.
pub fn wire_control_index<'a>(
    buttons: &'a BTreeMap<String, serde_json::Value>,
    toggles: &'a BTreeMap<String, serde_json::Value>,
) -> Result<Controls<'a>, ControlIndexError> {
    index_controls(buttons, toggles, std::iter::empty())
}

fn index_controls<'a>(
    buttons: &'a BTreeMap<String, serde_json::Value>,
    toggles: &'a BTreeMap<String, serde_json::Value>,
    cycles: impl Iterator<Item = (&'a String, &'a serde_json::Value)>,
) -> Result<Controls<'a>, ControlIndexError> {
    let mut controls = Vec::new();
    for (name, data) in buttons {
        controls.push(wire_control(name, data, InteractiveKind::Button, true)?);
    }
    let mut pending: Vec<_> = toggles
        .iter()
        .map(|(name, data)| (name.as_str(), data, Kind::Toggle, 0))
        .chain(cycles.map(|(name, data)| (name.as_str(), data, Kind::Cycle, 0)))
        .collect();
    while let Some((name, data, kind, depth)) = pending.pop() {
        let lists = if kind == Kind::Cycle {
            crate::document::bindings::cycle_event_lists(data)
                .map_err(|_| ControlIndexError::InvalidEvent)?
        } else {
            controls.push(wire_control(
                name,
                data,
                InteractiveKind::Toggle,
                depth == 0,
            )?);
            data.get("events").into_iter().collect()
        };
        for list in lists {
            for event in list.as_array().ok_or(ControlIndexError::InvalidEvent)? {
                if !event.is_object() {
                    return Err(ControlIndexError::InvalidEvent);
                }
                if event["type"] != "show" {
                    continue;
                }
                if depth == MAX_EMBEDDED_DEPTH {
                    return Err(ControlIndexError::TooDeep);
                }
                let show = event["asset"]
                    .as_object()
                    .ok_or(ControlIndexError::InvalidEvent)?;
                let kind = show.get("group").and_then(serde_json::Value::as_str);
                if !matches!(kind, Some("button" | "toggle button" | "cycle button")) {
                    continue;
                }
                let name = show
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .ok_or(ControlIndexError::InvalidControl)?;
                let data = show.get("data").ok_or(ControlIndexError::InvalidControl)?;
                if kind == Some("button") {
                    controls.push(wire_control(name, data, InteractiveKind::Button, false)?);
                } else {
                    let child = if kind == Some("cycle button") {
                        Kind::Cycle
                    } else {
                        Kind::Toggle
                    };
                    pending.push((name, data, child, depth + 1));
                }
            }
        }
    }
    Ok(Controls::new(controls))
}

fn wire_control<'a>(
    name: &'a str,
    data: &serde_json::Value,
    kind: InteractiveKind,
    root: bool,
) -> Result<Control<'a>, ControlIndexError> {
    if !AssetRef::valid_name(name) || !data.is_object() {
        return Err(ControlIndexError::InvalidControl);
    }
    Ok(Control {
        name,
        kind,
        root,
        has_transition: data.get("transition").is_some(),
    })
}

pub struct BoundActions<'a, 'data> {
    scene: &'a PreparedDocument<'data>,
    actions: BTreeMap<&'a str, (&'a str, Control<'a>)>,
}

pub enum ControlIntent<'a> {
    Button(ButtonIntent<'a>),
    Toggle {
        reference: &'a AssetRef,
        action: Option<&'a str>,
        se: Option<&'a str>,
    },
    Background {
        reference: &'a AssetRef,
        se: Option<&'a str>,
        transition: Option<Transition<'a>>,
    },
}

pub struct ButtonIntent<'a> {
    pub reference: &'a AssetRef,
    pub action: Option<&'a str>,
    pub se: Option<&'a str>,
    pub transition: Option<Transition<'a>>,
    pub overlay_commands: Vec<OverlayCommand<'a>>,
    commands: Vec<(&'a str, GroupCommand)>,
    source_group: Option<&'a str>,
}

impl PreparedDocument<'_> {
    pub fn controls(&self) -> Controls<'_> {
        Controls::for_layout(&self.layout, |reference, _| {
            self.transitions.contains_key(reference)
        })
    }
}

impl<'data> PreparedDocument<'data> {
    pub fn bind_actions<'a>(
        &'a self,
        declarations: impl IntoIterator<Item = (&'a str, &'a str)>,
        handlers: &BTreeMap<&'a str, Handler<'_>>,
    ) -> Result<BoundActions<'a, 'data>, BindingError<'a>> {
        let actions = self.controls().actions(self.name, declarations, handlers)?;
        Ok(BoundActions {
            scene: self,
            actions,
        })
    }
}

impl<'a> BoundActions<'a, '_> {
    pub fn intent(
        &self,
        release: Release<&'a AssetRef>,
    ) -> Result<Option<ControlIntent<'a>>, IntentError<'a>> {
        if !release.activate {
            return Ok(None);
        }
        let (reference, expected) = match release.press.target {
            Target::Button(reference) => (reference, Kind::Button),
            Target::Toggle(reference) if reference.parts().0 == Kind::Cycle => {
                (reference, Kind::Cycle)
            }
            Target::Toggle(reference) => (reference, Kind::Toggle),
            Target::Background(reference) => (reference, Kind::Background),
        };
        let node = self
            .scene
            .layout
            .nodes
            .get(reference)
            .filter(|_| reference.parts().0 == expected)
            .ok_or(IntentError::UnknownControl)?;
        let se = node.data["se"].as_str().filter(|name| !name.is_empty());
        let action = (node.owner.is_none() && expected != Kind::Cycle)
            .then(|| self.actions.get(reference.parts().1))
            .flatten()
            .map(|(action, _)| *action);
        Ok(Some(match expected {
            Kind::Button => ControlIntent::Button(ButtonIntent {
                reference,
                action,
                se,
                transition: self
                    .scene
                    .transitions
                    .get(reference)
                    .map(|binding| binding.as_transition()),
                commands: scroll_commands(node.data)
                    .map_err(|_| IntentError::InvalidScrollCommand)?,
                overlay_commands: button_overlay_commands(node.data)
                    .map_err(|_| IntentError::InvalidScrollCommand)?,
                source_group: self.scene.scroll_groups.iter().find_map(|(&name, group)| {
                    group.members.contains(&reference.as_str()).then_some(name)
                }),
            }),
            Kind::Toggle | Kind::Cycle => ControlIntent::Toggle {
                reference,
                action,
                se,
            },
            Kind::Background => {
                let Some(button) = node.data.get("button") else {
                    return Ok(None);
                };
                ControlIntent::Background {
                    reference,
                    se: button["se"].as_str(),
                    transition: self
                        .scene
                        .transitions
                        .get(reference)
                        .map(|binding| binding.as_transition()),
                }
            }
            _ => return Err(IntentError::UnknownControl),
        }))
    }
}

impl<'a> ButtonIntent<'a> {
    pub fn begin_action(&self) -> Option<ActionTransition> {
        self.action
            .map(|_| ActionTransition::new(self.transition.is_some()))
    }

    pub fn apply_scroll(
        &self,
        visible: &BTreeMap<&'a str, bool>,
        overrides: &mut BTreeMap<&'a str, bool>,
    ) -> Result<(), IntentError<'a>> {
        apply_group_commands(visible, overrides, self.source_group, &self.commands)
            .map_err(IntentError::Scroll)
    }

    /// Conditions are evaluated against post-Action state only when the adapter
    /// confirms the Action permits the JSON transition.
    pub fn next_scene(
        &self,
        action: ActionOutcome,
        condition: impl FnMut(&str) -> Option<bool>,
    ) -> Result<Option<SceneName<'a>>, IntentError<'a>> {
        match self.next_request(action, condition)? {
            Some(TransitionRequest::Scene(scene)) => Ok(Some(scene)),
            Some(TransitionRequest::Back) => {
                Err(IntentError::Route(RouteError::BackRequiresHistory))
            }
            None => Ok(None),
        }
    }

    pub fn next_request(
        &self,
        action: ActionOutcome,
        condition: impl FnMut(&str) -> Option<bool>,
    ) -> Result<Option<TransitionRequest<'a>>, IntentError<'a>> {
        match (self.action, action) {
            (None, ActionOutcome::NoAction) | (Some(_), ActionOutcome::AllowTransition) => {
                let Some(transition) = self.transition else {
                    return Ok(None);
                };
                if transition.is_back() {
                    Ok(Some(TransitionRequest::Back))
                } else {
                    transition
                        .resolve(condition)
                        .map(|scene| scene.map(TransitionRequest::Scene))
                        .map_err(IntentError::Route)
                }
            }
            (Some(_), ActionOutcome::PreventTransition | ActionOutcome::DelegatedTransition) => {
                Ok(None)
            }
            _ => Err(IntentError::InvalidActionOutcome),
        }
    }
}
