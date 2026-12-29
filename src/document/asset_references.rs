use crate::asset::{AssetPath, PathUse};
use serde_json::{Value, json};

/// Stable Scene wire identity. Directory indices and resolved paths are never serialized here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileReference<'a> {
    pub name: &'a str,
    pub sha256: &'a str,
}

impl<'a> FileReference<'a> {
    pub fn new(name: &'a str, sha256: &'a str) -> Result<Self, String> {
        let (stem, suffix) = name.rsplit_once('.').ok_or("Invalid asset filename")?;
        if stem.is_empty()
            || suffix.is_empty()
            || !suffix.bytes().all(|b| b.is_ascii_alphanumeric())
            || name.contains(['/', '\\', ':', '?', '#', '%'])
            || name.chars().any(char::is_control)
        {
            return Err("Invalid asset filename".into());
        }
        if sha256.len() != 64
            || !sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("Invalid asset SHA-256".into());
        }
        Ok(Self { name, sha256 })
    }

    pub fn parse(value: &'a Value) -> Result<Self, String> {
        let object = value
            .as_object()
            .filter(|object| object.len() == 2)
            .ok_or("Asset reference must contain name and sha256")?;
        Self::new(
            object
                .get("name")
                .and_then(Value::as_str)
                .ok_or("Missing asset name")?,
            object
                .get("sha256")
                .and_then(Value::as_str)
                .ok_or("Missing asset SHA-256")?,
        )
    }

    pub fn to_value(self) -> Value {
        json!({"name":self.name,"sha256":self.sha256})
    }
}

#[derive(Clone, Copy)]
enum Scope {
    Assets,
    Ui,
    Registry,
    Data,
}

impl Scope {
    // Registry keys are user-defined names, even when named "file" or "plist".
    fn child(self, key: &str) -> Self {
        match self {
            Self::Assets if key == "ui" => Self::Ui,
            Self::Assets | Self::Ui => Self::Registry,
            Self::Registry | Self::Data => Self::Data,
        }
    }

    fn is_reference(self, key: &str) -> bool {
        matches!(self, Self::Data) && matches!(key, "file" | "plist")
    }
}

fn visit<'a>(
    value: &'a Value,
    scope: Scope,
    check: &mut impl FnMut(&'a Value) -> Result<(), String>,
) -> Result<(), String> {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                if scope.is_reference(key) {
                    check(child)?;
                } else {
                    visit(child, scope.child(key), check)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                visit(item, scope, check)?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl super::SceneDocument {
    /// Collects dictionary identities without resolving or accessing local material.
    pub fn declared_file_references(
        &self,
    ) -> Result<std::collections::BTreeSet<FileReference<'_>>, String> {
        let layout = self.layout().map_err(|error| format!("{error:?}"))?;
        let mut references = std::collections::BTreeSet::new();
        for node in layout.nodes.values() {
            visit(node.data, Scope::Data, &mut |value| {
                references.insert(FileReference::parse(value)?);
                Ok(())
            })?;
        }
        Ok(references)
    }
}

fn map(
    value: &mut Value,
    scope: Scope,
    convert: &mut impl FnMut(&Value) -> Result<Option<Value>, String>,
) -> Result<(), String> {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                if scope.is_reference(key) {
                    if let Some(replacement) = convert(child)? {
                        *child = replacement;
                    }
                } else {
                    map(child, scope.child(key), convert)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                map(item, scope, convert)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Checks the formal wire even when the source file is unavailable locally.
pub fn validate_scene_asset_references(value: &Value) -> Result<(), String> {
    if value["assets"]["background"]
        .as_object()
        .is_some_and(|backgrounds| {
            backgrounds
                .values()
                .any(|background| background.get("sha256").is_some())
        })
    {
        return Err("Background SHA-256 belongs inside its file reference".into());
    }
    visit(&value["assets"], Scope::Assets, &mut |reference| {
        FileReference::parse(reference).map(|_| ())
    })
}

/// Projects verified wire references into ephemeral runtime paths. If resolution
/// fails, keeping the reference lets the editor display an individual missing asset.
pub fn resolve_scene_asset_references(
    value: &mut Value,
    mut resolve: impl FnMut(FileReference<'_>) -> Result<Option<String>, String>,
) -> Result<(), String> {
    validate_scene_asset_references(value)?;
    map(&mut value["assets"], Scope::Assets, &mut |value| {
        let reference = FileReference::parse(value)?;
        let Some(path) = resolve(reference)? else {
            return Ok(None);
        };
        let resolved = AssetPath::new(&path, PathUse::Authoring)
            .map_err(|error| format!("Invalid resolved asset path: {error:?}"))?;
        if !resolved
            .relative()
            .rsplit('/')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(reference.name))
        {
            return Err("Resolved filename does not match Scene reference".into());
        }
        Ok(Some(Value::String(path)))
    })
}

/// Encodes an editor's ephemeral selected paths as stable wire references. The
/// caller provides the original bytes' digest, never a generated image digest.
pub fn encode_scene_asset_references(
    value: &mut Value,
    mut digest: impl FnMut(AssetPath<'_>) -> Result<String, String>,
) -> Result<(), String> {
    if let Some(backgrounds) = value["assets"]["background"].as_object_mut() {
        for background in backgrounds.values_mut() {
            if let Some(object) = background.as_object_mut() {
                object.remove("sha256");
            }
        }
    }
    map(&mut value["assets"], Scope::Assets, &mut |value| {
        let Some(path) = value.as_str() else {
            return FileReference::parse(value).map(|_| None);
        };
        let path = AssetPath::new(path, PathUse::Authoring)
            .map_err(|error| format!("Invalid selected asset path: {error:?}"))?;
        let name = path
            .relative()
            .rsplit('/')
            .next()
            .ok_or("Invalid asset filename")?;
        let sha256 = digest(path)?;
        FileReference::new(name, &sha256).map(|reference| Some(reference.to_value()))
    })?;
    validate_scene_asset_references(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::SceneDocument;

    #[test]
    fn wire_references_survive_directory_changes_and_reject_old_strings() {
        let hash = "a".repeat(64);
        let mut scene = json!({"version":2,"scene":"sample","assets":{"bgm":{},"se":{},"background":{},"animation":{},"ui":{"image":{"icon":{"file":{"name":"icon.png","sha256":hash},"uv":{"u0":0,"v0":0,"u1":1,"v1":1}}},"button":{},"toggle button":{},"window":{}}},"asset_order":[],"critical":[],"prefetch":[]});
        let original = scene.clone();
        assert!(SceneDocument::from_value(scene.clone(), None).is_ok());
        resolve_scene_asset_references(&mut scene, |_| Ok(None)).unwrap();
        encode_scene_asset_references(&mut scene, |_| panic!("reference already has a digest"))
            .unwrap();
        assert_eq!(scene, original);
        resolve_scene_asset_references(&mut scene, |reference| {
            assert_eq!(reference.name, "icon.png");
            Ok(Some("./assets/new_directory/icon.png".into()))
        })
        .unwrap();
        assert!(SceneDocument::from_value(scene.clone(), None).is_err());
        encode_scene_asset_references(&mut scene, |_| Ok(hash.clone())).unwrap();
        assert_eq!(scene, original);
        scene["assets"]["ui"]["image"]["icon"]["file"]
            .as_object_mut()
            .unwrap()
            .remove("sha256");
        assert!(SceneDocument::from_value(scene, None).is_err());
    }
}
