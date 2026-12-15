use scene_logic::input::{Context, Hit, HitSelection, Input, Target};

const CURRENT: Context = Context {
    scene_instance: 2,
    layout_revision: 3,
};
const MOVED: Context = Context {
    layout_revision: 4,
    ..CURRENT
};

#[test]
fn only_the_owner_can_activate_and_cancel_is_sticky() {
    let mut input = Input::default();
    let hits = [Hit {
        target: Target::Button("start"),
        enabled: true,
    }];
    assert!(!input.available(true, 0));
    assert!(!input.available(false, 1));
    assert!(
        input
            .press(CURRENT, 1, &hits, None, HitSelection::Unique)
            .is_some()
    );
    assert!(input.release(2, CURRENT, false, true).is_none());
    assert!(input.move_pointer(1, CURRENT, false).is_some());
    assert!(input.release(1, CURRENT, false, true).is_none());

    let mut owned = Input::default();
    let target = Target::Button("ui.button.first".to_owned());
    let replacement = Target::Button("ui.button.second".to_owned());
    let owned_hits = [Hit {
        target: target.clone(),
        enabled: true,
    }];
    owned
        .press(CURRENT, 1, &owned_hits, None, HitSelection::Unique)
        .unwrap();
    assert!(owned.move_over(2, CURRENT, Some(&replacement)).is_none());
    assert_eq!(owned.owner_ref(1).unwrap().target, target);
    assert!(owned.move_over(1, CURRENT, Some(&target)).is_none());
    assert_eq!(
        owned
            .move_over(1, CURRENT, Some(&replacement))
            .unwrap()
            .target,
        target
    );
    assert!(
        owned
            .release_over(1, CURRENT, false, Some(&target))
            .is_none()
    );
    owned
        .press(CURRENT, 1, &owned_hits, None, HitSelection::Unique)
        .unwrap();
    assert!(
        !owned
            .release_over(1, CURRENT, false, Some(&replacement))
            .unwrap()
            .activate
    );
    input
        .press(CURRENT, 1, &hits, None, HitSelection::Unique)
        .unwrap();
    assert!(!input.release(1, MOVED, false, true).unwrap().activate);
    let target = input
        .press(CURRENT, 1, &hits, None, HitSelection::Unique)
        .unwrap()
        .target;
    assert_eq!(
        input.release(1, CURRENT, false, true).unwrap().press.target,
        target
    );
    assert!(input.release(1, CURRENT, false, true).is_none());
}

#[test]
fn ambiguous_hits_and_disabled_background_follow_existing_policies() {
    let mut input = Input::default();
    let hits = [
        Hit {
            target: Target::Button("lower"),
            enabled: true,
        },
        Hit {
            target: Target::Toggle("upper"),
            enabled: true,
        },
    ];
    assert!(
        input
            .press(CURRENT, 1, &hits, Some("background"), HitSelection::Unique)
            .is_none()
    );
    assert_eq!(
        input
            .press(CURRENT, 1, &hits, None, HitSelection::Frontmost)
            .unwrap()
            .target,
        Target::Toggle("upper")
    );
    input.cancel();
    assert!(
        input
            .press(
                CURRENT,
                1,
                &[Hit {
                    enabled: false,
                    ..hits[0]
                }],
                Some("background"),
                HitSelection::Unique
            )
            .is_none()
    );
    assert_eq!(
        input
            .press(CURRENT, 1, &[], Some("background"), HitSelection::Unique)
            .unwrap()
            .target,
        Target::Background("background")
    );
}
