use super::{ArmatureError, ExportDocument, Skeleton, list, named, number, transform};
use crate::animation::{ARMATURE_FPS, Bone, BonePose, Keyframe, Timeline, logical_frame, pose_at};
use serde_json::Value;
use std::collections::BTreeMap;

pub struct ArmatureMovement<'a> {
    pub name: &'a str,
    pub skeleton: Skeleton<'a>,
    pub source_duration: f64,
    pub duration: f64,
    pub looping: bool,
    timelines: BTreeMap<&'a str, Vec<Keyframe>>,
}

impl ExportDocument {
    pub fn armature_movement(
        &self,
        owner: Option<&str>,
        motion: &str,
    ) -> Result<ArmatureMovement<'_>, ArmatureError<'_>> {
        let (owner, name) = self
            .armature_motions()
            .map_err(|error| match error {
                super::super::ExportDocumentError::Structure(error) => ArmatureError::Motion(error),
                _ => ArmatureError::InvalidField("animation_data"),
            })?
            .resolve(owner, motion)
            .map_err(ArmatureError::Motion)?;
        let skeleton = self.skeleton(owner)?;
        let animation = list(self.raw(), "animation_data")?
            .iter()
            .find(|record| record["name"] == owner)
            .ok_or(ArmatureError::MissingMovement)?;
        let movement = list(animation, "mov_data")?
            .iter()
            .find(|record| record["name"] == name)
            .ok_or(ArmatureError::MissingMovement)?;
        parse_movement(name, skeleton, movement)
    }
}

impl ArmatureMovement<'_> {
    pub fn pose(&self, elapsed: f64) -> Result<Vec<BonePose>, ArmatureError<'_>> {
        let frame = logical_frame(elapsed, ARMATURE_FPS, self.duration, self.looping)
            .map_err(ArmatureError::Pose)?;
        let bones = self
            .skeleton
            .bones
            .iter()
            .map(|bone| {
                let frames = self.timelines.get(bone.name).map_or(&[][..], Vec::as_slice);
                Ok(Bone {
                    parent: bone.parent,
                    rest: bone.rest,
                    display: bone.display,
                    timeline: Timeline::new(frames).map_err(ArmatureError::Pose)?,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        pose_at(&bones, frame).map_err(ArmatureError::Pose)
    }
}

fn parse_movement<'a>(
    name: &'a str,
    skeleton: Skeleton<'a>,
    movement: &'a Value,
) -> Result<ArmatureMovement<'a>, ArmatureError<'a>> {
    let mut timelines = BTreeMap::new();
    let mut latest = 0.0_f64;
    for timeline in list(movement, "mov_bone_data")? {
        let bone = named(timeline)?;
        if !skeleton.bones.iter().any(|entry| entry.name == bone) {
            return Err(ArmatureError::UnknownTimelineBone(bone));
        }
        let mut frames = list(timeline, "frame_data")?
            .iter()
            .map(keyframe)
            .collect::<Result<Vec<_>, _>>()?;
        frames.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        Timeline::new(&frames).map_err(ArmatureError::Pose)?;
        if let Some(last) = frames.last() {
            latest = latest.max(last.frame);
        }
        if timelines.insert(bone, frames).is_some() {
            return Err(ArmatureError::DuplicateTimeline(bone));
        }
    }
    let source_duration = number(movement, "dr", 0.0)?;
    // A missing or nonpositive duration counts frames through the last authored key.
    let duration = if source_duration <= 0.0 {
        latest.floor() + 1.0
    } else {
        source_duration
    };
    if duration.fract() != 0.0 || duration > 9_007_199_254_740_991.0 {
        return Err(ArmatureError::InvalidField("dr"));
    }
    Ok(ArmatureMovement {
        name,
        skeleton,
        source_duration,
        duration,
        looping: flag(movement, "lp", false)?,
        timelines,
    })
}

fn keyframe(data: &Value) -> Result<Keyframe, ArmatureError<'_>> {
    let color = data.get("color");
    if color.is_some_and(|color| !color.is_object()) {
        return Err(ArmatureError::InvalidField("color"));
    }
    let mut channels = [255.0; 4];
    if let Some(color) = color {
        for (channel, key) in channels.iter_mut().zip(["r", "g", "b", "a"]) {
            *channel = number(color, key, 255.0)?;
            if !(0.0..=255.0).contains(channel) {
                return Err(ArmatureError::InvalidField("color"));
            }
        }
    }
    let display = if data.get("dI").is_some() {
        let index = number(data, "dI", 0.0)?;
        if index.fract() != 0.0 || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&index) {
            return Err(ArmatureError::InvalidField("dI"));
        }
        Some(index as i32)
    } else {
        None
    };
    let easing = number(data, "twE", 0.0)?;
    Ok(Keyframe {
        frame: number(data, "fi", 0.0)?,
        transform: transform(data)?,
        color: channels,
        display,
        tween: flag(data, "tweenFrame", true)?.then_some(easing),
    })
}

fn flag<'a>(data: &'a Value, key: &'static str, default: bool) -> Result<bool, ArmatureError<'a>> {
    match data.get(key) {
        None => Ok(default),
        Some(Value::Bool(value)) => Ok(*value),
        Some(value) if value == 0 => Ok(false),
        Some(value) if value == 1 => Ok(true),
        _ => Err(ArmatureError::InvalidField(key)),
    }
}
