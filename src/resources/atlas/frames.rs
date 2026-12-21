use super::{AtlasError, Frame, Rotation, Trim, trim_origin};
use crate::asset::AssetPath;
use crate::export::{DynamicDisplayKind, dynamic_frame_kind};
use crate::plist::Value;
use crate::uv::{PixelRect, TextureSize};
use std::collections::BTreeMap;

const RECT_KEYS: &[&str] = &["textureRect", "frame", "rect", "frameRect"];
const MAX_FRAME_DEPTH: usize = 128;
const MAX_FRAME_ENTRIES: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    MissingFrames,
    InvalidFrame(String),
    DuplicateFrame(String),
    Limit,
}

/// Parsed frame geometry before the image decoder supplies the actual texture size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameGeometry {
    packed_origin: [u32; 2],
    packed_size: [u32; 2],
    original: TextureSize,
    rotation: Rotation,
    trim: Trim,
    trim_origin: [u32; 2],
}

impl FrameGeometry {
    /// Parse one already identified plist frame without enumerating its atlas.
    pub fn from_plist_record(record: &Value) -> Option<Self> {
        read_frame(record)
    }

    pub fn packed_origin(self) -> [u32; 2] {
        self.packed_origin
    }

    pub fn packed_size(self) -> [u32; 2] {
        self.packed_size
    }

    pub fn packed_extent(self) -> [u32; 2] {
        std::array::from_fn(|axis| self.packed_origin[axis] + self.packed_size[axis])
    }

    pub fn original(self) -> TextureSize {
        self.original
    }

    pub fn rotation(self) -> Rotation {
        self.rotation
    }

    pub fn trim_origin(self) -> [u32; 2] {
        self.trim_origin
    }

    pub fn bind(self, texture: TextureSize) -> Result<Frame, AtlasError> {
        Ok(Frame {
            packed: PixelRect::new(self.packed_origin, self.packed_size, texture)
                .ok_or(AtlasError::InvalidPackedRect)?,
            rotation: self.rotation,
            original: self.original,
            trim: self.trim,
        })
    }
}

pub fn plist_frames(
    plist: &Value,
    texture: TextureSize,
) -> Result<BTreeMap<String, Frame>, FrameError> {
    plist_frame_geometry(plist)?
        .into_iter()
        .map(|(name, geometry)| {
            let frame = geometry
                .bind(texture)
                .map_err(|_| FrameError::InvalidFrame(name.clone()))?;
            Ok((name, frame))
        })
        .collect()
}

pub fn plist_frame_geometry(plist: &Value) -> Result<BTreeMap<String, FrameGeometry>, FrameError> {
    let frames = get(plist, "frames").ok_or(FrameError::MissingFrames)?;
    frame_geometry(frames)
}

