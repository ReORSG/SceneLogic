use super::PreparedDocument;
use crate::animation::{
    SpriteGeometry, blend_factors,
    particle::{GravityEmitter, Particle, ParticleError, owner_tint_bytes},
};
use crate::button::ButtonVisual;
use crate::drawing::{DrawPatch, DrawPlan, Placement, Rect, Surface, frontmost_hit_path};
use crate::edit::{AssetRef, Kind};
use crate::export::ArmatureDraw;
use crate::geometry::Viewport;
use crate::input::{Hit, Target};
use crate::scroll::ScrollPosition;
use crate::text::{Label, Raster};
use crate::uv::{TextureSize, UvRect};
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

#[derive(Clone, Copy)]
pub struct FrameLabel {
    pub raster: Raster,
    pub texture: u32,
}

#[derive(Clone, Copy)]
pub struct FrameAnimationPart {
    geometry: SpriteGeometry,
    tint: [f64; 4],
    blend: [u16; 2],
}

struct Entry<'a> {
    reference: &'a AssetRef,
    placement: Placement,
    patches: &'a [DrawPatch],
    enabled: bool,
    labels: &'a [Label<'a>],
    flip: [bool; 2],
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
                    .map(move |&member| (member, (name, group.viewport)))
            })
            .collect();
        let entries = self
            .layout
            .draw_order()
            .filter(|reference| state.visible.contains(reference.as_str()))
            .filter_map(|reference| {
                let asset = assets.get(reference)?;
                let data = self.layout.nodes[reference].data;
                let mut transform = *self.matrices.get(reference)?;
                let scroll_clip = membership
                    .get(reference.as_str())
                    .map(|&(group, viewport)| {
                        if let Some(position) = state
                            .scroll_positions
                            .get(group)
                            .and_then(|position| viewport.position(position.offset()))
                        {
                            transform = position.move_content(transform);
                        }
                        viewport.rect
                    });
                let draw = if reference.parts().0 == Kind::Button {
                    ButtonVisual::select(
                        state.pressed == Some(reference),
                        data["press_scale"].as_f64(),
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
                    labels: self.labels.get(reference).map_or(&[], Vec::as_slice),
                    flip: [data["flip_x"] == true, data["flip_y"] == true],
                })
            })
            .collect();
        SceneFrame { entries }
    }
}

impl<'a> SceneFrame<'a> {
    pub fn draw(&self, view: Viewport, surface: Surface) -> Vec<(&'a AssetRef, DrawPlan)> {
        self.draw_with_labels(view, surface, &BTreeMap::new())
    }

    /// Draws ready label textures immediately after their owners. Each raster
    /// slot corresponds to its index in the owner's authored text list.
    pub fn draw_with_labels(
        &self,
        view: Viewport,
        surface: Surface,
        rasters: &BTreeMap<AssetRef, Vec<Option<FrameLabel>>>,
    ) -> Vec<(&'a AssetRef, DrawPlan)> {
        self.draw_with_resources(view, surface, rasters, &BTreeMap::new())
    }

    /// Includes animation parts in their evaluated order at each owner's
    /// layer, then draws its attached labels. Parts use owner-local coordinates.
    pub fn draw_with_resources(
        &self,
        view: Viewport,
        surface: Surface,
        rasters: &BTreeMap<AssetRef, Vec<Option<FrameLabel>>>,
        animations: &BTreeMap<AssetRef, Vec<FrameAnimationPart>>,
    ) -> Vec<(&'a AssetRef, DrawPlan)> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let mut plan = entry.placement.draw_plan(view, surface, entry.patches)?;
                if entry.reference.parts().0 == Kind::Animation
                    && let Some(parts) = animations.get(entry.reference)
                {
                    plan.quads.extend(
                        parts
                            .iter()
                            .filter_map(|part| part.project(entry, view, surface)),
                    );
                }
                if let Some(ready) = rasters.get(entry.reference) {
                    for (label, raster) in entry.labels.iter().zip(ready) {
                        if let Some(raster) = raster {
                            append_label(&mut plan, entry, *label, *raster, view, surface);
                        }
                    }
                }
                Some((entry.reference, plan))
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

    /// Checks every sample against the captured control's input bounds.
    /// Other layers participate in capture selection, then the control owns the path.
    pub fn captured_control_path(
        &self,
        reference: &AssetRef,
        view: Viewport,
        points: &[[f64; 2]],
    ) -> bool {
        if !matches!(reference.parts().0, Kind::Button | Kind::Toggle) {
            return false;
        }
        let control = self
            .entries
            .iter()
            .find(|entry| entry.reference == reference && entry.enabled);
        frontmost_hit_path(
            control.into_iter().map(|entry| ((), &entry.placement)),
            view,
            points,
        )
        .is_some()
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

impl FrameAnimationPart {
    pub fn new(geometry: SpriteGeometry, tint: [f64; 4], blend: [u16; 2]) -> Option<Self> {
        if !tint.iter().all(|value| (0.0..=1.0).contains(value)) {
            return None;
        }
        let [source, destination] = blend.map(f64::from);
        Some(Self {
            geometry,
            tint,
            blend: blend_factors(source, destination)?,
        })
    }

    /// Binds a sampled emitter result in animation-local space to its texture.
    pub fn from_particle(
        particle: Particle,
        image: TextureSize,
        texture: u32,
        bone_tint: [u8; 4],
    ) -> Option<Self> {
        let geometry =
            SpriteGeometry::new(particle.matrix, image, [0.5; 2], 1.0, texture).ok()??;
        // Convert the composed 8-bit tint to unit channels for the renderer.
        let tint = particle
            .modulated_color(bone_tint)
            .map(|channel| f64::from(channel) / 255.0);
        Self::new(geometry, tint, particle.blend)
    }

    /// Converts an Armature particle display into ordered textured quads.
    pub fn from_particle_display(
        draw: ArmatureDraw<'_>,
        emitter: &GravityEmitter,
        image: TextureSize,
        texture: u32,
    ) -> Result<Vec<Self>, ParticleError> {
        let bone_tint = owner_tint_bytes(draw.tint);
        Ok(draw
            .particles(emitter, image.pixels())?
            .into_iter()
            .filter_map(|particle| Self::from_particle(particle, image, texture, bone_tint))
            .collect())
    }

    fn project(
        &self,
        owner: &Entry<'_>,
        view: Viewport,
        surface: Surface,
    ) -> Option<crate::drawing::Quad> {
        let draw = owner.placement.draw.compose(self.geometry.matrix);
        draw.unproject([0.0; 2])?;
        let mut quad = self
            .geometry
            .patch
            .project(view.surface_transform().compose(draw), surface);
        quad.tint = self.tint;
        quad.blend = self.blend;
        Some(quad)
    }
}

fn append_label(
    plan: &mut DrawPlan,
    entry: &Entry<'_>,
    label: Label<'_>,
    raster: FrameLabel,
    view: Viewport,
    surface: Surface,
) {
    if raster.raster.size.contains(&0) {
        return;
    }
    let label = label.placement(entry.placement.draw, entry.flip, raster.raster);
    let placement = Placement {
        draw: label.matrix,
        input: label.matrix,
        local_bounds: label.bounds,
        scroll_clip: entry.placement.scroll_clip,
        visible: true,
        enabled: false,
    };
    let patch = DrawPatch {
        texture: raster.texture,
        local: label.bounds,
        uv: UvRect::FULL,
        flip_x: false,
        repeat: None,
    };
    if let Some(label_plan) = placement.draw_plan(view, surface, &[patch]) {
        plan.quads.extend(label_plan.quads);
    }
}
