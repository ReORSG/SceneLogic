use crate::geometry::Affine;
use crate::uv::{PixelRect, TextureSize, UvRect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    None,
    Clockwise,
    Counterclockwise,
}

impl Rotation {
    /// Number of counterclockwise quarter turns to undo the packing rotation.
    pub fn upright_quarter_turns(self) -> i8 {
        match self {
            Self::None => 0,
            Self::Clockwise => 1,
            Self::Counterclockwise => -1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trim {
    TopLeft([u32; 2]),
    CenterOffset([f64; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasError {
    InvalidPackedRect,
    InvalidTrim,
    InvalidCrop,
    TextureMissing,
    TextureAmbiguous,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub packed: PixelRect,
    pub rotation: Rotation,
    pub original: TextureSize,
    pub trim: Trim,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteCopy {
    pub packed: PixelRect,
    pub origin: [u32; 2],
    pub rotation: Rotation,
}

impl SpriteCopy {
    /// Maps the local packed rectangle's pixel edges into the upright output.
    pub fn upright_transform(self) -> Affine {
        let [x, y] = self.origin.map(f64::from);
        let [width, height] = self.packed.size().map(f64::from);
        // Clockwise packing: (u, v) -> (x+v, y+width-u).
        // Counterclockwise packing: (u, v) -> (x+height-v, y+u).
        match self.rotation {
            Rotation::None => Affine([1.0, 0.0, 0.0, 1.0, x, y]),
            Rotation::Clockwise => Affine([0.0, -1.0, 1.0, 0.0, x, y + width]),
            Rotation::Counterclockwise => Affine([0.0, 1.0, -1.0, 0.0, x + height, y]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpritePlan {
    pub output: [u32; 2],
    pub copy: Option<SpriteCopy>,
}

impl Frame {
    pub fn restore(self, atlas: TextureSize, crop: UvRect) -> Result<SpritePlan, AtlasError> {
        self.packed
            .normalized(atlas)
            .ok_or(AtlasError::InvalidPackedRect)?;
        let [packed_width, packed_height] = self.packed.size();
        let trimmed = match self.rotation {
            Rotation::None => [packed_width, packed_height],
            _ => [packed_height, packed_width],
        };
        let origin = trim_origin(self.original, self.trim, trimmed)?;
        PixelRect::new(origin, trimmed, self.original).ok_or(AtlasError::InvalidTrim)?;
        let crop = crop.pixels(self.original).ok_or(AtlasError::InvalidCrop)?;
        let mut plan = SpritePlan {
            output: crop.size(),
            copy: None,
        };
        let near: [u32; 2] = std::array::from_fn(|axis| origin[axis].max(crop.origin()[axis]));
        let far: [u32; 2] = std::array::from_fn(|axis| {
            (origin[axis] + trimmed[axis]).min(crop.origin()[axis] + crop.size()[axis])
        });
        if (0..2).any(|axis| near[axis] >= far[axis]) {
            return Ok(plan);
        }
        let [left, top] = std::array::from_fn(|axis| near[axis] - origin[axis]);
        let [right, bottom] = std::array::from_fn(|axis| far[axis] - origin[axis]);
        let width = right - left;
        let height = bottom - top;
        // Map the upright half-open rectangle into the packed texture's orientation.
        let (packed_offset, size) = match self.rotation {
            Rotation::None => ([left, top], [width, height]),
            Rotation::Clockwise => ([trimmed[1] - bottom, left], [height, width]),
            Rotation::Counterclockwise => ([top, trimmed[0] - right], [height, width]),
        };
        let packed_origin =
            std::array::from_fn(|axis| self.packed.origin()[axis] + packed_offset[axis]);
        let packed =
            PixelRect::new(packed_origin, size, atlas).ok_or(AtlasError::InvalidPackedRect)?;
        plan.copy = Some(SpriteCopy {
            packed,
            origin: std::array::from_fn(|axis| near[axis] - crop.origin()[axis]),
            rotation: self.rotation,
        });
        Ok(plan)
    }
}

fn trim_origin(
    original: TextureSize,
    trim: Trim,
    trimmed: [u32; 2],
) -> Result<[u32; 2], AtlasError> {
    match trim {
        Trim::TopLeft(origin) => Ok(origin),
        Trim::CenterOffset([x, y]) => {
            let [width, height] = original.extent();
            // Trim is centered in the original image. Positive Scene Y moves up in the bitmap.
            let origin = [
                (width - f64::from(trimmed[0])) / 2.0 + x,
                (height - f64::from(trimmed[1])) / 2.0 - y,
            ];
            if origin
                .iter()
                .any(|&value| !(0.0..=f64::from(u32::MAX)).contains(&value) || value.fract() != 0.0)
            {
                return Err(AtlasError::InvalidTrim);
            }
            Ok(origin.map(|axis| axis as u32))
        }
    }
}

/// Select among available, already canonicalized external texture paths.
pub fn select_texture<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
) -> Result<&'a str, AtlasError> {
    select_candidate(candidates)
}

fn select_candidate<T: Eq>(candidates: impl IntoIterator<Item = T>) -> Result<T, AtlasError> {
    let mut candidates = candidates.into_iter();
    let first = candidates.next().ok_or(AtlasError::TextureMissing)?;
    if candidates.any(|candidate| candidate != first) {
        return Err(AtlasError::TextureAmbiguous);
    }
    Ok(first)
}

mod frames;
mod texture;
pub use frames::{
    AnimationFrameGeometry, FrameError, FrameGeometry, animation_plist_frame_geometry,
    atlas_coordinate_values, atlas_page_names, frame_geometry, plist_frame_geometry, plist_frames,
};
pub use texture::{
    AtlasTexture, ExternalTextures, ParticleSourceError, ParticleTexture, ParticleTextureError,
    TextureError, particle_external_texture_path, particle_texture, particle_texture_source,
    plist_texture,
};
