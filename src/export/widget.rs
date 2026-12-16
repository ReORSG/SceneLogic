use super::{ExportDocument, Kind};
use crate::widget::{self, Node, Pose, State, Track, WidgetError};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod action;
pub use action::{WidgetAction, WidgetTiming};

#[derive(Debug, PartialEq, Eq)]
pub enum WidgetSourceError {
    Field(&'static str),
    MissingAction,
    InvalidTrackTarget,
    DuplicateTrack,
    Pose(WidgetError),
}

pub struct WidgetBinding<'a> {
    pub image: Option<&'a str>,
    pub state: State,
    pub size: [f64; 2],
    pub anchor: [f64; 2],
    pub loading_percent: Option<f64>,
    pub children: Vec<usize>,
    z: f64,
}

pub struct WidgetModel<'a> {
    pub layout: [f64; 2],
    pub nodes: Vec<WidgetBinding<'a>>,
    ids: BTreeMap<String, BTreeSet<usize>>,
}

impl ExportDocument {
    pub fn widget_model(&self) -> Result<WidgetModel<'_>, WidgetSourceError> {
        if self.kind() != Kind::Widget {
            return Err(WidgetSourceError::Field("widgetTree"));
        }
        let root = self.raw();
        let layout = [
            number(root, "designWidth", 1280.0)?,
            number(root, "designHeight", 720.0)?,
        ];
        if layout.into_iter().any(|side| side <= 0.0) {
            return Err(WidgetSourceError::Field("design size"));
        }
        let mut model = WidgetModel {
            layout,
            nodes: Vec::new(),
            ids: BTreeMap::new(),
        };
        model.visit(&root["widgetTree"])?;
        Ok(model)
    }
}

impl<'a> WidgetModel<'a> {
    fn visit(&mut self, value: &'a Value) -> Result<usize, WidgetSourceError> {
        let index = self.nodes.len();
        let options = &value["options"];
        self.nodes
            .push(binding(value["classname"].as_str(), options)?);
        for id in identifiers(options, "actiontag") {
            self.ids.entry(id).or_default().insert(index);
        }
        let mut children = list(value, "children")?
            .iter()
            .map(|child| self.visit(child))
            .collect::<Result<Vec<_>, _>>()?;
        children.sort_by(|&a, &b| self.nodes[a].z.total_cmp(&self.nodes[b].z));
        self.nodes[index].children = children;
        Ok(index)
    }

    pub fn pose(
        &self,
        action: &WidgetAction,
        elapsed: f64,
        mut resolve: impl FnMut(&str) -> Result<Option<[f64; 2]>, WidgetSourceError>,
    ) -> Result<Pose, WidgetSourceError> {
        let nodes = self
            .nodes
            .iter()
            .enumerate()
            .map(|(index, binding)| {
                let frames = action
                    .tracks
                    .get(&index)
                    .map_or(&[][..], |track| track.frames.as_slice());
                Ok(Node {
                    state: binding.state,
                    track: Track::new(frames).map_err(WidgetSourceError::Pose)?,
                    size: binding.size,
                    anchor: binding.anchor,
                    sprite_size: binding.image.map(&mut resolve).transpose()?.flatten(),
                    loading_percent: binding.loading_percent,
                    children: &binding.children,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        widget::pose(
            &nodes,
            0,
            self.layout,
            elapsed,
            action.unit,
            action.duration,
            action.looping,
        )
        .map_err(WidgetSourceError::Pose)
    }
}

fn binding<'a>(
    kind: Option<&str>,
    options: &'a Value,
) -> Result<WidgetBinding<'a>, WidgetSourceError> {
    if !matches!(kind, Some("Panel" | "ImageView" | "Button" | "LoadingBar")) {
        return Err(WidgetSourceError::Field("classname"));
    }
    if !(options.is_object() || options.is_null()) {
        return Err(WidgetSourceError::Field("options"));
    }
    let size = [
        number(options, "width", 1.0)?,
        number(options, "height", 1.0)?,
    ];
    let opacity = number(options, "opacity", 255.0)?;
    let percent = number(options, "percent", 100.0)?;
    if size.into_iter().any(|extent| extent <= 0.0)
        || !(0.0..=255.0).contains(&opacity)
        || !(0.0..=100.0).contains(&percent)
    {
        return Err(WidgetSourceError::Field("bounds or opacity"));
    }
    Ok(WidgetBinding {
        image: image(options)?,
        state: State {
            position: [number(options, "x", 0.0)?, number(options, "y", 0.0)?],
            scale: [
                number(options, "scaleX", 1.0)?,
                number(options, "scaleY", 1.0)?,
            ],
            rotation_degrees: number(options, "rotation", 0.0)?,
            opacity,
            visible: flag(options, "visible", true)?,
        },
        size,
        anchor: [
            number(options, "anchorPointX", 0.5)?,
            number(options, "anchorPointY", 0.5)?,
        ],
        loading_percent: (kind == Some("LoadingBar")).then_some(percent),
        children: Vec::new(),
        z: number(options, "ZOrder", 0.0)?,
    })
}

fn image(options: &Value) -> Result<Option<&str>, WidgetSourceError> {
    for key in [
        "fileNameData",
        "textureData",
        "backGroundImageData",
        "normalData",
        "pressedData",
        "disabledData",
        "fileName",
        "texture",
    ] {
        let value = &options[key];
        let path = if value.is_string() {
            value
        } else {
            &value["path"]
        };
        if path.is_null() || path == false || path == 0 || path == "" || path == "None" {
            continue;
        }
        return path.as_str().map(Some).ok_or(WidgetSourceError::Field(key));
    }
    Ok(None)
}

fn identifiers(value: &Value, tag: &str) -> impl Iterator<Item = String> {
    let text = |value: &Value| {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    };
    let name = value.get("name").map(text).filter(|name| !name.is_empty());
    let tag = value.get(tag).map(|value| format!("tag:{}", text(value)));
    name.into_iter().chain(tag)
}

fn number(data: &Value, field: &'static str, default: f64) -> Result<f64, WidgetSourceError> {
    data.get(field).map_or(Ok(default), |value| {
        value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or(WidgetSourceError::Field(field))
    })
}

fn flag(data: &Value, field: &'static str, default: bool) -> Result<bool, WidgetSourceError> {
    match data.get(field) {
        None => Ok(default),
        Some(Value::Bool(value)) => Ok(*value),
        Some(value) if value == 0 => Ok(false),
        Some(value) if value == 1 => Ok(true),
        Some(Value::String(value)) if matches!(value.as_str(), "True" | "true" | "1") => Ok(true),
        Some(Value::String(value)) if matches!(value.as_str(), "False" | "false" | "0") => {
            Ok(false)
        }
        _ => Err(WidgetSourceError::Field(field)),
    }
}

fn list<'a>(data: &'a Value, field: &'static str) -> Result<&'a [Value], WidgetSourceError> {
    match &data[field] {
        Value::Null => Ok(&[]),
        Value::Array(values) => Ok(values),
        _ => Err(WidgetSourceError::Field(field)),
    }
}
