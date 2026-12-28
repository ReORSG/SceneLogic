use super::{MAX_NESTING, MAX_SAFE_INTEGER, Value};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Converts the XML adapter's element tree into the same values as binary plist.
/// The adapter has already parsed XML and decoded element text.
pub fn xml_tree(node: &Json) -> Result<Rc<Value>, &'static str> {
    element(node, 0)
}

fn element(node: &Json, depth: usize) -> Result<Rc<Value>, &'static str> {
    if depth >= MAX_NESTING {
        return Err("XML plist nesting limit exceeded");
    }
    let tag = node["tag"].as_str().ok_or("Invalid plist element")?;
    let text = node["text"].as_str().unwrap_or_default();
    let children = node["children"]
        .as_array()
        .ok_or("Invalid plist children")?;
    let value = match tag {
        "dict" => Value::Object(dictionary(children, depth + 1)?),
        "array" => Value::Array(
            children
                .iter()
                .map(|child| element(child, depth + 1))
                .collect::<Result<_, _>>()?,
        ),
        _ if !children.is_empty() => return Err("Invalid plist scalar children"),
        "string" => Value::String(text.to_owned()),
        "integer" => {
            let value = number(text)?;
            if value.fract() != 0.0 || value.abs() > MAX_SAFE_INTEGER as f64 {
                return Err("Invalid plist integer");
            }
            Value::Integer(value as i64)
        }
        "real" => Value::Real(number(text)?),
        "true" => Value::Boolean(true),
        "false" => Value::Boolean(false),
        "data" => Value::Data(base64(text)?),
        _ => return Err("Unsupported plist element"),
    };
    Ok(Rc::new(value))
}

fn dictionary(
    children: &[Json],
    depth: usize,
) -> Result<BTreeMap<String, Rc<Value>>, &'static str> {
    let (entries, remainder) = children.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("Invalid plist dictionary");
    }
    let particle = ["emitterType", "maxParticles", "particleLifespan"]
        .iter()
        .all(|name| entries.iter().any(|[key, _]| key["text"] == *name));
    let mut result = BTreeMap::new();
    let mut omitted = BTreeSet::new();
    for [key, item] in entries {
        let name = key["text"].as_str().ok_or("Invalid plist key")?;
        if key["tag"] != "key"
            || key["children"]
                .as_array()
                .is_none_or(|children| !children.is_empty())
            || result.contains_key(name)
            || omitted.contains(name)
        {
            return Err("Invalid plist key");
        }
        // Particle position comes from its owning display transform.
        // Some XML sources leave these unused legacy coordinates as NaN.
        if particle
            && matches!(name, "sourcePositionx" | "sourcePositiony")
            && item["tag"] == "real"
            && item["text"]
                .as_str()
                .is_some_and(|text| text.trim() == "NaN")
            && item["children"].as_array().is_some_and(Vec::is_empty)
        {
            omitted.insert(name);
        } else {
            result.insert(name.to_owned(), element(item, depth)?);
        }
    }
    Ok(result)
}

fn number(text: &str) -> Result<f64, &'static str> {
    let text = text.trim();
    let value = if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|_| "Invalid plist number")? as f64
    } else {
        text.parse::<f64>().map_err(|_| "Invalid plist number")?
    };
    value
        .is_finite()
        .then_some(value)
        .ok_or("Invalid plist number")
}

pub(crate) fn base64(text: &str) -> Result<Vec<u8>, &'static str> {
    let mut decoded = Vec::new();
    let mut accumulator = 0_u16;
    let mut bits = 0;
    let mut symbols = 0_usize;
    let mut padding = 0;
    for character in text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{feff}')
    {
        if character == '=' {
            padding += 1;
            if padding > 2 {
                return Err("Invalid base64 data");
            }
            continue;
        }
        if padding != 0 {
            return Err("Invalid base64 data");
        }
        let value = match character {
            'A'..='Z' => character as u16 - u16::from(b'A'),
            'a'..='z' => character as u16 - u16::from(b'a') + 26,
            '0'..='9' => character as u16 - u16::from(b'0') + 52,
            '+' => 62,
            '/' => 63,
            _ => return Err("Invalid base64 data"),
        };
        symbols += 1;
        // Each symbol contributes six bits. Every complete byte is emitted in input order.
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            decoded.push((accumulator >> bits) as u8);
            accumulator &= (1 << bits) - 1;
        }
    }
    if symbols % 4 == 1 || (padding != 0 && !(symbols + padding).is_multiple_of(4)) {
        return Err("Invalid base64 data");
    }
    Ok(decoded)
}
