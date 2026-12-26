use super::dependencies::{asset_dependencies, inspect_dependencies};
use crate::document::{AudioWireError, SceneDocument, VisualError};
use crate::edit::AssetRef;
use crate::layout::SceneLayout;
use crate::loading::{Binding, Dependency, Plan, PlanError, Priority, Resource, Stage};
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
