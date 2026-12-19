use super::loading::{inspect_dependencies, plan_for_layout};
use crate::asset::PathUse;
use crate::document::{
    DocumentLayoutError, DocumentLoadError, DocumentVisibilityError, SceneDocument,
    ScrollGroupBinding, TransitionBinding, TransitionBindingError, VisualError, WindowBinding,
    WindowBindingError, button_transitions, placement,
};
use crate::edit::{AssetRef, Kind};
use crate::geometry::Affine;
use crate::layout::SceneLayout;
use crate::loading::{Dependency, Plan, PlanError, Stage};
use crate::migration::CURRENT_SCENE_VERSION;
use crate::text::Label;
use crate::transition::{SceneName, Ticket};
use crate::window::OutputLimits;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentPrepareError<'a> {
    Identity,
    Overlays(crate::document::OverlayError),
    Layout(DocumentLayoutError),
    Placement(AssetRef, VisualError),
    Window(AssetRef, WindowBindingError),
    Animation(AssetRef),
    Visibility(String),
    Transition(AssetRef, TransitionBindingError<'a>),
    Dependency(DocumentLoadError<'a>),
}

pub struct PreparedDocument<'a> {
    pub name: SceneName<'a>,
    pub layout: SceneLayout<'a, Value>,
    pub matrices: BTreeMap<AssetRef, Affine>,
    pub windows: BTreeMap<AssetRef, WindowBinding<'a>>,
    pub transitions: BTreeMap<AssetRef, TransitionBinding<'a>>,
    pub initial_visible: BTreeSet<String>,
    pub initial_groups: BTreeMap<String, bool>,
    pub initial_on: BTreeSet<String>,
    pub scroll_groups: BTreeMap<&'a str, ScrollGroupBinding<'a>>,
    pub labels: BTreeMap<AssetRef, Vec<Label<'a>>>,
    dependencies: BTreeMap<AssetRef, Vec<Dependency<'a>>>,
}

impl SceneDocument {
    pub fn prepare(
        &self,
        limits: OutputLimits,
    ) -> Result<PreparedDocument<'_>, DocumentPrepareError<'_>> {
        self.prepare_with_diagnostics(limits, false)
            .map(|(prepared, _)| prepared)
    }

    /// Editor preparation retains valid layout and resource bindings even when an
    /// individual visual source cannot be resolved. Formal preparation remains strict.
    pub fn prepare_editor(
        &self,
        limits: OutputLimits,
    ) -> Result<(PreparedDocument<'_>, Vec<DocumentPrepareError<'_>>), DocumentPrepareError<'_>>
    {
        self.prepare_with_diagnostics(limits, true)
    }

