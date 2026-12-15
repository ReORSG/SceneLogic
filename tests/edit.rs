use scene_logic::edit::{Asset, AssetRef, Document, EditError, Kind, TargetEvent};
use std::collections::{BTreeMap, BTreeSet};

fn asset(owner: Option<AssetRef>, targets: Vec<TargetEvent>) -> Asset<u8> {
    Asset {
        payload: 7,
        owner,
        targets,
    }
}

#[test]
fn rename_updates_orders_membership_and_root_and_embedded_events() {
    let parent = AssetRef::new(Kind::Toggle, "parent").unwrap();
    let child = AssetRef::new(Kind::Toggle, "child").unwrap();
    let target = AssetRef::new(Kind::Image, "panel").unwrap();
    let renamed = AssetRef::new(Kind::Image, "renamed").unwrap();
    let document = Document {
        assets: BTreeMap::from([
            (
                parent.clone(),
                asset(None, vec![TargetEvent::ShowExisting(target.clone())]),
            ),
            (
                child.clone(),
                asset(
                    Some(parent.clone()),
                    vec![TargetEvent::Hide(target.clone())],
                ),
            ),
            (target.clone(), asset(None, vec![])),
        ]),
        layers: vec![parent.clone(), child.clone(), target.clone()],
        critical: vec![target.clone()],
        prefetch: vec![target.clone()],
        scroll_members: BTreeMap::from([("list".into(), vec![target.clone()])]),
    };
    assert_eq!(
        document.rename(&target, child.clone()),
        Err(EditError::NameCollision(child.clone()))
    );
    let next = document.rename(&target, renamed.clone()).unwrap();
    assert_eq!(next.layers().unwrap().embedded[&child], 1);
    assert_eq!(next.layers().unwrap().roots, [&parent, &renamed]);
    assert_eq!(next.critical, std::slice::from_ref(&renamed));
    assert_eq!(next.prefetch, std::slice::from_ref(&renamed));
    assert_eq!(next.scroll_members["list"], std::slice::from_ref(&renamed));
    assert_eq!(
        next.assets[&parent].targets,
        [TargetEvent::ShowExisting(renamed.clone())]
    );
    assert_eq!(next.assets[&child].targets, [TargetEvent::Hide(renamed)]);
    assert!(document.assets.contains_key(&target));
}

#[test]
fn deleting_a_root_removes_its_subtree_and_reindexes_surviving_children() {
    let first = AssetRef::new(Kind::Toggle, "first").unwrap();
    let child = AssetRef::new(Kind::Image, "child").unwrap();
    let second = AssetRef::new(Kind::Toggle, "second").unwrap();
    let surviving = AssetRef::new(Kind::Image, "surviving").unwrap();
    let document = Document {
        assets: BTreeMap::from([
            (first.clone(), asset(None, vec![])),
            (child.clone(), asset(Some(first.clone()), vec![])),
            (
                second.clone(),
                asset(None, vec![TargetEvent::Hide(first.clone())]),
            ),
            (surviving.clone(), asset(Some(second.clone()), vec![])),
        ]),
        layers: vec![
            first.clone(),
            child.clone(),
            surviving.clone(),
            second.clone(),
        ],
        critical: vec![first.clone()],
        prefetch: vec![],
        scroll_members: BTreeMap::from([("list".into(), vec![child.clone(), surviving.clone()])]),
    };
    let result = document.delete(&BTreeSet::from([first.clone()])).unwrap();
    assert_eq!(result.removed, BTreeSet::from([first, child]));
    assert!(result.document.critical.is_empty());
    assert!(result.document.assets[&second].targets.is_empty());
    assert_eq!(
        result.document.scroll_members["list"],
        std::slice::from_ref(&surviving)
    );
    assert_eq!(result.document.layers().unwrap().embedded[&surviving], 0);
}
