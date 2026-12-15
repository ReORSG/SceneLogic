use super::{
    Candidate, Identity, MigrationError, Source, SourceRewriteError, choose_source,
    rewrite_generated_sources, source_identity,
};
use crate::fingerprint::Digest;
use crate::uv::TextureSize;
use serde_json::Value;

const MAX_PIXELS: u64 = 16_777_216;

/// Header for the legacy filename hash. Hosts can hash the header and decoded
/// pixels incrementally without passing the pixel buffer through the bridge.
pub fn legacy_rgba_header(size: TextureSize) -> String {
    let [width, height] = size.extent();
    // The legacy filename is the first sixteen bytes of SHA-256(ASCII("WxH:") || RGBA).
    format!("{width}x{height}:")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba<'a> {
    size: TextureSize,
    bytes: &'a [u8],
}

impl<'a> Rgba<'a> {
    pub fn new(size: TextureSize, bytes: &'a [u8]) -> Result<Self, MigrationError> {
        let [width, height] = size.extent();
        // An RGBA image has width * height pixels and four bytes per pixel.
        let pixels = (width as u64) * (height as u64);
        if pixels > MAX_PIXELS {
            return Err(MigrationError::PixelLimit);
        }
        if u64::try_from(bytes.len()).ok() != Some(pixels * 4) {
            return Err(MigrationError::InvalidPixels);
        }
        Ok(Self { size, bytes })
    }

    pub fn identity(self, mut sha256: impl FnMut(&[&[u8]]) -> Digest) -> Identity {
        Identity::Rgba {
            size: self.size,
            sha256: sha256(&[self.bytes]),
        }
    }

    pub fn candidate<'s>(
        self,
        source: Source<'s>,
        mut sha256: impl FnMut(&[&[u8]]) -> Digest,
    ) -> Candidate<'s> {
        let prefix = legacy_rgba_header(self.size);
        let digest = sha256(&[prefix.as_bytes(), self.bytes]);
        let mut legacy_identifier = [0; 16];
        legacy_identifier.copy_from_slice(&digest[..16]);
        Candidate {
            source,
            restored_size: self.size,
            rgba_sha256: sha256(&[self.bytes]),
            legacy_identifier: Some(legacy_identifier),
        }
    }
}

/// Resolves all legacy sources against exact candidate identities before
/// returning a replacement document. Only missing images use filename matching.
pub fn rewrite_matching_sources<'a, 'pixels>(
    document: &Value,
    candidates: &[Candidate<'a>],
    mut decoded: impl FnMut(&str) -> Result<Option<Rgba<'pixels>>, MigrationError>,
    mut explicit: impl FnMut(&str, &str) -> Option<Source<'a>>,
    mut sha256: impl FnMut(&[&[u8]]) -> Digest,
) -> Result<Value, SourceRewriteError> {
    rewrite_generated_sources(document, |pointer, file, uv| {
        let pixels = decoded(file)?.map(|rgba| (rgba.size, sha256(&[rgba.bytes])));
        let identity = source_identity(file, uv, pixels)?;
        choose_source(identity, candidates, explicit(pointer, file))
    })
}
