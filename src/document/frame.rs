use super::PreparedDocument;
use crate::button::ButtonVisual;
use crate::drawing::{DrawPatch, DrawPlan, Placement, Rect, Surface, frontmost_hit_path};
use crate::edit::{AssetRef, Kind};
use crate::geometry::Viewport;
use crate::input::{Hit, Target};
use crate::scroll::ScrollPosition;
use std::collections::{BTreeMap, BTreeSet};

pub struct FrameAsset<'a> {
    pub local_bounds: Rect,
    pub patches: &'a [DrawPatch],
    pub enabled: bool,
}

pub struct FrameState<'a> {
    pub visible: &'a BTreeSet<String>,
    pub scroll_positions: &'a BTreeMap<&'a str, ScrollPosition>,
    pub pressed: Option<&'a AssetRef>,
}

struct Entry<'a> {
    reference: &'a AssetRef,
    placement: Placement,
    patches: &'a [DrawPatch],
    enabled: bool,
}

pub struct SceneFrame<'a> {
    entries: Vec<Entry<'a>>,
}

impl PreparedDocument<'_> {
    /// Joins the Scene's authored order and runtime state to resolved texture geometry.
    pub fn frame<'a>(
        &'a self,
        assets: &'a BTreeMap<AssetRef, FrameAsset<'a>>,
        state: &FrameState<'_>,
    ) -> SceneFrame<'a> {
        let membership: BTreeMap<_, _> = self
            .scroll_groups
            .iter()
            .flat_map(|(&name, group)| {
                group
                    .members
                    .iter()
                    .map(move |&member| (member, (name, group.viewport.rect)))
            })
            .collect();
        let background = self
            .layout
            .nodes
            .keys()
            .find(|reference| reference.as_str() == "background.main");
        let entries = background
            .into_iter()
            .chain(&self.layout.layers)
            .filter(|reference| state.visible.contains(reference.as_str()))
            .filter_map(|reference| {
                let asset = assets.get(reference)?;
                let mut transform = *self.matrices.get(reference)?;
                let scroll_clip = membership.get(reference.as_str()).map(|&(group, clip)| {
                    if let Some(position) = state.scroll_positions.get(group) {
                        transform = position.move_content(transform);
                    }
                    clip
                });
                let draw = if reference.parts().0 == Kind::Button {
                    ButtonVisual::select(
                        state.pressed == Some(reference),
                        self.layout.nodes[reference].data["press_scale"].as_f64(),
                    )
                    .draw_transform(transform)
                    .unwrap_or(transform)
                } else {
                    transform
                };
                Some(Entry {
                    reference,
                    placement: Placement {
                        draw,
                        input: transform,
                        local_bounds: asset.local_bounds,
                        scroll_clip,
                        visible: true,
                        enabled: true,
                    },
                    patches: asset.patches,
                    enabled: asset.enabled,
                })
            })
            .collect();
        SceneFrame { entries }
    }
}

impl<'a> SceneFrame<'a> {
    pub fn draw(&self, view: Viewport, surface: Surface) -> Vec<(&'a AssetRef, DrawPlan)> {
        self.entries
            .iter()
            .filter_map(|entry| {
                entry
                    .placement
                    .draw_plan(view, surface, entry.patches)
                    .map(|plan| (entry.reference, plan))
            })
            .collect()
    }

    /// Retains disabled physical hits so they cannot trigger the background.
    pub fn hits(&self, view: Viewport, point: [f64; 2]) -> Vec<Hit<&'a AssetRef>> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let target = match entry.reference.parts().0 {
                    Kind::Button => Target::Button(entry.reference),
                    Kind::Toggle => Target::Toggle(entry.reference),
                    _ => return None,
                };
                entry.placement.hit(view, point).then_some(Hit {
                    target,
                    enabled: entry.enabled,
                })
            })
            .collect()
    }

    /// Applies the Tools preview's visual ordering to a sequence of pointer
    /// samples. The background is handled separately by the input adapter.
    pub fn frontmost_visual_path(
        &self,
        view: Viewport,
        points: &[[f64; 2]],
    ) -> Option<&'a AssetRef> {
        let visuals = self.entries.iter().filter_map(|entry| {
            (entry.reference.parts().0 != Kind::Background)
                .then_some((entry.reference, &entry.placement))
        });
        frontmost_hit_path(visuals, view, points)
    }
}
