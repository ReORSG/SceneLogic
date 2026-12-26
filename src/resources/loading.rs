use crate::asset::dictionary_path_key;
use crate::transition::Ticket;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Background,
    Image,
    Idle,
    Pressed,
    Off,
    On,
    Repeat,
    RightEdge,
    Plist,
    Texture,
    Animation,
    Font,
    Bgm,
    Se,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    OnDemand,
    Prefetch,
    Required,
}

/// Orders concurrently runnable physical reads using the declared file plan.
/// Paths are already validated, relative to the asset root. Browser locks and
/// cancellation stay with the caller.
pub struct FileReadOrder {
    declared: BTreeMap<String, (usize, bool)>,
    required_bindings: BTreeSet<String>,
}

impl FileReadOrder {
    pub fn new<'a>(
        declared: impl IntoIterator<Item = (&'a str, bool)>,
        required_bindings: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut files = BTreeMap::new();
        for (rank, (path, required)) in declared.into_iter().enumerate() {
            let entry = files
                .entry(dictionary_path_key(path).into_owned())
                .or_insert((rank, required));
            // Dictionary aliases share the first declared rank and strongest priority.
            entry.1 |= required;
        }
        Self {
            declared: files,
            required_bindings: required_bindings.into_iter().map(str::to_owned).collect(),
        }
    }

    pub fn ready_indices(&self, requests: &[(&str, Option<&str>)]) -> Vec<usize> {
        let mut indices: Vec<_> = (0..requests.len()).collect();
        indices.sort_by_cached_key(|&index| {
            let (path, binding) = requests[index];
            let (rank, required) = self
                .declared
                .get(dictionary_path_key(path).as_ref())
                .copied()
                .unwrap_or((usize::MAX, false));
            let required =
                required || binding.is_some_and(|name| self.required_bindings.contains(name));
            (Reverse(required), rank)
        });
        indices
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dependency<'a> {
    pub path: &'a str,
    pub role: Role,
}

pub struct Binding<'a, 'b> {
    pub priority: Priority,
    pub dependencies: &'b [Dependency<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Entry,
    Visible,
    /// Initial visible resources and entry prefetches in a single plan.
    Initial,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Usage<'a> {
    pub reference: &'a str,
    pub role: Role,
    pub priority: Priority,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Readiness {
    #[default]
    Pending,
    Ready,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resource<'a> {
    pub uses: BTreeSet<Usage<'a>>,
    pub readiness: Readiness,
    dependencies: BTreeSet<Dependency<'a>>,
}

impl Resource<'_> {
    pub fn priority(&self) -> Priority {
        let mut priority = Priority::OnDemand;
        for usage in &self.uses {
            priority = priority.max(usage.priority);
            if priority == Priority::Required {
                break;
            }
        }
        priority
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError<'a> {
    UnknownReference(&'a str),
    UnknownResource(&'a str),
    StaleTicket,
}

pub struct Plan<'a> {
    ticket: Ticket,
    resources: BTreeMap<&'a str, Resource<'a>>,
    direct_uses: BTreeMap<&'a str, BTreeSet<Usage<'a>>>,
}

impl<'a> Plan<'a> {
    pub fn prepare(
        ticket: &Ticket,
        stage: Stage,
        root_critical: &BTreeSet<&'a str>,
        visible: &BTreeSet<&'a str>,
        previously_visible: &BTreeSet<&'a str>,
        bgm: Option<&'a str>,
        bindings: &BTreeMap<&'a str, Binding<'a, '_>>,
    ) -> Result<Self, PlanError<'a>> {
        for &reference in root_critical.iter().chain(visible).chain(bgm.iter()) {
            if !bindings.contains_key(reference) {
                return Err(PlanError::UnknownReference(reference));
            }
        }
        let mut plan = Self {
            ticket: ticket.clone(),
            resources: BTreeMap::new(),
            direct_uses: BTreeMap::new(),
        };
        for (&reference, binding) in bindings {
            let priority = match stage {
                Stage::Entry if root_critical.contains(reference) || bgm == Some(reference) => {
                    Priority::Required
                }
                Stage::Visible | Stage::Initial
                    if root_critical.contains(reference)
                        || visible.contains(reference)
                        || bgm == Some(reference) =>
                {
                    Priority::Required
                }
                Stage::Toggle
                    if visible.contains(reference)
                        && !previously_visible.contains(reference)
                        && binding.priority == Priority::Required =>
                {
                    Priority::Required
                }
                Stage::Entry | Stage::Initial if binding.priority == Priority::Prefetch => {
                    Priority::Prefetch
                }
                _ => Priority::OnDemand,
            };
            for dependency in binding.dependencies {
                plan.resources
                    .entry(dependency.path)
                    .or_default()
                    .uses
                    .insert(Usage {
                        reference,
                        role: dependency.role,
                        priority,
                    });
            }
        }
        plan.direct_uses = plan
            .resources
            .iter()
            .map(|(&path, resource)| (path, resource.uses.clone()))
            .collect();
        Ok(plan)
    }

    pub fn resources(&self) -> &BTreeMap<&'a str, Resource<'a>> {
        &self.resources
    }

    /// Lists files to check during this stage, with required files ahead of prefetch.
    /// Within a priority, paths are ordered lexicographically for stable diagnostics.
    pub fn scheduled_resources(&self) -> Vec<(&'a str, &Resource<'a>)> {
        let mut required = Vec::new();
        let mut prefetch = Vec::new();
        // The BTreeMap already visits paths in lexicographic order.
        for (&path, resource) in &self.resources {
            match resource.priority() {
                Priority::Required => required.push((path, resource)),
                Priority::Prefetch => prefetch.push((path, resource)),
                Priority::OnDemand => {}
            }
        }
        required.extend(prefetch);
        required
    }

    /// Selects the next unfinished check without retrying a recorded failure.
    pub fn next_check(&self) -> Option<(&'a str, &Resource<'a>)> {
        let mut first_prefetch = None;
        // Path order is already lexicographic, so the first pending required file wins.
        for (&path, resource) in &self.resources {
            if resource.readiness != Readiness::Pending {
                continue;
            }
            match resource.priority() {
                Priority::Required => return Some((path, resource)),
                Priority::Prefetch if first_prefetch.is_none() => {
                    first_prefetch = Some((path, resource));
                }
                _ => {}
            }
        }
        first_prefetch
    }

    /// Records readiness and the complete discovery result for the resource.
    pub fn complete(
        &mut self,
        ticket: &Ticket,
        path: &'a str,
        result: Result<&[Dependency<'a>], ()>,
    ) -> Result<(), PlanError<'a>> {
        if let Ok(dependencies) = result {
            self.discover(ticket, path, dependencies)?;
        }
        self.finish(ticket, path, result.map(|_| ()))
    }

    /// Replaces the discovered dependencies before the resource is ready.
    pub fn discover(
        &mut self,
        ticket: &Ticket,
        path: &'a str,
        dependencies: &[Dependency<'a>],
    ) -> Result<(), PlanError<'a>> {
        if &self.ticket != ticket {
            return Err(PlanError::StaleTicket);
        }
        let resource = self
            .resources
            .get_mut(path)
            .ok_or(PlanError::UnknownResource(path))?;
        resource.readiness = Readiness::Pending;
        let dependencies = dependencies.iter().copied().collect();
        if resource.dependencies == dependencies {
            return Ok(());
        }
        let removed = !resource.dependencies.is_subset(&dependencies);
        resource.dependencies = dependencies;
        if removed {
            // A retry can replace a discovered path. Rebuild usage from the
            // authored bindings so alternate paths to shared files retain priority.
            for (path, resource) in &mut self.resources {
                resource.uses = self.direct_uses.get(path).cloned().unwrap_or_default();
            }
            self.propagate(self.direct_uses.keys().copied().collect());
            self.resources
                .retain(|_, resource| !resource.uses.is_empty());
        } else {
            self.propagate(vec![path]);
        }
        Ok(())
    }

    /// Records the outcome of preparing a resource without changing its dependencies.
    pub fn finish(
        &mut self,
        ticket: &Ticket,
        path: &'a str,
        result: Result<(), ()>,
    ) -> Result<(), PlanError<'a>> {
        if &self.ticket != ticket {
            return Err(PlanError::StaleTicket);
        }
        let resource = self
            .resources
            .get_mut(path)
            .ok_or(PlanError::UnknownResource(path))?;
        resource.readiness = if result.is_ok() {
            Readiness::Ready
        } else {
            Readiness::Failed
        };
        Ok(())
    }

