use crate::document::SceneDocument;
use crate::edit::{AssetRef, Kind};
use crate::layout::{Definition, LayoutError, LoadingFlags, MAX_EMBEDDED_DEPTH, SceneLayout, Show};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub enum DocumentLayoutError {
    InvalidReference(String),
    InvalidAsset(AssetRef),
    InvalidShow(AssetRef),
    Layout(LayoutError),
}

impl SceneDocument {
    pub fn layout(&self) -> Result<SceneLayout<'_, Value>, DocumentLayoutError> {
        let registries = [
            (Kind::Bgm, &self.assets.bgm),
            (Kind::Se, &self.assets.se),
            (Kind::Background, &self.assets.background),
            (Kind::Image, &self.assets.ui.image),
            (Kind::Button, &self.assets.ui.button),
            (Kind::Toggle, &self.assets.ui.toggle),
            (Kind::Window, &self.assets.ui.window),
            (Kind::Animation, &self.assets.animation),
        ];
        let roots = registries
            .into_iter()
            .flat_map(|(kind, registry)| {
                registry.iter().map(move |(name, data)| (kind, name, data))
            })
            .map(|(kind, name, data)| {
                let reference = AssetRef::new(kind, name)
                    .ok_or_else(|| DocumentLayoutError::InvalidReference(name.clone()))?;
                definition(reference, data, 0)
            })
            .collect::<Result<Vec<_>, _>>()?;
        SceneLayout::build(
            &roots,
            &references(&self.asset_order)?,
            &references(&self.critical)?,
            &references(&self.prefetch)?,
        )
        .map_err(DocumentLayoutError::Layout)
    }
}

fn references(list: &[String]) -> Result<Vec<AssetRef>, DocumentLayoutError> {
    list.iter()
        .map(|entry| {
            AssetRef::parse(entry)
                .ok_or_else(|| DocumentLayoutError::InvalidReference(entry.clone()))
        })
        .collect()
}

/// Orders editable roots by authored layer, then unplaced roots by registry order.
/// Invalid entries are ignored, and repeated entries retain their last position.
pub fn draft_root_order(roots: &[String], order: &[Value]) -> Vec<usize> {
    let positions: BTreeMap<_, _> = order
        .iter()
        .enumerate()
        .filter_map(|(index, name)| Some((name.as_str()?, index)))
        .collect();
    let mut sorted: Vec<_> = (0..roots.len()).collect();
    sorted.sort_by_key(|&index| {
        positions
            .get(roots[index].as_str())
            .copied()
            .unwrap_or(usize::MAX)
    });
    sorted
}

/// Orders editable visual entries, preserving all entries even in an invalid draft.
/// Row fields are the canonical reference, parent row index, and absolute child layer.
pub fn draft_visual_order(rows: &[(String, Option<usize>, Option<usize>)]) -> (bool, Vec<usize>) {
    if let Some(order) = strict_visual_order(rows) {
        return (true, order);
    }
    let mut slots = vec![None; rows.len()];
    let mut roots = Vec::new();
    let mut unplaced = Vec::new();
    for (index, (_, owner, layer)) in rows.iter().enumerate() {
        if owner.is_none() {
            roots.push(index);
        } else if let Some(slot @ None) = layer.and_then(|layer| slots.get_mut(layer)) {
            *slot = Some(index);
        } else {
            unplaced.push(index);
        }
    }
    // Keep the first claimant to a layer and fill gaps with roots before unplaced children.
    let mut remaining = roots.into_iter().chain(unplaced);
    let order = slots
        .into_iter()
        .map(|slot| {
            slot.or_else(|| remaining.next())
                .expect("one entry per slot")
        })
        .collect();
    (false, order)
}

fn strict_visual_order(rows: &[(String, Option<usize>, Option<usize>)]) -> Option<Vec<usize>> {
    let identities: Vec<_> = (0..rows.len()).collect();
    let mut children = (0..rows.len()).map(|_| Vec::new()).collect::<Vec<_>>();
    let mut roots = Vec::new();
    for (index, (reference, owner, layer)) in rows.iter().enumerate().rev() {
        let definition = Definition {
            reference: AssetRef::parse(reference)?,
            data: &identities[index],
            shows: std::mem::take(&mut children[index]),
        };
        if let Some(owner) = *owner {
            if owner >= index {
                return None;
            }
            children[owner].push(Show {
                definition,
                layer: (*layer)?,
                loading: LoadingFlags::default(),
            });
        } else {
            roots.push(definition);
        }
    }
    roots.reverse();
    let root_order: Vec<_> = roots.iter().map(|entry| entry.reference.clone()).collect();
    let layout = SceneLayout::build(&roots, &root_order, &[], &[]).ok()?;
    Some(
        layout
            .layers
            .iter()
            .map(|reference| *layout.nodes[reference].data)
            .collect(),
    )
}

fn definition(
    reference: AssetRef,
    data: &Value,
    depth: usize,
) -> Result<Definition<'_, Value>, DocumentLayoutError> {
    if depth > MAX_EMBEDDED_DEPTH {
        return Err(DocumentLayoutError::Layout(LayoutError::TooDeep));
    }
    if !data.is_object() {
        return Err(DocumentLayoutError::InvalidAsset(reference));
    }
    let shows = show_events(&data["events"])
        .map(|(_, show)| {
            let (child, layer, loading) = show_fields(show)
                .ok_or_else(|| DocumentLayoutError::InvalidShow(reference.clone()))?;
            Ok(Show {
                definition: definition(child, &show["data"], depth + 1)?,
                layer,
                loading,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Definition {
        reference,
        data,
        shows,
    })
}

fn show_events(events: &Value) -> impl Iterator<Item = (usize, &Value)> {
    events
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, event)| (event["type"] == "show").then_some((index, &event["asset"])))
}

fn show_kind(show: &Value) -> Option<Kind> {
    Some(match show["group"].as_str()? {
        "image" => Kind::Image,
        "button" => Kind::Button,
        "toggle button" => Kind::Toggle,
        "window" => Kind::Window,
        "animation" => Kind::Animation,
        _ => return None,
    })
}

pub(in crate::document) fn show_reference(show: &Value) -> Option<AssetRef> {
    AssetRef::new(show_kind(show)?, show["name"].as_str()?)
}

/// Flattens draft show links as pairs of owner slot and original event index.
/// Editor drafts can omit names, layers and loading flags during editing.
pub fn draft_show_links(roots: &[Value]) -> Vec<[usize; 2]> {
    let mut links = Vec::new();
    for (owner, events) in roots.iter().enumerate() {
        append_draft_links(events, owner, roots.len(), 0, &mut links);
    }
    links
}

fn append_draft_links(
    events: &Value,
    owner: usize,
    root_count: usize,
    depth: usize,
    links: &mut Vec<[usize; 2]>,
) {
    if depth >= MAX_EMBEDDED_DEPTH {
        return;
    }
    for (index, show) in show_events(events) {
        if let Some(kind) = show_kind(show)
            && show["data"].is_object()
        {
            let child = root_count + links.len();
            links.push([owner, index]);
            if kind == Kind::Toggle {
                append_draft_links(&show["data"]["events"], child, root_count, depth + 1, links);
            }
        }
    }
}

fn show_fields(show: &Value) -> Option<(AssetRef, usize, LoadingFlags)> {
    Some((
        show_reference(show)?,
        usize::try_from(show["layer"].as_u64()?).ok()?,
        LoadingFlags {
            critical: show["critical"].as_bool()?,
            prefetch: show["prefetch"].as_bool()?,
        },
    ))
}
