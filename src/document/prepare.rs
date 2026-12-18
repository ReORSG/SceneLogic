use super::{
    DocumentLayoutError, DocumentLoadError, DocumentVisibilityError, SceneDocument,
    ScrollGroupBinding, TransitionBinding, TransitionBindingError, VisualError, WindowBinding,
    WindowBindingError, button_transitions,
    loading::{inspect_dependencies, plan_for_layout},
    placement,
};
use crate::asset::PathUse;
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
    Overlays(super::OverlayError),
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
        let name = SceneName::new(&self.scene)
            .filter(|_| self.version == CURRENT_SCENE_VERSION)
            .ok_or(DocumentPrepareError::Identity)?;
        super::overlays::validate_references(self).map_err(DocumentPrepareError::Overlays)?;
        let layout = self.layout().map_err(DocumentPrepareError::Layout)?;
        let mut matrices = BTreeMap::new();
        let mut windows = BTreeMap::new();
        for (reference, node) in &layout.nodes {
            let (kind, _) = reference.parts();
            let matrix = match kind {
                Kind::Bgm | Kind::Se => continue,
                Kind::Background => Affine::IDENTITY,
                Kind::Window => {
                    let window = WindowBinding::parse(node.data, PathUse::Runtime, limits)
                        .map_err(|error| DocumentPrepareError::Window(reference.clone(), error))?;
                    let placement = window.placement;
                    windows.insert(reference.clone(), window);
                    validated_matrix(reference, placement, true)?
                }
                _ => {
                    if kind == Kind::Animation
                        && node.data["key"]
                            .as_str()
                            .is_none_or(|key| key.trim().is_empty())
                    {
                        return Err(DocumentPrepareError::Animation(reference.clone()));
                    }
                    let placement = placement(node.data).map_err(|error| {
                        DocumentPrepareError::Placement(reference.clone(), error)
                    })?;
                    validated_matrix(reference, placement, false)?
                }
            };
            matrices.insert(reference.clone(), matrix);
        }
        let graph =
            self.visibility_graph(&layout)
                .map_err(|error: DocumentVisibilityError<'_>| {
                    DocumentPrepareError::Visibility(format!("{error:?}"))
                })?;
        let on = graph.initial_on();
        let visibility = graph.visibility(&on, &BTreeMap::new());
        let initial_visible = visibility.nodes.into_iter().map(str::to_owned).collect();
        let initial_groups = visibility
            .groups
            .into_iter()
            .map(|(name, shown)| (name.to_owned(), shown))
            .collect();
        let initial_on = on.into_iter().map(str::to_owned).collect();
        let scroll_groups = self
            .scroll_group_bindings()
            .map_err(|error| DocumentPrepareError::Visibility(format!("{error:?}")))?;
        let transitions = button_transitions(&layout)
            .map_err(|(reference, error)| DocumentPrepareError::Transition(reference, error))?;
        let inspection = inspect_dependencies(&layout, false);
        if let Some(error) = inspection.issues.into_iter().next() {
            return Err(DocumentPrepareError::Dependency(error));
        }
        Ok(PreparedDocument {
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
        })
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