    fn propagate(&mut self, mut pending: Vec<&'a str>) {
        while let Some(path) = pending.pop() {
            let resource = &self.resources[path];
            let origins: Vec<_> = resource.uses.iter().copied().collect();
            let out: Vec<_> = resource.dependencies.iter().copied().collect();
            for dependency in out {
                let target = self.resources.entry(dependency.path).or_default();
                let previous = target.uses.len();
                target.uses.extend(origins.iter().map(|usage| Usage {
                    role: dependency.role,
                    ..*usage
                }));
                if target.uses.len() != previous {
                    pending.push(dependency.path);
                }
            }
        }
    }

    pub fn critical_ready(&self) -> bool {
        self.pending_required_references().next().is_none()
    }

    /// Returns the bindings blocked by unfinished required dependencies.
    /// Shared files can appear once per usage so callers can retain their binding order.
    pub fn pending_required_references(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.pending_required_files()
            .map(|(_, reference)| reference)
    }

    /// Yields each unfinished path paired with its required binding references.
    pub fn pending_required_files(&self) -> impl Iterator<Item = (&'a str, &'a str)> + '_ {
        self.resources
            .iter()
            .filter(|(_, resource)| resource.readiness != Readiness::Ready)
            .flat_map(|(&path, resource)| {
                resource.uses.iter().filter_map(move |usage| {
                    (usage.priority == Priority::Required).then_some((path, usage.reference))
                })
            })
    }
}
