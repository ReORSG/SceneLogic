use crate::geometry::{SCENE_HEIGHT, SCENE_WIDTH};

const UV_DECIMAL_PLACES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureSize {
    width: u32,
    height: u32,
}

impl TextureSize {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        (width != 0 && height != 0).then_some(Self { width, height })
    }

    pub fn extent(self) -> [f64; 2] {
        [f64::from(self.width), f64::from(self.height)]
    }

    pub(crate) fn pixels(self) -> [u32; 2] {
        [self.width, self.height]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    start: [u32; 2],
    end: [u32; 2],
}

impl PixelRect {
    pub fn new(start: [u32; 2], size: [u32; 2], texture: TextureSize) -> Option<Self> {
        let end = [
            start[0].checked_add(size[0])?,
            start[1].checked_add(size[1])?,
        ];
        if size.contains(&0) || end[0] > texture.width || end[1] > texture.height {
            return None;
        }
        Some(Self { start, end })
    }

    pub fn origin(self) -> [u32; 2] {
        self.start
    }

    pub fn size(self) -> [u32; 2] {
        [self.end[0] - self.start[0], self.end[1] - self.start[1]]
    }

    pub fn normalized(self, texture: TextureSize) -> Option<UvRect> {
        Self::new(self.start, self.size(), texture)?;
        let [width, height] = texture.extent();
        // Normalized edge = integer pixel edge / texture extent.
        UvRect::new([
            f64::from(self.start[0]) / width,
            f64::from(self.start[1]) / height,
            f64::from(self.end[0]) / width,
            f64::from(self.end[1]) / height,
        ])
    }

    pub fn authored_uv(self, texture: TextureSize) -> Option<UvRect> {
        let mut edges = self.normalized(texture)?.edges();
        for edge in &mut edges {
            // Round the binary float directly to ten decimal places, avoiding a second
            // rounding operation on a scaled float near decimal halfway points.
            *edge = format!("{edge:.UV_DECIMAL_PLACES$}").parse().ok()?;
        }
        UvRect::new(edges)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UvRect([f64; 4]);

impl UvRect {
    pub const FULL: Self = Self([0.0, 0.0, 1.0, 1.0]);

    pub fn new(edges: [f64; 4]) -> Option<Self> {
        let [u0, v0, u1, v1] = edges;
        (edges.iter().all(|edge| (0.0..=1.0).contains(edge)) && u0 < u1 && v0 < v1)
            .then_some(Self(edges))
    }

    pub fn edges(self) -> [f64; 4] {
        self.0
    }

    pub fn pixels(self, texture: TextureSize) -> Option<PixelRect> {
        let [u0, v0, u1, v1] = self.0;
        let [width, height] = texture.extent();
        // Each half-open edge is restored independently, with ties rounded to even.
        let x0 = (u0 * width).round_ties_even() as u32;
        let y0 = (v0 * height).round_ties_even() as u32;
        let x1 = (u1 * width).round_ties_even() as u32;
        let y1 = (v1 * height).round_ties_even() as u32;
        PixelRect::new([x0, y0], [x1 - x0, y1 - y0], texture)
    }

    pub fn continuous_extent(self, texture: TextureSize) -> [f64; 2] {
        let [u0, v0, u1, v1] = self.0;
        let [width, height] = texture.extent();
        // The current Client's normal image geometry uses the continuous UV span.
        [(u1 - u0) * width, (v1 - v0) * height]
    }

    pub fn background_cover(texture: TextureSize) -> Self {
        let [width, height] = texture.extent();
        // Scale to cover, then take the centered Scene extent / scaled texture extent.
        let scale = (SCENE_WIDTH / width).max(SCENE_HEIGHT / height);
        let u0 = (1.0 - (SCENE_WIDTH / (width * scale)).min(1.0)) / 2.0;
        let v0 = (1.0 - (SCENE_HEIGHT / (height * scale)).min(1.0)) / 2.0;
        Self([u0, v0, 1.0 - u0, 1.0 - v0])
    }
}
