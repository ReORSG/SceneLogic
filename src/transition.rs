use std::collections::BTreeSet;
use std::sync::Arc;

const MAX_SCENE_NAME_BYTES: usize = 120;
pub(crate) const MAX_ROUTES: usize = 64;
const MAX_CONDITION_BYTES: usize = 128;

pub fn valid_condition_name(name: &str) -> bool {
    (1..=MAX_CONDITION_BYTES).contains(&name.len())
        && name.bytes().all(|c| c.is_ascii_alphabetic() || c == b'_')
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SceneName<'a>(&'a str);

impl<'a> SceneName<'a> {
    pub fn new(name: &'a str) -> Option<Self> {
        let (folder, leaf) = name.rsplit_once('/').unwrap_or(("", name));
        let valid_component = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        };
        (name.len() <= MAX_SCENE_NAME_BYTES
            && leaf != "scene_index"
            && leaf.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && valid_component(leaf)
            && (!name.contains('/') || folder.split('/').all(valid_component)))
        .then_some(Self(name))
    }

    pub fn as_str(self) -> &'a str {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route<'a> {
    pub scene: SceneName<'a>,
    pub condition: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError<'a> {
    InvalidCount,
    InvalidCondition(&'a str),
    DuplicateCondition(&'a str),
    UnboundCondition(&'a str),
    MissingScene(SceneName<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition<'a>(TransitionKind<'a>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TransitionKind<'a> {
    Normal(SceneName<'a>),
    Conditional(&'a [Route<'a>]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteStep<'a> {
    Condition(&'a str),
    Complete(Option<&'a str>),
}

/// Owns a validated route while the host evaluates conditions asynchronously.
pub struct RouteEvaluation {
    routes: Vec<(String, String)>,
    cursor: usize,
    awaiting: bool,
    destination: Option<String>,
}

impl RouteEvaluation {
    pub fn step(&mut self) -> RouteStep<'_> {
        if self.destination.is_some() {
            return RouteStep::Complete(self.destination.as_deref());
        }
        let Some((condition, _)) = self.routes.get(self.cursor) else {
            return RouteStep::Complete(None);
        };
        self.awaiting = true;
        RouteStep::Condition(condition)
    }

    pub fn submit(&mut self, value: bool) -> bool {
        if !std::mem::take(&mut self.awaiting) {
            return false;
        }
        if value {
            self.destination = Some(std::mem::take(&mut self.routes[self.cursor].1));
        }
        self.cursor += 1;
        true
    }

    /// A host can echo the requested condition when submitting an asynchronous result.
    pub fn submit_for(&mut self, condition: &str, value: bool) -> bool {
        self.routes
            .get(self.cursor)
            .is_some_and(|(name, _)| name == condition)
            && self.submit(value)
    }
}

impl<'a> Transition<'a> {
    pub fn normal(scene: SceneName<'a>) -> Self {
        Self(TransitionKind::Normal(scene))
    }

    pub fn conditional(routes: &'a [Route<'a>]) -> Result<Self, RouteError<'a>> {
        validate_routes(routes)?;
        Ok(Self::validated_routes(routes))
    }

    pub(crate) fn validated_routes(routes: &'a [Route<'a>]) -> Self {
        Self(TransitionKind::Conditional(routes))
    }

    pub fn evaluation(self) -> RouteEvaluation {
        let (routes, destination) = match self.0 {
            TransitionKind::Normal(scene) => (Vec::new(), Some(scene.as_str().to_owned())),
            TransitionKind::Conditional(routes) => (
                routes
                    .iter()
                    .map(|route| (route.condition.to_owned(), route.scene.as_str().to_owned()))
                    .collect(),
                None,
            ),
        };
        RouteEvaluation {
            routes,
            cursor: 0,
            awaiting: false,
            destination,
        }
    }

    pub fn diagnostics(
        self,
        known_scene: impl Fn(SceneName<'a>) -> bool,
        known_condition: impl Fn(&str) -> bool,
    ) -> Vec<RouteError<'a>> {
        let mut errors = Vec::new();
        match self.0 {
            TransitionKind::Normal(scene) => {
                if !known_scene(scene) {
                    errors.push(RouteError::MissingScene(scene));
                }
            }
            TransitionKind::Conditional(routes) => {
                for route in routes {
                    if !known_condition(route.condition) {
                        errors.push(RouteError::UnboundCondition(route.condition));
                    }
                    if !known_scene(route.scene) {
                        errors.push(RouteError::MissingScene(route.scene));
                    }
                }
            }
        }
        errors
    }

    pub fn resolve(
        self,
        mut condition: impl FnMut(&str) -> Option<bool>,
    ) -> Result<Option<SceneName<'a>>, RouteError<'a>> {
        match self.0 {
            TransitionKind::Normal(scene) => Ok(Some(scene)),
            TransitionKind::Conditional(routes) => {
                for route in routes {
                    if condition(route.condition)
                        .ok_or(RouteError::UnboundCondition(route.condition))?
                    {
                        return Ok(Some(route.scene));
                    }
                }
                Ok(None)
            }
        }
    }
}

pub(crate) fn validate_routes<'a>(routes: &[Route<'a>]) -> Result<(), RouteError<'a>> {
    if !(1..=MAX_ROUTES).contains(&routes.len()) {
        return Err(RouteError::InvalidCount);
    }
    let mut seen = BTreeSet::new();
    for route in routes {
        let name = route.condition;
        if !valid_condition_name(name) {
            return Err(RouteError::InvalidCondition(name));
        }
        if !seen.insert(name) {
            return Err(RouteError::DuplicateCondition(name));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity<'a> {
    pub build: &'a str,
    pub dictionary_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    controller: ControllerIdentity,
    request: u64,
    build: String,
    dictionary_generation: u64,
    scene: String,
}

#[derive(Clone, Debug, Default)]
struct ControllerIdentity(Arc<()>);

impl PartialEq for ControllerIdentity {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ControllerIdentity {}

impl Ticket {
    pub fn request(&self) -> u64 {
        self.request
    }

    pub fn identity(&self) -> Identity<'_> {
        Identity {
            build: &self.build,
            dictionary_generation: self.dictionary_generation,
        }
    }

    pub fn scene(&self) -> SceneName<'_> {
        SceneName(&self.scene)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    Busy,
    InvalidIdentity,
    Exhausted,
    Stale,
    NotReady,
}

#[derive(Default)]
pub struct Controller {
    identity: ControllerIdentity,
    serial: u64,
    active: Option<Ticket>,
    pending: Option<Ticket>,
}

impl Controller {
    pub fn active(&self) -> Option<&Ticket> {
        self.active.as_ref()
    }

    pub fn pending(&self) -> Option<&Ticket> {
        self.pending.as_ref()
    }

    pub fn begin(
        &mut self,
        scene: SceneName<'_>,
        identity: Identity<'_>,
    ) -> Result<Ticket, LoadError> {
        if self.pending.is_some() {
            return Err(LoadError::Busy);
        }
        if identity.build.is_empty() {
            return Err(LoadError::InvalidIdentity);
        }
        self.serial = self.serial.checked_add(1).ok_or(LoadError::Exhausted)?;
        let ticket = Ticket {
            controller: self.identity.clone(),
            request: self.serial,
            build: identity.build.to_owned(),
            dictionary_generation: identity.dictionary_generation,
            scene: scene.as_str().to_owned(),
        };
        self.pending = Some(ticket.clone());
        Ok(ticket)
    }

    /// Checks a prepared view before the host publishes it, without taking the ticket.
    pub fn verify_prepared(
        &self,
        ticket: &Ticket,
        current_identity: Identity<'_>,
        prepared_scene: SceneName<'_>,
        critical_ready: bool,
    ) -> Result<(), LoadError> {
        self.verify_pending_identity(ticket, current_identity)?;
        if ticket.scene() != prepared_scene || !critical_ready {
            return Err(LoadError::NotReady);
        }
        Ok(())
    }

    pub fn verify_pending_identity(
        &self,
        ticket: &Ticket,
        current_identity: Identity<'_>,
    ) -> Result<(), LoadError> {
        if self.pending() != Some(ticket) || ticket.identity() != current_identity {
            return Err(LoadError::Stale);
        }
        Ok(())
    }

    pub fn commit(
        &mut self,
        ticket: &Ticket,
        current_identity: Identity<'_>,
        prepared_scene: SceneName<'_>,
        critical_ready: bool,
    ) -> Result<(), LoadError> {
        self.verify_prepared(ticket, current_identity, prepared_scene, critical_ready)?;
        self.active = self.pending.take();
        Ok(())
    }

    pub fn fail(&mut self, ticket: &Ticket) -> bool {
        if self.pending() == Some(ticket) {
            self.pending = None;
            true
        } else {
            false
        }
    }
}
