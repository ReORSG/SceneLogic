use scene_logic::drawing::Rect;
use scene_logic::geometry::{Affine, Viewport};
use scene_logic::scroll::{
    CommandError, GroupCommand::*, MemberError, ScrollViewport, apply_group_commands,
    membership_index, unique_scroll_target,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn button_commands_validate_atomically_and_can_hide_their_own_group() {
    let groups = BTreeMap::from([("a", true), ("b", false)]);
    let mut overrides = BTreeMap::new();
    assert_eq!(
        apply_group_commands(&groups, &mut overrides, None, &[("a", Toggle), ("a", Hide)]),
        Err(CommandError::DuplicateGroup("a"))
    );
    assert!(overrides.is_empty());
    assert_eq!(
        apply_group_commands(
            &groups,
            &mut overrides,
            Some("b"),
            &[("a", Hide), ("b", Show)]
        ),
        Err(CommandError::SelfReveal("b"))
    );
    assert!(overrides.is_empty());
    apply_group_commands(
        &groups,
        &mut overrides,
        Some("a"),
        &[("a", Hide), ("b", Toggle)],
    )
    .unwrap();
    assert_eq!(overrides, BTreeMap::from([("a", false), ("b", true)]));
}

#[test]
fn scroll_moves_content_in_scene_units_and_rejects_ambiguous_hits() {
    let group = ScrollViewport::new([0.0, 0.0], [100.0, 100.0], [true, false]).unwrap();
    let view = Viewport::show_all([640.0, 360.0], [0.0; 4]).unwrap();
    assert_eq!(
        unique_scroll_target(
            view,
            [320.0, 180.0],
            &BTreeMap::from([("a", group)]),
            &BTreeMap::from([("a", true)])
        ),
        Some("a")
    );
    assert_eq!(
        unique_scroll_target(
            view,
            [320.0, 180.0],
            &BTreeMap::from([("a", group), ("b", group)]),
            &BTreeMap::from([("a", true), ("b", true)])
        ),
        None
    );
    let position = group.wheel(Default::default(), view, [25.0, 20.0]).unwrap();
    assert_eq!(position.offset(), [50.0, 0.0]);
    assert_eq!(
        group.wheel(Default::default(), view, [25.0, f64::MAX]),
        Some(position)
    );
    assert!(
        group
            .wheel(Default::default(), view, [f64::MAX, 20.0])
            .is_none()
    );
    let content = Some(Rect {
        origin: [-50.0, -50.0],
        size: [120.0, 100.0],
    });
    assert_eq!(group.offset_limits(content), [[0.0, 20.0], [0.0, 0.0]]);
    assert_eq!(group.offset_limits(None), [[0.0; 2]; 2]);
    let position = group.clamp(position, content);
    assert_eq!(
        position.move_content(Affine::IDENTITY).project([0.0, 0.0]),
        [-20.0, 0.0]
    );
    assert_eq!(group.rect.origin, [-50.0, -50.0]);
    assert!(ScrollViewport::new([0.0; 2], [7681.0, 1.0], [true; 2]).is_none());
    assert!(ScrollViewport::new([1_000_000.0, -1_000_000.0], [1.0; 2], [true; 2]).is_some());
    assert!(ScrollViewport::new([1_000_001.0, 0.0], [1.0; 2], [true; 2]).is_none());
    let assets = BTreeSet::from(["member"]);
    let members: &[&str] = &["member"];
    assert_eq!(
        membership_index(&assets, [("a", members), ("b", members)]),
        Err(MemberError::Duplicate("member"))
    );
    let missing: &[&str] = &["missing"];
    assert_eq!(
        membership_index(&assets, [("a", missing)]),
        Err(MemberError::Unknown("missing"))
    );
}
