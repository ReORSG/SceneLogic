use super::VisualError;
use crate::asset::{AssetPath, PathError, PathUse};
use crate::audio::{AudioError, BgmSelection, BgmTarget, Track, Volume, select_bgm};
use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioRegistration<'r, 'a> {
    pub reference: &'r str,
    pub path: AssetPath<'a>,
    looped: bool,
}

impl AudioRegistration<'_, '_> {
    pub fn track<'a>(self, content_id: &'a str, volume: Volume) -> Track<'a> {
        Track {
            content_id,
            looped: self.looped,
            volume,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSelection<'r, 'a> {
    Keep,
    Play(AudioRegistration<'r, 'a>),
    Silence,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AudioWireError {
    pub reference: AssetRef,
    pub error: VisualError,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectBindingError<'a> {
    InvalidName,
    UnknownName(&'a str),
}

pub fn resolve_attached_effect<T>(
    data: &Value,
    lookup: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, EffectBindingError<'_>> {
    let Some(name) = data.get("se") else {
        return Ok(None);
    };
    let name = name
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or(EffectBindingError::InvalidName)?;
    lookup(name)
        .map(Some)
        .ok_or(EffectBindingError::UnknownName(name))
}

#[derive(Default)]
pub struct AudioBindings<'r, 'a> {
    bgm: BTreeMap<&'r str, AudioRegistration<'r, 'a>>,
    se: BTreeMap<&'r str, AudioRegistration<'r, 'a>>,
}

impl<'r, 'a> AudioBindings<'r, 'a> {
    pub fn from_layout(layout: &'r SceneLayout<'a, Value>) -> Result<Self, AudioWireError> {
        let (bindings, errors) = Self::inspect_layout(layout);
        match errors.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(bindings),
        }
    }

    /// Collects valid registrations and diagnostics for editor inspection.
    pub fn inspect_layout(layout: &'r SceneLayout<'a, Value>) -> (Self, Vec<AudioWireError>) {
        let mut bindings = Self::default();
        let mut errors = Vec::new();
        for (reference, node) in &layout.nodes {
            let (kind, name) = reference.parts();
            let registry = match kind {
                Kind::Bgm => &mut bindings.bgm,
                Kind::Se => &mut bindings.se,
                _ => continue,
            };
            let path = match sound_path(node.data) {
                Ok(path) => path,
                Err(error) => {
                    errors.push(AudioWireError {
                        reference: reference.clone(),
                        error,
                    });
                    continue;
                }
            };
            registry.insert(
                name,
                AudioRegistration {
                    reference: reference.as_str(),
                    path,
                    looped: kind == Kind::Bgm,
                },
            );
        }
        (bindings, errors)
    }

    pub fn select_bgm(
        &self,
        selection: BgmSelection<'_>,
    ) -> Result<AudioSelection<'r, 'a>, AudioError> {
        let names = self.bgm.keys().copied().collect();
        Ok(match select_bgm(&names, selection)? {
            BgmTarget::Keep => AudioSelection::Keep,
            BgmTarget::Play(name) => AudioSelection::Play(self.bgm[name]),
            BgmTarget::Silence => AudioSelection::Silence,
        })
    }

    pub fn bgm(&self, name: &str) -> Option<AudioRegistration<'r, 'a>> {
        self.bgm.get(name).copied()
    }

    pub fn effect(&self, name: &str) -> Option<AudioRegistration<'r, 'a>> {
        self.se.get(name).copied()
    }

    pub fn attached_effect<'v>(
        &self,
        data: &'v Value,
    ) -> Result<Option<AudioRegistration<'r, 'a>>, EffectBindingError<'v>> {
        resolve_attached_effect(data, |name| self.effect(name))
    }
}

fn sound_path(data: &Value) -> Result<AssetPath<'_>, VisualError> {
    let path = data["file"].as_str().ok_or(VisualError::Field("file"))?;
    let path = AssetPath::new(path, PathUse::Runtime).map_err(VisualError::Path)?;
    path.is_one_of(&["hca"])
        .then_some(path)
        .ok_or(VisualError::Path(PathError::Format))
}
