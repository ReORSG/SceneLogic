use crate::asset::{AssetPath, PathUse};
use crate::drawing::Rect;
use crate::geometry::Affine;

const MAX_LABEL_CHARS: usize = 2048;
const MAX_LINES: usize = 32;
const MAX_OFFSET: f64 = 1_000_000.0;
const MAX_FONT_SIZE: u16 = 512;
pub const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_OWNER_LABELS: usize = 32;
pub const MAX_SCENE_LABELS: usize = 4096;
const MAX_RASTER_SIDE: f64 = 8192.0;
const MAX_RASTER_PIXELS: f64 = 16_777_216.0;
pub const MAX_SCENE_RASTER_PIXELS: u64 = 67_108_864;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextError {
    Text,
    Offset,
    FontSize,
    FontPath,
    Color,
    Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontRef<'a>(&'a str);

impl<'a> FontRef<'a> {
    pub fn new(path: &'a str) -> Result<Self, TextError> {
        let asset = AssetPath::new(path, PathUse::Authoring).map_err(|_| TextError::FontPath)?;
        if path.len() > 4096 || !asset.is_one_of(&["ttf", "otf", "ttc"]) {
            return Err(TextError::FontPath);
        }
        Ok(Self(path))
    }

    pub fn path(self) -> &'a str {
        self.0
    }

    pub fn relative(self) -> &'a str {
        &self.0["./assets/".len()..]
    }

    pub fn face(self) -> u32 {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label<'a> {
    text: &'a str,
    offset: [f64; 2],
    font: FontRef<'a>,
    font_size: u16,
    rgba: [u8; 4],
}

/// Identifies the appearance to rasterize within one asset revision.
/// A caller retaining rasters across revisions also keys on the font content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RasterKey<'a> {
    pub text: &'a str,
    pub font: FontRef<'a>,
    pub font_size: u16,
    pub rgba: [u8; 4],
}

impl<'a> Label<'a> {
    pub fn new(
        text: &'a str,
        offset: [f64; 2],
        font: FontRef<'a>,
        font_size: u16,
        color: &str,
    ) -> Result<Self, TextError> {
        if text.trim().is_empty()
            || text.chars().count() > MAX_LABEL_CHARS
            || text.split('\n').count() > MAX_LINES
            || text
                .chars()
                .any(|c| (c < ' ' && c != '\n') || c == '\u{7f}')
        {
            return Err(TextError::Text);
        }
        if !offset
            .iter()
            .all(|axis| (-MAX_OFFSET..=MAX_OFFSET).contains(axis))
        {
            return Err(TextError::Offset);
        }
        if !(1..=MAX_FONT_SIZE).contains(&font_size) {
            return Err(TextError::FontSize);
        }
        let hex = color
            .strip_prefix('#')
            .filter(|hex| hex.len() == 8 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(TextError::Color)?;
        let mut rgba = [0; 4];
        for (index, channel) in rgba.iter_mut().enumerate() {
            *channel = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                .map_err(|_| TextError::Color)?;
        }
        Ok(Self {
            text,
            offset,
            font,
            font_size,
            rgba,
        })
    }

    pub fn text(self) -> &'a str {
        self.text
    }
    pub fn font(self) -> FontRef<'a> {
        self.font
    }
    pub fn font_size(self) -> u16 {
        self.font_size
    }
    pub fn rgba(self) -> [u8; 4] {
        self.rgba
    }

    pub fn raster_key(self) -> RasterKey<'a> {
        RasterKey {
            text: self.text,
            font: self.font,
            font_size: self.font_size,
            rgba: self.rgba,
        }
    }

    pub fn line_spacing(self) -> u16 {
        // The editor uses max(1, floor(font size / 5)).
        (self.font_size / 5).max(1)
    }

    pub fn placement(self, owner: Affine, flip: [bool; 2], raster: Raster) -> TextPlacement {
        TextPlacement::new(owner, flip, self.offset, raster.size)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raster {
    pub size: [u32; 2],
    pub draw_origin: [f64; 2],
}

impl Raster {
    /// Use an explicit font engine's measured bounding box for the centered multiline block.
    pub fn from_measured_bounds([left, top, right, bottom]: [f64; 4]) -> Result<Self, TextError> {
        if ![left, top, right, bottom].iter().all(|v| v.is_finite()) || right < left || bottom < top
        {
            return Err(TextError::Bounds);
        }
        let left = left.floor();
        let top = top.floor();
        // Expand to inclusive pixel edges; raster size is far edge minus near edge.
        let width = (right.ceil() - left).max(1.0);
        let height = (bottom.ceil() - top).max(1.0);
        if width > MAX_RASTER_SIDE || height > MAX_RASTER_SIDE || width * height > MAX_RASTER_PIXELS
        {
            return Err(TextError::Bounds);
        }
        Ok(Self {
            size: [width as u32, height as u32],
            draw_origin: [-left, -top],
        })
    }
}

/// Tracks the combined pixel area of a Scene's distinct measured rasters.
#[derive(Default)]
pub struct RasterBudget {
    pixels: u64,
}

impl RasterBudget {
    pub fn from_reserved_pixels(pixels: u64) -> Result<Self, TextError> {
        if pixels > MAX_SCENE_RASTER_PIXELS {
            return Err(TextError::Bounds);
        }
        Ok(Self { pixels })
    }

    pub fn reserved_pixels(&self) -> u64 {
        self.pixels
    }

    pub fn reserve(&mut self, raster: Raster) -> Result<(), TextError> {
        let [width, height] = raster.size.map(u64::from);
        // Total pixels = previously reserved pixels + width × height.
        let total = self
            .pixels
            .checked_add(width * height)
            .filter(|&total| total <= MAX_SCENE_RASTER_PIXELS)
            .ok_or(TextError::Bounds)?;
        self.pixels = total;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPlacement {
    pub matrix: Affine,
    pub bounds: Rect,
}

impl TextPlacement {
    /// Place an already measured, centered raster at an authored attachment.
    pub fn new(owner: Affine, flip: [bool; 2], offset: [f64; 2], size: [u32; 2]) -> Self {
        // The parent's reflection affects the offset. The local reflection cancels it for glyphs.
        let matrix = owner.compose(Affine::placement(offset, [1.0; 2], 0.0, flip));
        let size = size.map(f64::from);
        let origin = size.map(|axis| -axis / 2.0);
        Self {
            matrix,
            bounds: Rect { origin, size },
        }
    }
}
