use crate::fingerprint::Digest;
use crate::json;
use crate::transition::SceneName;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_SCENE_ID: u64 = (1 << 48) - 1;

/// Validate the canonical distribution path and derive the globally unique Scene name.
pub fn scene_path_name(path: &str) -> Option<SceneName<'_>> {
    scene_relative_name(path.strip_prefix("./assets/scene/")?)
}

pub fn scene_relative_name(relative: &str) -> Option<SceneName<'_>> {
    let (directory, file) = relative.rsplit_once('/').unwrap_or(("", relative));
    if relative.contains('/')
        && directory.split('/').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        })
    {
        return None;
    }
    SceneName::new(file.strip_suffix(".json")?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SceneId(u64);

impl SceneId {
    pub fn new(value: u64) -> Option<Self> {
        (1..=MAX_SCENE_ID).contains(&value).then_some(Self(value))
    }

    pub fn from_digest(digest: Digest) -> Option<Self> {
        // SceneID is the big-endian integer represented by the first six SHA-256 bytes.
        let mut bytes = [0; 8];
        bytes[2..].copy_from_slice(&digest[..6]);
        Self::new(u64::from_be_bytes(bytes))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexError<'a> {
    InvalidId(SceneName<'a>),
    IdMismatch(SceneName<'a>),
    DuplicateName(SceneName<'a>),
    Collision {
        first: SceneName<'a>,
        second: SceneName<'a>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct SceneIndex<'a> {
    by_name: BTreeMap<SceneName<'a>, SceneId>,
    by_id: BTreeMap<SceneId, SceneName<'a>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SceneIndexDocument {
    scenes: Vec<SceneIndexEntry>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SceneIndexEntry {
    scene_id: u64,
    scene_name: String,
    path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum IndexDocumentError<'a> {
    InvalidName(&'a str),
    InvalidPath(&'a str),
    InvalidIndex(IndexError<'a>),
}

impl SceneIndexDocument {
    pub fn parse(text: &str) -> Result<Self, String> {
        json::parse(text)
    }

    pub fn from_paths<'a>(
        paths: impl IntoIterator<Item = &'a str>,
        sha256: impl Fn(&[u8]) -> Digest,
    ) -> Result<Self, IndexDocumentError<'a>> {
        let mut by_name = BTreeMap::new();
        for path in paths {
            let name = scene_path_name(path).ok_or(IndexDocumentError::InvalidPath(path))?;
            if by_name.insert(name, path).is_some() {
                return Err(IndexDocumentError::InvalidIndex(IndexError::DuplicateName(
                    name,
                )));
            }
        }
        let index = SceneIndex::build(by_name.keys().copied(), sha256)
            .map_err(IndexDocumentError::InvalidIndex)?;
        Ok(Self {
            scenes: index
                .entries()
                .map(|(name, id)| SceneIndexEntry {
                    scene_id: id.value(),
                    scene_name: name.as_str().to_owned(),
                    path: by_name[&name].to_owned(),
                })
                .collect(),
        })
    }

    pub fn paths(&self) -> impl Iterator<Item = (&str, &str)> {
        self.scenes
            .iter()
            .map(|entry| (entry.scene_name.as_str(), entry.path.as_str()))
    }

    pub fn verify(
        &self,
        sha256: impl Fn(&[u8]) -> Digest,
    ) -> Result<SceneIndex<'_>, IndexDocumentError<'_>> {
        let entries = self.scenes.iter().map(|entry| {
            let name = SceneName::new(&entry.scene_name)
                .ok_or(IndexDocumentError::InvalidName(&entry.scene_name))?;
            if scene_path_name(&entry.path) != Some(name) {
                return Err(IndexDocumentError::InvalidPath(&entry.path));
            }
            Ok((name, entry.scene_id))
        });
        SceneIndex::verify(entries.collect::<Result<Vec<_>, _>>()?, sha256)
            .map_err(IndexDocumentError::InvalidIndex)
    }
}

impl<'a> SceneIndex<'a> {
    pub fn build(
        names: impl IntoIterator<Item = SceneName<'a>>,
        sha256: impl Fn(&[u8]) -> Digest,
    ) -> Result<Self, IndexError<'a>> {
        Self::from_digests(
            names
                .into_iter()
                .map(|name| (name, sha256(name.as_str().as_bytes()))),
        )
    }

    /// Build an index when the platform adapter already computed each digest.
    pub fn from_digests(
        entries: impl IntoIterator<Item = (SceneName<'a>, Digest)>,
    ) -> Result<Self, IndexError<'a>> {
        Self::collect(entries.into_iter().map(|(name, digest)| {
            let id = SceneId::from_digest(digest).ok_or(IndexError::InvalidId(name))?;
            Ok((name, id))
        }))
    }

    pub fn verify(
        entries: impl IntoIterator<Item = (SceneName<'a>, u64)>,
        sha256: impl Fn(&[u8]) -> Digest,
    ) -> Result<Self, IndexError<'a>> {
        Self::collect(entries.into_iter().map(|(name, value)| {
            let id = SceneId::new(value).ok_or(IndexError::InvalidId(name))?;
            if SceneId::from_digest(sha256(name.as_str().as_bytes())) != Some(id) {
                return Err(IndexError::IdMismatch(name));
            }
            Ok((name, id))
        }))
    }

    fn collect(
        entries: impl IntoIterator<Item = Result<(SceneName<'a>, SceneId), IndexError<'a>>>,
    ) -> Result<Self, IndexError<'a>> {
        let mut by_name = BTreeMap::new();
        let mut by_id = BTreeMap::new();
        for entry in entries {
            let (name, id) = entry?;
            if by_name.insert(name, id).is_some() {
                return Err(IndexError::DuplicateName(name));
            }
            if let Some(first) = by_id.insert(id, name) {
                return Err(IndexError::Collision {
                    first,
                    second: name,
                });
            }
        }
        Ok(Self { by_name, by_id })
    }

    pub fn name(&self, id: SceneId) -> Option<SceneName<'a>> {
        self.by_id.get(&id).copied()
    }

    pub fn id(&self, name: SceneName<'_>) -> Option<SceneId> {
        self.by_name.get(&name).copied()
    }

    pub fn entries(&self) -> impl Iterator<Item = (SceneName<'a>, SceneId)> + '_ {
        self.by_name.iter().map(|(&name, &id)| (name, id))
    }
}
