use crate::uv::{PixelRect, TextureSize, UvRect};

pub const MAX_BASE_SIDE: u32 = 8192;
pub const SCALE_RANGE: std::ops::RangeInclusive<f64> = 0.02..=32.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliceMode {
    #[default]
    Nine,
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Repeat,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputLimits {
    pub max_side: u32,
    pub max_pixels: u64,
}

impl OutputLimits {
    /// Geometry-only validation. Raster allocation limits are supplied by the host.
    pub const UNBOUNDED: Self = Self {
        max_side: u32::MAX,
        max_pixels: u64::MAX,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub size: [u32; 2],
    pub scale: [f64; 2],
    pub edges: [[u32; 2]; 2],
    pub mode: SliceMode,
    pub fill: Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowError {
    InvalidEdges,
    InvalidScale,
    InvalidBase,
    InvalidOutput,
    OutputLimit,
    InvalidCrop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowGeometry {
    pub size: [u32; 2],
    pub patches: Vec<Patch>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub origin: [u32; 2],
    pub size: [u32; 2],
    pub uv: UvRect,
    pub repetitions: [f64; 2],
}

impl Window {
    pub fn separate_geometry(
        mut self,
        sources: [(TextureSize, UvRect); 3],
        limits: OutputLimits,
    ) -> Result<WindowGeometry, WindowError> {
        let axis = match self.mode {
            SliceMode::Horizontal => 0,
            SliceMode::Vertical => 1,
            SliceMode::Nine => return Err(WindowError::InvalidEdges),
        };
        let crops = sources.map(|(texture, uv)| uv.pixels(texture));
        let [Some(near_crop), Some(center_crop), Some(far_crop)] = crops else {
            return Err(WindowError::InvalidCrop);
        };
        self.edges = [[0; 2]; 2];
        self.edges[axis] = [near_crop.size()[axis], far_crop.size()[axis]];
        let size = self.output_size(limits)?;
        let [near, far] = self.edges[axis];
        let bounds = boundaries(size[axis], near, far);
        let mut patches = Vec::with_capacity(3);
        for (index, ((texture, _), crop)) in sources
            .into_iter()
            .zip([near_crop, center_crop, far_crop])
            .enumerate()
        {
            let mut origin = [0; 2];
            let mut extent = size;
            origin[axis] = bounds[index];
            // Patch extent = next boundary minus current boundary, with native end widths.
            extent[axis] = bounds[index + 1] - bounds[index];
            let mut repetitions = [1.0; 2];
            if index == 1 && self.fill == Fill::Repeat {
                // Tile count = remaining extent / native center extent.
                repetitions[axis] = f64::from(extent[axis]) / f64::from(crop.size()[axis]);
            }
            patches.push(Patch {
                origin,
                size: extent,
                uv: crop.normalized(texture).ok_or(WindowError::InvalidCrop)?,
                repetitions,
            });
        }
        Ok(WindowGeometry { size, patches })
    }

    pub fn output_size(self, limits: OutputLimits) -> Result<[u32; 2], WindowError> {
        let split = match self.mode {
            SliceMode::Nine => [true, true],
            SliceMode::Horizontal => [true, false],
            SliceMode::Vertical => [false, true],
        };
        let mut output = [0; 2];
        for (axis, split) in split.into_iter().enumerate() {
            let [near, far] = self.edges[axis];
            if (split && (near == 0 || far == 0)) || (!split && (near != 0 || far != 0)) {
                return Err(WindowError::InvalidEdges);
            }
            if !SCALE_RANGE.contains(&self.scale[axis]) {
                return Err(WindowError::InvalidScale);
            }
            // A slice has one or more center pixels after subtracting both fixed edges.
            let minimum = near
                .checked_add(far)
                .and_then(|total| total.checked_add(1))
                .ok_or(WindowError::InvalidEdges)?;
            if !(minimum..=MAX_BASE_SIDE).contains(&self.size[axis]) {
                return Err(WindowError::InvalidBase);
            }
            // Output extent = nearest-even(base extent * axis scale).
            let extent = (f64::from(self.size[axis]) * self.scale[axis]).round_ties_even() as u32;
            if extent < minimum {
                return Err(WindowError::InvalidOutput);
            }
            if extent > limits.max_side {
                return Err(WindowError::OutputLimit);
            }
            output[axis] = extent;
        }
        if u64::from(output[0]) * u64::from(output[1]) > limits.max_pixels {
            return Err(WindowError::OutputLimit);
        }
        Ok(output)
    }

    pub fn geometry(
        self,
        texture: TextureSize,
        uv: UvRect,
        limits: OutputLimits,
    ) -> Result<WindowGeometry, WindowError> {
        let size = self.output_size(limits)?;
        let crop = uv.pixels(texture).ok_or(WindowError::InvalidCrop)?;
        let [width, height] = crop.size();
        let [[left, right], [top, bottom]] = self.edges;
        if width <= left + right || height <= top + bottom {
            return Err(WindowError::InvalidCrop);
        }
        let source_x = boundaries(width, left, right);
        let source_y = boundaries(height, top, bottom);
        let output_x = boundaries(size[0], left, right);
        let output_y = boundaries(size[1], top, bottom);
        let [x0, y0] = crop.origin();
        let mut patches = Vec::with_capacity(9);
        for row in 0..3 {
            for column in 0..3 {
                let source_size = [
                    source_x[column + 1] - source_x[column],
                    source_y[row + 1] - source_y[row],
                ];
                if source_size.contains(&0) {
                    continue;
                }
                let patch_size = [
                    output_x[column + 1] - output_x[column],
                    output_y[row + 1] - output_y[row],
                ];
                let source = PixelRect::new(
                    [x0 + source_x[column], y0 + source_y[row]],
                    source_size,
                    texture,
                )
                .and_then(|rect| rect.normalized(texture))
                .ok_or(WindowError::InvalidCrop)?;
                let mut repetitions = [1.0; 2];
                if self.fill == Fill::Repeat {
                    // Tile count = output extent / source extent on the sliced center axis.
                    if left > 0 && column == 1 {
                        repetitions[0] = f64::from(patch_size[0]) / f64::from(source_size[0]);
                    }
                    if top > 0 && row == 1 {
                        repetitions[1] = f64::from(patch_size[1]) / f64::from(source_size[1]);
                    }
                }
                patches.push(Patch {
                    origin: [output_x[column], output_y[row]],
                    size: patch_size,
                    uv: source,
                    repetitions,
                });
            }
        }
        Ok(WindowGeometry { size, patches })
    }
}

fn boundaries(extent: u32, near: u32, far: u32) -> [u32; 4] {
    [0, near, extent - far, extent]
}
