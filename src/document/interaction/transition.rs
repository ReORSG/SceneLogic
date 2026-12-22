use crate::edit::{AssetRef, Kind};
use crate::layout::SceneLayout;
use crate::transition::{MAX_ROUTES, Route, RouteError, SceneName, Transition, validate_routes};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum TransitionBindingError<'a> {
    Shape,
    Scene,
    Condition,
    Routes(RouteError<'a>),
    InvalidOwner,
    InlineAction,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TransitionBinding<'a>(Binding<'a>);

#[derive(Debug, PartialEq, Eq)]
enum Binding<'a> {
    Back,
    Normal(SceneName<'a>),
    Conditional(Vec<Route<'a>>),
}

impl<'a> TransitionBinding<'a> {
    pub fn parse(value: &'a Value) -> Result<Self, TransitionBindingError<'a>> {
        if value["mode"] == "back" {
            return if value.as_object().is_some_and(|fields| fields.len() == 1) {
                Ok(Self(Binding::Back))
            } else {
                Err(TransitionBindingError::Shape)
            };
        }
        if value.as_object().is_none_or(|fields| fields.len() != 2) {
            return Err(TransitionBindingError::Shape);
        }
        match value["mode"].as_str() {
            Some("normal") => Ok(Self(Binding::Normal(scene_name(&value["scene"])?))),
            Some("conditional") => {
                let routes = value["routes"]
                    .as_array()
                    .ok_or(TransitionBindingError::Shape)?;
                if !(1..=MAX_ROUTES).contains(&routes.len()) {
                    return Err(TransitionBindingError::Routes(RouteError::InvalidCount));
                }
                let routes = routes.iter().map(route).collect::<Result<Vec<_>, _>>()?;
                validate_routes(&routes).map_err(TransitionBindingError::Routes)?;
                Ok(Self(Binding::Conditional(routes)))
            }
            _ => Err(TransitionBindingError::Shape),
        }
    }

    pub fn as_transition(&self) -> Transition<'_> {
        match &self.0 {
            Binding::Back => Transition::back(),
            Binding::Normal(scene) => Transition::normal(*scene),
            Binding::Conditional(routes) => Transition::validated_routes(routes),
        }
    }
}

pub fn button_transitions<'a>(
    layout: &SceneLayout<'a, Value>,
) -> Result<BTreeMap<AssetRef, TransitionBinding<'a>>, (AssetRef, TransitionBindingError<'a>)> {
    let mut transitions = BTreeMap::new();
    for (reference, node) in &layout.nodes {
        let button = reference.parts().0 == Kind::Button;
        let background = reference.as_str() == "background.main";
        if button && node.data.get("action").is_some() {
            return Err((reference.clone(), TransitionBindingError::InlineAction));
        }
        if background && let Some(value) = node.data.get("button") {
            if value.as_object().is_none_or(|fields| {
                fields
                    .keys()
                    .any(|key| !matches!(key.as_str(), "se" | "transition"))
            }) {
                return Err((reference.clone(), TransitionBindingError::Shape));
            }
            if let Some(value) = value.get("transition") {
                let transition =
                    TransitionBinding::parse(value).map_err(|error| (reference.clone(), error))?;
                transitions.insert(reference.clone(), transition);
            }
        }
        if let Some(value) = node.data.get("transition") {
            if !button {
                return Err((reference.clone(), TransitionBindingError::InvalidOwner));
            }
            let transition =
                TransitionBinding::parse(value).map_err(|error| (reference.clone(), error))?;
            transitions.insert(reference.clone(), transition);
        }
    }
    Ok(transitions)
}

fn scene_name(value: &Value) -> Result<SceneName<'_>, TransitionBindingError<'_>> {
    value
        .as_str()
        .and_then(SceneName::new)
        .ok_or(TransitionBindingError::Scene)
}

fn route(value: &Value) -> Result<Route<'_>, TransitionBindingError<'_>> {
    if value.as_object().is_none_or(|fields| fields.len() != 2) {
        return Err(TransitionBindingError::Shape);
    }
    Ok(Route {
        scene: scene_name(&value["scene"])?,
        condition: value["condition"]
            .as_str()
            .ok_or(TransitionBindingError::Condition)?,
    })
}
