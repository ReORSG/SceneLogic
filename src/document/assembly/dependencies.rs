use super::loading::DocumentLoadError;
use crate::asset::{AssetPath, ImageSource, PathUse};
use crate::document::{AudioBindings, VisualError, button_appearance, image_source};
use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::loading::{Dependency, Role};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub fn asset_dependencies<'a>(
    layout: &SceneLayout<'a, Value>,
) -> Result<BTreeMap<AssetRef, Vec<Dependency<'a>>>, DocumentLoadError<'a>> {
    let inspection = inspect_dependencies(layout);
    match inspection.issues.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(inspection.dependencies),
    }
}

pub(super) struct DependencyInspection<'a> {
    pub dependencies: BTreeMap<AssetRef, Vec<Dependency<'a>>>,
    pub issues: Vec<DocumentLoadError<'a>>,
    pub labels: BTreeMap<AssetRef, Vec<crate::text::Label<'a>>>,
}

pub(super) fn inspect_dependencies<'a>(
    layout: &SceneLayout<'a, Value>,
) -> DependencyInspection<'a> {
    let (texts, text_errors) = crate::document::bindings::inspect_attached_text(layout);
    let mut issues: Vec<_> = text_errors
        .into_iter()
        .map(DocumentLoadError::Text)
        .collect();
    let (audio, audio_errors) = AudioBindings::inspect_layout(layout);
    issues.extend(audio_errors.into_iter().map(DocumentLoadError::Audio));
    let dependencies = layout
        .nodes
        .iter()
        .map(|(reference, node)| {
            let (kind, name) = reference.parts();
            let mut dependencies = match sources(kind, node.data) {
                Ok(dependencies) => dependencies,
                Err(error) => {
                    issues.push(DocumentLoadError::Asset(reference.clone(), error));
                    Vec::new()
                }
            };
            if let Some((sound, role)) = match kind {
                Kind::Bgm => audio.bgm(name).map(|sound| (sound, Role::Bgm)),
                Kind::Se => audio.effect(name).map(|sound| (sound, Role::Se)),
                _ => None,
            } {
                dependencies.push(Dependency {
                    path: sound.path.relative(),
                    role,
                });
            }
            let background_button = if kind == Kind::Background && name == "main" {
                node.data.get("button")
            } else {
                None
            };
            for owner in std::iter::once(node.data).chain(background_button) {
                match audio.attached_effect(owner) {
                    Ok(Some(sound)) => dependencies.push(Dependency {
                        path: sound.path.relative(),
                        role: Role::Se,
                    }),
                    Ok(None) => {}
                    Err(_) => issues.push(DocumentLoadError::Sound(reference.clone())),
                }
            }
            if let Some(labels) = texts.get(reference) {
                dependencies.extend(labels.iter().map(|label| Dependency {
                    path: label.font().relative(),
                    role: Role::Font,
                }));
            }
            (reference.clone(), dependencies)
        })
        .collect();
    DependencyInspection {
        dependencies,
        issues,
        labels: texts,
    }
}

fn sources(kind: Kind, data: &Value) -> Result<Vec<Dependency<'_>>, VisualError> {
    let usage = PathUse::Runtime;
    Ok(match kind {
        Kind::Image => vec![visual(image_source(data, usage, false)?, Role::Image)],
        Kind::Button => {
            let appearance = button_appearance(data, usage)?;
            let mut dependencies = Vec::new();
            for (state, role) in [
                (appearance.idle, Role::Idle),
                (appearance.pressed, Role::Pressed),
            ] {
                dependencies.extend(
                    state
                        .image_parts()
                        .into_iter()
                        .zip([role, Role::Repeat, Role::RightEdge])
                        .filter_map(|(source, role)| source.map(|image| visual(image, role))),
                );
            }
            dependencies
        }
        Kind::Toggle => {
            let [off, on] = crate::document::bindings::toggle_sources(data, usage)?;
            vec![visual(off, Role::Off), visual(on, Role::On)]
        }
        Kind::Cycle => crate::document::cycle_states(data, usage)?
            .into_iter()
            .flat_map(|state| {
                std::iter::once(visual(state.image, Role::Image))
                    .chain(state.pressed.map(|source| visual(source, Role::Pressed)))
            })
            .collect(),
        Kind::Window => crate::document::WindowBinding::parse(
            data,
            usage,
            crate::window::OutputLimits::UNBOUNDED,
        )
        .map_err(|error| match error {
            crate::document::WindowBindingError::Visual(error) => error,
            crate::document::WindowBindingError::Field(field) => VisualError::Field(field),
            crate::document::WindowBindingError::Geometry(_) => VisualError::Field("slice"),
        })?
        .image_parts()
        .into_iter()
        .map(|source| visual(source, Role::Image))
        .collect(),
        Kind::Background => vec![file(data, &["png", "jpg"], Role::Background)?],
        Kind::Animation => animation_dependencies(data)?,
        Kind::Bgm | Kind::Se => Vec::new(),
    })
}

fn animation_dependencies(data: &Value) -> Result<Vec<Dependency<'_>>, VisualError> {
    let mut dependencies = vec![file(data, &["exportjson"], Role::Animation)?];
    dependencies.extend(
        embedded_particle_plists(data)?
            .into_iter()
            .map(|path| Dependency {
                path: path.relative(),
                role: Role::Plist,
            }),
    );
    Ok(dependencies)
}

/// Returns declared particle plist paths in Scene order.
pub fn embedded_particle_plists(data: &Value) -> Result<Vec<AssetPath<'_>>, VisualError> {
    let Some(textures) = data.get("embedded_textures") else {
        return Ok(Vec::new());
    };
    let invalid = VisualError::Field("embedded_textures");
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for texture in textures.as_array().ok_or(invalid)? {
        if texture.as_object().is_none_or(|fields| fields.len() != 3)
            || texture["type"] != "plist_embedded"
            || texture["field"] != "textureImageData"
        {
            return Err(invalid);
        }
        let path = texture["plist"].as_str().ok_or(invalid)?;
        let path = AssetPath::new(path, PathUse::Runtime).map_err(VisualError::Path)?;
        if !path.is_one_of(&["plist"]) || !seen.insert(path.relative()) {
            return Err(invalid);
        }
        paths.push(path);
    }
    Ok(paths)
}

fn visual(image: ImageSource<'_>, role: Role) -> Dependency<'_> {
    Dependency {
        path: image.dependency().relative(),
        role,
    }
}

fn file<'a>(data: &'a Value, formats: &[&str], role: Role) -> Result<Dependency<'a>, VisualError> {
    let path = data["file"].as_str().ok_or(VisualError::Field("file"))?;
    let path = AssetPath::new(path, PathUse::Runtime).map_err(VisualError::Path)?;
    if !path.is_one_of(formats) {
        return Err(VisualError::Path(crate::asset::PathError::Format));
    }
    Ok(Dependency {
        path: path.relative(),
        role,
    })
}
