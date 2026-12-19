use crate::geometry::Affine;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub position: [f64; 2],
    pub scale: [f64; 2],
    pub rotation_degrees: f64,
    pub opacity: f64,
    pub visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyframe {
    pub frame: u64,
    pub position: [Option<f64>; 2],
    pub scale: [Option<f64>; 2],
    pub rotation_degrees: Option<f64>,
    pub opacity: Option<f64>,
    pub visible: Option<bool>,
    pub linear: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetError {
    InvalidTiming,
    InvalidTrack,
    InvalidTree,
    InvalidGeometry,
}

pub struct Track<'a>(&'a [Keyframe]);

impl<'a> Track<'a> {
    /// The action parser has already validated these immutable frame times.
    pub(crate) fn validated(keys: &'a [Keyframe]) -> Self {
        Self(keys)
    }

    pub fn new(keys: &'a [Keyframe]) -> Result<Self, WidgetError> {
        if keys.windows(2).any(|pair| pair[0].frame >= pair[1].frame) {
            return Err(WidgetError::InvalidTrack);
        }
        Ok(Self(keys))
    }

    pub fn sample(&self, base: State, frame: u64) -> State {
        let index = self
            .0
            .partition_point(|key| key.frame <= frame)
            .saturating_sub(1);
        let Some(start) = self.0.get(index) else {
            return base;
        };
        let end = self.0.get(index + 1).unwrap_or(start);
        sample_segment(base, frame, *start, *end)
    }
}

/// An editor key that may carry an invalid authored field alongside a parsed value.
pub struct PreviewKey {
    pub key: Keyframe,
    pub use_base_if_invalid: [bool; 6],
}

pub struct PreviewTrack<'a>(&'a [PreviewKey]);

impl<'a> PreviewTrack<'a> {
    pub fn new(keys: &'a [PreviewKey]) -> Result<Self, WidgetError> {
        if keys
            .windows(2)
            .any(|pair| pair[0].key.frame > pair[1].key.frame)
        {
            return Err(WidgetError::InvalidTrack);
        }
        Ok(Self(keys))
    }

    pub fn sample(&self, base: State, frame: u64) -> State {
        let next = self.0.partition_point(|key| key.key.frame <= frame);
        let Some(key) = self.0.get(next.saturating_sub(1)) else {
            return base;
        };
        let restore = |index: usize, field: Option<f64>, fallback: f64| {
            field.or_else(|| key.use_base_if_invalid[index].then_some(fallback))
        };
        let mut start = key.key;
        start.position = std::array::from_fn(|i| restore(i, start.position[i], base.position[i]));
        start.scale = std::array::from_fn(|i| restore(i + 2, start.scale[i], base.scale[i]));
        start.rotation_degrees = restore(4, start.rotation_degrees, base.rotation_degrees);
        start.opacity = restore(5, start.opacity, base.opacity);
        // Use the last repeated key at the current frame and only the first
        // key at the next frame. Before the first key, hold its value.
        let end = self
            .0
            .get(next)
            .filter(|_| next > 0)
            .map_or(start, |item| item.key);
        sample_segment(base, frame, start, end)
    }
}

fn sample_segment(base: State, frame: u64, start: Keyframe, end: Keyframe) -> State {
    // Linear progress = elapsed frames since the source key / span between keys.
    let ratio = if start.linear && end.frame != start.frame {
        frame.saturating_sub(start.frame) as f64 / (end.frame - start.frame) as f64
    } else {
        0.0
    };
    // An absent start field uses the base. An absent end field holds the start value.
    let blend = |base, start: Option<f64>, end: Option<f64>| {
        start.map_or(base, |value| value + (end.unwrap_or(value) - value) * ratio)
    };
    State {
        position: std::array::from_fn(|i| {
            blend(base.position[i], start.position[i], end.position[i])
        }),
        scale: std::array::from_fn(|i| blend(base.scale[i], start.scale[i], end.scale[i])),
        rotation_degrees: blend(
            base.rotation_degrees,
            start.rotation_degrees,
            end.rotation_degrees,
        ),
        opacity: blend(base.opacity, start.opacity, end.opacity),
        visible: start.visible.unwrap_or(base.visible),
    }
}

