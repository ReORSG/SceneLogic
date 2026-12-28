use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleEvent<'a> {
    ShowExisting(&'a str),
    Hide(&'a str),
    ShowGroup(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Toggle<'a> {
    pub initial_on: bool,
    pub exclusive_group: Option<&'a str>,
    pub events: &'a [ToggleEvent<'a>],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Node<'a> {
    pub owner: Option<&'a str>,
    pub scroll_group: Option<&'a str>,
    pub toggle: Option<Toggle<'a>>,
    pub background: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphError<'a> {
    InvalidOwner(&'a str),
    InvalidTarget(&'a str),
    InvalidGroup(&'a str),
    InvalidExclusiveGroup(&'a str),
    DuplicateEvent(&'a str),
    UnavailableToggle(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visibility<'a> {
    pub nodes: BTreeSet<&'a str>,
    pub groups: BTreeMap<&'a str, bool>,
}

#[derive(Default)]
struct Edges<'a> {
    children: Vec<&'a str>,
    hidden: Vec<&'a str>,
    groups: Vec<&'a str>,
}

pub struct Graph<'a> {
    nodes: BTreeMap<&'a str, Node<'a>>,
    edges: BTreeMap<&'a str, Edges<'a>>,
    roots: Vec<&'a str>,
    initial_groups: BTreeMap<&'a str, bool>,
}

impl<'a> Graph<'a> {
    pub(crate) fn restrict_cycle_effects(
        &mut self,
        owner: &'a str,
        active_children: &BTreeSet<&str>,
        managed_targets: &BTreeSet<&str>,
        managed_groups: &BTreeSet<&str>,
    ) {
        if let Some(edges) = self.edges.get_mut(owner) {
            edges.children.retain(|child| {
                self.nodes[child].owner != Some(owner) || active_children.contains(child)
            });
        }
        self.roots.retain(|name| !managed_targets.contains(name));
        for (group, open) in &mut self.initial_groups {
            if managed_groups.contains(group) {
                *open = false;
            }
        }
    }
    pub(crate) fn scroll_group_for(&self, asset: &str) -> Option<&'a str> {
        self.nodes.get(asset)?.scroll_group
    }

    pub fn new(
        nodes: BTreeMap<&'a str, Node<'a>>,
        scroll_groups: BTreeSet<&'a str>,
    ) -> Result<Self, GraphError<'a>> {
        Self::with_events(nodes, scroll_groups, |_, toggle| {
            toggle.events.iter().copied()
        })
    }

    pub(crate) fn with_events<I: IntoIterator<Item = ToggleEvent<'a>>>(
        nodes: BTreeMap<&'a str, Node<'a>>,
        scroll_groups: BTreeSet<&'a str>,
        mut events: impl FnMut(&'a str, Toggle<'a>) -> I,
    ) -> Result<Self, GraphError<'a>> {
        let mut edges: BTreeMap<_, Edges<'_>> = BTreeMap::new();
        let mut targets = BTreeSet::new();
        let mut groups: BTreeMap<_, _> =
            scroll_groups.into_iter().map(|name| (name, true)).collect();
        let mut exclusive: BTreeMap<_, (usize, usize)> = BTreeMap::new();
        for (&name, node) in &nodes {
            if let Some(owner) = node.owner {
                if owner == name || nodes.get(owner).and_then(|node| node.toggle).is_none() {
                    return Err(GraphError::InvalidOwner(name));
                }
                edges.entry(owner).or_default().children.push(name);
            }
            if let Some(group) = node.scroll_group
                && !groups.contains_key(group)
            {
                return Err(GraphError::InvalidGroup(group));
            }
            let Some(toggle) = node.toggle else { continue };
            if let Some(group) = toggle.exclusive_group {
                if node.owner.is_some() || group.is_empty() {
                    return Err(GraphError::InvalidExclusiveGroup(group));
                }
                let (count, on) = exclusive.entry(group).or_default();
                *count += 1;
                *on += usize::from(toggle.initial_on);
            }
            let outgoing = edges.entry(name).or_default();
            let mut shown = BTreeSet::new();
            for event in events(name, toggle) {
                match event {
                    ToggleEvent::ShowExisting(target) | ToggleEvent::Hide(target) => {
                        let existing =
                            nodes.get(target).ok_or(GraphError::InvalidTarget(target))?;
                        let show = matches!(event, ToggleEvent::ShowExisting(_));
                        if target == name
                            || existing.owner.is_some()
                            || (show && existing.background)
                        {
                            return Err(GraphError::InvalidTarget(target));
                        }
                        if show {
                            if !shown.insert(target) {
                                return Err(GraphError::DuplicateEvent(target));
                            }
                            targets.insert(target);
                            outgoing.children.push(target);
                        } else {
                            outgoing.hidden.push(target);
                        }
                    }
                    ToggleEvent::ShowGroup(group) => {
                        let open = groups
                            .get_mut(group)
                            .ok_or(GraphError::InvalidGroup(group))?;
                        if node.scroll_group == Some(group) {
                            return Err(GraphError::InvalidGroup(group));
                        }
                        *open = false;
                        outgoing.groups.push(group);
                    }
                }
            }
        }
        for (name, (count, on)) in exclusive {
            if count < 2 || on != 1 {
                return Err(GraphError::InvalidExclusiveGroup(name));
            }
        }
        for (&name, node) in &nodes {
            let mut owner = node.owner;
            // The Scene schema permits eight levels of embedded show assets.
            for _ in 0..8 {
                let Some(parent) = owner else { break };
                owner = nodes[parent].owner;
            }
            if owner.is_some() {
                return Err(GraphError::InvalidOwner(name));
            }
        }
        let roots = nodes
            .iter()
            .filter(|(name, node)| node.owner.is_none() && !targets.contains(*name))
            .map(|(&name, _)| name)
            .collect();
        Ok(Self {
            nodes,
            edges,
            roots,
            initial_groups: groups,
        })
    }

    pub fn initial_on(&self) -> BTreeSet<&'a str> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.toggle.is_some_and(|toggle| toggle.initial_on))
            .map(|(&name, _)| name)
            .collect()
    }

    /// Closes viewports opened by ordinary buttons until an input opens them.
    /// A toggle can still make a viewport visible through the normal graph edges.
    pub fn close_button_opened_groups(&mut self, groups: impl IntoIterator<Item = &'a str>) {
        for group in groups {
            if let Some(open) = self.initial_groups.get_mut(group) {
                *open = false;
            }
        }
    }

    pub fn propose_toggle(
        &self,
        name: &'a str,
        enabled: bool,
        on: &BTreeSet<&'a str>,
        visible: &Visibility<'a>,
    ) -> Result<BTreeSet<&'a str>, GraphError<'a>> {
        let toggle = self
            .nodes
            .get(name)
            .and_then(|node| node.toggle)
            .filter(|_| enabled && visible.nodes.contains(name))
            .ok_or(GraphError::UnavailableToggle(name))?;
        let mut next = on.clone();
        match toggle.exclusive_group {
            Some(group) => {
                next.retain(|candidate| {
                    self.nodes
                        .get(candidate)
                        .and_then(|node| node.toggle)
                        .and_then(|toggle| toggle.exclusive_group)
                        != Some(group)
                });
                next.insert(name);
            }
            None => {
                if !next.remove(name) {
                    next.insert(name);
                }
            }
        }
        Ok(next)
    }

    pub fn visibility(
        &self,
        on: &BTreeSet<&'a str>,
        overrides: &BTreeMap<&str, bool>,
    ) -> Visibility<'a> {
        let hidden = self.hidden(on);
        let mut groups = self.initial_groups.clone();
        for (group, open) in &mut groups {
            if let Some(value) = overrides.get(group) {
                *open = *value;
            }
        }
        if on.is_empty() || self.edges.is_empty() {
            let nodes = self
                .roots
                .iter()
                .copied()
                .filter(|name| {
                    self.nodes[name]
                        .scroll_group
                        .is_none_or(|group| groups[group])
                })
                .collect();
            return Visibility { nodes, groups };
        }
        let mut pending = self.roots.clone();
        let mut scheduled: BTreeSet<_> = self.roots.iter().copied().collect();
        let mut waiting: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut nodes = BTreeSet::new();
        // Each reachable node is scheduled once. A closed viewport postpones its
        // members until a visible ON toggle actually opens that viewport.
        while let Some(name) = pending.pop() {
            if hidden.contains(name) {
                continue;
            }
            if let Some(group) = self.nodes[name].scroll_group
                && !groups[group]
            {
                waiting.entry(group).or_default().push(name);
                continue;
            }
            nodes.insert(name);
            if on.contains(name)
                && let Some(edges) = self.edges.get(name)
            {
                pending.extend(
                    edges
                        .children
                        .iter()
                        .copied()
                        .filter(|child| scheduled.insert(child)),
                );
                for &group in &edges.groups {
                    if !overrides.contains_key(group)
                        && groups.insert(group, true) == Some(false)
                        && let Some(members) = waiting.remove(group)
                    {
                        pending.extend(members);
                    }
                }
            }
        }
        Visibility { nodes, groups }
    }

    fn hidden(&self, on: &BTreeSet<&'a str>) -> BTreeSet<&'a str> {
        if on.is_empty() || self.edges.is_empty() {
            return BTreeSet::new();
        }
        let mut pending: Vec<_> = self
            .roots
            .iter()
            .copied()
            .filter(|name| on.contains(name))
            .collect();
        let mut visited = BTreeSet::new();
        let mut hidden = BTreeSet::new();
        // Structural reachability precedes both hide and scroll-group visibility.
        while let Some(name) = pending.pop() {
            if visited.insert(name)
                && let Some(edges) = self.edges.get(name)
            {
                pending.extend(
                    edges
                        .children
                        .iter()
                        .copied()
                        .filter(|child| on.contains(child)),
                );
                hidden.extend(edges.hidden.iter().copied());
            }
        }
        hidden
    }
}
