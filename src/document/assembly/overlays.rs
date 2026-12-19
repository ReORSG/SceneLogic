use crate::document::SceneDocument;
use crate::transition::SceneName;
use std::{collections::BTreeSet, fmt};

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
