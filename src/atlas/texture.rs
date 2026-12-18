use super::{AtlasError, select_candidate};
use crate::asset::{AssetPath, PathUse, TextureStorage};
use crate::plist::{Value, base64};
use std::borrow::Cow;

#[derive(Debug, PartialEq, Eq)]
pub enum TextureError {
    StorageMismatch,
    EmbeddedMissing,
    InvalidEmbedded,
    InvalidReference,
    Lookup(AtlasError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleTextureError {
    InvalidParticle,
    MissingImage,
    InvalidImage,
}

/// Reads the explicitly declared texture field from a particle configuration.
pub fn particle_texture(plist: &Value) -> Result<Cow<'_, [u8]>, ParticleTextureError> {
    validate_particle_plist(plist)?;
    let data = get(plist, "textureImageData").ok_or(ParticleTextureError::MissingImage)?;
    embedded_bytes(data).map_err(|_| ParticleTextureError::InvalidImage)
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParticleTexture<'a> {
    Embedded(Cow<'a, [u8]>),
    External(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParticleSourceError {
    Texture(ParticleTextureError),
    InvalidReference,
}

/// Resolves the authored path without selecting a decoder from its extension.
/// The host may supply an explicitly chosen image before using textureFileName.
pub fn particle_texture_source<'a>(
    plist: &'a Value,
    path: AssetPath<'_>,
    explicit_image: Option<&str>,
    usage: PathUse,
) -> Result<ParticleTexture<'a>, ParticleSourceError> {
    match particle_texture(plist) {
        Ok(image) => return Ok(ParticleTexture::Embedded(image)),
        Err(ParticleTextureError::MissingImage) => {}
        Err(error) => return Err(ParticleSourceError::Texture(error)),
    }
    let name = if let Some(name) = explicit_image {
        name
    } else {
        match get(plist, "textureFileName") {
            Some(Value::String(name)) => name,
            None => {
                return Err(ParticleSourceError::Texture(
                    ParticleTextureError::MissingImage,
                ));
            }
            _ => return Err(ParticleSourceError::InvalidReference),
        }
    };
    particle_external_texture_path(path, name, usage).map(ParticleTexture::External)
}

/// Joins a particle image reference to its plist directory using the asset path rules.
pub fn particle_external_texture_path(
    path: AssetPath<'_>,
    name: &str,
    usage: PathUse,
) -> Result<String, ParticleSourceError> {
    let (directory, _) = atlas_location(path);
    let name = name.trim_start_matches("./");
    let image = if directory.is_empty() {
        format!("./assets/{name}")
    } else {
        format!("./assets/{directory}/{name}")
    };
    AssetPath::new(&image, usage).map_err(|_| ParticleSourceError::InvalidReference)?;
    Ok(image)
}

fn validate_particle_plist(plist: &Value) -> Result<(), ParticleTextureError> {
    if matches!(
        get(plist, "frames"),
        Some(Value::Object(_) | Value::Array(_))
    ) || !["emitterType", "maxParticles", "particleLifespan"]
        .iter()
        .all(|key| get(plist, key).is_some())
    {
        return Err(ParticleTextureError::InvalidParticle);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum AtlasTexture<'a> {
    Embedded(Cow<'a, [u8]>),
    External(ExternalTextures),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ExternalTextures {
    tiers: Vec<Vec<String>>,
}

impl ExternalTextures {
    pub fn tiers(&self) -> &[Vec<String>] {
        &self.tiers
    }

    /// Returns the lookup tiers accepted by the runtime material dictionary.
    pub fn runtime_tiers(&self) -> Vec<Vec<&str>> {
        self.tiers
            .iter()
            .map(|tier| {
                tier.iter()
                    .map(String::as_str)
                    .filter(|candidate| {
                        AssetPath::new(candidate, PathUse::Runtime)
                            .is_ok_and(AssetPath::runtime_dictionary)
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|tier| !tier.is_empty())
            .collect()
    }

    /// Appends authored page filenames together as the last lookup tier.
    pub fn with_page_names<'a>(
        mut self,
        atlas: AssetPath<'_>,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, TextureError> {
        let (directory, _) = atlas_location(atlas);
        let paths = names
            .into_iter()
            .map(|name| texture_path(directory, name))
            .collect::<Result<Vec<_>, _>>()?;
        if !paths.is_empty() {
            self.tiers.push(paths);
        }
        Ok(self)
    }

    /// The adapter returns permitted canonical paths for each logical reference.
    /// Equal canonical paths are treated as one candidate.
    pub fn select<T: Eq, I>(&self, mut lookup: impl FnMut(&str) -> I) -> Result<T, TextureError>
    where
        I: IntoIterator<Item = T>,
    {
        for tier in &self.tiers {
            match select_candidate(tier.iter().flat_map(|candidate| lookup(candidate))) {
                Ok(path) => return Ok(path),
                Err(AtlasError::TextureMissing) => {}
                Err(error) => return Err(TextureError::Lookup(error)),
            }
        }
        Err(TextureError::Lookup(AtlasError::TextureMissing))
    }
}

pub fn plist_texture<'a>(
    plist: &'a Value,
    path: AssetPath<'_>,
    storage: Option<TextureStorage>,
    explicit_image: Option<&str>,
    page_group: Option<&str>,
) -> Result<AtlasTexture<'a>, TextureError> {
    let metadata = get(plist, "metadata");
    let embedded = [metadata, Some(plist)]
        .into_iter()
        .flatten()
        .find_map(|object| {
            ["textureImageData", "textureData", "imageData"]
                .into_iter()
                .find_map(|key| get(object, key))
        });
    if let Some(embedded) = embedded {
        if storage == Some(TextureStorage::External) {
            return Err(TextureError::StorageMismatch);
        }
        return embedded_bytes(embedded).map(AtlasTexture::Embedded);
    }
    if storage == Some(TextureStorage::Embedded) {
        return Err(TextureError::EmbeddedMissing);
    }
    let (directory, filename) = atlas_location(path);
    let stem = filename
        .rsplit_once('.')
        .filter(|(_, ext)| ext.eq_ignore_ascii_case("plist"))
        .map(|(stem, _)| stem)
        .ok_or(TextureError::InvalidReference)?;
    let mut tiers = Vec::new();
    if let Some(name) = explicit_image {
        tiers.push(vec![texture_path(directory, name)?]);
    }
    if let Some(metadata) = metadata {
        for key in ["realTextureFileName", "textureFileName"] {
            if let Some(Value::String(name)) = get(metadata, key)
                && !name.is_empty()
                && let Ok(reference) = texture_reference(directory, name)
            {
                // Metadata is an optional lookup hint. An unsafe hint must
                // never be accessed, but authored same-name images remain valid.
                tiers.push(vec![reference]);
            }
        }
    }
    for name in std::iter::once(stem).chain(page_group) {
        tiers.push(
            ["png", "webp", "jpg", "jpeg"]
                .into_iter()
                .map(|ext| texture_path(directory, &format!("{name}.{ext}")))
                .collect::<Result<_, _>>()?,
        );
    }
    Ok(AtlasTexture::External(ExternalTextures { tiers }))
}

fn atlas_location(path: AssetPath<'_>) -> (&str, &str) {
    let relative = path.relative();
    relative.rsplit_once('/').unwrap_or(("", relative))
}

fn embedded_bytes(value: &Value) -> Result<Cow<'_, [u8]>, TextureError> {
    let bytes = match value {
        Value::Data(bytes) => Cow::Borrowed(bytes.as_slice()),
        Value::String(text) => Cow::Owned(base64(text).map_err(|_| TextureError::InvalidEmbedded)?),
        Value::Array(values) => Cow::Owned(
            values
                .iter()
                .map(|value| match value.as_ref() {
                    Value::Integer(byte) => {
                        u8::try_from(*byte).map_err(|_| TextureError::InvalidEmbedded)
                    }
                    _ => Err(TextureError::InvalidEmbedded),
                })
                .collect::<Result<_, _>>()?,
        ),
        _ => return Err(TextureError::InvalidEmbedded),
    };
    if bytes.is_empty() {
        return Err(TextureError::InvalidEmbedded);
    }
    Ok(bytes)
}

fn texture_path(directory: &str, name: &str) -> Result<String, TextureError> {
    let path = texture_reference(directory, name)?;
    let checked =
        AssetPath::new(&path, PathUse::Authoring).map_err(|_| TextureError::InvalidReference)?;
    if !checked.is_one_of(&["png", "webp", "jpg", "jpeg"]) {
        return Err(TextureError::InvalidReference);
    }
    Ok(path)
}

fn texture_reference(directory: &str, name: &str) -> Result<String, TextureError> {
    let name = name.trim_start_matches("./");
    let path = if directory.is_empty() {
        format!("./assets/{name}")
    } else {
        format!("./assets/{directory}/{name}")
    };
    AssetPath::new(&path, PathUse::Authoring).map_err(|_| TextureError::InvalidReference)?;
    Ok(path)
}

fn get<'a>(parent: &'a Value, key: &str) -> Option<&'a Value> {
    match parent {
        Value::Object(fields) => fields.get(key).map(AsRef::as_ref),
        _ => None,
    }
}
