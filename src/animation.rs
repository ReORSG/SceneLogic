use crate::geometry::Affine;

mod clock;
mod geometry;
pub mod particle;
pub use clock::{AnimationClock, ClockError, HiddenPlayback, PlaybackTime};
pub use geometry::{SpriteGeometry, SpriteGeometryError, sprite_bounds};

pub const ARMATURE_FPS: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationError {
    InvalidTime,
    InvalidTimeline,
    InvalidParent,
}

pub fn frame_at(
    elapsed: f64,
    fps: f64,
    duration: u32,
    looping: bool,
) -> Result<u32, AnimationError> {
    logical_frame(elapsed, fps, f64::from(duration), looping).map(|frame| frame as u32)
}

/// Select a logical frame without narrowing a format's duration to u32.
pub fn logical_frame(
    elapsed: f64,
    fps: f64,
    duration: f64,
    looping: bool,
) -> Result<f64, AnimationError> {
    sample_frame(elapsed, fps, duration, looping).map(|sample| sample.frame)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSample {
    pub frame: f64,
    /// The clock reached the end of the first cycle, including in loop mode.
    pub completed_first_cycle: bool,
}

pub fn sample_frame(
    elapsed: f64,
    fps: f64,
    duration: f64,
    looping: bool,
) -> Result<FrameSample, AnimationError> {
    if !elapsed.is_finite()
        || !fps.is_finite()
        || fps <= 0.0
        || !duration.is_finite()
        || duration < 1.0
    {
        return Err(AnimationError::InvalidTime);
    }
    // Logical frame = floor(elapsed seconds * fps); loop or hold the final frame.
    let frame = (elapsed.max(0.0) * fps).floor();
    if !frame.is_finite() {
        return Err(AnimationError::InvalidTime);
    }
    Ok(FrameSample {
        frame: if looping {
            frame % duration
        } else {
            frame.min(duration - 1.0)
        },
        completed_first_cycle: frame >= duration,
    })
}

pub fn easing(code: f64, ratio: f64) -> f64 {
    use std::f64::consts::PI;
    // Codes 1 through 3 are sine eases; the next three groups are powers 2, 3 and 4.
    match code {
        1.0 => 1.0 - (ratio * PI / 2.0).cos(),
        2.0 => (ratio * PI / 2.0).sin(),
        3.0 => (1.0 - (PI * ratio).cos()) / 2.0,
        4.0..=12.0 if code.fract() == 0.0 => {
            let index = code as i32 - 4;
            let power = 2 + index / 3;
            match index % 3 {
                0 => ratio.powi(power),
                1 => 1.0 - (1.0 - ratio).powi(power),
                _ if ratio < 0.5 => (2.0 * ratio).powi(power) / 2.0,
                _ => 1.0 - (2.0 * (1.0 - ratio)).powi(power) / 2.0,
            }
        }
        _ => ratio,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub position: [f64; 2],
    pub scale: [f64; 2],
    pub skew: [f64; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.0; 2],
            scale: [1.0; 2],
            skew: [0.0; 2],
        }
    }
}

impl Transform {
    pub fn matrix(self) -> Affine {
        let [x, y] = self.position;
        let [sx, sy] = self.scale;
        let [kx, ky] = self.skew;
        // Cocos skew Y controls the first matrix column and skew X the second.
        Affine([
            sx * ky.cos(),
            sx * ky.sin(),
            sy * kx.sin(),
            sy * kx.cos(),
            x,
            y,
        ])
    }

    fn offset(self, frame: Self) -> Self {
        // Movement adds translation and skew; a frame scale of 1 contributes zero.
        Self {
            position: zip(self.position, frame.position, |a, b| a + b),
            scale: zip(self.scale, frame.scale, |a, b| a + b - 1.0),
            skew: zip(self.skew, frame.skew, |a, b| a + b),
        }
    }

    fn parented(self, parent: Self, matrix: Affine) -> Self {
        // Cocos applies the parent matrix to position, multiplies scales, and adds skew.
        Self {
            position: matrix.project(self.position),
            scale: zip(self.scale, parent.scale, |a, b| a * b),
            skew: zip(self.skew, parent.skew, |a, b| a + b),
        }
    }
}

