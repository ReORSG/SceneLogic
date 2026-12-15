use super::{
    AudioBindings, AudioWireError, ButtonState, RepeatEdges, SceneDocument, VisualError,
    button_appearance, image_source,
};
use crate::asset::{AssetPath, ImageSource, PathUse};
use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::loading::{Binding, Dependency, Plan, PlanError, Priority, Role, Stage};
use crate::transition::Ticket;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentLoadError<'a> {
    Asset(AssetRef, VisualError),
    Sound(AssetRef),
    Audio(AudioWireError),
    Text(super::DocumentTextError),
    Plan(PlanError<'a>),
}

impl SceneDocument {
    pub fn load_plan<'a>(
        &self,
        layout: &'a SceneLayout<'a, Value>,
        ticket: &Ticket,
        stage: Stage,
        visible: &BTreeSet<&'a str>,
        previously_visible: &BTreeSet<&'a str>,
        bgm: Option<&'a str>,
    ) -> Result<Plan<'a>, DocumentLoadError<'a>> {
        if ticket.scene().as_str() != self.scene {
            return Err(DocumentLoadError::Plan(PlanError::StaleTicket));
        }
        let dependencies = asset_dependencies(layout)?;
        plan_for_layout(
            layout,
            &dependencies,
            ticket,
            stage,
            visible,
            previously_visible,
            bgm,
        )
    }
}

pub(super) fn plan_for_layout<'a>(
    layout: &'a SceneLayout<'a, Value>,
    dependencies: &BTreeMap<AssetRef, Vec<Dependency<'a>>>,
    ticket: &Ticket,
    stage: Stage,
    visible: &BTreeSet<&'a str>,
    previously_visible: &BTreeSet<&'a str>,
    bgm: Option<&'a str>,
) -> Result<Plan<'a>, DocumentLoadError<'a>> {
    let root_critical = layout
        .nodes
        .iter()
        .filter(|(_, node)| node.owner.is_none() && node.loading.critical)
        .map(|(reference, _)| reference.as_str())
        .collect();
    let bindings = layout
        .nodes
        .iter()
        .map(|(reference, node)| {
            let priority = if node.loading.critical {
                Priority::Required
            } else if node.loading.prefetch {
                Priority::Prefetch
            } else {
                Priority::OnDemand
            };
            (
                reference.as_str(),
                Binding {
                    priority,
                    dependencies: &dependencies[reference],
                },
            )
        })
        .collect();
    Plan::prepare(
        ticket,
        stage,
        &root_critical,
        visible,
        previously_visible,
        bgm,
        &bindings,
    )
    .map_err(DocumentLoadError::Plan)
}

pub fn asset_dependencies<'a>(
    layout: &SceneLayout<'a, Value>,
) -> Result<BTreeMap<AssetRef, Vec<Dependency<'a>>>, DocumentLoadError<'a>> {
    let texts = super::attached_text(layout).map_err(DocumentLoadError::Text)?;
    let audio = AudioBindings::from_layout(layout).map_err(DocumentLoadError::Audio)?;
    layout
        .nodes
        .iter()
        .map(|(reference, node)| {
            let (kind, name) = reference.parts();
            let mut dependencies = sources(kind, node.data)
                .map_err(|error| DocumentLoadError::Asset(reference.clone(), error))?;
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
            if let Some(se) = node.data["se"].as_str().filter(|se| !se.is_empty()) {
                let sound = audio
                    .effect(se)
                    .ok_or_else(|| DocumentLoadError::Sound(reference.clone()))?;
                dependencies.push(Dependency {
                    path: sound.path.relative(),
                    role: Role::Se,
                });
            }
            if let Some(labels) = texts.get(reference) {
                dependencies.extend(labels.iter().map(|label| Dependency {
                    path: label.font().relative(),
                    role: Role::Font,
                }));
            }
            Ok((reference.clone(), dependencies))
        })
        .collect()
}

fn sources(kind: Kind, data: &Value) -> Result<Vec<Dependency<'_>>, VisualError> {
    let usage = PathUse::Runtime;
    let states = &data["state"];
    Ok(match kind {
        Kind::Image => vec![visual(image_source(data, usage, false)?, Role::Image)],
        Kind::Button => {
            let appearance = button_appearance(data, usage)?;
            let mut dependencies = Vec::new();
            for (state, role) in [
                (appearance.idle, Role::Idle),
                (appearance.pressed, Role::Pressed),
            ] {
                dependencies.push(visual(state.primary(), role));
                if let ButtonState::Repeated(state) = state {
                    dependencies.push(visual(state.repeat, Role::Repeat));
                    if let RepeatEdges::Separate { right } = state.edges {
                        dependencies.push(visual(right, Role::RightEdge));
                    }
                }
            }
            dependencies
        }
        Kind::Toggle => vec![
            visual(image_source(&states["off"], usage, true)?, Role::Off),
            visual(image_source(&states["on"], usage, true)?, Role::On),
        ],
        Kind::Window => vec![file(data, &["png", "jpg"], Role::Image)?],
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
