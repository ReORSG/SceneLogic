use crate::asset::{AssetPath, ImageSource};
use crate::bindings::{Control, Controls, InteractiveKind};
use crate::edit::{AssetRef, Kind};
use crate::geometry::Affine;
use crate::layout::{Definition, LayoutError, SceneLayout};
use crate::loading::{Binding, Dependency, Plan, PlanError, Priority, Role, Stage};
use crate::migration::CURRENT_SCENE_VERSION;
use crate::scroll::{ScrollViewport, membership_index};
use crate::text::{Label, MAX_OWNER_LABELS, MAX_SCENE_LABELS};
use crate::transition::{SceneName, Ticket, Transition};
use crate::visibility::{Graph, Node, Toggle};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_SCROLL_GROUPS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub position: [f64; 2],
    pub scale: [f64; 2],
    pub radians: f64,
    pub flip: [bool; 2],
}

impl Placement {
    pub fn matrix(self, scale_in_geometry: bool) -> Option<Affine> {
        if !self
            .position
            .iter()
            .chain(&self.scale)
            .all(|value| value.is_finite())
            || !self.radians.is_finite()
        {
            return None;
        }
        let scale = if scale_in_geometry {
            [1.0; 2]
        } else {
            self.scale
        };
        Some(Affine::placement(
            self.position,
            scale,
            self.radians,
            self.flip,
        ))
    }
}

#[derive(Clone, Copy)]
pub enum Source<'a> {
    Image(ImageSource<'a>),
    Button {
        idle: ImageSource<'a>,
        pressed: ImageSource<'a>,
        transition: Option<Transition<'a>>,
    },
    Toggle {
        off: ImageSource<'a>,
        on: ImageSource<'a>,
        state: Toggle<'a>,
    },
    Window {
        image: AssetPath<'a>,
        geometry: crate::window::Window,
    },
    Animation {
        export: AssetPath<'a>,
        action: &'a str,
    },
    Background(AssetPath<'a>),
    Bgm(AssetPath<'a>),
    Se(AssetPath<'a>),
}

impl Source<'_> {
    fn kind(&self) -> Kind {
        match self {
            Self::Image(_) => Kind::Image,
            Self::Button { .. } => Kind::Button,
            Self::Toggle { .. } => Kind::Toggle,
            Self::Window { .. } => Kind::Window,
            Self::Animation { .. } => Kind::Animation,
            Self::Background(_) => Kind::Background,
            Self::Bgm(_) => Kind::Bgm,
            Self::Se(_) => Kind::Se,
        }
    }
}

pub struct Asset<'a> {
    pub placement: Option<Placement>,
    pub source: Source<'a>,
    pub labels: &'a [Label<'a>],
    pub se: Option<&'a str>,
}

pub struct ScrollGroup<'a> {
    pub viewport: ScrollViewport,
    pub members: &'a [&'a str],
}

pub struct Scene<'a> {
    pub version: u32,
    pub name: SceneName<'a>,
    pub roots: &'a [Definition<'a, Asset<'a>>],
    pub asset_order: &'a [AssetRef],
    pub critical: &'a [AssetRef],
    pub prefetch: &'a [AssetRef],
    pub scroll_groups: BTreeMap<&'a str, ScrollGroup<'a>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneError {
    Version,
    Layout(LayoutError),
    AssetKind(AssetRef),
    Placement(AssetRef),
    AssetFormat(AssetRef),
    Labels(AssetRef),
    Sound(AssetRef),
    ScrollGroups,
    ScrollMember(String),
    Visibility(String),
}

pub struct Prepared<'a> {
    pub name: SceneName<'a>,
    pub layout: SceneLayout<'a, Asset<'a>>,
    pub matrices: BTreeMap<AssetRef, Affine>,
    pub visible: BTreeSet<String>,
    pub visible_groups: BTreeMap<String, bool>,
}

