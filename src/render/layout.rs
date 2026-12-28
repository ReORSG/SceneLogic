use crate::edit::{AssetRef, Kind};
use std::collections::{BTreeMap, BTreeSet};

const MAX_NODES: usize = 1000;
pub(crate) const MAX_EMBEDDED_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadingFlags {
    pub critical: bool,
    pub prefetch: bool,
}

pub struct Definition<'a, T> {
    pub reference: AssetRef,
    pub data: &'a T,
    pub shows: Vec<Show<'a, T>>,
}

pub struct Show<'a, T> {
    pub definition: Definition<'a, T>,
    pub layer: usize,
    pub loading: LoadingFlags,
}

pub struct Node<'a, T> {
    pub data: &'a T,
    pub owner: Option<AssetRef>,
    pub loading: LoadingFlags,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    DuplicateAsset(AssetRef),
    InvalidOwner(AssetRef),
    InvalidEmbeddedKind(AssetRef),
    TooManyAssets,
    TooDeep,
    InvalidOrder(AssetRef),
    MissingOrder(AssetRef),
    InvalidLayer(usize),
    InvalidLoading(AssetRef),
}

pub struct SceneLayout<'a, T> {
    pub nodes: BTreeMap<AssetRef, Node<'a, T>>,
    /// Visual entries only, bottom to top, with all explicit child layers applied.
    pub layers: Vec<AssetRef>,
}

impl<'a, T> SceneLayout<'a, T> {
    /// Yields the background, when present, followed by authored visual layers.
    pub fn draw_order(&self) -> impl Iterator<Item = &AssetRef> {
        self.nodes
            .get_key_value("background.main")
            .map(|(reference, _)| reference)
            .into_iter()
            .chain(&self.layers)
    }

    pub fn build(
        roots: &[Definition<'a, T>],
        order: &[AssetRef],
        critical: &[AssetRef],
        prefetch: &[AssetRef],
    ) -> Result<Self, LayoutError> {
        let mut nodes = BTreeMap::new();
        let mut embedded = BTreeMap::new();
        let mut regular = BTreeSet::new();
        let mut pending: Vec<_> = roots
            .iter()
            .rev()
            .map(|definition| (definition, None, 0, None))
            .collect();
        while let Some((definition, owner, depth, layer)) = pending.pop() {
            if depth > MAX_EMBEDDED_DEPTH {
                return Err(LayoutError::TooDeep);
            }
            if nodes.len() == MAX_NODES {
                return Err(LayoutError::TooManyAssets);
            }
            let reference = &definition.reference;
            let (kind, _) = reference.parts();
            if !definition.shows.is_empty() && !matches!(kind, Kind::Toggle | Kind::Cycle) {
                return Err(LayoutError::InvalidOwner(reference.clone()));
            }
            let visual = !matches!(kind, Kind::Bgm | Kind::Se | Kind::Background);
            let loading = if let Some((layer, loading)) = layer {
                if !visual {
                    return Err(LayoutError::InvalidEmbeddedKind(reference.clone()));
                }
                if embedded.insert(layer, reference.clone()).is_some() {
                    return Err(LayoutError::InvalidLayer(layer));
                }
                loading
            } else {
                if visual {
                    regular.insert(reference);
                }
                LoadingFlags::default()
            };
            let node = Node {
                data: definition.data,
                owner,
                loading,
            };
            if nodes.insert(reference.clone(), node).is_some() {
                return Err(LayoutError::DuplicateAsset(reference.clone()));
            }
            pending.extend(definition.shows.iter().rev().map(|show| {
                (
                    &show.definition,
                    Some(reference.clone()),
                    depth + 1,
                    Some((show.layer, show.loading)),
                )
            }));
        }

        for reference in order {
            if !regular.remove(reference) {
                return Err(LayoutError::InvalidOrder(reference.clone()));
            }
        }
        if let Some(missing) = regular.into_iter().next() {
            return Err(LayoutError::MissingOrder(missing.clone()));
        }
        apply_root_flags(&mut nodes, critical, |flags| &mut flags.critical)?;
        apply_root_flags(&mut nodes, prefetch, |flags| &mut flags.prefetch)?;

        let count = order.len() + embedded.len();
        if let Some((&layer, _)) = embedded.last_key_value()
            && layer >= count
        {
            return Err(LayoutError::InvalidLayer(layer));
        }
        let mut roots = order.iter();
        let mut children = embedded.into_iter().peekable();
        let mut layers = Vec::with_capacity(count);
        for index in 0..count {
            if let Some((child_layer, _)) = children.peek()
                && *child_layer == index
                && let Some((_, child)) = children.next()
            {
                layers.push(child);
            } else if let Some(root) = roots.next() {
                layers.push(root.clone());
            }
        }
        Ok(Self { nodes, layers })
    }
}

fn apply_root_flags<T>(
    nodes: &mut BTreeMap<AssetRef, Node<'_, T>>,
    references: &[AssetRef],
    flag: impl Fn(&mut LoadingFlags) -> &mut bool,
) -> Result<(), LayoutError> {
    for reference in references {
        let entry = nodes
            .get_mut(reference)
            .filter(|node| node.owner.is_none())
            .ok_or_else(|| LayoutError::InvalidLoading(reference.clone()))?;
        let value = flag(&mut entry.loading);
        if std::mem::replace(value, true) {
            return Err(LayoutError::InvalidLoading(reference.clone()));
        }
    }
    Ok(())
}
