use super::{
    ArmatureDisplay, ArmatureError, ExportDocument, Skeleton, list, named, number, transform,
};
use crate::animation::{
    ARMATURE_FPS, Bone, BonePose, DEFAULT_BLEND, DrawProperties, Keyframe, Timeline,
    TimelinePolicy, blend_factors, evaluate_pose,
    particle::{GravityEmitter, Particle, ParticleError},
    sample_frame,
};
use crate::geometry::Affine;
use crate::uv::TextureSize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PARTICLE_DISPLAY: u32 = 2;

pub struct ArmatureMovement<'a> {
    pub name: &'a str,
    pub skeleton: Skeleton<'a>,
    pub source_duration: f64,
    pub duration: f64,
    pub looping: bool,
    timelines: BTreeMap<&'a str, Vec<Keyframe>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmatureDraw<'a> {
    pub source_bone_index: usize,
    pub bone_name: &'a str,
    pub display_index: u32,
    pub display: ArmatureDisplay<'a>,
    pub matrix: Affine,
    pub z: f64,
    pub tint: [f64; 4],
    pub blend: [u16; 2],
    particle_interval: Option<[f64; 2]>,
}

impl<'a> ArmatureDraw<'a> {
    pub fn geometry(
        self,
        binding: crate::export::DisplayBinding<'_>,
        image: TextureSize,
        texture: u32,
    ) -> Result<Option<crate::animation::SpriteGeometry>, crate::export::DisplayError> {
        binding.validate_extent(image)?;
        crate::animation::SpriteGeometry::new(self.matrix, image, binding.pivot, 1.0, texture)
            .map_err(crate::export::DisplayError::Geometry)
    }

    /// Resolve dynamic content for this selected display using the original
    /// atlas frame provenance.
    pub fn dynamic_slot(
        self,
        export: crate::asset::AssetPath<'_>,
        binding: crate::export::DisplayBinding<'_>,
    ) -> Result<Option<crate::export::DynamicSlot<'a>>, crate::export::DisplayError> {
        match binding.asset {
            crate::export::DisplayAsset::Atlas(sprite) => {
                crate::export::dynamic_slot(export, sprite, self.bone_name)
            }
            crate::export::DisplayAsset::File(_) => Ok(None),
        }
    }

    /// Anchor and extent are supplied explicitly by the consumer. The
    /// placeholder frame dimensions do not constrain the replacement.
    pub fn dynamic_geometry(
        self,
        image: TextureSize,
        pivot: [f64; 2],
        texture: u32,
    ) -> Result<Option<crate::animation::SpriteGeometry>, crate::export::DisplayError> {
        crate::animation::SpriteGeometry::new(self.matrix, image, pivot, 1.0, texture)
            .map_err(crate::export::DisplayError::Geometry)
    }

    /// Evaluates a resolved emitter in animation space at the pose's frame.
    pub fn particles(
        self,
        emitter: &GravityEmitter,
        texture: [u32; 2],
    ) -> Result<Vec<Particle>, ParticleError> {
        match self.particle_interval {
            Some([frame, start]) => emitter.sample(frame, start, texture, self.matrix),
            None => Ok(Vec::new()),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ArmatureRenderPose<'a> {
    pub draw: Vec<ArmatureDraw<'a>>,
    pub finished: bool,
    pub loop_completed: bool,
}

impl ExportDocument {
    pub fn armature_movement(
        &self,
        owner: Option<&str>,
        motion: &str,
    ) -> Result<ArmatureMovement<'_>, ArmatureError<'_>> {
        self.armature_movement_with_policy(owner, motion, TimelinePolicy::Strict)
    }

    pub fn armature_movement_for_preview(
        &self,
        owner: Option<&str>,
        motion: &str,
    ) -> Result<ArmatureMovement<'_>, ArmatureError<'_>> {
        self.armature_movement_with_policy(owner, motion, TimelinePolicy::LegacyExport)
    }

    fn armature_movement_with_policy(
        &self,
        owner: Option<&str>,
        motion: &str,
        policy: TimelinePolicy,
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
        parse_movement(name, skeleton, movement, policy)
    }
}

impl<'a> ArmatureMovement<'a> {
    /// Inspect all declared displays, including hidden bones, for a dynamic
    /// display editor. Ordinary animations need no extra resource resolution.
    pub fn dynamic_slots(
        &self,
        export: crate::asset::AssetPath<'_>,
        resolver: &crate::export::DisplayResolver<'_>,
        catalog: &crate::export::Catalog<'_>,
        sprites: &crate::export::SpriteIndex<'_>,
        usage: crate::asset::PathUse,
    ) -> Result<Vec<crate::export::DynamicSlot<'a>>, crate::export::DisplayError> {
        if export.relative().rsplit('/').next() != Some("chain.ExportJson") {
            return Ok(Vec::new());
        }
        let mut slots = Vec::new();
        for bone in &self.skeleton.bones {
            for &display in &bone.displays {
                if display.kind != 0 {
                    continue;
                }
                let binding = resolver
                    .armature_display_for_export(export, display, catalog, sprites, usage)?;
                if let crate::export::DisplayAsset::Atlas(sprite) = binding.asset
                    && let Some(slot) = crate::export::dynamic_slot(export, sprite, bone.name)?
                    && !slots.contains(&slot)
                {
                    slots.push(slot);
                }
            }
        }
        Ok(slots)
    }

    pub fn pose(&self, elapsed: f64) -> Result<Vec<BonePose>, ArmatureError<'_>> {
        let sample = sample_frame(elapsed, ARMATURE_FPS, self.duration, self.looping)
            .map_err(ArmatureError::Pose)?;
        self.pose_at_frame(sample.frame)
    }

    fn timeline(&self, bone: &str) -> Timeline<'_> {
        let frames = self.timelines.get(bone).map_or(&[][..], Vec::as_slice);
        Timeline::validated(frames)
    }

    fn pose_at_frame(&self, frame: f64) -> Result<Vec<BonePose>, ArmatureError<'_>> {
        let bones = self.skeleton.bones.iter().map(|bone| Bone {
            parent: bone.parent,
            rest: bone.rest,
            display: bone.display,
            timeline: self.timeline(bone.name),
        });
        evaluate_pose(bones, frame).map_err(ArmatureError::Pose)
    }

    pub fn render_pose(&self, elapsed: f64) -> Result<ArmatureRenderPose<'a>, ArmatureError<'_>> {
        let sample = sample_frame(elapsed, ARMATURE_FPS, self.duration, self.looping)
            .map_err(ArmatureError::Pose)?;
        let pose = self.pose_at_frame(sample.frame)?;
        let mut draw = Vec::with_capacity(pose.len());
        for (bone, pose) in self.skeleton.bones.iter().zip(pose) {
            let Some(index) = pose.display else { continue };
            let Some(&display) = bone.displays.get(index as usize) else {
                continue;
            };
            let (matrix, particle_interval) = match display.kind {
                0 => {
                    // Apply the selected sprite skin before the world-space bone transform.
                    (pose.matrix.compose(display.skin.matrix()), None)
                }
                PARTICLE_DISPLAY => {
                    let start = self.timeline(bone.name).visible_since(
                        sample.frame,
                        bone.display,
                        bone.displays.len(),
                    );
                    (pose.matrix, start.map(|start| [sample.frame, start]))
                }
                _ => continue,
            };
            draw.push(ArmatureDraw {
                source_bone_index: bone.source_index,
                bone_name: bone.name,
                display_index: index,
                display,
                matrix,
                z: bone.z + pose.draw.z,
                tint: pose.tint,
                blend: pose.draw.blend,
                particle_interval,
            });
        }
        draw.sort_by(|a, b| {
            a.z.total_cmp(&b.z)
                .then(a.source_bone_index.cmp(&b.source_bone_index))
        });
        Ok(ArmatureRenderPose {
            draw,
            finished: !self.looping && sample.completed_first_cycle,
            loop_completed: self.looping && sample.completed_first_cycle,
        })
    }
}

