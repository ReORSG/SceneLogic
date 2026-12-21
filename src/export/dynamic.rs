use super::{DisplayError, Sprite};
use crate::asset::AssetPath;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicDisplayKind {
    CharacterImage,
    ChainCount,
    PlayerName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynamicSlot<'a> {
    pub bone: &'a str,
    pub kind: DynamicDisplayKind,
}

fn filename(path: AssetPath<'_>) -> &str {
    path.relative().rsplit('/').next().unwrap_or_default()
}

/// Only the exact resolved source filenames and original atlas frame name
/// authorize skipping sprite restoration.
pub fn dynamic_frame_kind(
    export: AssetPath<'_>,
    atlas: AssetPath<'_>,
    frame: &str,
) -> Option<DynamicDisplayKind> {
    if filename(export) != "chain.ExportJson" || filename(atlas) != "chain0.plist" {
        return None;
    }
    match frame {
        "card_n_0000.png" | "card_n_1018_3.png" => Some(DynamicDisplayKind::CharacterImage),
        "chain_f09.png" => Some(DynamicDisplayKind::ChainCount),
        "name_00.png" => Some(DynamicDisplayKind::PlayerName),
        _ => None,
    }
}

/// Resolve the content independently for every bone, even when several
/// bones share the same atlas frame.
pub fn dynamic_slot<'a>(
    export: AssetPath<'_>,
    sprite: Sprite<'_>,
    bone: &'a str,
) -> Result<Option<DynamicSlot<'a>>, DisplayError> {
    use DynamicDisplayKind::*;
    let Some(kind) = dynamic_frame_kind(export, sprite.atlas, sprite.frame) else {
        return Ok(None);
    };
    let expected = match bone {
        "card_n00" | "card_n01" | "card_n02" | "card_n03" => Some(CharacterImage),
        "font00_00001" | "font01_00001" | "font02_00001" | "font03_00001" => Some(ChainCount),
        "name00" | "name01" | "name02" | "name03" => Some(PlayerName),
        _ => None,
    };
    if expected != Some(kind) {
        return Err(DisplayError::InvalidDynamicBone(bone.to_owned()));
    }
    Ok(Some(DynamicSlot { bone, kind }))
}
