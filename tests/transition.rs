use scene_logic::transition::{
    Controller, Identity, LoadError, Route, RouteError, SceneName, Transition,
};

#[test]
fn conditional_routes_report_invalid_bindings_and_choose_the_first_true() {
    let home = SceneName::new("home").unwrap();
    let quest = SceneName::new("quest_select").unwrap();
    assert!(SceneName::new("../home").is_none());
    assert!(SceneName::new("scene_index").is_none());
    let routes = [
        Route {
            scene: home,
            condition: "online",
        },
        Route {
            scene: quest,
            condition: "can_quest",
        },
    ];
    let transition = Transition::conditional(&routes).unwrap();
    assert_eq!(transition.resolve(|_| Some(true)), Ok(Some(home)));
    assert_eq!(transition.resolve(|_| Some(false)), Ok(None));
    assert_eq!(
        transition.resolve(|_| None),
        Err(RouteError::UnboundCondition("online"))
    );
    assert_eq!(
        transition.diagnostics(|scene| scene == home, |name| name == "online"),
        [
            RouteError::UnboundCondition("can_quest"),
            RouteError::MissingScene(quest)
        ]
    );
    assert_eq!(
        Transition::conditional(&[routes[0]; 2]),
        Err(RouteError::DuplicateCondition("online"))
    );
}

#[test]
fn commit_rejects_stale_results_and_keeps_the_old_scene_until_ready() {
    let home = SceneName::new("home").unwrap();
    let quest = SceneName::new("quest_select").unwrap();
    let identity = Identity {
        build: "alpha",
        dictionary_generation: 1,
    };
    let changed = Identity {
        dictionary_generation: 2,
        ..identity
    };
    let mut controller = Controller::default();
    let old = controller.begin(home, identity).unwrap();
    controller.commit(old, identity, home, true).unwrap();
    let next = controller.begin(quest, identity).unwrap();
    assert_eq!(controller.begin(home, identity), Err(LoadError::Busy));
    assert_eq!(
        controller.commit(next, changed, quest, true),
        Err(LoadError::Stale)
    );
    assert_eq!(
        controller.commit(next, identity, quest, false),
        Err(LoadError::NotReady)
    );
    assert_eq!(controller.active(), Some(old));
    assert!(controller.fail(next));
    let replacement = controller.begin(quest, changed).unwrap();
    assert!(!controller.fail(next));
    controller
        .commit(replacement, changed, quest, true)
        .unwrap();
    assert_eq!(controller.active().unwrap().scene(), quest);
}
