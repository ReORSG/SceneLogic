use scene_logic::loading::{
    Binding, Dependency, Plan, PlanError, Priority, Readiness, Role, Stage,
};
use scene_logic::transition::{Controller, Identity, SceneName};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn runnable_reads_keep_declared_priority_and_promote_discovered_dependencies() {
    use scene_logic::loading::FileReadOrder;
    let schedule = FileReadOrder::new(
        [
            ("images/Required.PNG", false),
            ("images/optional.png", false),
            ("images/required.png", true),
        ],
        ["animation.critical"],
    );
    let requests = [
        ("images/optional.png", None),
        ("images/texture.png", Some("animation.critical")),
        ("images/required.png", None),
        ("Images/required.png", None),
        ("images/optional.png", Some("animation.critical")),
        ("images/another.png", Some("animation.critical")),
    ];
    assert_eq!(schedule.ready_indices(&requests), [2, 4, 1, 5, 0, 3]);
}

#[test]
fn discovers_shared_dependencies_and_propagates_late_critical_usage() {
    let mut controller = Controller::default();
    let scene = SceneName::new("home").unwrap();
    let identity = Identity {
        build: "client",
        dictionary_generation: 2,
    };
    let stale = controller.begin(scene, identity).unwrap();
    controller.fail(&stale);
    let ticket = controller.begin(scene, identity).unwrap();
    let bindings = BTreeMap::from([
        (
            "ui.button.play",
            Binding {
                priority: Priority::Required,
                dependencies: &[
                    Dependency {
                        path: "main.plist",
                        role: Role::Plist,
                    },
                    Dependency {
                        path: "click.hca",
                        role: Role::Se,
                    },
                ],
            },
        ),
        (
            "ui.image.preview",
            Binding {
                priority: Priority::Prefetch,
                dependencies: &[Dependency {
                    path: "shared.plist",
                    role: Role::Plist,
                }],
            },
        ),
    ]);
    let empty = BTreeSet::new();
    let mut plan = Plan::prepare(
        &ticket,
        Stage::Entry,
        &BTreeSet::from(["ui.button.play"]),
        &empty,
        &empty,
        None,
        &bindings,
    )
    .unwrap();
    assert_eq!(plan.next_check().map(|(path, _)| path), Some("click.hca"));
    assert_eq!(
        plan.pending_required_references().collect::<BTreeSet<_>>(),
        BTreeSet::from(["ui.button.play"])
    );
    assert_eq!(
        plan.scheduled_resources()
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>(),
        ["click.hca", "main.plist", "shared.plist"]
    );
    assert_eq!(
        plan.pending_required_files().collect::<Vec<_>>(),
        [
            ("click.hca", "ui.button.play"),
            ("main.plist", "ui.button.play"),
        ]
    );
    assert_eq!(
        plan.complete(&stale, "main.plist", Ok(&[])),
        Err(PlanError::StaleTicket)
    );
    assert_eq!(
        plan.discover(&stale, "main.plist", &[]),
        Err(PlanError::StaleTicket)
    );
    assert_eq!(
        plan.finish(&stale, "main.plist", Ok(())),
        Err(PlanError::StaleTicket)
    );
    plan.complete(
        &ticket,
        "shared.plist",
        Ok(&[Dependency {
            path: "shared.png",
            role: Role::Texture,
        }]),
    )
    .unwrap();
    assert_eq!(
        plan.resources()["shared.png"].priority(),
        Priority::Prefetch
    );
    plan.discover(
        &ticket,
        "main.plist",
        &[Dependency {
            path: "shared.plist",
            role: Role::Plist,
        }],
    )
    .unwrap();
    plan.complete(&ticket, "click.hca", Ok(&[])).unwrap();
    assert_eq!(
        plan.resources()["shared.png"].priority(),
        Priority::Required
    );
    assert_eq!(plan.resources()["shared.png"].uses.len(), 2);
    assert_eq!(plan.next_check().map(|(path, _)| path), Some("main.plist"));
    assert!(!plan.critical_ready());
    plan.complete(&ticket, "shared.png", Err(())).unwrap();
    assert!(!plan.critical_ready());
    plan.complete(&ticket, "shared.png", Ok(&[])).unwrap();
    assert_eq!(plan.resources()["main.plist"].readiness, Readiness::Pending);
    assert!(!plan.critical_ready());
    plan.finish(&ticket, "main.plist", Ok(())).unwrap();
    assert!(plan.critical_ready());

    let uses_before = plan.resources()["shared.png"].uses.clone();
    plan.discover(
        &ticket,
        "main.plist",
        &[Dependency {
            path: "shared.plist",
            role: Role::Plist,
        }],
    )
    .unwrap();
    assert_eq!(plan.resources()["shared.png"].uses, uses_before);
    assert_eq!(plan.next_check().map(|(path, _)| path), Some("main.plist"));

    plan.complete(
        &ticket,
        "main.plist",
        Ok(&[Dependency {
            path: "replacement.png",
            role: Role::Texture,
        }]),
    )
    .unwrap();
    assert_eq!(
        plan.resources()["shared.png"].priority(),
        Priority::Prefetch
    );
    assert_eq!(
        plan.resources()["replacement.png"].priority(),
        Priority::Required
    );
    assert!(!plan.critical_ready());
    plan.complete(&ticket, "main.plist", Ok(&[])).unwrap();
    assert!(!plan.resources().contains_key("replacement.png"));
    assert!(plan.critical_ready());

    // A cycle must converge, and removing its entry must release inherited uses.
    let edge = |path| Dependency {
        path,
        role: Role::Plist,
    };
    plan.discover(&ticket, "shared.plist", &[edge("main.plist")])
        .unwrap();
    plan.discover(&ticket, "main.plist", &[edge("shared.plist")])
        .unwrap();
    assert_eq!(plan.resources()["main.plist"].uses.len(), 2);
    assert_eq!(
        plan.resources()["shared.plist"].priority(),
        Priority::Required
    );
    plan.discover(&ticket, "main.plist", &[]).unwrap();
    assert_eq!(
        plan.resources()["shared.plist"].priority(),
        Priority::Prefetch
    );
    assert_eq!(plan.resources()["main.plist"].uses.len(), 2);
}

