use scene_logic::visibility::{Graph, GraphError, Node, Toggle, ToggleEvent::*};
use std::collections::{BTreeMap, BTreeSet};

fn toggle<'a>(
    initial_on: bool,
    exclusive_group: Option<&'a str>,
    events: &'a [scene_logic::visibility::ToggleEvent<'a>],
) -> Node<'a> {
    Node {
        toggle: Some(Toggle {
            initial_on,
            exclusive_group,
            events,
        }),
        ..Node::default()
    }
}

#[test]
fn shared_targets_exclusive_selection_and_hide_use_one_result() {
    let graph = Graph::new(
        BTreeMap::from([
            (
                "first",
                toggle(
                    true,
                    Some("tabs"),
                    &[ShowExisting("panel"), ShowGroup("list")],
                ),
            ),
            (
                "second",
                toggle(false, Some("tabs"), &[ShowExisting("panel"), Hide("badge")]),
            ),
            ("badge", Node::default()),
            (
                "panel",
                Node {
                    scroll_group: Some("list"),
                    ..Node::default()
                },
            ),
            (
                "child",
                Node {
                    owner: Some("second"),
                    ..Node::default()
                },
            ),
            ("cycle-a", toggle(true, None, &[ShowExisting("cycle-b")])),
            ("cycle-b", toggle(true, None, &[ShowExisting("cycle-a")])),
        ]),
        BTreeSet::from(["list"]),
    )
    .unwrap();
    let empty = BTreeMap::new();
    let on = graph.initial_on();
    let start = graph.visibility(&on, &empty);
    assert_eq!(
        start.nodes,
        BTreeSet::from(["badge", "first", "panel", "second"])
    );
    assert_eq!(
        graph.propose_toggle("first", true, &on, &start),
        Ok(on.clone())
    );
    assert_eq!(
        graph.propose_toggle("second", false, &on, &start),
        Err(GraphError::UnavailableToggle("second"))
    );
    let next = graph.propose_toggle("second", true, &on, &start).unwrap();
    let after = graph.visibility(&next, &empty);
    assert_eq!(after.nodes, BTreeSet::from(["child", "first", "second"]));
    assert_eq!(
        graph
            .visibility(&next, &BTreeMap::from([("list", true)]))
            .nodes,
        BTreeSet::from(["child", "first", "panel", "second"])
    );
}

#[test]
fn rejects_invalid_targets_and_exclusive_defaults() {
    let default = Node::default();
    for events in [
        &[ShowExisting("child")][..],
        &[ShowExisting("toggle")][..],
        &[ShowExisting("missing")][..],
        &[ShowExisting("background")][..],
        &[ShowExisting("panel"), ShowExisting("panel")][..],
    ] {
        assert!(
            Graph::new(
                BTreeMap::from([
                    ("toggle", toggle(false, None, events)),
                    ("panel", default),
                    (
                        "child",
                        Node {
                            owner: Some("toggle"),
                            ..default
                        }
                    ),
                    (
                        "background",
                        Node {
                            background: true,
                            ..default
                        }
                    ),
                ]),
                BTreeSet::new()
            )
            .is_err()
        );
    }
    assert!(matches!(
        Graph::new(
            BTreeMap::from([
                ("one", toggle(true, Some("tab"), &[])),
                ("two", toggle(true, Some("tab"), &[])),
            ]),
            BTreeSet::new()
        ),
        Err(GraphError::InvalidExclusiveGroup("tab"))
    ));
}
