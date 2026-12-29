use super::{VisualError, button_appearance, image_source};
use crate::asset::{ImageSource, PathUse};
use crate::edit::Kind;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleState<'a> {
    pub name: &'a str,
    pub image: ImageSource<'a>,
    pub pressed: Option<ImageSource<'a>>,
    pub events: Option<&'a Value>,
}

pub fn cycle_states(value: &Value, usage: PathUse) -> Result<Vec<CycleState<'_>>, VisualError> {
    cycle_state_entries(value)?
        .into_iter()
        .map(|(name, state, events)| {
            Ok(CycleState {
                name,
                image: image_source(&state["image"], usage, true)?,
                pressed: state
                    .get("on push")
                    .map(|source| image_source(source, usage, true))
                    .transpose()?,
                events,
            })
        })
        .collect()
}

pub(crate) fn cycle_event_lists(value: &Value) -> Result<Vec<&Value>, VisualError> {
    Ok(cycle_state_entries(value)?
        .into_iter()
        .filter_map(|(_, _, events)| events)
        .collect())
}

type CycleStateEntry<'a> = (&'a str, &'a Value, Option<&'a Value>);

pub(in crate::document) fn cycle_state_entries(
    value: &Value,
) -> Result<Vec<CycleStateEntry<'_>>, VisualError> {
    super::button::press_scale(value)?;
    let states = value["states"]
        .as_array()
        .filter(|states| states.len() >= 2 && u32::try_from(states.len()).is_ok())
        .ok_or(VisualError::Field("states"))?;
    let mut names = BTreeSet::new();
    states
        .iter()
        .map(|state| {
            let fields = state.as_object().ok_or(VisualError::Field("states"))?;
            if fields
                .keys()
                .any(|key| !matches!(key.as_str(), "name" | "image" | "on push" | "events"))
            {
                return Err(VisualError::Field("states"));
            }
            let name = state["name"]
                .as_str()
                .filter(|name| !name.is_empty() && names.insert(*name))
                .ok_or(VisualError::Field("states.name"))?;
            let events = state.get("events");
            if events
                .is_some_and(|events| events.as_array().is_none_or(|events| events.len() > 500))
            {
                return Err(VisualError::Field("states.events"));
            }
            state
                .get("image")
                .filter(|image| image.is_object())
                .ok_or(VisualError::Field("states.image"))?;
            Ok((name, state, events))
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisualSources<'a> {
    Image(ImageSource<'a>),
    Button {
        idle: ImageSource<'a>,
        pressed: ImageSource<'a>,
    },
    Toggle {
        off: ImageSource<'a>,
        on: ImageSource<'a>,
    },
}

/// Decodes the primary image states of a layout node.
pub fn visual_sources(
    kind: Kind,
    value: &Value,
    usage: PathUse,
) -> Result<Option<VisualSources<'_>>, VisualError> {
    Ok(match kind {
        Kind::Image => Some(VisualSources::Image(image_source(value, usage, false)?)),
        Kind::Button => {
            let appearance = button_appearance(value, usage)?;
            Some(VisualSources::Button {
                idle: appearance.idle.primary(),
                pressed: appearance.pressed.primary(),
            })
        }
        Kind::Toggle => {
            let [off, on] = toggle_sources(value, usage)?;
            Some(VisualSources::Toggle { off, on })
        }
        Kind::Cycle => Some(VisualSources::Image(cycle_states(value, usage)?[0].image)),
        Kind::Window | Kind::Animation | Kind::Background | Kind::Bgm | Kind::Se => None,
    })
}

pub(in crate::document) fn toggle_sources(
    value: &Value,
    usage: PathUse,
) -> Result<[ImageSource<'_>; 2], VisualError> {
    let states = value["state"]
        .as_object()
        .filter(|states| states.len() == 2)
        .ok_or(VisualError::Field("state"))?;
    let off = states.get("off").ok_or(VisualError::Field("state"))?;
    let on = states.get("on").ok_or(VisualError::Field("state"))?;
    Ok([
        image_source(off, usage, true)?,
        image_source(on, usage, true)?,
    ])
}
