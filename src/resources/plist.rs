use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

mod bytes;
mod xml;
pub use bytes::parse;
pub(crate) use xml::base64;
pub use xml::xml_tree;

const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
const MAX_NESTING: usize = 128;

#[derive(Debug, PartialEq)]
pub enum Value {
    Null,
    Boolean(bool),
    Integer(i64),
    Real(f64),
    Data(Vec<u8>),
    String(String),
    Array(Vec<Rc<Self>>),
    Object(BTreeMap<String, Rc<Self>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Atlas,
    Particle,
    Unsupported,
}

/// Classify the parsed root before attempting atlas or particle-specific reads.
pub fn kind(plist: &Value) -> Kind {
    let Value::Object(fields) = plist else {
        return Kind::Unsupported;
    };
    if matches!(
        fields.get("frames").map(AsRef::as_ref),
        Some(Value::Object(_) | Value::Array(_))
    ) {
        Kind::Atlas
    } else if ["emitterType", "maxParticles", "particleLifespan"]
        .iter()
        .all(|key| {
            fields
                .get(*key)
                .is_some_and(|value| !matches!(value.as_ref(), Value::Null))
        })
    {
        Kind::Particle
    } else {
        Kind::Unsupported
    }
}

struct Binary<'a> {
    data: &'a [u8],
    table: usize,
    count: usize,
    offset_size: usize,
    ref_size: usize,
    memo: BTreeMap<usize, (Rc<Value>, usize)>,
    heights: Vec<usize>,
    visiting: BTreeSet<usize>,
}
fn uint(data: &[u8], at: usize, size: usize) -> Result<u64, &'static str> {
    if !(1..=8).contains(&size) {
        return Err("Invalid plist integer bounds");
    }
    let end = at.checked_add(size).ok_or("Invalid plist integer bounds")?;
    let bytes = data.get(at..end).ok_or("Invalid plist integer bounds")?;
    let n = bytes.iter().fold(0u64, |n, b| (n << 8) | u64::from(*b));
    if n > MAX_SAFE_INTEGER {
        return Err("Plist integer exceeds safe range");
    }
    Ok(n)
}
impl Binary<'_> {
    fn require(&self, at: usize, size: usize) -> Result<&[u8], &'static str> {
        if at > self.table || size > self.table - at {
            return Err("Truncated plist object");
        }
        Ok(&self.data[at..at + size])
    }
    fn reference(&mut self, at: usize) -> Result<Rc<Value>, &'static str> {
        let id = usize::try_from(uint(self.data, at, self.ref_size)?)
            .map_err(|_| "Invalid plist reference")?;
        let (value, height) = self.parse(id)?;
        // A parent spans one level plus the deepest child, including shared subtrees.
        if let Some(parent) = self.heights.last_mut() {
            *parent = (*parent).max(1 + height);
        }
        Ok(value)
    }
    fn parse(&mut self, id: usize) -> Result<(Rc<Value>, usize), &'static str> {
        if let Some((value, height)) = self.memo.get(&id) {
            if self.visiting.len() + height > MAX_NESTING {
                return Err("Binary plist nesting limit exceeded");
            }
            return Ok((value.clone(), *height));
        }
        if self.visiting.len() == MAX_NESTING {
            return Err("Binary plist nesting limit exceeded");
        }
        if id >= self.count || !self.visiting.insert(id) {
            return Err("Invalid or cyclic plist reference");
        }
        let mut at = usize::try_from(uint(
            self.data,
            self.table + id * self.offset_size,
            self.offset_size,
        )?)
        .map_err(|_| "Invalid plist object offset")?;
        if at < 8 || at >= self.table {
            return Err("Invalid plist object offset");
        }
        let tag = self.data[at];
        at += 1;
        let kind = tag >> 4;
        let mut length = usize::from(tag & 15);
        if [4, 5, 6, 10, 13].contains(&kind) && length == 15 {
            let marker = self.require(at, 1)?[0];
            at += 1;
            if marker >> 4 != 1 {
                return Err("Invalid plist length");
            }
            let size = 1usize << (marker & 15);
            self.require(at, size)?;
            length =
                usize::try_from(uint(self.data, at, size)?).map_err(|_| "Invalid plist length")?;
            at += size;
        }
        self.heights.push(1);
        let value = Rc::new(self.value(kind, tag, at, length)?);
        self.visiting.remove(&id);
        let height = self.heights.pop().ok_or("Invalid plist nesting")?;
        self.memo.insert(id, (value.clone(), height));
        Ok((value, height))
    }
    fn value(
        &mut self,
        kind: u8,
        tag: u8,
        at: usize,
        length: usize,
    ) -> Result<Value, &'static str> {
        match kind {
            0 => match tag {
                0 => Ok(Value::Null),
                8 => Ok(Value::Boolean(false)),
                9 => Ok(Value::Boolean(true)),
                _ => Err("Unsupported plist scalar"),
            },
            1 => {
                let size = 1usize << length;
                let bytes = self.require(at, size)?;
                if size == 8 && bytes[0] >= 128 {
                    let n = i64::from_be_bytes(
                        bytes
                            .try_into()
                            .map_err(|_| "Invalid plist integer bounds")?,
                    );
                    if n < -(MAX_SAFE_INTEGER as i64) {
                        return Err("Plist integer out of range");
                    }
                    Ok(Value::Integer(n))
                } else {
                    Ok(Value::Integer(uint(self.data, at, size)? as i64))
                }
            }
            2 => {
                let bytes = self.require(at, 1usize << length)?;
                let n = match bytes.len() {
                    4 => f64::from(f32::from_be_bytes(
                        bytes.try_into().map_err(|_| "Unsupported plist real")?,
                    )),
                    8 => {
                        f64::from_be_bytes(bytes.try_into().map_err(|_| "Unsupported plist real")?)
                    }
                    _ => return Err("Unsupported plist real"),
                };
                if !n.is_finite() {
                    return Err("Nonfinite plist real");
                }
                Ok(Value::Real(n))
            }
            4 => Ok(Value::Data(self.require(at, length)?.to_vec())),
            5 => Ok(Value::String(
                std::str::from_utf8(self.require(at, length)?)
                    .map_err(|_| "Invalid plist string")?
                    .to_owned(),
            )),
            6 => {
                let bytes =
                    self.require(at, length.checked_mul(2).ok_or("Truncated plist object")?)?;
                let words = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_be_bytes(*b))
                    .collect::<Vec<_>>();
                Ok(Value::String(
                    String::from_utf16(&words).map_err(|_| "Invalid plist string")?,
                ))
            }
            10 => {
                self.require(
                    at,
                    length
                        .checked_mul(self.ref_size)
                        .ok_or("Truncated plist object")?,
                )?;
                (0..length)
                    .map(|i| self.reference(at + i * self.ref_size))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::Array)
            }
            13 => {
                self.require(
                    at,
                    length
                        .checked_mul(self.ref_size * 2)
                        .ok_or("Truncated plist object")?,
                )?;
                let mut map = BTreeMap::new();
                for i in 0..length {
                    let key = self.reference(at + i * self.ref_size)?;
                    let Value::String(key) = key.as_ref() else {
                        return Err("Invalid plist dictionary key");
                    };
                    if map.contains_key(key) {
                        return Err("Invalid plist dictionary key");
                    }
                    map.insert(
                        key.to_owned(),
                        self.reference(at + (length + i) * self.ref_size)?,
                    );
                }
                Ok(Value::Object(map))
            }
            _ => Err("Unsupported binary plist object"),
        }
    }
}
pub fn binary(data: &[u8]) -> Result<Rc<Value>, &'static str> {
    if data.len() < 40 || !data.starts_with(b"bplist00") {
        return Err("Invalid binary plist");
    }
    let trailer = data.len() - 32;
    let offset_size = usize::from(data[trailer + 6]);
    let ref_size = usize::from(data[trailer + 7]);
    let offset = |at| usize::try_from(uint(data, at, 8)?).map_err(|_| "Invalid plist trailer");
    let count = offset(trailer + 8)?;
    let root = offset(trailer + 16)?;
    let table = offset(trailer + 24)?;
    let end = count
        .checked_mul(offset_size)
        .and_then(|n| table.checked_add(n))
        .ok_or("Invalid plist trailer")?;
    if count == 0
        || root >= count
        || ![1, 2, 4, 8].contains(&ref_size)
        || ![1, 2, 4, 8].contains(&offset_size)
        || table < 8
        || end > trailer
    {
        return Err("Invalid plist trailer");
    }
    Binary {
        data,
        table,
        count,
        offset_size,
        ref_size,
        memo: BTreeMap::new(),
        heights: Vec::new(),
        visiting: BTreeSet::new(),
    }
    .parse(root)
    .map(|(value, _)| value)
}
