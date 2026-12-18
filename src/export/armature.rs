use super::{ExportDocument, Kind};
use crate::animation::{Bone, BonePose, Timeline, Transform, pose};
use serde_json::Value;
use std::collections::BTreeMap;

mod movement;
pub use movement::{ArmatureDraw, ArmatureMovement, ArmatureRenderPose, armature_duration};

#[derive(Debug, PartialEq, Eq)]
pub enum ArmatureError<'a> {
    InvalidField(&'static str),
    MissingArmature,
    DuplicateArmature(&'a str),
    DuplicateBone(&'a str),
    UnknownParent(&'a str),
    ParentCycle(&'a str),
    MissingMovement,
    Motion(super::ExportError),
    UnknownTimelineBone(&'a str),
    DuplicateTimeline(&'a str),
    Pose(crate::animation::AnimationError),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RestBone<'a> {
    pub name: &'a str,
    pub parent: Option<usize>,
    pub source_index: usize,
    pub rest: Transform,
    pub display: i32,
    pub z: f64,
    pub displays: Vec<ArmatureDisplay<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmatureDisplay<'a> {
    pub kind: u32,
    pub name: Option<&'a str>,
    pub plist: Option<&'a str>,
    pub skin: Transform,
}

pub struct Skeleton<'a> {
    pub name: &'a str,
    /// Parent-first order for pose evaluation. Source indices are retained for drawing.
    pub bones: Vec<RestBone<'a>>,
}

impl ExportDocument {
    pub fn skeleton(&self, name: &str) -> Result<Skeleton<'_>, ArmatureError<'_>> {
        if self.kind() != Kind::Armature {
            return Err(ArmatureError::InvalidField("armature_data"));
        }
        let mut selected = None;
        for record in list(self.raw(), "armature_data")? {
            let candidate = named(record)?;
            if candidate == name && selected.replace(record).is_some() {
                return Err(ArmatureError::DuplicateArmature(candidate));
            }
        }
        let selected = selected.ok_or(ArmatureError::MissingArmature)?;
        let records = list(selected, "bone_data")?;
        let mut names = BTreeMap::new();
        let mut bones = Vec::with_capacity(records.len());
        for (index, record) in records.iter().enumerate() {
            let name = named(record)?;
            if names.insert(name, index).is_some() {
                return Err(ArmatureError::DuplicateBone(name));
            }
            bones.push(rest_bone(record, name, index)?);
        }
        let parents = records
            .iter()
            .map(|record| parent(record, &names))
            .collect::<Result<Vec<_>, _>>()?;
        let order = ordered_bones(&bones, &parents)?;
        let mut indices = vec![0; order.len()];
        for (index, &source_index) in order.iter().enumerate() {
            indices[source_index] = index;
        }
        let bones = order
            .into_iter()
            .map(|index| RestBone {
                parent: parents[index].map(|parent| indices[parent]),
                ..bones[index].clone()
            })
            .collect();
        Ok(Skeleton {
            name: named(selected)?,
            bones,
        })
    }
}

impl Skeleton<'_> {
    pub fn rest_pose(&self) -> Result<Vec<BonePose>, ArmatureError<'_>> {
        let bones = self
            .bones
            .iter()
            .map(|bone| {
                Ok(Bone {
                    parent: bone.parent,
                    rest: bone.rest,
                    display: bone.display,
                    timeline: Timeline::new(&[]).map_err(ArmatureError::Pose)?,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        pose(&bones, 0).map_err(ArmatureError::Pose)
    }
}

fn ordered_bones<'a>(
    bones: &[RestBone<'a>],
    parents: &[Option<usize>],
) -> Result<Vec<usize>, ArmatureError<'a>> {
    let mut pending = vec![false; bones.len()];
    let mut visited = vec![false; bones.len()];
    let mut order = Vec::with_capacity(bones.len());
    let mut path = Vec::new();
    for start in 0..bones.len() {
        let mut current = Some(start);
        while let Some(index) = current {
            if visited[index] {
                break;
            }
            if pending[index] {
                return Err(ArmatureError::ParentCycle(bones[index].name));
            }
            pending[index] = true;
            path.push(index);
            current = parents[index];
        }
        while let Some(index) = path.pop() {
            pending[index] = false;
            visited[index] = true;
            order.push(index);
        }
    }
    Ok(order)
}

fn parent<'a>(
    record: &'a Value,
    names: &BTreeMap<&str, usize>,
) -> Result<Option<usize>, ArmatureError<'a>> {
    match &record["parent"] {
        Value::Null => Ok(None),
        Value::String(name) if name.is_empty() => Ok(None),
        Value::String(name) => names
            .get(name.as_str())
            .copied()
            .map(Some)
            .ok_or(ArmatureError::UnknownParent(name)),
        _ => Err(ArmatureError::InvalidField("parent")),
    }
}

fn rest_bone<'a>(
    record: &'a Value,
    name: &'a str,
    source_index: usize,
) -> Result<RestBone<'a>, ArmatureError<'a>> {
    let display = number(record, "dI", 0.0)?;
    if display.fract() != 0.0 || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&display) {
        return Err(ArmatureError::InvalidField("dI"));
    }
    Ok(RestBone {
        name,
        parent: None,
        source_index,
        rest: transform(record)?,
        display: display as i32,
        z: number(record, "z", 0.0)?,
        displays: list(record, "display_data")?
            .iter()
            .map(display_record)
            .collect::<Result<_, _>>()?,
    })
}

fn display_record(data: &Value) -> Result<ArmatureDisplay<'_>, ArmatureError<'_>> {
    if !data.is_object() {
        return Err(ArmatureError::InvalidField("display_data"));
    }
    let kind = number(data, "displayType", 0.0)?;
    if kind.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&kind) {
        return Err(ArmatureError::InvalidField("displayType"));
    }
    let mut skin = Transform::default();
    for (index, record) in list(data, "skin_data")?.iter().enumerate() {
        let parsed = transform(record)?;
        if index == 0 {
            skin = parsed;
        }
    }
    Ok(ArmatureDisplay {
        kind: kind as u32,
        name: data["name"].as_str(),
        plist: data["plist"].as_str().filter(|name| !name.is_empty()),
        skin,
    })
}

fn transform(record: &Value) -> Result<Transform, ArmatureError<'_>> {
    if !record.is_object() {
        return Err(ArmatureError::InvalidField("transform"));
    }
    Ok(Transform {
        position: [number(record, "x", 0.0)?, number(record, "y", 0.0)?],
        scale: [number(record, "cX", 1.0)?, number(record, "cY", 1.0)?],
        skew: [number(record, "kX", 0.0)?, number(record, "kY", 0.0)?],
    })
}

fn number<'a>(
    record: &'a Value,
    key: &'static str,
    fallback: f64,
) -> Result<f64, ArmatureError<'a>> {
    record.get(key).map_or(Ok(fallback), |value| {
        value
            .as_f64()
            .filter(|n| n.is_finite())
            .ok_or(ArmatureError::InvalidField(key))
    })
}

fn named(record: &Value) -> Result<&str, ArmatureError<'_>> {
    record["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or(ArmatureError::InvalidField("name"))
}

fn list<'a>(record: &'a Value, field: &'static str) -> Result<&'a [Value], ArmatureError<'a>> {
    match &record[field] {
        Value::Null => Ok(&[]),
        Value::Array(values) => Ok(values),
        _ => Err(ArmatureError::InvalidField(field)),
    }
}