    fn prepare_with_diagnostics(
        &self,
        limits: OutputLimits,
        editor: bool,
    ) -> Result<(PreparedDocument<'_>, Vec<DocumentPrepareError<'_>>), DocumentPrepareError<'_>>
    {
        let name = SceneName::new(&self.scene)
            .filter(|_| self.version == CURRENT_SCENE_VERSION)
            .ok_or(DocumentPrepareError::Identity)?;
        let mut diagnostics = Vec::new();
        if let Err(error) =
            super::overlays::validate_references(self).map_err(DocumentPrepareError::Overlays)
        {
            if !editor {
                return Err(error);
            }
            diagnostics.push(error);
        }
        let layout = self.layout().map_err(DocumentPrepareError::Layout)?;
        let mut matrices = BTreeMap::new();
        let mut windows = BTreeMap::new();
        for (reference, node) in &layout.nodes {
            let (kind, _) = reference.parts();
            let matrix = match kind {
                Kind::Bgm | Kind::Se => continue,
                Kind::Background => Ok(Affine::IDENTITY),
                Kind::Window => match WindowBinding::parse(node.data, PathUse::Runtime, limits) {
                    Ok(window) => {
                        windows.insert(reference.clone(), window);
                        validated_matrix(reference, window.placement, true)
                    }
                    Err(error) => Err(DocumentPrepareError::Window(reference.clone(), error)),
                },
                _ => {
                    if kind == Kind::Animation
                        && node.data["key"]
                            .as_str()
                            .is_none_or(|key| key.trim().is_empty())
                    {
                        if !editor {
                            return Err(DocumentPrepareError::Animation(reference.clone()));
                        }
                        diagnostics.push(DocumentPrepareError::Animation(reference.clone()));
                    }
                    placement(node.data)
                        .map_err(|error| DocumentPrepareError::Placement(reference.clone(), error))
                        .and_then(|placement| validated_matrix(reference, placement, false))
                }
            };
            let matrix = match matrix {
                Ok(matrix) => matrix,
                Err(error) if editor => {
                    diagnostics.push(error);
                    let position = ["px", "py"].map(|field| {
                        node.data[field]
                            .as_f64()
                            .filter(|value| value.is_finite())
                            .unwrap_or_default()
                    });
                    placement(node.data)
                        .ok()
                        .and_then(|placement| placement.matrix(kind == Kind::Window))
                        .filter(|matrix| matrix.0.into_iter().all(f64::is_finite))
                        .unwrap_or_else(|| Affine::placement(position, [1.0; 2], 0.0, [false; 2]))
                }
                Err(error) => return Err(error),
            };
            matrices.insert(reference.clone(), matrix);
        }
        let parsed_groups = self.scroll_group_bindings();
        let graph = parsed_groups
            .as_ref()
            .map_err(|error| DocumentVisibilityError::ScrollGroup(*error))
            .and_then(|groups| {
                crate::document::interaction::visibility_graph_with_bindings(&layout, groups)
            })
            .map_err(|error: DocumentVisibilityError<'_>| {
                DocumentPrepareError::Visibility(format!("{error:?}"))
            });
        let (initial_visible, initial_groups, initial_on) = match graph {
            Ok(graph) => {
                let on = graph.initial_on();
                let visibility = graph.visibility(&on, &BTreeMap::new());
                (
                    visibility.nodes.into_iter().map(str::to_owned).collect(),
                    visibility
                        .groups
                        .into_iter()
                        .map(|(name, shown)| (name.to_owned(), shown))
                        .collect(),
                    on.into_iter().map(str::to_owned).collect(),
                )
            }
            Err(error) if editor => {
                diagnostics.push(error);
                (
                    layout
                        .draw_order()
                        .map(|reference| reference.as_str().to_owned())
                        .collect(),
                    BTreeMap::new(),
                    BTreeSet::new(),
                )
            }
            Err(error) => return Err(error),
        };
        let scroll_groups = match parsed_groups
            .map_err(|error| DocumentPrepareError::Visibility(format!("{error:?}")))
        {
            Ok(groups) => groups,
            Err(error) if editor => {
                diagnostics.push(error);
                BTreeMap::new()
            }
            Err(error) => return Err(error),
        };
        let transitions = match button_transitions(&layout)
            .map_err(|(reference, error)| DocumentPrepareError::Transition(reference, error))
        {
            Ok(transitions) => transitions,
            Err(error) if editor => {
                diagnostics.push(error);
                BTreeMap::new()
            }
            Err(error) => return Err(error),
        };
        let inspection = inspect_dependencies(&layout);
        for error in inspection.issues {
            let error = DocumentPrepareError::Dependency(error);
            if !editor {
                return Err(error);
            }
            diagnostics.push(error);
        }
        Ok((
            PreparedDocument {
                name,
                layout,
                matrices,
                windows,
                transitions,
                initial_visible,
                initial_groups,
                initial_on,
                scroll_groups,
                labels: inspection.labels,
                dependencies: inspection.dependencies,
            },
            diagnostics,
        ))
    }
}

impl PreparedDocument<'_> {
    pub fn load_plan<'a>(
        &'a self,
        ticket: &Ticket,
        stage: Stage,
        visible: &BTreeSet<&'a str>,
        previously_visible: &BTreeSet<&'a str>,
        bgm: Option<&'a str>,
    ) -> Result<Plan<'a>, DocumentLoadError<'a>> {
        if ticket.scene() != self.name {
            return Err(DocumentLoadError::Plan(PlanError::StaleTicket));
        }
        plan_for_layout(
            &self.layout,
            &self.dependencies,
            ticket,
            stage,
            visible,
            previously_visible,
            bgm,
        )
    }
}

fn validated_matrix<'a>(
    reference: &AssetRef,
    placement: crate::scene::Placement,
    scale_in_geometry: bool,
) -> Result<Affine, DocumentPrepareError<'a>> {
    placement
        .matrix(scale_in_geometry)
        .filter(|matrix| matrix.0.into_iter().all(f64::is_finite))
        .ok_or_else(|| {
            DocumentPrepareError::Placement(reference.clone(), VisualError::Field("transform"))
        })
}
