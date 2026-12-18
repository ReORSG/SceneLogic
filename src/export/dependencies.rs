use super::{Catalog, ExportDocument, ExportError, Kind, default_armature_atlas};
use crate::asset::AssetPath;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub enum ExportDependencyError {
    Field(&'static str),
    Resolve {
        reference: String,
        error: ExportError,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExportDependency<'a> {
    pub reference: String,
    pub path: Option<AssetPath<'a>>,
    pub inferred: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExportDependencies<'a> {
    pub atlases: Vec<ExportDependency<'a>>,
    pub images: Vec<ExportDependency<'a>>,
    /// Particle configurations explicitly referenced by Armature displays.
    pub particles: Vec<ExportDependency<'a>>,
}

impl ExportDocument {
    /// Returns the authored plist field, or its display name fallback, for each
    /// particle display. Invalid or missing declarations stay in the stream so
    /// a caller preparing playback can report them.
    pub fn particle_display_references(&self) -> impl Iterator<Item = &Value> {
        self.raw()["armature_data"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|armature| armature["bone_data"].as_array().into_iter().flatten())
            .flat_map(|bone| bone["display_data"].as_array().into_iter().flatten())
            .filter(|display| display["displayType"].as_f64() == Some(2.0))
            .map(|display| {
                if display["plist"].is_null() || display["plist"].as_str() == Some("") {
                    &display["name"]
                } else {
                    &display["plist"]
                }
            })
    }

    pub fn dependencies<'a>(
        &self,
        path: AssetPath<'_>,
        catalog: &Catalog<'a>,
    ) -> Result<ExportDependencies<'a>, ExportDependencyError> {
        let (atlas_field, image_field) = match self.kind() {
            Kind::Armature => ("config_file_path", "config_png_path"),
            Kind::Widget => ("textures", "texturesPng"),
        };
        let raw = self.raw();
        let armature = self.kind() == Kind::Armature;
        let atlas_default =
            if armature && (raw[atlas_field].is_null() || raw[image_field].is_null()) {
                Some(default_armature_atlas(path).map_err(|error| {
                    ExportDependencyError::Resolve {
                        reference: path.relative().to_owned(),
                        error,
                    }
                })?)
            } else {
                None
            };
        let image_default = atlas_default
            .as_ref()
            .and_then(|atlas| atlas.strip_suffix(".plist"))
            .map(|stem| format!("{stem}.png"));
        let atlases = resolve(raw, atlas_field, atlas_default, catalog)?;
        let images = resolve(raw, image_field, image_default, catalog)?;
        let particles = if armature {
            let mut seen = BTreeSet::new();
            self.particle_display_references()
                .filter_map(Value::as_str)
                .filter(|reference| !reference.is_empty() && seen.insert(*reference))
                .map(|reference| resolve_reference(reference.to_owned(), false, catalog))
                .collect::<Result<_, _>>()?
        } else {
            Vec::new()
        };
        Ok(ExportDependencies {
            atlases,
            images,
            particles,
        })
    }
}

fn resolve<'a>(
    raw: &Value,
    field: &'static str,
    default: Option<String>,
    catalog: &Catalog<'a>,
) -> Result<Vec<ExportDependency<'a>>, ExportDependencyError> {
    let value = &raw[field];
    let inferred = value.is_null();
    let references = match value {
        Value::Null => default.into_iter().collect(),
        Value::String(name) if !name.is_empty() => vec![name.clone()],
        Value::Array(names) => names
            .iter()
            .map(|name| {
                name.as_str()
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .ok_or(ExportDependencyError::Field(field))
            })
            .collect::<Result<_, _>>()?,
        _ => return Err(ExportDependencyError::Field(field)),
    };
    references
        .into_iter()
        .map(|reference| resolve_reference(reference, inferred, catalog))
        .collect()
}

fn resolve_reference<'a>(
    reference: String,
    inferred: bool,
    catalog: &Catalog<'a>,
) -> Result<ExportDependency<'a>, ExportDependencyError> {
    let path = catalog
        .resolve(&reference)
        .map_err(|error| ExportDependencyError::Resolve {
            reference: reference.clone(),
            error,
        })?;
    Ok(ExportDependency {
        reference,
        path,
        inferred,
    })
}
