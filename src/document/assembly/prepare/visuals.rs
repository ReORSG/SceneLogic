use super::DocumentPrepareError;
use crate::asset::PathUse;
use crate::document::{VisualError, WindowBinding, placement};
use crate::edit::{AssetRef, Kind};
use crate::geometry::Affine;
use crate::layout::SceneLayout;
use crate::window::OutputLimits;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct Visuals<'a> {
    pub(super) matrices: BTreeMap<AssetRef, Affine>,
    pub(super) windows: BTreeMap<AssetRef, WindowBinding<'a>>,
}

pub(super) fn prepare_visuals<'a>(
    layout: &SceneLayout<'a, Value>,
    limits: OutputLimits,
    editor: bool,
    diagnostics: &mut Vec<DocumentPrepareError<'a>>,
) -> Result<Visuals<'a>, DocumentPrepareError<'a>> {
    let mut matrices = BTreeMap::new();
    let mut windows = BTreeMap::new();
    for (reference, node) in &layout.nodes {
        let (kind, _) = reference.parts();
        let matrix = match kind {
            Kind::Bgm | Kind::Se => continue,
            Kind::Background => Ok(Affine::IDENTITY),
            Kind::Window => match WindowBinding::parse(node.data, PathUse::Runtime, limits) {
                Ok(window) => {
                    windows.insert(reference.clone(), window);
                    validated_matrix(reference, window.placement, true)
                }
                Err(error) => Err(DocumentPrepareError::Window(reference.clone(), error)),
            },
            _ => {
                if kind == Kind::Animation
                    && node.data["key"]
                        .as_str()
                        .is_none_or(|key| key.trim().is_empty())
                {
                    if !editor {
                        return Err(DocumentPrepareError::Animation(reference.clone()));
                    }
                    diagnostics.push(DocumentPrepareError::Animation(reference.clone()));
                }
                placement(node.data)
                    .map_err(|error| DocumentPrepareError::Placement(reference.clone(), error))
                    .and_then(|placement| validated_matrix(reference, placement, false))
            }
        };
        let matrix = match matrix {
            Ok(matrix) => matrix,
            Err(error) if editor => {
                diagnostics.push(error);
                let position = ["px", "py"].map(|field| {
                    node.data[field]
                        .as_f64()
                        .filter(|value| value.is_finite())
                        .unwrap_or_default()
                });
                let recovered_window = if kind == Kind::Window {
                    // A bad slice source can still supply valid placement for the editor.
                    placement(node.data)
                        .ok()
                        .and_then(|placement| placement.matrix(true))
                        .filter(|matrix| matrix.0.into_iter().all(f64::is_finite))
                } else {
                    None
                };
                recovered_window
                    .unwrap_or_else(|| Affine::placement(position, [1.0; 2], 0.0, [false; 2]))
            }
            Err(error) => return Err(error),
        };
        matrices.insert(reference.clone(), matrix);
    }
    Ok(Visuals { matrices, windows })
}

fn validated_matrix<'a>(
    reference: &AssetRef,
    placement: crate::scene::Placement,
    scale_in_geometry: bool,
) -> Result<Affine, DocumentPrepareError<'a>> {
    placement
        .matrix(scale_in_geometry)
        .filter(|matrix| matrix.0.into_iter().all(f64::is_finite))
        .ok_or_else(|| {
            DocumentPrepareError::Placement(reference.clone(), VisualError::Field("transform"))
        })
}