#[test]
fn toggling_requires_only_newly_visible_critical_assets() {
    let mut controller = Controller::default();
    let ticket = controller
        .begin(
            SceneName::new("home").unwrap(),
            Identity {
                build: "client",
                dictionary_generation: 1,
            },
        )
        .unwrap();
    let bindings = BTreeMap::from([
        (
            "old",
            Binding {
                priority: Priority::Required,
                dependencies: &[Dependency {
                    path: "old.png",
                    role: Role::Image,
                }],
            },
        ),
        (
            "new",
            Binding {
                priority: Priority::Required,
                dependencies: &[Dependency {
                    path: "new.png",
                    role: Role::Image,
                }],
            },
        ),
    ]);
    let plan = Plan::prepare(
        &ticket,
        Stage::Toggle,
        &BTreeSet::new(),
        &BTreeSet::from(["old", "new"]),
        &BTreeSet::from(["old"]),
        None,
        &bindings,
    )
    .unwrap();
    assert_eq!(plan.resources()["old.png"].priority(), Priority::OnDemand);
    assert_eq!(plan.resources()["new.png"].priority(), Priority::Required);
}

#[test]
fn initial_plan_promotes_visible_prefetches_and_keeps_hidden_prefetches() {
    let ticket = Controller::default()
        .begin(
            SceneName::new("home").unwrap(),
            Identity {
                build: "client",
                dictionary_generation: 1,
            },
        )
        .unwrap();
    let visible_file = [Dependency {
        path: "visible.png",
        role: Role::Image,
    }];
    let hidden_file = [Dependency {
        path: "hidden.png",
        role: Role::Image,
    }];
    let bindings = BTreeMap::from([
        (
            "visible",
            Binding {
                priority: Priority::Prefetch,
                dependencies: &visible_file,
            },
        ),
        (
            "hidden",
            Binding {
                priority: Priority::Prefetch,
                dependencies: &hidden_file,
            },
        ),
    ]);
    let plan = Plan::prepare(
        &ticket,
        Stage::Initial,
        &BTreeSet::new(),
        &BTreeSet::from(["visible"]),
        &BTreeSet::new(),
        None,
        &bindings,
    )
    .unwrap();
    assert_eq!(
        plan.resources()["visible.png"].priority(),
        Priority::Required
    );
    assert_eq!(
        plan.resources()["hidden.png"].priority(),
        Priority::Prefetch
    );
}
