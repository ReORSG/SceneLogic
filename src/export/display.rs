use super::{
    ArmatureDisplay, Catalog, ExportDocument, ExportError, Kind, Sprite, SpriteIndex, sprite_stem,
};
use crate::asset::{AssetPath, PathUse};
use crate::uv::TextureSize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum DisplayError {
    MissingName,
    UnsupportedDisplay(u32),
    InvalidMetadata(&'static str),
    AmbiguousMetadata(String),
    MissingAtlas(String),
    MissingImage(String),
    InvalidDynamicBone(String),
    DimensionMismatch,
    Geometry(crate::animation::SpriteGeometryError),
    Reference(ExportError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayAsset<'a> {
    Atlas(Sprite<'a>),
    File(AssetPath<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayBinding<'a> {
    pub asset: DisplayAsset<'a>,
    pub pivot: [f64; 2],
    pub declared_extent: [Option<f64>; 2],
}

impl DisplayBinding<'_> {
    pub fn validate_extent(self, actual: TextureSize) -> Result<(), DisplayError> {
        if self
            .declared_extent
            .into_iter()
            .zip(actual.extent())
            .any(|(expected, actual)| expected.is_some_and(|expected| expected != actual))
        {
            return Err(DisplayError::DimensionMismatch);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct TextureMetadata<'a> {
    plist: Option<&'a str>,
    pivot: [f64; 2],
    extent: [Option<f64>; 2],
}

pub struct DisplayResolver<'a> {
    metadata: BTreeMap<String, Option<TextureMetadata<'a>>>,
}

impl ExportDocument {
    pub fn display_resolver(&self) -> Result<DisplayResolver<'_>, DisplayError> {
        let mut metadata = BTreeMap::new();
        if self.kind() == Kind::Armature && !self.raw()["texture_data"].is_null() {
            let entries = self.raw()["texture_data"]
                .as_array()
                .ok_or(DisplayError::InvalidMetadata("texture_data"))?;
            for entry in entries {
                let name = entry["name"]
                    .as_str()
                    .filter(|name| !name.is_empty())
                    .ok_or(DisplayError::InvalidMetadata("name"))?;
                let info = TextureMetadata {
                    plist: entry
                        .get("plistFile")
                        .filter(|value| !value.is_null())
                        .map(|value| {
                            value
                                .as_str()
                                .ok_or(DisplayError::InvalidMetadata("plistFile"))
                        })
                        .transpose()?
                        .filter(|name| !name.is_empty()),
                    pivot: [
                        number(entry, "pX")?.unwrap_or(0.5),
                        number(entry, "pY")?.unwrap_or(0.5),
                    ],
                    extent: [number(entry, "width")?, number(entry, "height")?],
                };
                metadata
                    .entry(sprite_stem(name))
                    .and_modify(|value| *value = None)
                    .or_insert(Some(info));
            }
        }
        Ok(DisplayResolver { metadata })
    }
}

impl DisplayResolver<'_> {
    pub fn armature_display<'a>(
        &self,
        display: ArmatureDisplay<'_>,
        catalog: &Catalog<'a>,
        sprites: &SpriteIndex<'a>,
        usage: PathUse,
    ) -> Result<DisplayBinding<'a>, DisplayError> {
        if display.kind != 0 {
            return Err(DisplayError::UnsupportedDisplay(display.kind));
        }
        self.resolve(
            display.name.ok_or(DisplayError::MissingName)?,
            display.plist,
            catalog,
            sprites,
            usage,
        )
    }

    pub fn armature_display_for_export<'a>(
        &self,
        export: AssetPath<'_>,
        display: ArmatureDisplay<'_>,
        catalog: &Catalog<'a>,
        sprites: &SpriteIndex<'a>,
        usage: PathUse,
    ) -> Result<DisplayBinding<'a>, DisplayError> {
        if display.kind != 0 {
            return Err(DisplayError::UnsupportedDisplay(display.kind));
        }
        self.resolve_with_export(
            display.name.ok_or(DisplayError::MissingName)?,
            display.plist,
            catalog,
            sprites,
            usage,
            Some(export),
        )
    }

    pub fn resolve<'a>(
        &self,
        name: &str,
        plist: Option<&str>,
        catalog: &Catalog<'a>,
        sprites: &SpriteIndex<'a>,
        usage: PathUse,
    ) -> Result<DisplayBinding<'a>, DisplayError> {
        self.resolve_with_export(name, plist, catalog, sprites, usage, None)
    }

    fn resolve_with_export<'a>(
        &self,
        name: &str,
        plist: Option<&str>,
        catalog: &Catalog<'a>,
        sprites: &SpriteIndex<'a>,
        usage: PathUse,
        export: Option<AssetPath<'_>>,
    ) -> Result<DisplayBinding<'a>, DisplayError> {
        if name.is_empty() {
            return Err(DisplayError::MissingName);
        }
        let metadata = self
            .metadata
            .get(&sprite_stem(name))
            .copied()
            .map(|entry| entry.ok_or_else(|| DisplayError::AmbiguousMetadata(name.to_owned())))
            .transpose()?;
        let scope = plist
            .filter(|name| !name.is_empty())
            .or_else(|| metadata.and_then(|entry| entry.plist))
            .map(|reference| {
                catalog
                    .resolve(reference)
                    .map_err(DisplayError::Reference)?
                    .ok_or_else(|| DisplayError::MissingAtlas(reference.to_owned()))
            })
            .transpose()?;
        let asset = match sprites
            .resolve(name, scope)
            .map_err(DisplayError::Reference)?
        {
            Some(sprite) => DisplayAsset::Atlas(sprite),
            None => {
                if let Some(export) = export
                    && export.relative().rsplit('/').next() == Some("chain.ExportJson")
                    && let Some(atlas) = catalog
                        .resolve("chain0.plist")
                        .map_err(DisplayError::Reference)?
                    && scope.is_none_or(|scope| scope == atlas)
                    && super::dynamic_frame_kind(export, atlas, name).is_some()
                {
                    return Err(DisplayError::Reference(ExportError::MissingSprite));
                }
                DisplayAsset::File(individual_image(catalog, name, usage)?)
            }
        };
        Ok(DisplayBinding {
            asset,
            pivot: metadata.map_or([0.5; 2], |entry| entry.pivot),
            declared_extent: metadata.map_or([None; 2], |entry| entry.extent),
        })
    }
}

fn individual_image<'a>(
    catalog: &Catalog<'a>,
    name: &str,
    usage: PathUse,
) -> Result<AssetPath<'a>, DisplayError> {
    let formats: &[&str] = match usage {
        PathUse::Runtime => &["png", "jpg"],
        PathUse::Authoring => &["png", "webp", "jpg", "jpeg"],
    };
    let stem = sprite_stem(name);
    if stem.is_empty() {
        return Err(DisplayError::MissingImage(name.to_owned()));
    }
    for ext in formats {
        let reference = format!("{stem}.{ext}");
        if let Some(path) = catalog
            .resolve(&reference)
            .map_err(DisplayError::Reference)?
        {
            return Ok(path);
        }
    }
    Err(DisplayError::MissingImage(name.to_owned()))
}

fn number(entry: &Value, field: &'static str) -> Result<Option<f64>, DisplayError> {
    entry
        .get(field)
        .map(|value| {
            value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or(DisplayError::InvalidMetadata(field))
        })
        .transpose()
}