impl Prepared<'_> {
    pub fn controls(&self) -> Controls<'_> {
        Controls::new(self.layout.nodes.iter().filter_map(|(reference, node)| {
            let (kind, has_transition) = match node.data.source {
                Source::Button { transition, .. } => {
                    (InteractiveKind::Button, transition.is_some())
                }
                Source::Toggle { .. } => (InteractiveKind::Toggle, false),
                _ => return None,
            };
            Some(Control {
                name: reference.parts().1,
                kind,
                root: node.owner.is_none(),
                has_transition,
            })
        }))
    }

    pub fn load_plan<'p>(
        &'p self,
        ticket: Ticket<'p>,
        stage: Stage,
        visible: &BTreeSet<&'p str>,
        previously_visible: &BTreeSet<&'p str>,
        bgm: Option<&'p str>,
    ) -> Result<Plan<'p>, PlanError<'p>> {
        if ticket.scene() != self.name {
            return Err(PlanError::StaleTicket);
        }
        let dependencies: BTreeMap<_, _> = self
            .layout
            .nodes
            .iter()
            .map(|(reference, node)| {
                let mut inputs = node.data.dependencies();
                if let Some(sound) = node.data.se.and_then(|name| AssetRef::new(Kind::Se, name))
                    && let Some(sound) = self.layout.nodes.get(&sound)
                    && let Source::Se(path) = sound.data.source
                {
                    inputs.push(Dependency {
                        path: path.relative(),
                        role: Role::Se,
                    });
                }
                (reference.as_str(), inputs)
            })
            .collect();
        let root_critical = self
            .layout
            .nodes
            .iter()
            .filter(|(_, node)| node.owner.is_none() && node.loading.critical)
            .map(|(reference, _)| reference.as_str())
            .collect();
        let bindings = self
            .layout
            .nodes
            .iter()
            .map(|(reference, node)| {
                let priority = if node.loading.critical {
                    Priority::Required
                } else if node.loading.prefetch {
                    Priority::Prefetch
                } else {
                    Priority::OnDemand
                };
                (
                    reference.as_str(),
                    Binding {
                        priority,
                        dependencies: &dependencies[reference.as_str()],
                    },
                )
            })
            .collect();
        Plan::prepare(
            ticket,
            stage,
            &root_critical,
            visible,
            previously_visible,
            bgm,
            &bindings,
        )
    }
}

impl<'a> Asset<'a> {
    pub fn dependencies(&self) -> Vec<Dependency<'a>> {
        let file = |path: AssetPath<'a>, role| Dependency {
            path: path.relative(),
            role,
        };
        let visual = |image: ImageSource<'a>, role| file(image.dependency(), role);
        let mut result = match self.source {
            Source::Image(image) => vec![visual(image, Role::Image)],
            Source::Button { idle, pressed, .. } => {
                vec![visual(idle, Role::Idle), visual(pressed, Role::Pressed)]
            }
            Source::Toggle { off, on, .. } => vec![visual(off, Role::Off), visual(on, Role::On)],
            Source::Window { image, .. } => vec![file(image, Role::Image)],
            Source::Animation { export, .. } => vec![file(export, Role::Animation)],
            Source::Background(path) => vec![file(path, Role::Background)],
            Source::Bgm(path) => vec![file(path, Role::Bgm)],
            Source::Se(path) => vec![file(path, Role::Se)],
        };
        result.extend(self.labels.iter().map(|label| Dependency {
            path: label.font().relative(),
            role: Role::Font,
        }));
        result
    }
}

