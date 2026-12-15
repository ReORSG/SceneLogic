use super::{ExportDocument, WidgetModel, WidgetSourceError, flag, identifiers, list, number};
use crate::widget::{Keyframe, Track};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct WidgetAction {
    pub unit: f64,
    pub duration: u64,
    pub looping: bool,
    pub(super) tracks: BTreeMap<usize, Vec<Keyframe>>,
}

impl WidgetModel<'_> {
    pub fn action(
        &self,
        document: &ExportDocument,
        name: &str,
    ) -> Result<WidgetAction, WidgetSourceError> {
        let actions = document
            .widget_actions()
            .map_err(|_| WidgetSourceError::Field("actionlist"))?;
        let action = actions.get(name).ok_or(WidgetSourceError::MissingAction)?;
        let unit = number(action, "unittime", 1.0 / 60.0)?;
        if !(1.0 / 240.0..=60.0).contains(&unit) {
            return Err(WidgetSourceError::Field("unittime"));
        }
        let mut duration = 1;
        let mut tracks = BTreeMap::new();
        for raw_track in list(action, "actionnodelist")? {
            let matches: BTreeSet<_> = identifiers(raw_track, "ActionTag")
                .filter_map(|key| self.ids.get(&key))
                .flat_map(|ids| ids.iter().copied())
                .collect();
            if matches.len() != 1 {
                return Err(WidgetSourceError::InvalidTrackTarget);
            }
            let index = *matches
                .first()
                .ok_or(WidgetSourceError::InvalidTrackTarget)?;
            let mut frames = list(raw_track, "actionframelist")?
                .iter()
                .map(keyframe)
                .collect::<Result<Vec<_>, _>>()?;
            frames.sort_by_key(|key| key.frame);
            Track::new(&frames).map_err(WidgetSourceError::Pose)?;
            if let Some(last) = frames.last() {
                // Duration counts frame zero through the last keyframe, inclusive.
                duration = duration.max(last.frame + 1);
            }
            if tracks.insert(index, frames).is_some() {
                return Err(WidgetSourceError::DuplicateTrack);
            }
        }
        let looping = if action["loop"].is_null() {
            false
        } else {
            flag(action, "loop", false)?
        };
        Ok(WidgetAction {
            unit,
            duration,
            looping,
            tracks,
        })
    }
}

fn keyframe(frame: &Value) -> Result<Keyframe, WidgetSourceError> {
    if !frame.is_object() {
        return Err(WidgetSourceError::Field("actionframelist"));
    }
    let index = number(frame, "frameid", 0.0)?;
    if index.fract() != 0.0 || !(0.0..=9_007_199_254_740_991.0).contains(&index) {
        return Err(WidgetSourceError::Field("frameid"));
    }
    let optional = |key| frame.get(key).map(|_| number(frame, key, 0.0)).transpose();
    let opacity = optional("opacity")?;
    if opacity.is_some_and(|value| !(0.0..=255.0).contains(&value)) {
        return Err(WidgetSourceError::Field("opacity"));
    }
    Ok(Keyframe {
        frame: index as u64,
        position: [optional("positionx")?, optional("positiony")?],
        scale: [optional("scalex")?, optional("scaley")?],
        rotation_degrees: optional("rotation")?,
        opacity,
        visible: frame
            .get("visible")
            .map(|_| flag(frame, "visible", true))
            .transpose()?,
        linear: number(frame, "tweenType", 0.0)? == 0.0,
    })
}
