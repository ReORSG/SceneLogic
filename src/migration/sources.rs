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

/// An authored record that may be migrated to a plist sprite.
pub struct GeneratedImage<'a> {
    pub pointer: String,
    pub record: &'a Value,
}

/// Enumerates generated images in the schema positions supported by rewriting.
pub fn generated_images(document: &Value) -> Result<Vec<GeneratedImage<'_>>, SourceRewriteError> {
    let mut records = Vec::new();
    if let Some(ui) = document["assets"]["ui"].as_object() {
        for (kind, assets) in ui {
            let registry = child("/assets/ui", kind);
            if let Some(assets) = assets.as_object() {
                for (name, asset) in assets {
                    visit_asset(asset, kind, &child(&registry, name), 0, &mut records)?;
                }
            }
        }
    }
    Ok(records)
}

/// Rewrites a copy of a Scene. The resolver receives the JSON pointer of the
/// image record, the original filename and its optional UV.
pub fn rewrite_generated_sources<'a>(
    document: &Value,
    mut resolve: impl FnMut(&str, &str, Option<UvRect>) -> Result<Source<'a>, MigrationError>,
) -> Result<Value, SourceRewriteError> {
    let mut next = document.clone();
    for GeneratedImage { pointer, .. } in generated_images(document)? {
        let record = next
            .pointer_mut(&pointer)
            .ok_or_else(|| problem(&pointer, SourceRewriteIssue::Unconverted))?;
        rewrite_image(record, &pointer, &mut resolve)?;
    }
    reject_unconverted(&next)?;
    Ok(next)
}

fn visit_asset<'a>(
    asset: &'a Value,
    kind: &str,
    pointer: &str,
    depth: usize,
    records: &mut Vec<GeneratedImage<'a>>,
) -> Result<(), SourceRewriteError> {
    if depth > MAX_EMBEDDED_DEPTH {
        return Err(problem(pointer, SourceRewriteIssue::TooDeep));
    }
    if kind == "image" {
        record_image(asset, pointer.to_owned(), records);
    }
    if matches!(kind, "button" | "toggle button")
        && let Some(states) = asset["state"].as_object()
    {
        for (state_name, state) in states {
            let pointer = child(&child(pointer, "state"), state_name);
            record_image(state, pointer.clone(), records);
            if kind == "button" {
                record_image(&state["repeat"], child(&pointer, "repeat"), records);
                if state["edge_layout"]["mode"] == "separate" {
                    record_image(
                        &state["edge_layout"]["right"],
                        format!("{pointer}/edge_layout/right"),
                        records,
                    );
                }
            }
        }
    }
    if let Some(events) = asset["events"].as_array() {
        for (index, event) in events.iter().enumerate() {
            if event["type"] == "show"
                && let Some(group) = event["asset"]["group"].as_str()
                && let Some(data) = event["asset"].get("data")
            {
                visit_asset(
                    data,
                    group,
                    &format!("{pointer}/events/{index}/asset/data"),
                    depth + 1,
                    records,
                )?;
            }
        }
    }
    Ok(())
}

fn record_image<'a>(record: &'a Value, pointer: String, records: &mut Vec<GeneratedImage<'a>>) {
    if record["file"].as_str().is_some_and(generated_path) {
        records.push(GeneratedImage { pointer, record });
    }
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
    if let Some((pointer, _)) = generated_references(document).next() {
        return Err(problem(&pointer, SourceRewriteIssue::Unconverted));
    }
    Ok(())
}

/// Finds generated file or plist references, including extension fields that
/// cannot be rewritten automatically.
pub fn generated_references(document: &Value) -> impl Iterator<Item = (String, &str)> {
    let mut pending = vec![(String::new(), document, false)];
    std::iter::from_fn(move || {
        while let Some((pointer, value, material_field)) = pending.pop() {
            if material_field && let Some(path) = value.as_str().filter(|path| generated_path(path))
            {
                return Some((pointer, path));
            }
            match value {
                Value::Object(fields) => pending.extend(fields.iter().rev().map(|(key, value)| {
                    (
                        child(&pointer, key),
                        value,
                        matches!(key.as_str(), "file" | "plist"),
                    )
                })),
                Value::Array(items) => pending.extend(
                    items
                        .iter()
                        .enumerate()
                        .rev()
                        .map(|(index, value)| (format!("{pointer}/{index}"), value, false)),
                ),
                _ => {}
            }
        }
        None
    })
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
