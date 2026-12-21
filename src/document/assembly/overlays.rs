use crate::document::SceneDocument;
use crate::transition::SceneName;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OverlayBounds {
    pub px: f64,
    pub py: f64,
    pub width: f64,
    pub height: f64,
}

impl OverlayBounds {
    pub fn valid(self) -> bool {
        [self.px, self.py, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }

    pub fn contains(self, point: [f64; 2]) -> bool {
        // Bounds are centered at (px, py), including the edges.
        (point[0] - self.px).abs() <= self.width / 2.0
            && (point[1] - self.py).abs() <= self.height / 2.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct OverlayOptions {
    pub close_on_outside_tap: bool,
    pub dim_below: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_bounds: Option<OverlayBounds>,
}

impl Default for OverlayOptions {
    fn default() -> Self {
        Self {
            close_on_outside_tap: false,
            dim_below: true,
            window_bounds: None,
        }
    }
}

impl OverlayOptions {
    pub fn valid(self) -> bool {
        self.window_bounds.is_none_or(OverlayBounds::valid)
            && (!self.close_on_outside_tap || self.window_bounds.is_some())
    }

    pub fn outside(self, point: [f64; 2]) -> bool {
        self.close_on_outside_tap
            && self
                .window_bounds
                .is_some_and(|bounds| !bounds.contains(point))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayCommand<'a> {
    Open(SceneName<'a>),
    Close,
}

pub fn overlay_command(event: &Value) -> Result<Option<OverlayCommand<'_>>, &'static str> {
    match event["type"].as_str() {
        Some("open_overlay") => {
            if event.as_object().is_none_or(|fields| fields.len() != 2) {
                return Err("Invalid open_overlay fields");
            }
            let name = event["scene"]
                .as_str()
                .and_then(SceneName::new)
                .ok_or("Invalid open_overlay scene")?;
            Ok(Some(OverlayCommand::Open(name)))
        }
        Some("close_overlay") => {
            if event.as_object().is_none_or(|fields| fields.len() != 1) {
                return Err("Invalid close_overlay fields");
            }
            Ok(Some(OverlayCommand::Close))
        }
        _ => Ok(None),
    }
}

pub fn button_overlay_commands(data: &Value) -> Result<Vec<OverlayCommand<'_>>, &'static str> {
    let Some(events) = data.get("events") else {
        return Ok(Vec::new());
    };
    events
        .as_array()
        .ok_or("Invalid button events")?
        .iter()
        .filter_map(|event| overlay_command(event).transpose())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayError {
    pub path: Vec<String>,
    pub reason: String,
}

impl fmt::Display for OverlayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path.join(" -> "), self.reason)
    }
}

impl std::error::Error for OverlayError {}

pub(in crate::document) fn validate_references(scene: &SceneDocument) -> Result<(), OverlayError> {
    if scene
        .overlay_options
        .is_some_and(|options| !options.valid())
    {
        return Err(OverlayError {
            path: vec![scene.scene.clone()],
            reason: "invalid overlay_options".into(),
        });
    }
    let mut seen = BTreeSet::new();
    for name in &scene.overlays {
        let reason = if SceneName::new(name).is_none() {
            "invalid overlay Scene name"
        } else if name == &scene.scene {
            "cyclic overlay Scene reference"
        } else if !seen.insert(name) {
            "duplicate overlay Scene reference"
        } else {
            continue;
        };
        return Err(OverlayError {
            path: vec![scene.scene.clone(), name.clone()],
            reason: reason.into(),
        });
    }
    if let Ok(layout) = scene.layout() {
        for (reference, node) in &layout.nodes {
            if reference.parts().0 != crate::edit::Kind::Button {
                continue;
            }
            let commands = button_overlay_commands(node.data).map_err(|reason| OverlayError {
                path: vec![scene.scene.clone(), reference.as_str().into()],
                reason: reason.into(),
            })?;
            for command in commands {
                if let OverlayCommand::Open(name) = command
                    && !scene
                        .overlays
                        .iter()
                        .any(|registered| registered == name.as_str())
                {
                    return Err(OverlayError {
                        path: vec![scene.scene.clone(), name.as_str().into()],
                        reason: format!(
                            "{}: unregistered open_overlay destination",
                            reference.as_str()
                        ),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Resolve each occurrence in authored depth-first order. A Scene referenced by
/// two different branches remains two independent layer instances.
pub fn resolve_overlays(
    root: &SceneDocument,
    mut load: impl FnMut(SceneName<'_>) -> Result<SceneDocument, String>,
) -> Result<Vec<SceneDocument>, OverlayError> {
    validate_references(root)?;
    let mut result = Vec::new();
    let mut path = vec![root.scene.clone()];
    let mut stack = vec![root.overlays.clone().into_iter()];
    while let Some(children) = stack.last_mut() {
        let Some(name) = children.next() else {
            stack.pop();
            path.pop();
            continue;
        };
        if path.contains(&name) {
            path.push(name);
            return Err(OverlayError {
                path,
                reason: "cyclic overlay Scene reference".into(),
            });
        }
        path.push(name.clone());
        let child =
            load(SceneName::new(&name).expect("validated reference")).map_err(|reason| {
                OverlayError {
                    path: path.clone(),
                    reason,
                }
            })?;
        if child.scene != name {
            return Err(OverlayError {
                path,
                reason: "overlay Scene identity mismatch".into(),
            });
        }
        validate_references(&child).map_err(|mut error| {
            error.path.splice(..1, path.iter().cloned());
            error
        })?;
        stack.push(child.overlays.clone().into_iter());
        result.push(child);
    }
    Ok(result)
}
