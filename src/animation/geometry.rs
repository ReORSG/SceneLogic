use crate::drawing::{DrawPatch, Rect};
use crate::geometry::Affine;
use crate::uv::{TextureSize, UvRect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteGeometryError {
    InvalidGeometry,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpriteGeometry {
    pub matrix: Affine,
    pub patch: DrawPatch,
}

impl SpriteGeometry {
    pub fn new(
        matrix: Affine,
        image: TextureSize,
        pivot: [f64; 2],
        fraction: f64,
        texture: u32,
    ) -> Result<Option<Self>, SpriteGeometryError> {
        if !matrix.0.into_iter().chain(pivot).all(f64::is_finite)
            || !(0.0..=1.0).contains(&fraction)
        {
            return Err(SpriteGeometryError::InvalidGeometry);
        }
        if fraction == 0.0 {
            return Ok(None);
        }
        let size = image.extent();
        // Quad center offset = (0.5 - normalized pivot) * image extent.
        let offset = std::array::from_fn(|axis| (0.5 - pivot[axis]) * size[axis]);
        let matrix = matrix.compose(Affine::placement(offset, [1.0; 2], 0.0, [false; 2]));
        if !matrix.0.into_iter().all(f64::is_finite) {
            return Err(SpriteGeometryError::InvalidGeometry);
        }
        // Loading bars scale the drawn width upstream and sample [0, fraction] horizontally.
        let uv =
            UvRect::new([0.0, 0.0, fraction, 1.0]).ok_or(SpriteGeometryError::InvalidGeometry)?;
        Ok(Some(Self {
            matrix,
            patch: DrawPatch {
                texture,
                local: Rect {
                    origin: size.map(|side| -side / 2.0),
                    size,
                },
                uv,
                flip_x: false,
                repeat: None,
            },
        }))
    }
}

pub fn sprite_bounds(
    sprites: impl IntoIterator<Item = SpriteGeometry>,
) -> Result<Option<Rect>, SpriteGeometryError> {
    let mut near = [f64::INFINITY; 2];
    let mut far = [f64::NEG_INFINITY; 2];
    let mut any = false;
    for sprite in sprites {
        let [x, y] = sprite.patch.local.origin;
        let [width, height] = sprite.patch.local.size;
        for corner in [
            [x, y],
            [x + width, y],
            [x, y + height],
            [x + width, y + height],
        ] {
            let point = sprite.matrix.project(corner);
            if !point.into_iter().all(f64::is_finite) {
                return Err(SpriteGeometryError::InvalidGeometry);
            }
            any = true;
            for axis in 0..2 {
                // Bounds are the componentwise minimum and maximum of transformed corners.
                near[axis] = near[axis].min(point[axis]);
                far[axis] = far[axis].max(point[axis]);
            }
        }
    }
    if !any {
        return Ok(None);
    }
    let size = std::array::from_fn(|axis| far[axis] - near[axis]);
    if !size.into_iter().all(f64::is_finite) {
        return Err(SpriteGeometryError::InvalidGeometry);
    }
    Ok(Some(Rect { origin: near, size }))
}