/// Finds top-level page groups with an image filename as their key.
pub fn atlas_page_names(frames: &Value) -> impl Iterator<Item = &str> {
    let groups = match frames {
        Value::Object(groups) => Some(groups),
        _ => None,
    };
    groups.into_iter().flatten().filter_map(|(name, group)| {
        let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
        (matches!(group.as_ref(), Value::Object(_))
            && ["png", "webp", "jpg", "jpeg"].contains(&extension.as_str())
            && !has_rect(group))
        .then_some(name.as_str())
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationFrameGeometry {
    Static(FrameGeometry),
    Dynamic(DynamicDisplayKind),
}

/// Animation-only frame enumeration. Keep original names in the sprite
/// index, but dynamic slots have no restored image geometry.
pub fn animation_plist_frame_geometry(
    plist: &Value,
    export: AssetPath<'_>,
    atlas: AssetPath<'_>,
) -> Result<BTreeMap<String, AnimationFrameGeometry>, FrameError> {
    let frames = get(plist, "frames").ok_or(FrameError::MissingFrames)?;
    collect_frames(frames, |name, record| {
        if let Some(kind) = dynamic_frame_kind(export, atlas, name) {
            return Ok(AnimationFrameGeometry::Dynamic(kind));
        }
        read_frame(record)
            .map(AnimationFrameGeometry::Static)
            .ok_or_else(|| FrameError::InvalidFrame(name.to_owned()))
    })
}

pub fn frame_geometry(frames: &Value) -> Result<BTreeMap<String, FrameGeometry>, FrameError> {
    collect_frames(frames, |name, record| {
        read_frame(record).ok_or_else(|| FrameError::InvalidFrame(name.to_owned()))
    })
}

fn collect_frames<T>(
    frames: &Value,
    mut parse: impl FnMut(&str, &Value) -> Result<T, FrameError>,
) -> Result<BTreeMap<String, T>, FrameError> {
    let mut pending = vec![(String::new(), frames, 0)];
    let mut remaining = MAX_FRAME_ENTRIES;
    let mut result = BTreeMap::new();
    while let Some((path, value, depth)) = pending.pop() {
        if depth > MAX_FRAME_DEPTH {
            return Err(FrameError::Limit);
        }
        remaining = remaining.checked_sub(1).ok_or(FrameError::Limit)?;
        if has_rect(value) {
            let name = match get(value, "name") {
                Some(Value::String(name)) => name.as_str(),
                None => &path,
                _ => return Err(FrameError::InvalidFrame(path)),
            };
            if name.is_empty() {
                return Err(FrameError::InvalidFrame(path));
            }
            let frame = parse(name, value)?;
            if result.insert(name.to_owned(), frame).is_some() {
                return Err(FrameError::DuplicateFrame(name.to_owned()));
            }
            continue;
        }
        match value {
            Value::Object(entries) if entries.len() <= remaining.saturating_sub(pending.len()) => {
                for (key, child) in entries.iter().rev() {
                    let child_path = if matches!(key.as_str(), "frames" | "sprites") {
                        path.clone()
                    } else if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{path}/{key}")
                    };
                    pending.push((child_path, child.as_ref(), depth + 1));
                }
            }
            Value::Array(entries) if entries.len() <= remaining.saturating_sub(pending.len()) => {
                for (index, child) in entries.iter().enumerate().rev() {
                    let child_path = if path.is_empty() {
                        index.to_string()
                    } else {
                        format!("{path}/{index}")
                    };
                    pending.push((child_path, child.as_ref(), depth + 1));
                }
            }
            Value::Array(_) | Value::Object(_) => return Err(FrameError::Limit),
            _ => return Err(FrameError::InvalidFrame(path)),
        }
    }
    if result.is_empty() {
        return Err(FrameError::MissingFrames);
    }
    Ok(result)
}

fn has_rect(value: &Value) -> bool {
    first(value, RECT_KEYS).is_some()
        || has_scalar_rect(value)
        || (get(value, "position").is_some() && get(value, "size").is_some())
}

fn has_scalar_rect(value: &Value) -> bool {
    get(value, "x").is_some()
        && get(value, "y").is_some()
        && first(value, &["w", "width"]).is_some()
        && first(value, &["h", "height"]).is_some()
}

fn read_frame(value: &Value) -> Option<FrameGeometry> {
    let rotated = match first(value, &["textureRotated", "rotated"]) {
        None | Some(Value::Boolean(false)) => false,
        Some(Value::Boolean(true)) => true,
        _ => return None,
    };
    let ([x, y, width, height], packed_rect) =
        if let Some(key) = RECT_KEYS.iter().find(|key| get(value, key).is_some()) {
            (rect(get(value, key)?)?, rotated && *key == "frameRect")
        } else if has_scalar_rect(value) {
            (rect(value)?, false)
        } else {
            let [x, y] = pair(get(value, "position")?)?;
            let [width, height] = pair(get(value, "size")?)?;
            ([x, y, width, height], false)
        };
    if integer(width)? == 0 || integer(height)? == 0 {
        return None;
    }
    let authored_trim = if packed_rect {
        [height, width]
    } else {
        [width, height]
    };
    let trimmed = get(value, "spriteSize").map_or(Some(authored_trim), pair)?;
    let trimmed_pixels = [integer(trimmed[0])?, integer(trimmed[1])?];
    let packed_size = if rotated {
        [trimmed_pixels[1], trimmed_pixels[0]]
    } else {
        trimmed_pixels
    };
    let packed_origin = [integer(x)?, integer(y)?];
    packed_origin[0].checked_add(packed_size[0])?;
    packed_origin[1].checked_add(packed_size[1])?;
    let [width, height] = if let Some(size) = first(value, &["spriteSourceSize", "sourceSize"]) {
        pair(size)?
    } else if let Some(width) = get(value, "originalWidth") {
        [
            number(width)?.abs(),
            number(get(value, "originalHeight")?)?.abs(),
        ]
    } else {
        trimmed
    };
    let original = TextureSize::new(integer(width)?, integer(height)?)?;
    let trim = read_trim(value, trimmed)?;
    let rotation = if rotated {
        Rotation::Clockwise
    } else {
        Rotation::None
    };
    let trim_origin = trim_origin(original, trim, trimmed_pixels).ok()?;
    PixelRect::new(trim_origin, trimmed_pixels, original)?;
    Some(FrameGeometry {
        packed_origin,
        packed_size,
        rotation,
        original,
        trim,
        trim_origin,
    })
}

fn read_trim(value: &Value, trimmed: [f64; 2]) -> Option<Trim> {
    if let Some(color_rect) = first(value, &["spriteColorRect", "sourceColorRect", "sourceRect"]) {
        let [x, y, width, height] = rect(color_rect)?;
        if [width, height] != trimmed {
            return None;
        }
        return Some(Trim::TopLeft([integer(x)?, integer(y)?]));
    }
    if let Some(corner) = get(value, "cornerOffset") {
        let [x, y] = pair(corner)?;
        return Some(Trim::TopLeft([integer(x)?, integer(y)?]));
    }
    let offset = if let Some(offset) = first(value, &["spriteOffset", "offset"]) {
        pair(offset)?
    } else {
        let axis = |key| get(value, key).map_or(Some(0.0), number);
        [axis("offsetX")?, axis("offsetY")?]
    };
    Some(Trim::CenterOffset(offset))
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    if let Value::Object(fields) = value {
        fields
            .get(key)
            .map(AsRef::as_ref)
            .filter(|value| !matches!(value, Value::Null))
    } else {
        None
    }
}

fn first<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().find_map(|key| get(value, key))
}

fn number(value: &Value) -> Option<f64> {
    let value = match value {
        Value::Integer(value) => *value as f64,
        Value::Real(value) => *value,
        _ => return None,
    };
    value.is_finite().then_some(value)
}

fn integer(value: f64) -> Option<u32> {
    ((0.0..=f64::from(u32::MAX)).contains(&value) && value.fract() == 0.0).then_some(value as u32)
}

fn pair(value: &Value) -> Option<[f64; 2]> {
    if let Value::Object(_) = value {
        Some([
            number(first(value, &["x", "w", "width"])?)?,
            number(first(value, &["y", "h", "height"])?)?,
        ])
    } else {
        atlas_coordinate_values(value)
    }
}

fn rect(value: &Value) -> Option<[f64; 4]> {
    if let Value::Object(_) = value {
        if let (Some(origin), Some(size)) = (get(value, "origin"), get(value, "size")) {
            let [x, y] = pair(origin)?;
            let [width, height] = pair(size)?;
            Some([x, y, width, height])
        } else {
            Some([
                number(get(value, "x")?)?,
                number(get(value, "y")?)?,
                number(first(value, &["w", "width"])?)?,
                number(first(value, &["h", "height"])?)?,
            ])
        }
    } else {
        atlas_coordinate_values(value)
    }
}

/// Reads finite coordinates expressed as a comma-separated plist rectangle or
/// point string, or as a bounded nested array of numbers.
pub fn atlas_coordinate_values<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let mut result = [0.0; N];
    if let Value::String(text) = value {
        let mut parts = text.trim_start_matches('\u{feff}').split(',');
        for field in &mut result {
            // Trim tuple delimiters only at component boundaries. Removing
            // them inside a numeric token would reinterpret malformed data.
            *field = parts
                .next()?
                .trim_matches(|c: char| matches!(c, '{' | '}') || c.is_whitespace())
                .parse()
                .ok()?;
        }
        return (parts.next().is_none() && result.iter().all(|part: &f64| part.is_finite()))
            .then_some(result);
    }
    let mut pending = vec![(value, 0)];
    let mut output = result.iter_mut();
    while let Some((value, depth)) = pending.pop() {
        if depth > N {
            return None;
        }
        if let Value::Array(parts) = value {
            if parts.is_empty() || parts.len() > N {
                return None;
            }
            pending.extend(parts.iter().rev().map(|part| (part.as_ref(), depth + 1)));
        } else {
            *output.next()? = number(value)?;
        }
    }
    output.next().is_none().then_some(result)
}
