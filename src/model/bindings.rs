use crate::edit::Kind;
use crate::layout::SceneLayout;
use crate::transition::SceneName;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractiveKind {
    Button,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control<'a> {
    pub name: &'a str,
    pub kind: InteractiveKind,
    pub root: bool,
    pub has_transition: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler<'a> {
    pub kind: InteractiveKind,
    /// None means the handler can be executed from any Scene.
    pub scenes: Option<&'a [SceneName<'a>]>,
    pub executable: bool,
    pub same_scene: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingError<'a> {
    EmptyKey,
    DuplicateKey(&'a str),
    MissingControl(&'a str),
    AmbiguousControl(&'a str),
    UnknownHandler(&'a str),
    UnavailableHandler(&'a str),
    WrongScope(&'a str),
    TransitionConflict(&'a str),
    UnknownExternalTarget(&'a str),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ButtonNames<'a> {
    pub unique: Vec<&'a str>,
    pub ambiguous: Vec<&'a str>,
}

pub struct Controls<'a> {
    root: BTreeMap<&'a str, Option<Control<'a>>>,
    buttons: BTreeMap<&'a str, Option<Control<'a>>>,
}

impl<'a> Controls<'a> {
    /// Supply each definition once, including embedded controls. Reference-only
    /// events such as show_existing do not create definitions.
    pub fn new(controls: impl IntoIterator<Item = Control<'a>>) -> Self {
        let mut index = Self {
            root: BTreeMap::new(),
            buttons: BTreeMap::new(),
        };
        for control in controls {
            if control.root {
                insert(&mut index.root, control);
            }
            if control.kind == InteractiveKind::Button {
                insert(&mut index.buttons, control);
            }
        }
        index
    }

    pub fn for_layout<T>(
        layout: &'a SceneLayout<'_, T>,
        has_transition: impl Fn(&crate::edit::AssetRef, &T) -> bool,
    ) -> Self {
        Self::new(layout.nodes.iter().filter_map(|(reference, node)| {
            let (kind, name) = reference.parts();
            let kind = match kind {
                Kind::Button => InteractiveKind::Button,
                Kind::Toggle => InteractiveKind::Toggle,
                _ => return None,
            };
            Some(Control {
                name,
                kind,
                root: node.owner.is_none(),
                has_transition: has_transition(reference, node.data),
            })
        }))
    }

    pub fn button_names(&self) -> ButtonNames<'a> {
        let mut result = ButtonNames {
            unique: Vec::new(),
            ambiguous: Vec::new(),
        };
        for (&key, definition) in &self.buttons {
            if definition.is_some() {
                result.unique.push(key);
            } else {
                result.ambiguous.push(key);
            }
        }
        result
    }

    pub fn actions(
        &self,
        scene: SceneName<'_>,
        declarations: impl IntoIterator<Item = (&'a str, &'a str)>,
        handlers: &BTreeMap<&'a str, Handler<'_>>,
    ) -> Result<BTreeMap<&'a str, (&'a str, Control<'a>)>, BindingError<'a>> {
        let mut result = BTreeMap::new();
        for (name, action) in declarations {
            if result.contains_key(name) {
                return Err(BindingError::DuplicateKey(name));
            }
            let control = lookup(&self.root, name)?;
            let handler = handlers
                .get(action)
                .ok_or(BindingError::UnknownHandler(action))?;
            if !handler.executable || handler.kind != control.kind {
                return Err(BindingError::UnavailableHandler(action));
            }
            if handler
                .scenes
                .is_some_and(|scenes| !scenes.contains(&scene))
            {
                return Err(BindingError::WrongScope(action));
            }
            if handler.same_scene && control.has_transition {
                return Err(BindingError::TransitionConflict(name));
            }
            result.insert(name, (action, control));
        }
        Ok(result)
    }

    pub fn external_button(&self, name: &'a str) -> Result<Control<'a>, BindingError<'a>> {
        lookup(&self.buttons, name)
    }

    pub fn external_mapping<T>(
        &self,
        rows: impl IntoIterator<Item = (&'a str, T)>,
        known: impl Fn(&T) -> bool,
    ) -> Result<BTreeMap<&'a str, T>, BindingError<'a>> {
        let mut result = BTreeMap::new();
        for (name, target) in rows {
            self.external_button(name)?;
            if result.contains_key(name) {
                return Err(BindingError::DuplicateKey(name));
            }
            if !known(&target) {
                return Err(BindingError::UnknownExternalTarget(name));
            }
            result.insert(name, target);
        }
        Ok(result)
    }
}

fn insert<'a>(index: &mut BTreeMap<&'a str, Option<Control<'a>>>, control: Control<'a>) {
    index
        .entry(control.name)
        .and_modify(|value| *value = None)
        .or_insert(Some(control));
}

fn lookup<'a>(
    index: &BTreeMap<&'a str, Option<Control<'a>>>,
    name: &'a str,
) -> Result<Control<'a>, BindingError<'a>> {
    if name.trim().is_empty() {
        return Err(BindingError::EmptyKey);
    }
    match index.get(name).copied() {
        Some(Some(control)) => Ok(control),
        Some(None) => Err(BindingError::AmbiguousControl(name)),
        None => Err(BindingError::MissingControl(name)),
    }
}
