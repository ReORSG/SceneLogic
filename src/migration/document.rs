use super::CURRENT_SCENE_VERSION;
use crate::edit::{AssetRef, Kind};
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentUpgradeError {
    Json(String),
    Field(&'static str),
    Reference(String),
}

pub fn upgrade_document(text: &str) -> Result<(Value, bool), DocumentUpgradeError> {
    upgrade_document_with_limit(text, crate::json::MAX_JSON_BYTES)
}

pub fn upgrade_document_with_limit(
    text: &str,
    max_bytes: usize,
) -> Result<(Value, bool), DocumentUpgradeError> {
    let mut document =
        crate::json::parse_value_with_limit(text, max_bytes).map_err(DocumentUpgradeError::Json)?;
    if document["version"].as_u64() == Some(u64::from(CURRENT_SCENE_VERSION)) {
        return Ok((document, false));
    }
    if document["version"].as_u64() != Some(1) {
        return Err(DocumentUpgradeError::Field("version"));
    }

    let root = document
        .as_object_mut()
        .ok_or(DocumentUpgradeError::Field("version"))?;
    let needs_order = !root.contains_key("asset_order");
    let assets = object_field(root, "assets")?;
    let ui = object_field(assets, "ui")?;
    for key in ["image", "button"] {
        if !ui.get(key).is_some_and(Value::is_object) {
            return Err(DocumentUpgradeError::Field(key));
        }
    }
    for key in ["toggle button", "window"] {
        ensure_type(ui, key, Value::Object(Map::new()), Value::is_object)?;
    }
    for key in ["background", "bgm", "se", "animation"] {
        ensure_type(assets, key, Value::Object(Map::new()), Value::is_object)?;
    }
    for key in ["critical", "prefetch"] {
        ensure_type(root, key, Value::Array(Vec::new()), Value::is_array)?;
    }
    if needs_order {
        let original: LegacyScene = serde_json::from_str(text)
            .map_err(|error| DocumentUpgradeError::Json(error.to_string()))?;
        root.insert("asset_order".into(), Value::Array(original.order()?));
    }
    root.insert("version".into(), CURRENT_SCENE_VERSION.into());
    Ok((document, true))
}

fn object_field<'a>(
    object: &'a mut Map<String, Value>,
    key: &'static str,
) -> Result<&'a mut Map<String, Value>, DocumentUpgradeError> {
    object
        .get_mut(key)
        .and_then(Value::as_object_mut)
        .ok_or(DocumentUpgradeError::Field(key))
}

fn ensure_type(
    object: &mut Map<String, Value>,
    key: &'static str,
    default: Value,
    valid: impl Fn(&Value) -> bool,
) -> Result<(), DocumentUpgradeError> {
    let value = object.entry(key).or_insert(default);
    valid(value)
        .then_some(())
        .ok_or(DocumentUpgradeError::Field(key))
}

#[derive(Deserialize)]
struct LegacyScene {
    assets: LegacyAssets,
}

#[derive(Deserialize)]
struct LegacyAssets {
    ui: LegacyUi,
    #[serde(default)]
    animation: Keys,
}

#[derive(Deserialize)]
struct LegacyUi {
    image: Keys,
    button: Keys,
    #[serde(default, rename = "toggle button")]
    toggle: Keys,
    #[serde(default)]
    window: Keys,
}

impl LegacyScene {
    fn order(self) -> Result<Vec<Value>, DocumentUpgradeError> {
        let ui = self.assets.ui;
        [
            (Kind::Image, ui.image),
            (Kind::Button, ui.button),
            (Kind::Toggle, ui.toggle),
            (Kind::Window, ui.window),
            (Kind::Animation, self.assets.animation),
        ]
        .into_iter()
        .flat_map(|(kind, keys)| keys.0.into_iter().map(move |key| (kind, key)))
        .map(|(kind, key)| {
            AssetRef::new(kind, &key)
                .map(|reference| Value::String(reference.as_str().to_owned()))
                .ok_or(DocumentUpgradeError::Reference(key))
        })
        .collect()
    }
}

#[derive(Default)]
struct Keys(Vec<String>);

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyOrder;

        impl<'de> Visitor<'de> for KeyOrder {
            type Value = Keys;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an ordered asset registry")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Keys, M::Error> {
                // The original registry order determines the implicit v1 draw order.
                let mut keys = Vec::new();
                while let Some((key, IgnoredAny)) = map.next_entry::<String, IgnoredAny>()? {
                    keys.push(key);
                }
                Ok(Keys(keys))
            }
        }

        deserializer.deserialize_map(KeyOrder)
    }
}