impl<'a> Scene<'a> {
    pub fn prepare(&self) -> Result<Prepared<'a>, SceneError> {
        if self.version != CURRENT_SCENE_VERSION {
            return Err(SceneError::Version);
        }
        if self.scroll_groups.len() > MAX_SCROLL_GROUPS || self.scroll_groups.contains_key("") {
            return Err(SceneError::ScrollGroups);
        }
        let layout = SceneLayout::build(self.roots, self.asset_order, self.critical, self.prefetch)
            .map_err(SceneError::Layout)?;
        let available = layout
            .nodes
            .keys()
            .filter(|reference| {
                !matches!(reference.parts().0, Kind::Bgm | Kind::Se | Kind::Background)
            })
            .map(AssetRef::as_str)
            .collect();
        let membership = membership_index(
            &available,
            self.scroll_groups
                .iter()
                .map(|(&name, group)| (name, group.members)),
        )
        .map_err(|error| match error {
            crate::scroll::MemberError::Unknown(member)
            | crate::scroll::MemberError::Duplicate(member) => {
                SceneError::ScrollMember(member.to_owned())
            }
        })?;
        let mut matrices = BTreeMap::new();
        let mut nodes = BTreeMap::new();
        let mut labels = 0;
        for (reference, node) in &layout.nodes {
            let kind = reference.parts().0;
            let asset = node.data;
            validate_asset(reference, asset, &layout, &mut labels)?;
            let visual = !matches!(kind, Kind::Bgm | Kind::Se | Kind::Background);
            if visual {
                let matrix = asset
                    .placement
                    .and_then(|placement| placement.matrix(kind == Kind::Window))
                    .ok_or_else(|| SceneError::Placement(reference.clone()))?;
                matrices.insert(reference.clone(), matrix);
            } else if kind != Kind::Background {
                continue;
            }
            nodes.insert(
                reference.as_str(),
                Node {
                    owner: node.owner.as_ref().map(AssetRef::as_str),
                    scroll_group: membership.get(reference.as_str()).copied(),
                    toggle: match asset.source {
                        Source::Toggle { state, .. } => Some(state),
                        _ => None,
                    },
                    background: kind == Kind::Background,
                },
            );
        }
        let graph = Graph::new(nodes, self.scroll_groups.keys().copied().collect())
            .map_err(|error| SceneError::Visibility(format!("{error:?}")))?;
        let visibility = graph.visibility(&graph.initial_on(), &BTreeMap::new());
        let visible = visibility.nodes.into_iter().map(str::to_owned).collect();
        let visible_groups = visibility
            .groups
            .into_iter()
            .map(|(name, visible)| (name.to_owned(), visible))
            .collect();
        Ok(Prepared {
            name: self.name,
            layout,
            matrices,
            visible,
            visible_groups,
        })
    }
}

fn validate_asset(
    reference: &AssetRef,
    asset: &Asset<'_>,
    layout: &SceneLayout<'_, Asset<'_>>,
    label_count: &mut usize,
) -> Result<(), SceneError> {
    let kind = reference.parts().0;
    if asset.source.kind() != kind {
        return Err(SceneError::AssetKind(reference.clone()));
    }
    let format_matches = match asset.source {
        Source::Window { image, .. } | Source::Background(image) => {
            image.is_one_of(&["png", "jpg"])
        }
        Source::Animation { export, action } => {
            export.is_one_of(&["exportjson"]) && !action.trim().is_empty()
        }
        Source::Bgm(path) | Source::Se(path) => path.is_one_of(&["hca"]),
        _ => true,
    };
    if !format_matches {
        return Err(SceneError::AssetFormat(reference.clone()));
    }
    *label_count += asset.labels.len();
    if asset.labels.len() > MAX_OWNER_LABELS
        || *label_count > MAX_SCENE_LABELS
        || (!asset.labels.is_empty() && matches!(kind, Kind::Background | Kind::Bgm | Kind::Se))
    {
        return Err(SceneError::Labels(reference.clone()));
    }
    if let Some(name) = asset.se
        && !AssetRef::new(Kind::Se, name).is_some_and(|sound| layout.nodes.contains_key(&sound))
    {
        return Err(SceneError::Sound(reference.clone()));
    }
    Ok(())
}