pub struct Node<'a> {
    pub state: State,
    pub track: Track<'a>,
    pub size: [f64; 2],
    pub anchor: [f64; 2],
    pub sprite_size: Option<[f64; 2]>,
    pub loading_percent: Option<f64>,
    pub children: &'a [usize],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub node: usize,
    pub matrix: Affine,
    pub fraction: f64,
    pub alpha: f64,
    pub pivot: [f64; 2],
}

impl Draw {
    pub fn geometry(
        self,
        image: crate::uv::TextureSize,
        texture: u32,
    ) -> Result<Option<crate::animation::SpriteGeometry>, crate::animation::SpriteGeometryError>
    {
        crate::animation::SpriteGeometry::new(
            self.matrix,
            image,
            self.pivot,
            self.fraction,
            texture,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub draw: Vec<Draw>,
    pub finished: bool,
}

pub fn pose(
    nodes: &[Node<'_>],
    root: usize,
    layout: [f64; 2],
    elapsed: f64,
    unit: f64,
    duration: u64,
    looping: bool,
) -> Result<Pose, WidgetError> {
    if !elapsed.is_finite() || !unit.is_finite() || unit <= 0.0 || duration == 0 {
        return Err(WidgetError::InvalidTiming);
    }
    // Widget logical frame = floor(elapsed seconds / unittime).
    let logical = (elapsed.max(0.0) / unit).floor();
    if !logical.is_finite() {
        return Err(WidgetError::InvalidTiming);
    }
    let duration = duration as f64;
    let frame = if looping {
        logical % duration
    } else {
        logical.min(duration - 1.0)
    } as u64;
    // The root origin is the bottom-left corner relative to the center of the layout.
    let base = Affine::placement(layout.map(|side| -side / 2.0), [1.0; 2], 0.0, [false; 2]);
    let mut draw = Vec::new();
    let mut pending = vec![(root, base, [0.0; 2], 1.0)];
    let mut visited = vec![false; nodes.len()];
    while let Some((index, parent, offset, alpha)) = pending.pop() {
        let node = nodes.get(index).ok_or(WidgetError::InvalidTree)?;
        if std::mem::replace(&mut visited[index], true) {
            return Err(WidgetError::InvalidTree);
        }
        let state = node.track.sample(node.state, frame);
        if !state.visible {
            continue;
        }
        // Widget clockwise degrees become negative Scene radians.
        let local = Affine::placement(
            std::array::from_fn(|i| state.position[i] + offset[i]),
            state.scale,
            -state.rotation_degrees * std::f64::consts::PI / 180.0,
            [false; 2],
        );
        let matrix = parent.compose(local);
        // Child alpha = inherited alpha * authored opacity / 255; bar width = percent * width / 100.
        let alpha = alpha * state.opacity / 255.0;
        let fraction = node.loading_percent.map_or(1.0, |percent| percent / 100.0);
        let size = [node.size[0] * fraction, node.size[1]];
        if let Some(sprite) = node.sprite_size
            && fraction > 0.0
        {
            if !sprite.iter().all(|side| side.is_finite() && *side > 0.0) {
                return Err(WidgetError::InvalidGeometry);
            }
            // Scale the sprite into the authored widget rectangle.
            let scale = std::array::from_fn(|i| size[i] / sprite[i]);
            draw.push(Draw {
                node: index,
                matrix: matrix.compose(Affine::placement([0.0; 2], scale, 0.0, [false; 2])),
                fraction,
                alpha,
                pivot: node.anchor,
            });
        }
        // Children are offset from the parent's normalized anchor.
        let offset = std::array::from_fn(|i| -size[i] * node.anchor[i]);
        pending.extend(
            node.children
                .iter()
                .rev()
                .map(|&child| (child, matrix, offset, alpha)),
        );
    }
    Ok(Pose {
        draw,
        finished: !looping && logical >= duration,
    })
}
