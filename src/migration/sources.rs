use super::{MigrationError, Source, generated_path};
use crate::asset::{AssetPath, ImageSource, PathUse};
use crate::document::uv_rect;
use crate::layout::MAX_EMBEDDED_DEPTH;
use crate::uv::UvRect;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRewriteIssue {
    MixedSource,
    InvalidUv,
    InvalidSource,
    TooDeep,
    Unconverted,
    Resolve(MigrationError),
}

#[derive(Debug, PartialEq, Eq)]
pub struct SourceRewriteError {
    pub pointer: String,
    pub issue: SourceRewriteIssue,
}

/// Rewrites a copy of a Scene. The resolver receives the JSON pointer of the
/// image record, the original filename and its optional UV.
pub fn rewrite_generated_sources<'a>(
    document: &Value,
    mut resolve: impl FnMut(&str, &str, Option<UvRect>) -> Result<Source<'a>, MigrationError>,
) -> Result<Value, SourceRewriteError> {
    let mut next = document.clone();
    if let Some(ui) = next
        .get_mut("assets")
        .and_then(|assets| assets.get_mut("ui"))
        .and_then(Value::as_object_mut)
    {
        for (kind, assets) in ui {
            let registry = child("/assets/ui", kind);
            if let Some(assets) = assets.as_object_mut() {
                for (name, asset) in assets {
                    visit_asset(asset, kind, &child(&registry, name), 0, &mut resolve)?;
                }
            }
        }
    }
    reject_unconverted(&next)?;
    Ok(next)
}

fn visit_asset<'a>(
    asset: &mut Value,
    kind: &str,
    pointer: &str,
    depth: usize,
    resolve: &mut impl FnMut(&str, &str, Option<UvRect>) -> Result<Source<'a>, MigrationError>,
) -> Result<(), SourceRewriteError> {
    if depth > MAX_EMBEDDED_DEPTH {
        return Err(problem(pointer, SourceRewriteIssue::TooDeep));
    }
    if kind == "image" {
        rewrite_image(asset, pointer, resolve)?;
    }
    if matches!(kind, "button" | "toggle button")
        && let Some(states) = asset.get_mut("state").and_then(Value::as_object_mut)
    {
        for (state_name, state) in states {
            let pointer = child(&child(pointer, "state"), state_name);
            rewrite_image(state, &pointer, resolve)?;
            if kind == "button" {
                if let Some(repeat) = state.get_mut("repeat") {
                    rewrite_image(repeat, &child(&pointer, "repeat"), resolve)?;
                }
                if let Some(edges) = state.get_mut("edge_layout")
                    && edges["mode"] == "separate"
                    && let Some(right) = edges.get_mut("right")
                {
                    rewrite_image(right, &format!("{pointer}/edge_layout/right"), resolve)?;
                }
            }
        }
    }
    if let Some(events) = asset.get_mut("events").and_then(Value::as_array_mut) {
        for (index, event) in events.iter_mut().enumerate() {
            if event["type"] == "show"
                && let Some(spec) = event.get_mut("asset").and_then(Value::as_object_mut)
                && let Some(group) = spec.get("group").and_then(Value::as_str).map(str::to_owned)
                && let Some(data) = spec.get_mut("data")
            {
                visit_asset(
                    data,
                    &group,
                    &format!("{pointer}/events/{index}/asset/data"),
                    depth + 1,
                    resolve,
                )?;
            }
        }
    }
    Ok(())
}

fn rewrite_image<'a>(
    value: &mut Value,
    pointer: &str,
    resolve: &mut impl FnMut(&str, &str, Option<UvRect>) -> Result<Source<'a>, MigrationError>,
) -> Result<(), SourceRewriteError> {
    let Some(record) = value.as_object_mut() else {
        return Ok(());
    };
    let Some(file) = record
        .get("file")
        .and_then(Value::as_str)
        .filter(|file| generated_path(file))
    else {
        return Ok(());
    };
    if record.contains_key("source") {
        return Err(problem(pointer, SourceRewriteIssue::MixedSource));
    }
    if !file
        .rsplit(['/', '\\'])
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("png"))
    {
        return Err(problem(
            pointer,
            SourceRewriteIssue::Resolve(MigrationError::NotGeneratedPng),
        ));
    }
    let uv = record
        .get("uv")
        .map(uv_rect)
        .transpose()
        .map_err(|_| problem(pointer, SourceRewriteIssue::InvalidUv))?;
    let source = resolve(pointer, file, uv)
        .map_err(|error| problem(pointer, SourceRewriteIssue::Resolve(error)))?;
    AssetPath::new(source.plist, PathUse::Authoring)
        .and_then(|path| ImageSource::plist(path, source.sprite, None))
        .map_err(|_| problem(pointer, SourceRewriteIssue::InvalidSource))?;
    record.remove("file");
    record.remove("uv");
    record.insert(
        "source".into(),
        json!({
            "type": "plist_sprite",
            "plist": source.plist,
            "sprite": source.sprite,
            "texture": if source.embedded { "embedded" } else { "external" }
        }),
    );
    Ok(())
}

fn reject_unconverted(document: &Value) -> Result<(), SourceRewriteError> {
    let mut pending = vec![(String::new(), document)];
    while let Some((pointer, value)) = pending.pop() {
        match value {
            Value::Object(fields) => {
                for (key, value) in fields {
                    let pointer = child(&pointer, key);
                    if matches!(key.as_str(), "file" | "plist")
                        && value.as_str().is_some_and(generated_path)
                    {
                        return Err(problem(&pointer, SourceRewriteIssue::Unconverted));
                    }
                    pending.push((pointer, value));
                }
            }
            Value::Array(items) => pending.extend(
                items
                    .iter()
                    .enumerate()
                    .map(|(index, value)| (format!("{pointer}/{index}"), value)),
            ),
            _ => {}
        }
    }
    Ok(())
}

fn child(pointer: &str, name: &str) -> String {
    format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"))
}

fn problem(pointer: &str, issue: SourceRewriteIssue) -> SourceRewriteError {
    SourceRewriteError {
        pointer: pointer.to_owned(),
        issue,
    }
}
