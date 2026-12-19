use crate::geometry::{Affine, Viewport};
use crate::uv::UvRect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub origin: [f64; 2],
    pub size: [f64; 2],
}

impl Rect {
    pub fn corners(self) -> [[f64; 2]; 4] {
        let [x, y] = self.origin;
        let [width, height] = self.size;
        [
            [x, y],
            [x + width, y],
            [x, y + height],
            [x + width, y + height],
        ]
    }

    pub fn contains(self, point: [f64; 2]) -> bool {
        self.origin
            .iter()
            .zip(self.size)
            .zip(point)
            .all(|((&near, size), value)| size > 0.0 && (near..=near + size).contains(&value))
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        // Intersection edges are max of the near edges and min of the far edges.
        let origin = std::array::from_fn(|axis| self.origin[axis].max(other.origin[axis]));
        let size = std::array::from_fn(|axis| {
            let far =
                (self.origin[axis] + self.size[axis]).min(other.origin[axis] + other.size[axis]);
            far - origin[axis]
        });
        size.iter()
            .all(|&extent| extent > 0.0)
            .then_some(Self { origin, size })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidBounds;

/// Bounds of unclipped world-space content, from resolved draw geometry.
#[derive(Clone, Copy, Debug, Default)]
pub struct ContentBounds(Option<([f64; 2], [f64; 2])>);

impl ContentBounds {
    pub fn include(&mut self, point: [f64; 2]) -> Result<(), InvalidBounds> {
        if !point.into_iter().all(f64::is_finite) {
            return Err(InvalidBounds);
        }
        let (near, far) = self.0.get_or_insert((point, point));
        // The combined rectangle spans the minimum and maximum corner on each axis.
        for (axis, coordinate) in point.into_iter().enumerate() {
            near[axis] = near[axis].min(coordinate);
            far[axis] = far[axis].max(coordinate);
        }
        Ok(())
    }

    pub fn include_transformed(&mut self, rect: Rect, matrix: Affine) -> Result<(), InvalidBounds> {
        let mut next = *self;
        for corner in rect.corners() {
            next.include(matrix.project(corner))?;
        }
        *self = next;
        Ok(())
    }

    pub fn rect(self) -> Result<Option<Rect>, InvalidBounds> {
        let Some((origin, far)) = self.0 else {
            return Ok(None);
        };
        // Extent = far edge - near edge, including zero-sized content.
        let size = std::array::from_fn(|axis| far[axis] - origin[axis]);
        if !size.into_iter().all(f64::is_finite) {
            return Err(InvalidBounds);
        }
        Ok(Some(Rect { origin, size }))
    }
}

impl Viewport {
    pub(crate) fn surface_transform(self) -> Affine {
        let [x, y] = self.center;
        let scale = self.scale;
        Affine([scale, 0.0, 0.0, -scale, x, y])
    }

    pub fn scene_to_surface(self, [x, y]: [f64; 2]) -> [f64; 2] {
        // Convert the upward Scene Y axis into downward surface Y once.
        [
            self.center[0] + x * self.scale,
            self.center[1] - y * self.scale,
        ]
    }

    pub fn surface_to_scene(self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return None;
        }
        // Invert the same viewport projection used for drawing.
        Some([
            (x - self.center[0]) / self.scale,
            (self.center[1] - y) / self.scale,
        ])
    }

    pub fn surface_clip(self, scene_clip: Option<Rect>) -> Option<Rect> {
        if !self.scale.is_finite()
            || self.scale <= 0.0
            || !self
                .origin
                .into_iter()
                .chain(self.center)
                .all(f64::is_finite)
            || !self
                .size
                .into_iter()
                .all(|axis| axis.is_finite() && axis > 0.0)
        {
            return None;
        }
        let viewport = Rect {
            origin: self.origin,
            size: self.size,
        };
        if let Some(clip) = scene_clip {
            // A Scene rectangle's top in surface coordinates is its maximum Scene Y.
            let [x, y] = clip.origin;
            let origin = self.scene_to_surface([x, y + clip.size[1]]);
            viewport.intersection(Rect {
                origin,
                size: clip.size.map(|axis| axis * self.scale),
            })
        } else {
            Some(viewport)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub css: [f64; 2],
    pub framebuffer: [u32; 2],
}

impl Surface {
    /// Resolves the backing size from the CSS extent and device pixel ratio.
    /// A zero-sized backing axis is valid while the canvas is waiting for layout.
    pub fn from_css(css: [f64; 2], pixel_ratio: f64) -> Option<Self> {
        if !pixel_ratio.is_finite() || pixel_ratio <= 0.0 {
            return None;
        }
        let mut framebuffer = [0; 2];
        for (extent, pixels) in css.into_iter().zip(&mut framebuffer) {
            // Backing pixels = floor(CSS extent × device pixel ratio + 0.5).
            let rounded = (extent * pixel_ratio + 0.5).floor();
            if !extent.is_finite() || extent < 0.0 || rounded > f64::from(u32::MAX) {
                return None;
            }
            *pixels = rounded as u32;
        }
        Some(Self { css, framebuffer })
    }

    pub fn scissor(self, clip: Rect) -> Option<[f64; 4]> {
        if !self.css.iter().all(|&axis| axis.is_finite() && axis > 0.0)
            || self.framebuffer.contains(&0)
        {
            return None;
        }
        // Round each clip edge independently in framebuffer pixels. Scissor Y starts at the bottom.
        let [sx, sy] =
            std::array::from_fn(|axis| f64::from(self.framebuffer[axis]) / self.css[axis]);
        let [x, y] = clip.origin;
        let [width, height] = clip.size;
        let round = |v: f64| (v + 0.5).floor();
        let left = round(x * sx);
        let right = round((x + width) * sx);
        let bottom = round((self.css[1] - y - height) * sy);
        let top = round((self.css[1] - y) * sy);
        Some([left, bottom, right - left, top - bottom])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawPatch {
    pub texture: u32,
    pub local: Rect,
    pub uv: UvRect,
    pub flip_x: bool,
    pub repeat: Option<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub texture: u32,
    pub vertices: [[f64; 4]; 6],
    pub uv: UvRect,
    pub tiled: bool,
    pub tint: [f64; 4],
    pub blend: [u16; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawPlan {
    pub scissor: [f64; 4],
    pub quads: Vec<Quad>,
}

pub struct Placement {
    pub draw: Affine,
    pub input: Affine,
    pub local_bounds: Rect,
    pub scroll_clip: Option<Rect>,
    pub visible: bool,
    pub enabled: bool,
}

impl Placement {
    /// Returns the draw transform and clip in CSS surface coordinates.
    pub fn draw_on_surface(&self, view: Viewport) -> Option<(Affine, Rect)> {
        let clip = self.draw_clip(view)?;
        // Surface transform = viewport projection × local-to-Scene draw transform.
        Some((view.surface_transform().compose(self.draw), clip))
    }

    fn draw_clip(&self, view: Viewport) -> Option<Rect> {
        if !self.visible || self.draw.unproject([0.0; 2]).is_none() {
            return None;
        }
        view.surface_clip(self.scroll_clip)
    }

    pub fn hit(&self, view: Viewport, surface_point: [f64; 2]) -> bool {
        self.visible
            && self.enabled
            && view
                .surface_clip(self.scroll_clip)
                .is_some_and(|clip| clip.contains(surface_point))
            && view
                .surface_to_scene(surface_point)
                .and_then(|point| self.input.unproject(point))
                .is_some_and(|local| self.local_bounds.contains(local))
    }

    pub fn draw_plan(
        &self,
        view: Viewport,
        surface: Surface,
        patches: &[DrawPatch],
    ) -> Option<DrawPlan> {
        let (draw, clip) = self.draw_on_surface(view)?;
        let scissor = surface.scissor(clip)?;
        let quads = patches
            .iter()
            .map(|patch| patch.project(draw, surface))
            .collect();
        Some(DrawPlan { scissor, quads })
    }
}

/// Returns the frontmost visual if every pointer sample hits that same entry.
/// Entries are supplied in draw order. Callers may include non-interactive
/// visuals when those visuals should block input to underlying controls.
pub fn frontmost_hit_path<'a, T: PartialEq>(
    entries: impl DoubleEndedIterator<Item = (T, &'a Placement)> + Clone,
    view: Viewport,
    points: &[[f64; 2]],
) -> Option<T> {
    let (first, rest) = points.split_first()?;
    let pick = |point| {
        entries
            .clone()
            .rfind(|(_, placement)| placement.hit(view, point))
            .map(|(target, _)| target)
    };
    let target = pick(*first)?;
    rest.iter()
        .all(|point| pick(*point).as_ref() == Some(&target))
        .then_some(target)
}

impl DrawPatch {
    pub(crate) fn project(self, draw: Affine, surface: Surface) -> Quad {
        let [x, y] = self.local.origin;
        let [width, height] = self.local.size;
        let [mut u0, v0, mut u1, v1] = if let Some([u, v]) = self.repeat {
            [0.0, 0.0, u, v]
        } else {
            self.uv.edges()
        };
        if self.flip_x {
            std::mem::swap(&mut u0, &mut u1);
        }
        let corners = [
            [x, y + height, u0, v0],
            [x + width, y + height, u1, v0],
            [x, y, u0, v1],
            [x + width, y, u1, v1],
        ];
        let projected = corners.map(|[x, y, u, v]| {
            let [x, y] = draw.project([x, y]);
            // CSS coordinates become clip coordinates in [-1, 1].
            [
                2.0 * x / surface.css[0] - 1.0,
                1.0 - 2.0 * y / surface.css[1],
                u,
                v,
            ]
        });
        Quad {
            texture: self.texture,
            vertices: [0, 2, 1, 1, 2, 3].map(|index| projected[index]),
            uv: self.uv,
            tiled: self.repeat.is_some(),
            tint: [1.0; 4],
            blend: crate::animation::DEFAULT_BLEND,
        }
    }
}
