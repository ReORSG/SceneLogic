use super::{Catalog, ExportDocument, ExportError, Kind, default_armature_atlas};
use crate::asset::AssetPath;
use serde_json::Value;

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
}

impl ExportDocument {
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
        Ok(ExportDependencies {
            atlases: resolve(raw, atlas_field, atlas_default, catalog)?,
            images: resolve(raw, image_field, image_default, catalog)?,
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
        .map(|reference| {
            let path =
                catalog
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
        })
        .collect()
}
