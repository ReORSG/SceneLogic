use super::{ExportDocument, WidgetModel, WidgetSourceError, flag, identifiers, list, number};
use crate::widget::{Keyframe, Track};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct WidgetTiming {
    pub unit: f64,
    pub duration: u64,
}

impl WidgetTiming {
    pub fn new(unit: f64, last_frame: u64) -> Option<Self> {
        if !(1.0 / 240.0..=60.0).contains(&unit) {
            return None;
        }
        // Frame count includes frame zero and the last authored frame.
        Some(Self {
            unit,
            duration: last_frame.checked_add(1)?,
        })
    }

    pub fn frames_per_second(&self) -> f64 {
        // Frames per second = 1 / seconds per frame.
        1.0 / self.unit
    }
}

pub struct WidgetAction {
    pub unit: f64,
    pub duration: u64,
    pub looping: bool,
    pub(super) tracks: BTreeMap<usize, WidgetTrack>,
    track_indices: Vec<usize>,
}

pub(super) struct WidgetTrack {
    pub(super) frames: Vec<Keyframe>,
    tween_types: Vec<f64>,
}

impl WidgetAction {
    /// The resolved node of each track, in the action's authored order.
    pub fn track_indices(&self) -> &[usize] {
        &self.track_indices
    }

    /// Normalized keys in frame order, paired with their authored tween codes.
    pub fn track_frames(&self, index: usize) -> Option<impl Iterator<Item = (&Keyframe, f64)>> {
        let track = self.tracks.get(&index)?;
        Some(track.frames.iter().zip(track.tween_types.iter().copied()))
    }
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
        let mut latest = 0;
        let mut tracks = BTreeMap::new();
        let mut track_indices = Vec::new();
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
            frames.sort_by_key(|(key, _)| key.frame);
            let (frames, tween_types): (Vec<_>, Vec<_>) = frames.into_iter().unzip();
            Track::new(&frames).map_err(WidgetSourceError::Pose)?;
            if let Some(last) = frames.last() {
                latest = latest.max(last.frame);
            }
            if tracks
                .insert(
                    index,
                    WidgetTrack {
                        frames,
                        tween_types,
                    },
                )
                .is_some()
            {
                return Err(WidgetSourceError::DuplicateTrack);
            }
            track_indices.push(index);
        }
        let timing = WidgetTiming::new(unit, latest).ok_or(WidgetSourceError::Field("unittime"))?;
        let looping = if action["loop"].is_null() {
            false
        } else {
            flag(action, "loop", false)?
        };
        Ok(WidgetAction {
            unit: timing.unit,
            duration: timing.duration,
            looping,
            tracks,
            track_indices,
        })
    }
}

fn keyframe(frame: &Value) -> Result<(Keyframe, f64), WidgetSourceError> {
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
    let tween_type = number(frame, "tweenType", 0.0)?;
    Ok((
        Keyframe {
            frame: index as u64,
            position: [optional("positionx")?, optional("positiony")?],
            scale: [optional("scalex")?, optional("scaley")?],
            rotation_degrees: optional("rotation")?,
            opacity,
            visible: frame
                .get("visible")
                .map(|_| flag(frame, "visible", true))
                .transpose()?,
            linear: tween_type == 0.0,
        },
        tween_type,
    ))
}
