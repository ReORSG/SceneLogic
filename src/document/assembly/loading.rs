use crate::asset::{AssetPath, ImageSource, PathUse};
use crate::document::{
    AudioBindings, AudioWireError, SceneDocument, VisualError, button_appearance, image_source,
};
use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::loading::{Binding, Dependency, Plan, PlanError, Priority, Resource, Role, Stage};
use crate::transition::Ticket;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentLoadError<'a> {
    Asset(AssetRef, VisualError),
    Sound(AssetRef),
    Audio(AudioWireError),
    Text(crate::document::DocumentTextError),
    Plan(PlanError<'a>),
}

impl SceneDocument {
    /// Lists declared dictionary paths across root and embedded assets.
    /// Paths remain verbatim so compatibility checks can report rejected declarations.
    pub fn declared_dictionary_paths(
        &self,
    ) -> Result<BTreeSet<&str>, crate::document::DocumentLayoutError> {
        let layout = self.layout()?;
        Ok(layout
            .nodes
            .values()
            .flat_map(|node| declared_paths(node.data))
            .collect())
    }

    /// Prepares an editor inspection plan alongside dependency issues.
    /// A partial plan with issues cannot establish runtime readiness.
    pub fn diagnostic_load_plan<'a>(
        &self,
        layout: &'a SceneLayout<'a, Value>,
        ticket: &Ticket,
        stage: Stage,
        visible: &BTreeSet<&'a str>,
        previously_visible: &BTreeSet<&'a str>,
        bgm: Option<&'a str>,
    ) -> Result<LoadDiagnostics<'a>, DocumentLoadError<'a>> {
        if ticket.scene().as_str() != self.scene {
            return Err(DocumentLoadError::Plan(PlanError::StaleTicket));
        }
        let inspection = inspect_dependencies(layout);
        let plan = plan_for_layout(
            layout,
            &inspection.dependencies,
            ticket,
            stage,
            visible,
            previously_visible,
            bgm,
        )?;
        Ok(LoadDiagnostics {
            plan,
            issues: inspection.issues,
        })
    }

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

fn declared_paths(value: &Value) -> impl Iterator<Item = &str> {
    let states = value["state"]
        .as_object()
        .into_iter()
        .flat_map(|states| states.values())
        .flat_map(|state| [state, &state["repeat"], &state["edge_layout"]["right"]]);
    let images = std::iter::once(value).chain(states).flat_map(|part| {
        [part["file"].as_str(), part["source"]["plist"].as_str()]
            .into_iter()
            .flatten()
    });
    let particles = value["embedded_textures"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|texture| texture["plist"].as_str());
    let slices = value["slice_sources"]
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.values())
        .filter_map(|source| source["file"].as_str());
    images.chain(particles).chain(slices)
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
    let inspection = inspect_dependencies(layout);
    match inspection.issues.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(inspection.dependencies),
    }
}

pub struct LoadDiagnostics<'a> {
    plan: Plan<'a>,
    pub issues: Vec<DocumentLoadError<'a>>,
}

impl<'a> LoadDiagnostics<'a> {
    pub fn resources(&self) -> &BTreeMap<&'a str, Resource<'a>> {
        self.plan.resources()
    }

    pub fn scheduled_resources(&self) -> Vec<(&'a str, &Resource<'a>)> {
        self.plan.scheduled_resources()
    }

    pub fn next_check(&self) -> Option<(&'a str, &Resource<'a>)> {
        self.plan.next_check()
    }

    pub fn complete_check(
        &mut self,
        ticket: &Ticket,
        path: &'a str,
        result: Result<&[Dependency<'a>], ()>,
    ) -> Result<(), PlanError<'a>> {
        self.plan.complete(ticket, path, result)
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
