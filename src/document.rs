use crate::{json, migration::CURRENT_SCENE_VERSION, transition::SceneName};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

mod assembly;
mod asset_references;
mod bindings;
mod edit;
mod interaction;
mod runtime;

pub use assembly::*;
pub use asset_references::*;
pub use bindings::*;
pub use edit::{DocumentEditError, ImageState, ToggleGrouping, window_conversion_defaults};
pub use interaction::*;
pub use runtime::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    pub version: u32,
    pub scene: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay_options: Option<OverlayOptions>,
    pub assets: Assets,
    pub asset_order: Vec<String>,
    pub critical: Vec<String>,
    pub prefetch: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scroll_groups: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    pub bgm: BTreeMap<String, Value>,
    pub se: BTreeMap<String, Value>,
    pub background: BTreeMap<String, Value>,
    pub ui: Ui,
    pub animation: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub image: BTreeMap<String, Value>,
    pub button: BTreeMap<String, Value>,
    #[serde(rename = "toggle button")]
    pub toggle: BTreeMap<String, Value>,
    #[serde(
        rename = "cycle button",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub cycle: BTreeMap<String, Value>,
    pub window: BTreeMap<String, Value>,
}

impl SceneDocument {
    /// Checks fields used by formal Scene output.
    pub fn validate_formal_fields(&self) -> Result<(), String> {
        assembly::validate_references(self).map_err(|error| error.to_string())?;
        let layout = self.layout().map_err(|error| format!("{error:?}"))?;
        attached_text(&layout)
            .map_err(|error| format!("Invalid Scene attached text: {error:?}"))?;
        button_transitions(&layout)
            .map_err(|(reference, error)| format!("{}: {error:?}", reference.as_str()))?;
        if let Some(button) = self
            .assets
            .background
            .get("main")
            .and_then(|background| background.get("button"))
        {
            resolve_attached_effect(button, |name| self.assets.se.get(name))
                .map_err(|error| format!("background.main: {error:?}"))?;
        }
        Ok(())
    }

    /// Reads the wire envelope. Asset preparation is a separate validation step.
    pub fn parse(text: &str, expected_name: SceneName<'_>) -> Result<Self, String> {
        Self::from_value(json::parse_value(text)?, Some(expected_name.as_str()))
    }

    /// Validates an already decoded wire envelope, optionally against its
    /// expected catalogue name.
    pub fn from_value(value: Value, expected_name: Option<&str>) -> Result<Self, String> {
        validate_scene_asset_references(&value)?;
        Self::from_resolved_value(value, expected_name)
    }

    /// Internal layout/renderer input after the caller has resolved the wire identities.
    pub fn from_resolved_value(value: Value, expected_name: Option<&str>) -> Result<Self, String> {
        if value.get("overlay_options").is_some_and(|options| {
            options.is_null() || options.get("window_bounds").is_some_and(Value::is_null)
        }) {
            return Err("invalid overlay_options".into());
        }
        let document: Self = serde_json::from_value(value).map_err(|error| error.to_string())?;
        if document.version != CURRENT_SCENE_VERSION
            || SceneName::new(&document.scene).is_none()
            || expected_name.is_some_and(|name| name != document.scene)
        {
            return Err("scene version or name mismatch".into());
        }
        assembly::validate_references(&document).map_err(|error| error.to_string())?;
        Ok(document)
    }

    /// Serializes a parsed Scene for content identity. The caller supplies the
    /// authored scroll registry order because it determines overlapping input priority.
    pub fn canonical_bytes(&self, scroll_group_order: &[&str]) -> Result<Vec<u8>, String> {
        let names: BTreeSet<_> = scroll_group_order.iter().copied().collect();
        if names.len() != scroll_group_order.len()
            || !names
                .iter()
                .copied()
                .eq(self.scroll_groups.keys().map(String::as_str))
        {
            return Err("invalid scroll group order".into());
        }
        let scene = serde_json::to_value(self).map_err(|error| error.to_string())?;
        // Keep registry priority as an ordered array in the identity preimage.
        json::canonical_bytes(serde_json::json!([scene, scroll_group_order]))
            .map_err(|error| error.to_string())
    }
}