/// Resolves the end-exclusive duration using the largest authored key time.
/// Pass zero when the movement contains no keys.
pub fn armature_duration(source_duration: f64, latest_frame: f64) -> Option<f64> {
    if !source_duration.is_finite() || !latest_frame.is_finite() {
        return None;
    }
    // For dr <= 0, duration = max(1, floor(latest_frame) + 1).
    let duration = if source_duration <= 0.0 {
        (latest_frame.floor() + 1.0).max(1.0)
    } else {
        source_duration
    };
    const MAX_EXACT_FRAME: f64 = 9_007_199_254_740_991.0;
    (duration.fract() == 0.0 && duration <= MAX_EXACT_FRAME).then_some(duration)
}

fn parse_movement<'a>(
    name: &'a str,
    skeleton: Skeleton<'a>,
    movement: &'a Value,
    policy: TimelinePolicy,
) -> Result<ArmatureMovement<'a>, ArmatureError<'a>> {
    let mut timelines = BTreeMap::new();
    let mut latest = 0.0_f64;
    let bone_names: BTreeSet<_> = skeleton.bones.iter().map(|bone| bone.name).collect();
    for timeline in list(movement, "mov_bone_data")? {
        let bone = named(timeline)?;
        if !bone_names.contains(bone) {
            return Err(ArmatureError::UnknownTimelineBone(bone));
        }
        let mut frames = list(timeline, "frame_data")?
            .iter()
            .map(keyframe)
            .collect::<Result<Vec<_>, _>>()?;
        frames.sort_by(|left, right| left.frame.total_cmp(&right.frame));
        match policy {
            TimelinePolicy::Strict => Timeline::new(&frames),
            TimelinePolicy::LegacyExport => Timeline::from_legacy_export(&frames),
        }
        .map_err(ArmatureError::Pose)?;
        if let Some(last) = frames.last() {
            latest = latest.max(last.frame);
        }
        if timelines.insert(bone, frames).is_some() {
            return Err(ArmatureError::DuplicateTimeline(bone));
        }
    }
    let source_duration = number(movement, "dr", 0.0)?;
    let duration =
        armature_duration(source_duration, latest).ok_or(ArmatureError::InvalidField("dr"))?;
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
        draw: DrawProperties {
            z: number(data, "z", 0.0)?,
            blend: blend(data)?,
        },
    })
}

fn blend(data: &Value) -> Result<[u16; 2], ArmatureError<'_>> {
    let [default_source, default_destination] = DEFAULT_BLEND.map(f64::from);
    let source = number(data, "bd_src", default_source)?;
    if blend_factors(source, default_destination).is_none() {
        return Err(ArmatureError::InvalidField("bd_src"));
    }
    let destination = number(data, "bd_dst", default_destination)?;
    blend_factors(source, destination).ok_or(ArmatureError::InvalidField("bd_dst"))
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
