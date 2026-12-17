use crate::drawing::{Placement, Rect};
use crate::geometry::{Affine, Viewport};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_CENTER_COORDINATE: f64 = 1_000_000.0;
const MAX_GROUP_NAME_LENGTH: usize = 128;

pub(crate) fn valid_group_registry<'a>(mut names: impl ExactSizeIterator<Item = &'a str>) -> bool {
    names.len() <= crate::scene::MAX_SCROLL_GROUPS
        && names.all(|name| !name.is_empty() && name.chars().count() <= MAX_GROUP_NAME_LENGTH)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupCommand {
    Show,
    Hide,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError<'a> {
    UnknownGroup(&'a str),
    DuplicateGroup(&'a str),
    SelfReveal(&'a str),
}

pub fn apply_group_commands<'a>(
    visible: &BTreeMap<&'a str, bool>,
    overrides: &mut BTreeMap<&'a str, bool>,
    source_group: Option<&str>,
    commands: &[(&'a str, GroupCommand)],
) -> Result<(), CommandError<'a>> {
    let mut pending = BTreeMap::new();
    for &(group, command) in commands {
        let current = visible
            .get(group)
            .ok_or(CommandError::UnknownGroup(group))?;
        if source_group == Some(group) && command != GroupCommand::Hide {
            return Err(CommandError::SelfReveal(group));
        }
        let open = match command {
            GroupCommand::Show => true,
            GroupCommand::Hide => false,
            GroupCommand::Toggle => !current,
        };
        if pending.insert(group, open).is_some() {
            return Err(CommandError::DuplicateGroup(group));
        }
    }
    overrides.extend(pending);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewport {
    pub rect: Rect,
    pub axes: [bool; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollPosition([f64; 2]);

impl ScrollPosition {
    pub fn offset(self) -> [f64; 2] {
        self.0
    }

    pub fn move_content(self, mut matrix: Affine) -> Affine {
        // Scene translation for positive offset is (-x, +y).
        matrix.0[4] -= self.0[0];
        matrix.0[5] += self.0[1];
        matrix
    }
}

impl ScrollViewport {
    pub fn new(center: [f64; 2], size: [f64; 2], axes: [bool; 2]) -> Option<Self> {
        if !center.into_iter().all(|coordinate| {
            (-MAX_CENTER_COORDINATE..=MAX_CENTER_COORDINATE).contains(&coordinate)
        }) || !(1.0..=7680.0).contains(&size[0])
            || !(1.0..=4320.0).contains(&size[1])
        {
            return None;
        }
        // The Scene rectangle starts half an extent before the center on each axis.
        let origin = std::array::from_fn(|axis| center[axis] - size[axis] / 2.0);
        Some(Self {
            rect: Rect { origin, size },
            axes,
        })
    }

    pub fn position(self, offset: [f64; 2]) -> Option<ScrollPosition> {
        offset.into_iter().all(f64::is_finite).then(|| {
            ScrollPosition(std::array::from_fn(|axis| {
                if self.axes[axis] { offset[axis] } else { 0.0 }
            }))
        })
    }

    /// Applies the same viewport and offset to rendering and pointer input.
    pub fn place(self, mut placement: Placement, offset: [f64; 2]) -> Option<Placement> {
        let position = self.position(offset)?;
        placement.draw = position.move_content(placement.draw);
        placement.input = position.move_content(placement.input);
        placement.scroll_clip = Some(self.rect);
        Some(placement)
    }

    /// Inclusive logical offset bounds as `[[min_x, max_x], [min_y, max_y]]`.
    pub fn offset_limits(self, content: Option<Rect>) -> [[f64; 2]; 2] {
        let Some(content) = content else {
            return [[0.0; 2]; 2];
        };
        std::array::from_fn(|axis| {
            if !self.axes[axis] {
                return [0.0; 2];
            }
            // Translation range is [min(0, viewport far - content far),
            // max(0, viewport near - content near)].
            let near = self.rect.origin[axis] - content.origin[axis];
            let far = near + self.rect.size[axis] - content.size[axis];
            let minimum = far.min(0.0);
            let maximum = near.max(0.0);
            if axis == 0 {
                [-maximum, -minimum]
            } else {
                [minimum, maximum]
            }
        })
    }

    pub fn clamp(self, position: ScrollPosition, content: Option<Rect>) -> ScrollPosition {
        let limits = self.offset_limits(content);
        ScrollPosition(std::array::from_fn(|axis| {
            let [min, max] = limits[axis];
            if min == max {
                min
            } else {
                position.0[axis].clamp(min, max)
            }
        }))
    }

    pub fn move_offset(
        self,
        position: ScrollPosition,
        delta: [f64; 2],
        content: Option<Rect>,
    ) -> Option<ScrollPosition> {
        // Next offset = current offset + logical displacement, clamped to content.
        let next = self.position(std::array::from_fn(|axis| position.0[axis] + delta[axis]))?;
        Some(self.clamp(next, content))
    }

    pub fn wheel(
        self,
        position: ScrollPosition,
        view: Viewport,
        surface_delta: [f64; 2],
    ) -> Option<ScrollPosition> {
        if !view.scale.is_finite()
            || view.scale <= 0.0
            || !surface_delta.into_iter().all(f64::is_finite)
        {
            return None;
        }
        // Convert a surface wheel delta to logical offset by dividing by viewport scale.
        self.position(std::array::from_fn(|axis| {
            if self.axes[axis] {
                position.0[axis] + surface_delta[axis] / view.scale
            } else {
                0.0
            }
        }))
    }
}

/// Selects the last registered visible viewport containing the pointer.
pub fn last_scroll_target<T>(
    view: Viewport,
    point: [f64; 2],
    groups: impl DoubleEndedIterator<Item = (T, ScrollViewport)>,
) -> Option<T> {
    groups.rev().find_map(|(name, group)| {
        view.surface_clip(Some(group.rect))
            .filter(|clip| clip.contains(point))
            .map(|_| name)
    })
}

/// Converts DOM wheel input into logical offset independently of display scale.
pub fn wheel_delta(
    axes: [bool; 2],
    [dx, dy]: [f64; 2],
    mode: u32,
    shift: bool,
) -> Option<[f64; 2]> {
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    let vertical = axes[1];
    let horizontal = axes[0] && (shift || !vertical || (dy == 0.0 && dx != 0.0));
    if !horizontal && !vertical {
        return None;
    }
    let raw = if horizontal && dx != 0.0 { dx } else { dy };
    let pixels_per_unit = match mode {
        1 => 16.0,
        2 => crate::geometry::SCENE_HEIGHT,
        _ => 1.0,
    };
    // Logical displacement = clamp(pixel delta / 120, -3, 3) * 56.
    let delta = (raw * pixels_per_unit / 120.0).clamp(-3.0, 3.0) * 56.0;
    (delta != 0.0).then_some(if horizontal {
        [delta, 0.0]
    } else {
        [0.0, -delta]
    })
}

pub fn unique_scroll_target<'a>(
    view: Viewport,
    surface_point: [f64; 2],
    groups: &BTreeMap<&'a str, ScrollViewport>,
    visible: &BTreeMap<&str, bool>,
) -> Option<&'a str> {
    if !view.surface_clip(None)?.contains(surface_point) {
        return None;
    }
    let point = view.surface_to_scene(surface_point)?;
    let mut hits = groups
        .iter()
        .filter(|(name, group)| visible.get(**name) == Some(&true) && group.rect.contains(point));
    let (&name, _) = hits.next()?;
    hits.next().is_none().then_some(name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberError<'a> {
    Unknown(&'a str),
    Duplicate(&'a str),
}

pub fn membership_index<'a, 'groups>(
    assets: &BTreeSet<&str>,
    groups: impl IntoIterator<Item = (&'a str, &'groups [&'a str])>,
) -> Result<BTreeMap<&'a str, &'a str>, MemberError<'a>>
where
    'a: 'groups,
{
    let mut index = BTreeMap::new();
    for (group, members) in groups {
        for &member in members {
            if !assets.contains(member) {
                return Err(MemberError::Unknown(member));
            }
            if index.insert(member, group).is_some() {
                return Err(MemberError::Duplicate(member));
            }
        }
    }
    Ok(index)
}
