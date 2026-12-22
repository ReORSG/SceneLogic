use scene_logic::transition::{
    Controller, Identity, LoadError, Route, RouteError, RouteStep, SceneName, Transition,
    valid_condition_name,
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
    for (answers, destination) in [
        (&[true][..], Some("home")),
        (&[false, true][..], Some("quest_select")),
        (&[false, false][..], None),
    ] {
        let mut evaluation = transition.evaluation();
        assert!(!evaluation.submit(true));
        for (route, &answer) in routes.iter().zip(answers) {
            assert_eq!(evaluation.step(), RouteStep::Condition(route.condition));
            assert_eq!(evaluation.step(), RouteStep::Condition(route.condition));
            assert!(!evaluation.submit_for("other_condition", !answer));
            assert!(evaluation.submit_for(route.condition, answer));
            assert!(!evaluation.submit(!answer));
        }
        assert_eq!(evaluation.step(), RouteStep::Complete(destination));
        assert!(!evaluation.submit(true));
    }
    let mut normal = Transition::normal(home).evaluation();
    assert_eq!(normal.step(), RouteStep::Complete(Some("home")));
    assert!(!normal.submit(false));
    let back_value = serde_json::json!({"mode":"back"});
    let back = scene_logic::document::TransitionBinding::parse(&back_value).unwrap();
    assert!(back.as_transition().is_back());
    assert_eq!(back.as_transition().evaluation().step(), RouteStep::Back);
    assert!(
        scene_logic::document::TransitionBinding::parse(
            &serde_json::json!({"mode":"back","scene":"home"})
        )
        .is_err()
    );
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
    let max_length = "A".repeat(128);
    for (condition, expected) in [
        ("", false),
        ("can_Quest", true),
        ("can_quest2", false),
        ("can_quest\n", false),
        ("クエスト", false),
        (&max_length, true),
        (&format!("{max_length}_"), false),
    ] {
        assert_eq!(valid_condition_name(condition), expected);
        assert_eq!(
            Transition::conditional(&[Route {
                scene: home,
                condition
            }])
            .is_ok(),
            expected
        );
    }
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
    controller.commit(&old, identity, home, true).unwrap();
    let next = controller.begin(quest, identity).unwrap();
    let mut concurrent = Controller::default();
    let other_first = concurrent.begin(home, identity).unwrap();
    concurrent
        .commit(&other_first, identity, home, true)
        .unwrap();
    let other_next = concurrent.begin(quest, identity).unwrap();
    assert_eq!(next.request(), other_next.request());
    assert_eq!(
        controller.verify_prepared(&other_next, identity, quest, true),
        Err(LoadError::Stale)
    );
    assert!(!controller.fail(&other_next));
    assert_eq!(controller.begin(home, identity), Err(LoadError::Busy));
    assert_eq!(
        controller.verify_prepared(&next, identity, home, true),
        Err(LoadError::NotReady)
    );
    assert_eq!(
        controller.verify_prepared(&next, identity, quest, true),
        Ok(())
    );
    assert_eq!(controller.active(), Some(&old));
    assert_eq!(controller.pending(), Some(&next));
    assert_eq!(
        controller.commit(&next, changed, quest, true),
        Err(LoadError::Stale)
    );
    assert_eq!(
        controller.commit(&next, identity, quest, false),
        Err(LoadError::NotReady)
    );
    assert_eq!(controller.active(), Some(&old));
    assert!(controller.fail(&next));
    let replacement = controller.begin(quest, changed).unwrap();
    assert!(!controller.fail(&next));
    controller
        .commit(&replacement, changed, quest, true)
        .unwrap();
    assert_eq!(controller.active().unwrap().scene(), quest);
    assert!(controller.begin_back(changed).unwrap().is_none());
    let home_ticket = controller.begin(home, changed).unwrap();
    controller
        .commit(&home_ticket, changed, home, true)
        .unwrap();
    assert!(controller.begin_back(changed).unwrap().is_none());
    let next = controller.begin(quest, changed).unwrap();
    controller.commit(&next, changed, quest, true).unwrap();
    let back = controller.begin_back(changed).unwrap().unwrap();
    assert_eq!(back.scene(), home);
    assert_eq!(
        controller.commit(&back, changed, home, false),
        Err(LoadError::NotReady)
    );
    assert_eq!(controller.history().current(), Some(quest));
    assert!(controller.fail(&back));
    let back = controller.begin_back(changed).unwrap().unwrap();
    controller.commit(&back, changed, home, true).unwrap();
    assert_eq!(controller.history().current(), Some(home));
    assert!(controller.begin_back(changed).unwrap().is_none());
    let next = controller.begin(quest, changed).unwrap();
    controller.commit(&next, changed, quest, true).unwrap();
    let battle = SceneName::new("quest_battle").unwrap();
    let entry = controller.begin_replacing_history(battle, changed).unwrap();
    assert!(controller.fail(&entry));
    assert_eq!(controller.history().back_destination(), Some(home));
    let entry = controller.begin_replacing_history(battle, changed).unwrap();
    controller.commit(&entry, changed, battle, true).unwrap();
    assert_eq!(controller.history().current(), Some(battle));
    assert!(controller.begin_back(changed).unwrap().is_none());
}

#[test]
fn ticket_survives_the_request_buffers_and_compares_the_current_identity() {
    let mut controller = Controller::default();
    let ticket = {
        let build = String::from("fixed-build");
        let destination = String::from("quest_select");
        controller
            .begin(
                SceneName::new(&destination).unwrap(),
                Identity {
                    build: &build,
                    dictionary_generation: 3,
                },
            )
            .unwrap()
    };
    assert_eq!(ticket.request(), 1);
    assert_eq!(controller.pending(), Some(&ticket));
    let current_build = String::from("fixed-build");
    controller
        .commit(
            &ticket,
            Identity {
                build: &current_build,
                dictionary_generation: 3,
            },
            SceneName::new("quest_select").unwrap(),
            true,
        )
        .unwrap();
    assert!(controller.pending().is_none());
    assert_eq!(controller.active(), Some(&ticket));
}
