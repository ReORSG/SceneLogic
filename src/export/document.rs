use super::{ExportError, Kind, MotionIndex, classify};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub enum ExportDocumentError<'a> {
    Encoding,
    Size,
    Json(String),
    Structure(ExportError),
    Field(&'static str),
    DuplicateArmature(&'a str),
    UnknownArmature(&'a str),
    DuplicateAnimation(&'a str),
    DuplicateAction(&'a str),
}

pub struct ExportDocument {
    kind: Kind,
    root: Value,
}

impl ExportDocument {
    pub fn parse(bytes: &[u8], max_bytes: usize) -> Result<Self, ExportDocumentError<'static>> {
        if bytes.len() > max_bytes {
            return Err(ExportDocumentError::Size);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| ExportDocumentError::Encoding)?;
        let root =
            crate::json::parse_value_with_limit(text.trim_start_matches('\u{feff}'), max_bytes)
                .map_err(ExportDocumentError::Json)?;
        Self::from_value(root)
    }

    /// Classifies an existing JSON value. Byte limits and duplicate keys must
    /// already have been checked by the caller at the JSON input boundary.
    pub fn from_value(root: Value) -> Result<Self, ExportDocumentError<'static>> {
        let kind = classify(
            root["armature_data"].is_array(),
            root["widgetTree"].is_object() || root["widgetTree"].is_array(),
        )
        .map_err(ExportDocumentError::Structure)?;
        Ok(Self { kind, root })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn raw(&self) -> &Value {
        &self.root
    }

    pub fn armature_motions(&self) -> Result<MotionIndex<'_>, ExportDocumentError<'_>> {
        if self.kind != Kind::Armature {
            return Err(ExportDocumentError::Field("armature_data"));
        }
        let mut owners = BTreeSet::new();
        for armature in list(&self.root, "armature_data")? {
            let name = name(armature)?;
            if !owners.insert(name) {
                return Err(ExportDocumentError::DuplicateArmature(name));
            }
        }
        let mut defined = BTreeSet::new();
        let mut motions = Vec::new();
        for animation in list(&self.root, "animation_data")? {
            let owner = name(animation)?;
            if !owners.contains(owner) {
                return Err(ExportDocumentError::UnknownArmature(owner));
            }
            if !defined.insert(owner) {
                return Err(ExportDocumentError::DuplicateAnimation(owner));
            }
            for motion in list(animation, "mov_data")? {
                motions.push((owner, name(motion)?));
            }
        }
        MotionIndex::new(motions).map_err(ExportDocumentError::Structure)
    }

    pub fn widget_actions(&self) -> Result<BTreeMap<&str, &Value>, ExportDocumentError<'_>> {
        if self.kind != Kind::Widget {
            return Err(ExportDocumentError::Field("widgetTree"));
        }
        let mut actions = BTreeMap::new();
        for action in list(&self.root["animation"], "actionlist")? {
            let name = name(action)?;
            if actions.insert(name, action).is_some() {
                return Err(ExportDocumentError::DuplicateAction(name));
            }
        }
        Ok(actions)
    }
}

fn list<'a>(data: &'a Value, field: &'static str) -> Result<&'a [Value], ExportDocumentError<'a>> {
    match &data[field] {
        Value::Null => Ok(&[]),
        Value::Array(values) => Ok(values),
        _ => Err(ExportDocumentError::Field(field)),
    }
}

fn name(data: &Value) -> Result<&str, ExportDocumentError<'_>> {
    data["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or(ExportDocumentError::Field("name"))
}
