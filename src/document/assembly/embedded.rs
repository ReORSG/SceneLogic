use crate::edit::{AssetRef, Kind};
use crate::layout::LoadingFlags;
use serde_json::Value;

pub(super) fn show_events(events: &Value) -> impl Iterator<Item = (usize, &Value)> {
    events
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, event)| (event["type"] == "show").then_some((index, &event["asset"])))
}

pub(super) fn show_kind(show: &Value) -> Option<Kind> {
    Some(match show["group"].as_str()? {
        "image" => Kind::Image,
        "button" => Kind::Button,
        "toggle button" => Kind::Toggle,
        "cycle button" => Kind::Cycle,
        "window" => Kind::Window,
        "animation" => Kind::Animation,
        _ => return None,
    })
}

pub(in crate::document) fn show_reference(show: &Value) -> Option<AssetRef> {
    AssetRef::new(show_kind(show)?, show["name"].as_str()?)
}

pub(super) fn show_fields(show: &Value) -> Option<(AssetRef, usize, LoadingFlags)> {
    Some((
        show_reference(show)?,
        usize::try_from(show["layer"].as_u64()?).ok()?,
        LoadingFlags {
            critical: show["critical"].as_bool()?,
            prefetch: show["prefetch"].as_bool()?,
        },
    ))
}
