use crate::edit::AssetRef;
use crate::uv::{TextureSize, UvRect};

mod document;
mod pixels;
mod sources;
pub use document::{DocumentUpgradeError, upgrade_document, upgrade_document_with_limit};
pub use pixels::{Rgba, legacy_rgba_header, rewrite_matching_sources};
pub use sources::{
    GeneratedImage, SourceRewriteError, SourceRewriteIssue, generated_images, generated_references,
    rewrite_generated_sources,
};

pub const CURRENT_SCENE_VERSION: u32 = 2;

pub fn generated_path(path: &str) -> bool {
    path.split(['/', '\\']).any(|segment| {
        segment.eq_ignore_ascii_case("scene_generated")
            || segment.eq_ignore_ascii_case(".scene_generated")
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationError {
    UnsupportedVersion,
    NotGeneratedPng,
    PartialUv,
    MissingLegacyIdentifier,
    NoCandidate,
    AmbiguousCandidate,
    InvalidChoice,
    InvalidPixels,
    PixelLimit,
}

pub struct SceneHeader {
    pub version: u32,
    pub asset_order: Option<Vec<AssetRef>>,
    pub critical: Option<Vec<AssetRef>>,
    pub prefetch: Option<Vec<AssetRef>>,
}

impl SceneHeader {
    /// The supplied order follows the original v1 category and insertion order.
    pub fn upgrade(
        &mut self,
        legacy_order: impl FnOnce() -> Vec<AssetRef>,
    ) -> Result<bool, MigrationError> {
        match self.version {
            CURRENT_SCENE_VERSION => Ok(false),
            1 => {
                self.asset_order.get_or_insert_with(legacy_order);
                self.critical.get_or_insert_with(Vec::new);
                self.prefetch.get_or_insert_with(Vec::new);
                self.version = CURRENT_SCENE_VERSION;
                Ok(true)
            }
            _ => Err(MigrationError::UnsupportedVersion),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    Rgba { size: TextureSize, sha256: [u8; 32] },
    LegacyFilename([u8; 16]),
}

pub fn parse_legacy_identifier(hex: &str) -> Result<[u8; 16], MigrationError> {
    if hex.len() != 32 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(MigrationError::MissingLegacyIdentifier);
    }
    let mut id = [0; 16];
    for (index, byte) in id.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
            .map_err(|_| MigrationError::MissingLegacyIdentifier)?;
    }
    Ok(id)
}

pub fn source_identity(
    path: &str,
    uv: Option<UvRect>,
    decoded: Option<(TextureSize, [u8; 32])>,
) -> Result<Identity, MigrationError> {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .ok_or(MigrationError::NotGeneratedPng)?;
    let (stem, extension) = name
        .rsplit_once('.')
        .ok_or(MigrationError::NotGeneratedPng)?;
    if !generated_path(path) || !extension.eq_ignore_ascii_case("png") {
        return Err(MigrationError::NotGeneratedPng);
    }
    let uv = uv.unwrap_or(UvRect::FULL);
    if let Some((size, sha256)) = decoded {
        if uv.pixels(size) != UvRect::FULL.pixels(size) {
            return Err(MigrationError::PartialUv);
        }
        return Ok(Identity::Rgba { size, sha256 });
    }
    if uv != UvRect::FULL {
        return Err(MigrationError::PartialUv);
    }
    parse_legacy_identifier(stem).map(Identity::LegacyFilename)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source<'a> {
    pub plist: &'a str,
    pub sprite: &'a str,
    pub embedded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub source: Source<'a>,
    pub restored_size: TextureSize,
    pub rgba_sha256: [u8; 32],
    pub legacy_identifier: Option<[u8; 16]>,
}

pub fn choose_source<'a>(
    identity: Identity,
    candidates: &[Candidate<'a>],
    explicit: Option<Source<'a>>,
) -> Result<Source<'a>, MigrationError> {
    let mut matches = candidates.iter().filter(|candidate| match identity {
        Identity::Rgba { size, sha256 } => {
            candidate.restored_size == size && candidate.rgba_sha256 == sha256
        }
        Identity::LegacyFilename(identifier) => candidate.legacy_identifier == Some(identifier),
    });
    if let Some(choice) = explicit {
        return matches
            .any(|candidate| candidate.source == choice)
            .then_some(choice)
            .ok_or(MigrationError::InvalidChoice);
    }
    let first = matches.next().ok_or(MigrationError::NoCandidate)?;
    if matches.any(|candidate| candidate.source != first.source) {
        return Err(MigrationError::AmbiguousCandidate);
    }
    Ok(first.source)
}