fn zip<const N: usize>(left: [f64; N], right: [f64; N], f: impl Fn(f64, f64) -> f64) -> [f64; N] {
    std::array::from_fn(|index| f(left[index], right[index]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    pub frame: f64,
    pub transform: Transform,
    pub color: [f64; 4],
    pub display: Option<i32>,
    pub tween: Option<f64>,
    pub draw: DrawProperties,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawProperties {
    pub z: f64,
    pub blend: [u16; 2],
}

/// Default source-alpha compositing factors used by Cocos Studio.
pub const DEFAULT_BLEND: [u16; 2] = [770, 771];

/// Validates an OpenGL blend pair used by a sprite or particle draw command.
/// Source alpha saturate (776) is legal only as the source factor.
pub fn blend_factors(source: f64, destination: f64) -> Option<[u16; 2]> {
    fn factor(value: f64, maximum: f64) -> Option<u16> {
        (value.fract() == 0.0
            && (value == 0.0 || value == 1.0 || (768.0..=maximum).contains(&value)))
        .then_some(value as u16)
    }
    Some([factor(source, 776.0)?, factor(destination, 775.0)?])
}

impl Default for DrawProperties {
    fn default() -> Self {
        Self {
            z: 0.0,
            blend: DEFAULT_BLEND,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Timeline<'a>(&'a [Keyframe]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelinePolicy {
    Strict,
    LegacyExport,
}

/// Returns source indices in stable, ascending key time order. The legacy
/// viewer permits preroll and repeated times; runtime registration is strict.
pub fn keyframe_order(times: &[f64], policy: TimelinePolicy) -> Result<Vec<usize>, AnimationError> {
    if times
        .iter()
        .any(|&time| !time.is_finite() || (policy == TimelinePolicy::Strict && time < 0.0))
    {
        return Err(AnimationError::InvalidTimeline);
    }
    let mut indices: Vec<_> = (0..times.len()).collect();
    indices.sort_by(|&a, &b| {
        times[a]
            .partial_cmp(&times[b])
            .expect("finite keyframe times")
    });
    if policy == TimelinePolicy::Strict
        && indices
            .windows(2)
            .any(|pair| times[pair[0]] == times[pair[1]])
    {
        return Err(AnimationError::InvalidTimeline);
    }
    Ok(indices)
}

impl<'a> Timeline<'a> {
    /// For immutable keys validated when an authored movement was loaded.
    pub(crate) fn validated(frames: &'a [Keyframe]) -> Self {
        Self(frames)
    }

    pub fn new(frames: &'a [Keyframe]) -> Result<Self, AnimationError> {
        if frames
            .iter()
            .any(|key| !key.frame.is_finite() || key.frame < 0.0)
            || frames.windows(2).any(|pair| pair[0].frame >= pair[1].frame)
        {
            return Err(AnimationError::InvalidTimeline);
        }
        Ok(Self(frames))
    }

    /// Preserves the Tools importer's ordered key times, including preroll
    /// and repeated timestamps in existing ExportJson files.
    pub fn from_legacy_export(frames: &'a [Keyframe]) -> Result<Self, AnimationError> {
        if frames.iter().any(|key| !key.frame.is_finite())
            || frames.windows(2).any(|pair| pair[0].frame > pair[1].frame)
        {
            return Err(AnimationError::InvalidTimeline);
        }
        Ok(Self(frames))
    }

    pub fn sample(&self, at: u32) -> Option<Keyframe> {
        self.sample_at(f64::from(at))
    }

    /// Returns the start of the current visible interval for a particle
    /// display. Use authored display indices before checking asset availability.
    pub fn visible_since(
        &self,
        at: f64,
        default_display: i32,
        display_count: usize,
    ) -> Option<f64> {
        if !at.is_finite() {
            return None;
        }
        let in_range = |display| usize::try_from(display).is_ok_and(|index| index < display_count);
        let visible = |key: &Keyframe| in_range(key.display.unwrap_or(default_display));
        let end = self.0.partition_point(|key| key.frame <= at);
        let Some(last) = end.checked_sub(1).map(|index| &self.0[index]) else {
            return self
                .0
                .first()
                .map_or_else(|| in_range(default_display), visible)
                .then_some(0.0);
        };
        if !visible(last) {
            return None;
        }
        // The last hidden key ends the previous interval. Only keys in the
        // current visible run need to be examined, even late in the movement.
        Some(
            self.0[..end]
                .iter()
                .rposition(|key| !visible(key))
                .map_or(0.0, |index| self.0[index + 1].frame),
        )
    }

    /// Samples fractional and long timelines while keeping the selected key's
    /// discrete display and draw properties until the next authored key.
    pub fn sample_at(&self, at: f64) -> Option<Keyframe> {
        if !at.is_finite() {
            return None;
        }
        let index = self
            .0
            .partition_point(|key| key.frame <= at)
            .saturating_sub(1);
        let mut result = *self.0.get(index)?;
        // At an authored timestamp (or before the first one), keep the selected
        // key exactly. Even finite neighboring values can overflow subtraction.
        if at <= result.frame {
            return Some(result);
        }
        let (Some(code), Some(next)) = (result.tween, self.0.get(index + 1)) else {
            return Some(result);
        };
        // Progress is measured between authored keyframes. Interpolate skew directly.
        let ratio = easing(
            code,
            ((at - result.frame) / (next.frame - result.frame)).clamp(0.0, 1.0),
        );
        let lerp = |a, b| a + (b - a) * ratio;
        let a = result.transform;
        let b = next.transform;
        result.transform = Transform {
            position: zip(a.position, b.position, lerp),
            scale: zip(a.scale, b.scale, lerp),
            skew: zip(a.skew, b.skew, lerp),
        };
        result.color = zip(result.color, next.color, lerp);
        Some(result)
    }
}

#[derive(Clone, Copy)]
pub struct Bone<'a> {
    pub parent: Option<usize>,
    pub rest: Transform,
    pub display: i32,
    pub timeline: Timeline<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonePose {
    pub matrix: Affine,
    pub display: Option<u32>,
    pub tint: [f64; 4],
    pub draw: DrawProperties,
}

pub fn pose(bones: &[Bone<'_>], frame: u32) -> Result<Vec<BonePose>, AnimationError> {
    pose_at(bones, f64::from(frame))
}

/// Evaluates the hierarchy without narrowing the authored frame to `u32`.
pub fn pose_at(bones: &[Bone<'_>], frame: f64) -> Result<Vec<BonePose>, AnimationError> {
    evaluate_pose(bones.iter().copied(), frame)
}

pub(crate) fn evaluate_pose<'a>(
    bones: impl ExactSizeIterator<Item = Bone<'a>>,
    frame: f64,
) -> Result<Vec<BonePose>, AnimationError> {
    if !frame.is_finite() {
        return Err(AnimationError::InvalidTime);
    }
    let mut world = Vec::with_capacity(bones.len());
    let mut output: Vec<BonePose> = Vec::with_capacity(bones.len());
    for bone in bones {
        let sample = bone.timeline.sample_at(frame);
        let mut transform = sample.map_or(bone.rest, |key| bone.rest.offset(key.transform));
        // Normalize authored 8-bit color to unit tint.
        let mut tint = sample.map_or([1.0; 4], |key| key.color.map(|channel| channel / 255.0));
        if let Some(parent) = bone.parent {
            let inherited = *world.get(parent).ok_or(AnimationError::InvalidParent)?;
            // Parent matrices were computed when their poses were emitted.
            transform = transform.parented(inherited, output[parent].matrix);
            // World RGBA = local RGBA * parent's accumulated RGBA.
            tint = std::array::from_fn(|channel| tint[channel] * output[parent].tint[channel]);
        }
        world.push(transform);
        let display = sample.and_then(|key| key.display).unwrap_or(bone.display);
        output.push(BonePose {
            matrix: transform.matrix(),
            display: display.try_into().ok(),
            tint,
            draw: sample.map_or_else(DrawProperties::default, |key| key.draw),
        });
    }
    Ok(output)
}
