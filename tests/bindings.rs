use scene_logic::bindings::{BindingError, Control, Controls, Handler, InteractiveKind::*};
use scene_logic::transition::SceneName;
use std::collections::BTreeMap;

const ROOT: Control<'static> = Control {
    name: "root",
    kind: Button,
    root: true,
    has_transition: true,
};

#[test]
fn application_actions_validate_scope_kind_and_transition_ownership() {
    let home = SceneName::new("home").unwrap();
    let scope = [home];
    let controls = Controls::new([
        ROOT,
        Control {
            name: "nested",
            root: false,
            ..ROOT
        },
    ]);
    let mut handlers = BTreeMap::from([(
        "open",
        Handler {
            kind: Button,
            scenes: Some(&scope),
            executable: true,
            same_scene: true,
        },
    )]);
    assert_eq!(
        controls.actions(home, [("root", "open")], &handlers),
        Err(BindingError::TransitionConflict("root"))
    );
    assert_eq!(
        controls.actions(home, [("nested", "open")], &handlers),
        Err(BindingError::MissingControl("nested"))
    );
    handlers.get_mut("open").unwrap().same_scene = false;
    assert_eq!(
        controls
            .actions(home, [("root", "open")], &handlers)
            .unwrap()["root"],
        ("open", ROOT)
    );
    assert_eq!(
        controls.actions(
            SceneName::new("quest").unwrap(),
            [("root", "open")],
            &handlers
        ),
        Err(BindingError::WrongScope("open"))
    );
    handlers.get_mut("open").unwrap().kind = Toggle;
    assert_eq!(
        controls.actions(home, [("root", "open")], &handlers),
        Err(BindingError::UnavailableHandler("open"))
    );
}

#[test]
fn external_mapping_accepts_embedded_buttons_and_rejects_ambiguous_names() {
    let nested = Control {
        name: "nested",
        root: false,
        ..ROOT
    };
    let controls = Controls::new([
        ROOT,
        nested,
        Control {
            name: "toggle",
            kind: Toggle,
            ..ROOT
        },
    ]);
    assert_eq!(
        controls.external_mapping([("nested", 42_u32)], |id| *id == 42),
        Ok(BTreeMap::from([("nested", 42)]))
    );
    assert_eq!(
        controls.external_mapping([("toggle", 42_u32)], |_| true),
        Err(BindingError::MissingControl("toggle"))
    );
    assert_eq!(
        controls.external_mapping([("nested", 0_u32)], |id| *id != 0),
        Err(BindingError::UnknownExternalTarget("nested"))
    );
    assert_eq!(
        controls.external_mapping([("nested", 42), ("nested", 43)], |_| true),
        Err(BindingError::DuplicateKey("nested"))
    );
    let controls = Controls::new([
        ROOT,
        Control {
            root: false,
            ..ROOT
        },
    ]);
    assert_eq!(
        controls.external_mapping([("root", 42)], |_| true),
        Err(BindingError::AmbiguousControl("root"))
    );
}
