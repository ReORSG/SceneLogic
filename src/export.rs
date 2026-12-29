use crate::asset::{AssetPath, PathUse};
use std::collections::{BTreeMap, BTreeSet};

mod armature;
mod dependencies;
mod display;
mod document;
mod dynamic;
mod widget;
pub use armature::{
    ArmatureDisplay, ArmatureDraw, ArmatureError, ArmatureMovement, ArmatureRenderPose, RestBone,
    Skeleton, armature_duration,
};
pub use dependencies::{ExportDependencies, ExportDependency, ExportDependencyError};
pub use display::{DisplayAsset, DisplayBinding, DisplayError, DisplayResolver};
pub use document::{ExportDocument, ExportDocumentError};
pub use dynamic::{DynamicDisplayKind, DynamicSlot, dynamic_frame_kind, dynamic_slot};
pub use widget::{
    WidgetAction, WidgetBinding, WidgetLabel, WidgetModel, WidgetSourceError, WidgetTiming,
};

const RESOURCE_FOLDERS: &[&str] = &[
    "export",
    "exportjson",
    "json",
    "armature",
    "armatures",
    "animation",
    "animations",
    "res",
    "resources",
    "texture",
    "textures",
    "atlas",
    "atlases",
    "image",
    "images",
    "sprites",
    "assets",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Armature,
    Widget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportError {
    Unrecognized,
    AmbiguousKind,
    InvalidReference,
    AmbiguousDependency,
    MissingMotion,
    AmbiguousMotion,
    DuplicateMotion,
    MissingSprite,
    AmbiguousSprite,
}

pub fn classify(armature_data: bool, widget_tree: bool) -> Result<Kind, ExportError> {
    match (armature_data, widget_tree) {
        (true, false) => Ok(Kind::Armature),
        (false, true) => Ok(Kind::Widget),
        (true, true) => Err(ExportError::AmbiguousKind),
        (false, false) => Err(ExportError::Unrecognized),
    }
}

pub struct Catalog<'a> {
    canonical: BTreeMap<String, AssetPath<'a>>,
    tiers: [BTreeSet<String>; 3],
}

impl<'a> Catalog<'a> {
    pub fn new(
        base: AssetPath<'_>,
        paths: impl IntoIterator<Item = AssetPath<'a>>,
    ) -> Result<Self, ExportError> {
        let mut canonical = BTreeMap::new();
        let directory = base
            .relative()
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder);
        // A conventional directory directly under the asset root has the
        // asset root itself as its search parent.
        let (parent, leaf) = directory.rsplit_once('/').unwrap_or(("", directory));
        let parent = RESOURCE_FOLDERS
            .iter()
            .any(|name| name.eq_ignore_ascii_case(leaf))
            .then(|| folder_prefix(parent));
        let directory = folder_prefix(directory);
        let mut direct = BTreeSet::new();
        let mut peers = BTreeSet::new();
        if let Some(parent) = &parent {
            peers.insert(parent.clone());
        }
        for path in paths {
            if canonical.insert(path.key().into_owned(), path).is_some() {
                return Err(ExportError::AmbiguousDependency);
            }
            if let Some(folder) = child_folder(path, &directory) {
                direct.insert(folder);
            }
            if let Some(parent) = &parent
                && let Some(folder) = child_folder(path, parent)
                && folder != directory
            {
                peers.insert(folder);
            }
        }
        Ok(Self {
            canonical,
            tiers: [BTreeSet::from([directory]), direct, peers],
        })
    }

    pub fn resolve(&self, reference: &str) -> Result<Option<AssetPath<'a>>, ExportError> {
        let reference = reference.replace('\\', "/");
        let reference = reference.trim_start_matches("./");
        let full = format!("./assets/{reference}");
        AssetPath::new(&full, PathUse::Authoring).map_err(|_| ExportError::InvalidReference)?;
        let basename = reference
            .rsplit('/')
            .next()
            .ok_or(ExportError::InvalidReference)?;
        // Exact relative references have priority over a basename search.
        for fragment in [reference, basename] {
            for tier in &self.tiers {
                let mut found = None;
                for folder in tier {
                    let candidate = format!("./assets/{folder}{fragment}");
                    let Ok(candidate) = AssetPath::new(&candidate, PathUse::Authoring) else {
                        continue;
                    };
                    if let Some(&resolved) = self.canonical.get(candidate.key().as_ref()) {
                        if found.is_some_and(|current| current != resolved) {
                            return Err(ExportError::AmbiguousDependency);
                        }
                        found = Some(resolved);
                    }
                }
                if found.is_some() {
                    return Ok(found);
                }
            }
        }
        Ok(None)
    }
}

