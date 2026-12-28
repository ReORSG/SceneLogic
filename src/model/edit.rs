use std::{
    borrow::Borrow,
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Image,
    Button,
    Toggle,
    Cycle,
    Window,
    Animation,
    Background,
    Bgm,
    Se,
}

impl Kind {
    const ALL: [Self; 9] = [
        Self::Image,
        Self::Button,
        Self::Toggle,
        Self::Cycle,
        Self::Window,
        Self::Animation,
        Self::Background,
        Self::Bgm,
        Self::Se,
    ];

    fn prefix(self) -> &'static str {
        match self {
            Self::Image => "ui.image.",
            Self::Button => "ui.button.",
            Self::Toggle => "ui.toggle button.",
            Self::Cycle => "ui.cycle button.",
            Self::Window => "ui.window.",
            Self::Animation => "animation.",
            Self::Background => "background.",
            Self::Bgm => "bgm.",
            Self::Se => "se.",
        }
    }
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetRef {
    reference: Arc<str>,
    kind: Kind,
}

impl fmt::Debug for AssetRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("AssetRef")
            .field(&self.reference)
            .finish()
    }
}

impl Borrow<str> for AssetRef {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AssetRef {
    pub(crate) fn valid_name(name: &str) -> bool {
        !name.trim().is_empty() && !name.chars().any(char::is_control)
    }

    pub fn new(kind: Kind, name: &str) -> Option<Self> {
        if !Self::valid_name(name) {
            return None;
        }
        Some(Self {
            reference: format!("{}{name}", kind.prefix()).into(),
            kind,
        })
    }

    pub fn parse(reference: &str) -> Option<Self> {
        let (kind, name) = Kind::ALL.into_iter().find_map(|kind| {
            reference
                .strip_prefix(kind.prefix())
                .map(|name| (kind, name))
        })?;
        if !Self::valid_name(name) {
            return None;
        }
        Some(Self {
            reference: reference.into(),
            kind,
        })
    }

    pub fn parts(&self) -> (Kind, &str) {
        (self.kind, &self.reference[self.kind.prefix().len()..])
    }

    pub fn as_str(&self) -> &str {
        &self.reference
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetEvent {
    Hide(AssetRef),
    ShowExisting(AssetRef),
}

impl TargetEvent {
    fn target(&mut self) -> &mut AssetRef {
        match self {
            Self::Hide(reference) | Self::ShowExisting(reference) => reference,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asset<T> {
    pub payload: T,
    pub owner: Option<AssetRef>,
    pub targets: Vec<TargetEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document<T> {
    pub assets: BTreeMap<AssetRef, Asset<T>>,
    /// Combined back-to-front order, including children. A child's layer is its index.
    pub layers: Vec<AssetRef>,
    pub critical: Vec<AssetRef>,
    pub prefetch: Vec<AssetRef>,
    pub scroll_members: BTreeMap<String, Vec<AssetRef>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    UnknownAsset(AssetRef),
    NameCollision(AssetRef),
    InvalidRoots,
    InvalidLayers,
}

impl<T: Clone> Document<T> {
    pub fn rename(&self, source: &AssetRef, destination: AssetRef) -> Result<Self, EditError> {
        if !self.assets.contains_key(source) {
            return Err(EditError::UnknownAsset(source.clone()));
        }
        if *source == destination {
            return Ok(self.clone());
        }
        if self.assets.contains_key(&destination) {
            return Err(EditError::NameCollision(destination));
        }
        let mut document = self.clone();
        let asset = document
            .assets
            .remove(source)
            .ok_or_else(|| EditError::UnknownAsset(source.clone()))?;
        document.assets.insert(destination.clone(), asset);
        for asset in document.assets.values_mut() {
            if asset.owner.as_ref() == Some(source) {
                asset.owner = Some(destination.clone());
            }
            for event in &mut asset.targets {
                let target = event.target();
                if target == source {
                    *target = destination.clone();
                }
            }
        }
        for references in document.scroll_members.values_mut().chain([
            &mut document.layers,
            &mut document.critical,
            &mut document.prefetch,
        ]) {
            for reference in references {
                if reference == source {
                    *reference = destination.clone();
                }
            }
        }
        Ok(document)
    }

    pub fn delete(&self, roots: &BTreeSet<AssetRef>) -> Result<Deletion<T>, EditError> {
        let removed = deletion_set(
            roots,
            self.assets
                .iter()
                .map(|(reference, asset)| (reference, asset.owner.as_ref())),
        )?;
        let mut document = self.clone();
        document
            .assets
            .retain(|reference, _| !removed.contains(reference));
        for asset in document.assets.values_mut() {
            asset
                .targets
                .retain_mut(|event| !removed.contains(event.target()));
        }
        for references in document.scroll_members.values_mut().chain([
            &mut document.layers,
            &mut document.critical,
            &mut document.prefetch,
        ]) {
            references.retain(|reference| !removed.contains(reference));
        }
        Ok(Deletion { document, removed })
    }

    pub fn layers(&self) -> Result<LayerOrder<'_>, EditError> {
        let unique: BTreeSet<_> = self.layers.iter().collect();
        if unique.len() != self.layers.len() || !unique.iter().copied().eq(self.assets.keys()) {
            return Err(EditError::InvalidLayers);
        }
        let mut roots = Vec::new();
        let mut embedded = BTreeMap::new();
        for (layer, reference) in self.layers.iter().enumerate() {
            if self.assets[reference].owner.is_some() {
                embedded.insert(reference, layer);
            } else {
                roots.push(reference);
            }
        }
        if self
            .critical
            .iter()
            .chain(&self.prefetch)
            .any(|reference| !roots.contains(&reference))
        {
            return Err(EditError::InvalidRoots);
        }
        Ok(LayerOrder { roots, embedded })
    }
}

pub(crate) fn deletion_set<'a>(
    roots: &BTreeSet<AssetRef>,
    assets: impl Iterator<Item = (&'a AssetRef, Option<&'a AssetRef>)>,
) -> Result<BTreeSet<AssetRef>, EditError> {
    let mut available = BTreeSet::new();
    let mut children = BTreeMap::<_, Vec<_>>::new();
    for (reference, owner) in assets {
        available.insert(reference);
        if let Some(owner) = owner {
            children.entry(owner).or_default().push(reference);
        }
    }
    let mut removed = roots.clone();
    let mut pending: Vec<_> = roots.iter().collect();
    while let Some(reference) = pending.pop() {
        if !available.contains(reference) {
            return Err(EditError::UnknownAsset(reference.clone()));
        }
        for &child in children.get(reference).into_iter().flatten() {
            if removed.insert(child.clone()) {
                pending.push(child);
            }
        }
    }
    Ok(removed)
}

#[derive(Debug, PartialEq)]
pub struct Deletion<T> {
    pub document: Document<T>,
    pub removed: BTreeSet<AssetRef>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LayerOrder<'a> {
    pub roots: Vec<&'a AssetRef>,
    pub embedded: BTreeMap<&'a AssetRef, usize>,
}
