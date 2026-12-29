use super::{ARMATURE_FPS, DEFAULT_BLEND, Keyframe, Timeline, blend_factors};
use crate::{geometry::Affine, plist::Value};

const MIN_LIFETIME: f64 = 0.01;
const MAX_ACTIVE: u32 = 128;
const REQUIRED_SETTINGS: [&str; 3] = ["emitterType", "maxParticles", "particleLifespan"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleError {
    InvalidSettings,
    UnsupportedMode,
    InvalidBlend,
    InvalidTime,
    InvalidTexture,
    InvalidTransform,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub matrix: Affine,
    pub color: [u8; 4],
    pub blend: [u16; 2],
}

impl Particle {
    pub fn modulated_color(self, owner_tint: [u8; 4]) -> [u8; 4] {
        // Round each byte channel of (particle color × owner tint) / 255.
        std::array::from_fn(|index| {
            let product = u16::from(self.color[index]) * u16::from(owner_tint[index]);
            ((product + 127) / 255) as u8
        })
    }
}

pub fn owner_tint_bytes(tint: [f64; 4]) -> [u8; 4] {
    // Match the Tools raster: round(unit tint × 255) to even at exact ties.
    tint.map(|channel| (channel * 255.0).round_ties_even() as u8)
}

#[derive(serde::Deserialize)]
struct RasterSample {
    frame: f64,
    matrix: [f64; 6],
    tint: [u8; 4],
}

#[derive(serde::Deserialize)]
struct RasterRequest {
    settings: serde_json::Value,
    texture: [u32; 2],
    default_display: i32,
    display_count: usize,
    display_keys: Vec<(f64, Option<i32>)>,
    samples: Vec<RasterSample>,
}

/// Evaluates a batch for one decoded particle texture and bone display track.
/// Each result contains
/// the owner-space matrix, composed tint and blend pair in emission order.
pub fn raster_samples_json(input: &str) -> Result<String, String> {
    let request: RasterRequest = serde_json::from_value(crate::json::parse_value(input)?)
        .map_err(|error| error.to_string())?;
    if !(1..=12).contains(&request.samples.len()) {
        return Err("Invalid particle pose batch".to_owned());
    }
    let keys: Vec<_> = request
        .display_keys
        .into_iter()
        .map(|(frame, display)| Keyframe {
            frame,
            display,
            transform: Default::default(),
            color: [255.0; 4],
            tween: None,
            draw: Default::default(),
        })
        .collect();
    let timeline = Timeline::from_legacy_export(&keys).map_err(|error| format!("{error:?}"))?;
    let emitter = match GravityEmitter::from_json(&request.settings) {
        Ok(emitter) => emitter,
        Err(ParticleError::UnsupportedMode) => {
            return serde_json::to_string(&vec![[(); 0]; request.samples.len()])
                .map_err(|error| error.to_string());
        }
        Err(error) => return Err(format!("{error:?}")),
    };
    let frames = request
        .samples
        .into_iter()
        .map(|sample| {
            emitter
                .sample_visible(
                    &timeline,
                    request.default_display,
                    request.display_count,
                    sample.frame,
                    request.texture,
                    Affine(sample.matrix),
                )
                .map(|particles| {
                    particles
                        .into_iter()
                        .map(|particle| {
                            (
                                particle.matrix.0,
                                particle.modulated_color(sample.tint),
                                particle.blend,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .map_err(|error| format!("{error:?}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    serde_json::to_string(&frames).map_err(|error| error.to_string())
}

#[derive(Clone, Copy)]
struct Variation(f64, f64);

impl Variation {
    fn sample(self, index: u64, salt: u32) -> f64 {
        // Authored value plus a deterministic, symmetric fraction of its variance.
        self.0 + random(index, salt) * self.1
    }
}

enum Motion {
    Gravity {
        speed: Variation,
        gravity: [f64; 2],
    },
    Radius {
        start: Variation,
        end: Variation,
        rotation: Variation,
    },
}

// Retain the historical public name for existing consumers.
pub struct GravityEmitter {
    count: u32,
    life: Variation,
    duration: f64,
    angle: Variation,
    motion: Motion,
    spread: [f64; 2],
    start_size: Option<f64>,
    size_variance: f64,
    finish_size: Variation,
    rotation: [Variation; 2],
    start_color: [Variation; 4],
    end_color: [Variation; 4],
    blend: [u16; 2],
}

impl GravityEmitter {
    /// Samples a particle display using its current visible interval.
    pub fn sample_visible(
        &self,
        timeline: &Timeline<'_>,
        default_display: i32,
        display_count: usize,
        world_frame: f64,
        texture: [u32; 2],
        owner: Affine,
    ) -> Result<Vec<Particle>, ParticleError> {
        if !world_frame.is_finite() {
            return Err(ParticleError::InvalidTime);
        }
        match timeline.visible_since(world_frame, default_display, display_count) {
            Some(start) => self.sample(world_frame, start, texture, owner),
            None => Ok(Vec::new()),
        }
    }

    /// Reads the shared deterministic particle settings.
    pub fn from_plist(value: &Value) -> Result<Self, ParticleError> {
        let Value::Object(fields) = value else {
            return Err(ParticleError::InvalidSettings);
        };
        if !REQUIRED_SETTINGS
            .iter()
            .all(|key| fields.contains_key(*key))
        {
            return Err(ParticleError::InvalidSettings);
        }
        Self::from_settings(|key| fields.get(key).and_then(|value| number(value)))
    }

    /// Reads the numeric settings from a host's decoded plist dictionary.
    /// Texture payloads can be omitted from the transport.
    pub fn from_json(value: &serde_json::Value) -> Result<Self, ParticleError> {
        use serde_json::Value as Json;

        let fields = value.as_object().ok_or(ParticleError::InvalidSettings)?;
        if !REQUIRED_SETTINGS
            .iter()
            .all(|key| fields.contains_key(*key))
        {
            return Err(ParticleError::InvalidSettings);
        }
        Self::from_settings(|key| {
            let value = match fields.get(key)? {
                Json::Bool(value) => f64::from(u8::from(*value)),
                Json::Number(value) => value.as_f64()?,
                Json::String(value) => value.trim().parse().ok()?,
                _ => return None,
            };
            value.is_finite().then_some(value)
        })
    }

    fn from_settings(get: impl Fn(&str) -> Option<f64>) -> Result<Self, ParticleError> {
        let n = |key: &str, default| get(key).unwrap_or(default);
        let vary =
            |key: &str, variance: &str, default| Variation(n(key, default), n(variance, 0.0));
        let motion = match n("emitterType", -1.0) {
            0.0 => Motion::Gravity {
                speed: vary("speed", "speedVariance", 0.0),
                gravity: [n("gravityx", 0.0), n("gravityy", 0.0)],
            },
            1.0 => Motion::Radius {
                start: vary("maxRadius", "maxRadiusVariance", 0.0),
                end: vary("minRadius", "minRadiusVariance", 0.0),
                rotation: vary("rotatePerSecond", "rotatePerSecondVariance", 0.0),
            },
            _ => return Err(ParticleError::UnsupportedMode),
        };
        let color = |prefix: &str| {
            ["Red", "Green", "Blue", "Alpha"].map(|channel| {
                vary(
                    &format!("{prefix}Color{channel}"),
                    &format!("{prefix}ColorVariance{channel}"),
                    1.0,
                )
            })
        };
        let [source, destination] = DEFAULT_BLEND.map(f64::from);
        // Preserve the authoring preview's truncation of numeric plist values.
        let blend = blend_factors(
            n("blendFuncSource", source).trunc(),
            n("blendFuncDestination", destination).trunc(),
        )
        .ok_or(ParticleError::InvalidBlend)?;
        Ok(Self {
            count: (n("maxParticles", 0.0) as u32).min(MAX_ACTIVE),
            life: Variation(
                n("particleLifespan", 1.0),
                n("particleLifespanVariance", 0.0).abs(),
            ),
            duration: n("duration", -1.0),
            angle: vary("angle", "angleVariance", 0.0),
            motion,
            spread: [
                n("sourcePositionVariancex", 0.0),
                n("sourcePositionVariancey", 0.0),
            ],
            start_size: get("startParticleSize"),
            size_variance: n("startParticleSizeVariance", 0.0),
            finish_size: vary("finishParticleSize", "finishParticleSizeVariance", -1.0),
            rotation: [
                vary("rotationStart", "rotationStartVariance", 0.0),
                vary("rotationEnd", "rotationEndVariance", 0.0),
            ],
            start_color: color("start"),
            end_color: color("finish"),
            blend,
        })
    }

    pub fn sample(
        &self,
        world_frame: f64,
        visible_start: f64,
        texture: [u32; 2],
        owner: Affine,
    ) -> Result<Vec<Particle>, ParticleError> {
        if texture.contains(&0) {
            return Err(ParticleError::InvalidTexture);
        }
        if !world_frame.is_finite() || !visible_start.is_finite() {
            return Err(ParticleError::InvalidTime);
        }
        if !owner.0.into_iter().all(f64::is_finite) {
            return Err(ParticleError::InvalidTransform);
        }
        let Variation(life, variance) = self.life;
        if self.count == 0 || life <= 0.0 {
            return Ok(Vec::new());
        }
        // Birth rate = active particle count / base life. Measure age from the visible frame at 60 Hz.
        let rate = f64::from(self.count) / life;
        let elapsed = (world_frame - visible_start) / ARMATURE_FPS;
        if !rate.is_finite() || !elapsed.is_finite() {
            return Err(ParticleError::InvalidTime);
        }
        let elapsed = elapsed.max(0.0);
        let last_birth = if self.duration < 0.0 {
            elapsed
        } else {
            elapsed.min(self.duration)
        };
        if last_birth <= 0.0 {
            return Ok(Vec::new());
        }
        // Earliest possible birth = elapsed - maximum sampled lifetime.
        let longest = (life + variance).max(MIN_LIFETIME);
        let earliest = (((elapsed - longest) * rate).floor() - 1.0).max(0.0) as u64;
        let last = (last_birth * rate).ceil() as u64;
        let first = earliest.max(last.saturating_sub(u64::from(MAX_ACTIVE) * 4));
        (first..last)
            .filter_map(|index| {
                // A particle is born halfway through its interval and lives for its sampled lifespan.
                let birth = (index as f64 + 0.5) / rate;
                if birth > last_birth {
                    return None;
                }
                let age = elapsed - birth;
                let lifetime = self.life.sample(index, 17).max(MIN_LIFETIME);
                (age >= 0.0 && age < lifetime)
                    .then(|| self.particle(index, age, age / lifetime, texture, owner))
            })
            .collect()
    }

    fn position(&self, index: u64, age: f64, progress: f64) -> [f64; 2] {
        let angle = self.angle.sample(index, 1).to_radians();
        match self.motion {
            Motion::Gravity { speed, gravity } => {
                let speed = speed.sample(index, 2);
                // Position = sampled origin + velocity * age + gravity * age squared / 2.
                let velocity = [angle.cos() * speed, angle.sin() * speed];
                std::array::from_fn(|axis| {
                    random(index, 3 + axis as u32) * self.spread[axis]
                        + velocity[axis] * age
                        + 0.5 * gravity[axis] * age * age
                })
            }
            Motion::Radius {
                start,
                end,
                rotation,
            } => {
                let start = start.sample(index, 9);
                let end = end.sample(index, 10);
                // Radius = start + (end - start) * progress; angle = initial + angular speed * age.
                let radius = start + (end - start) * progress.clamp(0.0, 1.0);
                let angle = angle + rotation.sample(index, 11).to_radians() * age;
                let offset = [-radius * angle.cos(), -radius * angle.sin()];
                std::array::from_fn(|axis| {
                    random(index, 3 + axis as u32) * self.spread[axis] + offset[axis]
                })
            }
        }
    }

    fn particle(
        &self,
        index: u64,
        age: f64,
        progress: f64,
        [width, height]: [u32; 2],
        owner: Affine,
    ) -> Result<Particle, ParticleError> {
        let position = self.position(index, age, progress);
        let start = Variation(
            self.start_size.unwrap_or(f64::from(width)),
            self.size_variance,
        )
        .sample(index, 5)
        .max(0.1);
        let end = if self.finish_size.0 < 0.0 {
            start
        } else {
            self.finish_size.sample(index, 6).max(0.1)
        };
        // Size, angle and color advance linearly over the particle's own lifespan.
        let lerp = |start, end| start + (end - start) * progress;
        let scale = lerp(start, end) / f64::from(width.max(height));
        let rotation: f64 = lerp(
            self.rotation[0].sample(index, 7),
            self.rotation[1].sample(index, 8),
        );
        let local = Affine::placement(position, [scale; 2], rotation.to_radians(), [false; 2]);
        let color = std::array::from_fn(|axis| {
            let start = self.start_color[axis].sample(index, 19 + axis as u32);
            let end = self.end_color[axis].sample(index, 23 + axis as u32);
            (255.0 * lerp(start, end))
                .round_ties_even()
                .clamp(0.0, 255.0) as u8
        });
        let matrix = owner.compose(local);
        if !matrix.0.into_iter().all(f64::is_finite) {
            return Err(ParticleError::InvalidTransform);
        }
        Ok(Particle {
            matrix,
            color,
            blend: self.blend,
        })
    }
}

fn number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Boolean(value) => f64::from(u8::from(*value)),
        Value::Integer(value) => *value as f64,
        Value::Real(value) => *value,
        Value::String(value) => value.trim().parse().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

fn random(index: u64, salt: u32) -> f64 {
    // Mix the low 32 bits of the particle index and salt, then map the result into [-1, 1].
    let value = (index as u32)
        .wrapping_add(1)
        .wrapping_mul(747_796_405)
        .wrapping_add(salt.wrapping_add(1).wrapping_mul(2_891_336_453));
    let value = (value ^ (value >> 16)).wrapping_mul(2_246_822_519);
    f64::from(value ^ (value >> 13)) / f64::from(u32::MAX) * 2.0 - 1.0
}
