use super::{PreparedDocument, scroll_commands};
use crate::bindings::{BindingError, Control, Controls, Handler, InteractiveKind};
use crate::edit::{AssetRef, Kind};
use crate::input::{Release, Target};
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

#[derive(Debug, PartialEq, Eq)]
pub enum IntentError<'a> {
    UnknownControl,
    InvalidScrollCommand,
    Scroll(CommandError<'a>),
    InvalidActionOutcome,
    Route(RouteError<'a>),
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
    Background(&'a AssetRef),
}

pub struct ButtonIntent<'a> {
    pub reference: &'a AssetRef,
    pub action: Option<&'a str>,
    pub se: Option<&'a str>,
    pub transition: Option<Transition<'a>>,
    commands: Vec<(&'a str, GroupCommand)>,
    source_group: Option<&'a str>,
}

impl PreparedDocument<'_> {
    pub fn controls(&self) -> Controls<'_> {
        Controls::new(self.layout.nodes.iter().filter_map(|(reference, node)| {
            let (kind, name) = reference.parts();
            Some(Control {
                name,
                kind: interactive_kind(kind)?,
                root: node.owner.is_none(),
                has_transition: self.transitions.contains_key(reference),
            })
        }))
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
        let action = node
            .owner
            .is_none()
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
                source_group: self.scene.scroll_groups.iter().find_map(|(&name, group)| {
                    group.members.contains(&reference.as_str()).then_some(name)
                }),
            }),
            Kind::Toggle => ControlIntent::Toggle {
                reference,
                action,
                se,
            },
            _ => ControlIntent::Background(reference),
        }))
    }
}

impl<'a> ButtonIntent<'a> {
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
        match (self.action, action) {
            (None, ActionOutcome::NoAction) | (Some(_), ActionOutcome::AllowTransition) => self
                .transition
                .map(|transition| transition.resolve(condition))
                .transpose()
                .map(Option::flatten)
                .map_err(IntentError::Route),
            (Some(_), ActionOutcome::PreventTransition | ActionOutcome::DelegatedTransition) => {
                Ok(None)
            }
            _ => Err(IntentError::InvalidActionOutcome),
        }
    }
}

fn interactive_kind(kind: Kind) -> Option<InteractiveKind> {
    match kind {
        Kind::Button => Some(InteractiveKind::Button),
        Kind::Toggle => Some(InteractiveKind::Toggle),
        _ => None,
    }
}