fn child_folder(path: AssetPath<'_>, parent: &str) -> Option<String> {
    let (child, _) = path.relative().strip_prefix(parent)?.split_once('/')?;
    Some(format!("{parent}{child}/"))
}

fn folder_prefix(folder: &str) -> String {
    if folder.is_empty() {
        String::new()
    } else {
        format!("{folder}/")
    }
}

pub fn default_armature_atlas(export: AssetPath<'_>) -> Result<String, ExportError> {
    let filename = export.relative().rsplit('/').next().unwrap_or_default();
    let (stem, extension) = filename
        .rsplit_once('.')
        .ok_or(ExportError::InvalidReference)?;
    if stem.is_empty() || !extension.eq_ignore_ascii_case("exportjson") {
        return Err(ExportError::InvalidReference);
    }
    let [atlas, _] = armature_companion_names(stem);
    Ok(atlas)
}

/// Default page names for an Armature export whose stem is known.
pub fn armature_companion_names(stem: &str) -> [String; 2] {
    [format!("{stem}0.plist"), format!("{stem}0.png")]
}

pub struct MotionIndex<'a> {
    entries: BTreeSet<(&'a str, &'a str)>,
}

impl<'a> MotionIndex<'a> {
    pub fn new(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, ExportError> {
        let mut index = BTreeSet::new();
        for (armature, motion) in entries {
            if armature.is_empty() || motion.is_empty() || !index.insert((armature, motion)) {
                return Err(ExportError::DuplicateMotion);
            }
        }
        Ok(Self { entries: index })
    }

    pub fn resolve(
        &self,
        armature: Option<&str>,
        motion: &str,
    ) -> Result<(&'a str, &'a str), ExportError> {
        let mut candidates = self
            .entries
            .iter()
            .copied()
            .filter(|&(owner, key)| key == motion && armature.is_none_or(|name| name == owner));
        let chosen = candidates.next().ok_or(ExportError::MissingMotion)?;
        if candidates.next().is_some() {
            return Err(ExportError::AmbiguousMotion);
        }
        Ok(chosen)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sprite<'a> {
    pub atlas: AssetPath<'a>,
    pub frame: &'a str,
}

pub struct SpriteIndex<'a>(BTreeMap<String, Vec<Sprite<'a>>>);

impl<'a> SpriteIndex<'a> {
    pub fn new(sprites: impl IntoIterator<Item = Sprite<'a>>) -> Self {
        let mut index: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for sprite in sprites {
            index
                .entry(sprite_stem(sprite.frame))
                .or_default()
                .push(sprite);
        }
        Self(index)
    }

    pub fn resolve(
        &self,
        name: &str,
        atlas: Option<AssetPath<'_>>,
    ) -> Result<Option<Sprite<'a>>, ExportError> {
        let stem = sprite_stem(name);
        if stem.is_empty() {
            return Err(ExportError::MissingSprite);
        }
        let mut matches = self
            .0
            .get(&stem)
            .into_iter()
            .flatten()
            .copied()
            .filter(|sprite| atlas.is_none_or(|atlas| atlas == sprite.atlas));
        match (matches.next(), matches.next()) {
            (Some(_), Some(_)) => Err(ExportError::AmbiguousSprite),
            (None, _) if atlas.is_some() => Err(ExportError::MissingSprite),
            (sprite, _) => Ok(sprite),
        }
    }
}

fn sprite_stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let base = base.to_lowercase();
    match base.rsplit_once('.') {
        Some((stem, ext)) if PathUse::Authoring.image_extensions().contains(&ext) => {
            stem.to_owned()
        }
        _ => base,
    }
}
