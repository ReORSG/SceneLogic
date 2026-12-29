use super::{VisualError, image_source};
use crate::asset::{ImageSource, PathUse};
use crate::button::{ButtonError, ButtonGeometry, Edges, MAX_SIDE, Part};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RepeatEdges<'a> {
    Left,
    Right,
    Both { left: u32, right: u32 },
    Separate { right: ImageSource<'a> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepeatState<'a> {
    pub width: u32,
    pub edge: ImageSource<'a>,
    pub repeat: ImageSource<'a>,
    pub edges: RepeatEdges<'a>,
}

impl<'a> RepeatState<'a> {
    pub fn compose(
        self,
        mut resolve: impl FnMut(ImageSource<'a>) -> Result<Part, ButtonError>,
    ) -> Result<ButtonGeometry, ButtonError> {
        let edge = resolve(self.edge)?;
        let repeat = resolve(self.repeat)?;
        let edges = match self.edges {
            RepeatEdges::Left => Edges::Left,
            RepeatEdges::Right => Edges::Right,
            RepeatEdges::Both { left, right } => Edges::Both { left, right },
            RepeatEdges::Separate { right } => Edges::Separate {
                right: resolve(right)?,
            },
        };
        ButtonGeometry::compose(self.width, edge, repeat, edges)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ButtonState<'a> {
    Single(ImageSource<'a>),
    Repeated(RepeatState<'a>),
}

impl<'a> ButtonState<'a> {
    pub fn primary(self) -> ImageSource<'a> {
        match self {
            Self::Single(image) => image,
            Self::Repeated(state) => state.edge,
        }
    }

    /// The primary image, repeat, and independent right edge in renderer order.
    pub fn image_parts(self) -> [Option<ImageSource<'a>>; 3] {
        match self {
            Self::Single(image) => [Some(image), None, None],
            Self::Repeated(state) => {
                let right = match state.edges {
                    RepeatEdges::Separate { right } => Some(right),
                    _ => None,
                };
                [Some(state.edge), Some(state.repeat), right]
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonAppearance<'a> {
    pub idle: ButtonState<'a>,
    pub pressed: ButtonState<'a>,
    pub press_scale: Option<f64>,
}

pub fn button_image_states(value: &Value) -> Result<[&Value; 2], VisualError> {
    let states = &value["state"];
    let fields = states
        .as_object()
        .filter(|fields| fields.len() == 2)
        .ok_or(VisualError::Field("state"))?;
    match (fields.get("idle"), fields.get("on push")) {
        (Some(idle), Some(pressed)) => Ok([idle, pressed]),
        _ => Err(VisualError::Field("state")),
    }
}

/// Lists the original image records in idle and pressed order for renderer adapters.
/// The slots are the primary image, repeating image, and separate right edge.
pub fn button_render_sources(value: &Value) -> Result<[[Option<&Value>; 3]; 2], VisualError> {
    let states = button_image_states(value)?;
    let repeated = value.get("repeat_width").is_some();
    Ok(states.map(|state| {
        [
            Some(state),
            repeated.then(|| &state["repeat"]),
            (repeated && state["edge_layout"]["mode"] == "separate")
                .then(|| &state["edge_layout"]["right"]),
        ]
    }))
}

pub fn button_appearance(
    value: &Value,
    usage: PathUse,
) -> Result<ButtonAppearance<'_>, VisualError> {
    let width = value.get("repeat_width").map(side).transpose()?;
    let press_scale = press_scale(value)?;
    let [idle, pressed] = button_image_states(value)?;
    Ok(ButtonAppearance {
        idle: state(idle, width, usage, press_scale.is_some())?,
        pressed: state(pressed, width, usage, press_scale.is_some())?,
        press_scale,
    })
}

fn state(
    value: &Value,
    width: Option<u32>,
    usage: PathUse,
    scaled: bool,
) -> Result<ButtonState<'_>, VisualError> {
    let Some(width) = width else {
        if value.get("repeat").is_some() || value.get("edge_layout").is_some() {
            return Err(VisualError::Field("repeat_width"));
        }
        if scaled {
            check_part_fields(value, false)?;
        }
        return Ok(ButtonState::Single(image_source(value, usage, true)?));
    };
    check_part_fields(value, true)?;
    check_part_fields(&value["repeat"], false)?;
    Ok(ButtonState::Repeated(RepeatState {
        width,
        edge: image_source(value, usage, false)?,
        repeat: image_source(&value["repeat"], usage, false)?,
        edges: edges(value.get("edge_layout"), usage)?,
    }))
}

fn check_part_fields(value: &Value, edge: bool) -> Result<(), VisualError> {
    if value.as_object().is_some_and(|fields| {
        fields.keys().all(|key| {
            matches!(key.as_str(), "file" | "uv" | "source")
                || (edge && matches!(key.as_str(), "repeat" | "edge_layout"))
        })
    }) {
        return Ok(());
    }
    Err(VisualError::Field("button image"))
}

fn side(value: &Value) -> Result<u32, VisualError> {
    value
        .as_u64()
        .filter(|width| (1..=u64::from(MAX_SIDE)).contains(width))
        .and_then(|width| u32::try_from(width).ok())
        .ok_or(VisualError::Field("button width"))
}

fn edges(value: Option<&Value>, usage: PathUse) -> Result<RepeatEdges<'_>, VisualError> {
    let Some(value) = value else {
        return Ok(RepeatEdges::Left);
    };
    let count = value.as_object().map_or(0, serde_json::Map::len);
    match (value["mode"].as_str(), count) {
        (Some("left"), 1) => Ok(RepeatEdges::Left),
        (Some("right"), 1) => Ok(RepeatEdges::Right),
        (Some("both"), 3) => Ok(RepeatEdges::Both {
            left: side(&value["left"])?,
            right: side(&value["right"])?,
        }),
        (Some("separate"), 2) => {
            check_part_fields(&value["right"], false)?;
            Ok(RepeatEdges::Separate {
                right: image_source(&value["right"], usage, false)?,
            })
        }
        _ => Err(VisualError::Field("edge_layout")),
    }
}

pub(super) fn press_scale(value: &Value) -> Result<Option<f64>, VisualError> {
    value
        .get("press_scale")
        .map(|scale| {
            scale
                .as_f64()
                .filter(|scale| (0.02..=1.0).contains(scale))
                .ok_or(VisualError::Field("press_scale"))
        })
        .transpose()
}
