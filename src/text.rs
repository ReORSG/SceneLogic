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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextError {
    Text,
    Offset,
    FontSize,
    FontPath,
    Color,
    Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontRef<'a>(&'a str);

impl<'a> FontRef<'a> {
    pub fn new(path: &'a str) -> Result<Self, TextError> {
        let relative = path.strip_prefix("./assets/").ok_or(TextError::FontPath)?;
        let extension = relative.rsplit_once('.').map(|(_, extension)| extension);
        if path.len() > 4096
            || relative.contains(['\\', ':', '?', '#'])
            || relative.chars().any(char::is_control)
            || relative
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
            || relative
                .split('/')
                .any(|part| part.eq_ignore_ascii_case(".scene_generated"))
            || !extension.is_some_and(|extension| {
                ["ttf", "otf", "ttc"]
                    .iter()
                    .any(|value| extension.eq_ignore_ascii_case(value))
            })
        {
            return Err(TextError::FontPath);
        }
        Ok(Self(path))
    }

    pub fn path(self) -> &'a str {
        self.0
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

    pub fn line_spacing(self) -> u16 {
        // The editor uses max(1, floor(font size / 5)).
        (self.font_size / 5).max(1)
    }

    pub fn placement(self, owner: Affine, flip: [bool; 2], raster: Raster) -> TextPlacement {
        // Apply the parent's reflection to the offset, then cancel it for the glyphs.
        let matrix = owner.compose(Affine::placement(self.offset, [1.0; 2], 0.0, flip));
        let size = raster.size.map(f64::from);
        // The raster is centered around its attachment point.
        let origin = size.map(|axis| -axis / 2.0);
        TextPlacement {
            matrix,
            bounds: Rect { origin, size },
        }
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPlacement {
    pub matrix: Affine,
    pub bounds: Rect,
}
