use crate::geometry::Affine;
use crate::uv::{PixelRect, TextureSize, UvRect};

pub const MAX_SIDE: u32 = 8192;
pub const MAX_PIXELS: u64 = 16_777_216;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub texture: TextureSize,
    pub uv: UvRect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Edges {
    #[default]
    Left,
    Right,
    Both {
        left: u32,
        right: u32,
    },
    Separate {
        right: Part,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureRole {
    Edge,
    Repeat,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub texture: TextureRole,
    pub x: u32,
    pub width: u32,
    pub uv: UvRect,
    pub flip_x: bool,
    pub repeat_x: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonGeometry {
    pub size: [u32; 2],
    pub patches: [Patch; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonError {
    Crop,
    HeightMismatch,
    SizeLimit,
    Edges,
    EmptyMiddle,
}

impl ButtonGeometry {
    pub fn compose(
        width: u32,
        edge: Part,
        repeat: Part,
        edges: Edges,
    ) -> Result<Self, ButtonError> {
        let edge_rect = crop(edge)?;
        let repeat_rect = crop(repeat)?;
        let [edge_width, height] = edge_rect.size();
        if !(1..=MAX_SIDE).contains(&width)
            || height > MAX_SIDE
            || u64::from(width) * u64::from(height) > MAX_PIXELS
        {
            return Err(ButtonError::SizeLimit);
        }
        let (right, right_rect, right_role) = match edges {
            Edges::Separate { right } => (right, crop(right)?, TextureRole::Right),
            _ => (edge, edge_rect, TextureRole::Edge),
        };
        if repeat_rect.size()[1] != height || right_rect.size()[1] != height {
            return Err(ButtonError::HeightMismatch);
        }
        let (left_width, right_width) = match edges {
            Edges::Both { left, right } => {
                if left == 0
                    || right == 0
                    || left.checked_add(right).is_none_or(|sum| sum > edge_width)
                {
                    return Err(ButtonError::Edges);
                }
                (left, right)
            }
            _ => (edge_width, right_rect.size()[0]),
        };
        // Middle = authored width - fixed left and right widths.
        let middle = width
            .checked_sub(left_width)
            .and_then(|remaining| remaining.checked_sub(right_width))
            .filter(|remaining| *remaining != 0)
            .ok_or(ButtonError::EmptyMiddle)?;
        let [left_x, left_y] = edge_rect.origin();
        let [right_x, right_y] = right_rect.origin();
        let left_uv = slice(edge.texture, [left_x, left_y], [left_width, height])?;
        // The right segment ends at the far edge of its source rectangle.
        let right_uv = slice(
            right.texture,
            [right_x + right_rect.size()[0] - right_width, right_y],
            [right_width, height],
        )?;
        let repeat_uv = repeat_rect
            .normalized(repeat.texture)
            .ok_or(ButtonError::Crop)?;
        Ok(Self {
            size: [width, height],
            patches: [
                Patch {
                    texture: TextureRole::Edge,
                    x: 0,
                    width: left_width,
                    uv: left_uv,
                    flip_x: edges == Edges::Right,
                    repeat_x: 1.0,
                },
                Patch {
                    texture: TextureRole::Repeat,
                    x: left_width,
                    width: middle,
                    uv: repeat_uv,
                    flip_x: false,
                    repeat_x: f64::from(middle) / f64::from(repeat_rect.size()[0]),
                },
                Patch {
                    texture: right_role,
                    x: width - right_width,
                    width: right_width,
                    uv: right_uv,
                    flip_x: edges == Edges::Left,
                    repeat_x: 1.0,
                },
            ],
        })
    }
}

fn crop(part: Part) -> Result<PixelRect, ButtonError> {
    part.uv.pixels(part.texture).ok_or(ButtonError::Crop)
}

fn slice(texture: TextureSize, origin: [u32; 2], size: [u32; 2]) -> Result<UvRect, ButtonError> {
    PixelRect::new(origin, size, texture)
        .and_then(|rect| rect.normalized(texture))
        .ok_or(ButtonError::Crop)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonVisual {
    Idle,
    PressedImage,
    ScaledIdle(f64),
}

impl ButtonVisual {
    /// Select the appearance for a button whose authored press scale was validated.
    pub fn select(pressed: bool, scale: Option<f64>) -> Self {
        match (pressed, scale) {
            (false, _) => Self::Idle,
            (true, None) => Self::PressedImage,
            (true, Some(scale)) => Self::ScaledIdle(scale),
        }
    }

    pub fn draw_transform(self, idle: Affine) -> Option<Affine> {
        match self {
            Self::ScaledIdle(scale) => pressed_transform(idle, scale),
            Self::Idle | Self::PressedImage => Some(idle),
        }
    }
}

/// Apply to the draw transform only. Input continues to use the idle transform.
pub fn pressed_transform(idle: Affine, scale: f64) -> Option<Affine> {
    if !(0.02..=1.0).contains(&scale) {
        return None;
    }
    let [a, b, c, d, x, y] = idle.0;
    // A local uniform scale multiplies the linear terms and preserves translation.
    Some(Affine([a * scale, b * scale, c * scale, d * scale, x, y]))
}
