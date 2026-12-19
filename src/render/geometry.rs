pub const SCENE_WIDTH: f64 = 1280.0;
pub const SCENE_HEIGHT: f64 = 720.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f64; 6]);

impl Affine {
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn placement(origin: [f64; 2], scale: [f64; 2], angle: f64, flip: [bool; 2]) -> Self {
        let [x, y] = std::array::from_fn(|axis| scale[axis] * if flip[axis] { -1.0 } else { 1.0 });
        let (sin, cos) = angle.sin_cos();
        // Column-vector form of T * R * S * F.
        Self([cos * x, sin * x, -sin * y, cos * y, origin[0], origin[1]])
    }

    pub fn project(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b, c, d, tx, ty] = self.0;
        // X = ax + cy + tx, Y = bx + dy + ty.
        [a * x + c * y + tx, b * x + d * y + ty]
    }

    pub fn compose(self, local: Self) -> Self {
        let [a, b, c, d, tx, ty] = self.0;
        let [e, f, g, h, x, y] = local.0;
        // For column vectors, parent * local applies local first.
        Self([
            a * e + c * f,
            b * e + d * f,
            a * g + c * h,
            b * g + d * h,
            a * x + c * y + tx,
            b * x + d * y + ty,
        ])
    }

    pub fn unproject(self, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
        let [a, b, c, d, tx, ty] = self.0;
        let determinant = a * d - b * c;
        if determinant == 0.0 {
            return None;
        }
        let x = x - tx;
        let y = y - ty;
        // Apply adjugate(M) / determinant(M) after removing translation.
        Some([
            (d * x - c * y) / determinant,
            (-b * x + a * y) / determinant,
        ])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub scale: f64,
    pub center: [f64; 2],
    pub origin: [f64; 2],
    pub size: [f64; 2],
}

impl Viewport {
    pub fn show_all(size: [f64; 2], insets: [f64; 4]) -> Option<Self> {
        let [left, top, right, bottom] = insets;
        let width = size[0] - left - right;
        let height = size[1] - top - bottom;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        // Scale = min(safe width / scene width, safe height / scene height).
        let scale = (width / SCENE_WIDTH).min(height / SCENE_HEIGHT);
        let size = [SCENE_WIDTH * scale, SCENE_HEIGHT * scale];
        // Origin = safe origin + (safe size - scaled scene size) / 2.
        Some(Self {
            scale,
            center: [left + width / 2.0, top + height / 2.0],
            origin: [
                left + (width - size[0]) / 2.0,
                top + (height - size[1]) / 2.0,
            ],
            size,
        })
    }
}
