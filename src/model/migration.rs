use serde_json::Value;

pub const CURRENT_SCENE_VERSION: u32 = 2;

pub fn generated_path(path: &str) -> bool {
    path.split(['/', '\\']).any(|segment| {
        segment.eq_ignore_ascii_case("scene_generated")
            || segment.eq_ignore_ascii_case(".scene_generated")
    })
}

/// Finds generated file or plist references, including extension fields, for rejection during current Scene validation.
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
