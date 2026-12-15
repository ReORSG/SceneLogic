use scene_logic::asset::{AssetPath, ImageSource, PathUse};
use scene_logic::edit::AssetRef;
use scene_logic::layout::Definition;
use scene_logic::loading::{Priority, Role, Stage};
use scene_logic::scene::{Asset, Placement, Scene, SceneError, Source};
use scene_logic::transition::{Controller, Identity, SceneName};
use scene_logic::visibility::{Toggle, ToggleEvent};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn prepared_scene_joins_layout_geometry_and_initial_visibility() {
    let path = AssetPath::new("./assets/images/sprite.png", PathUse::Runtime).unwrap();
    let image = ImageSource::file(path, None, PathUse::Runtime).unwrap();
    let placement = Some(Placement {
        position: [21.0, 14.0],
        scale: [1.0; 2],
        radians: 0.0,
        flip: [false; 2],
    });
    let toggle = Asset {
        placement,
        source: Source::Toggle {
            off: image,
            on: image,
            state: Toggle {
                initial_on: false,
                exclusive_group: None,
                events: &[ToggleEvent::ShowExisting("ui.image.panel")],
            },
        },
        labels: &[],
        se: Some("click"),
    };
    let panel = Asset {
        placement,
        source: Source::Image(image),
        labels: &[],
        se: None,
    };
    let left = AssetRef::parse("ui.toggle button.tab").unwrap();
    let right = AssetRef::parse("ui.image.panel").unwrap();
    let sound = Asset {
        placement: None,
        source: Source::Se(AssetPath::new("./assets/audio/click.hca", PathUse::Runtime).unwrap()),
        labels: &[],
        se: None,
    };
    let roots = [
        Definition {
            reference: left.clone(),
            data: &toggle,
            shows: Vec::new(),
        },
        Definition {
            reference: right.clone(),
            data: &panel,
            shows: Vec::new(),
        },
        Definition {
            reference: AssetRef::parse("se.click").unwrap(),
            data: &sound,
            shows: Vec::new(),
        },
    ];
    let order = [left.clone(), right.clone()];
    let scene = Scene {
        version: 2,
        name: SceneName::new("home").unwrap(),
        roots: &roots,
        asset_order: &order,
        critical: &[],
        prefetch: &[],
        scroll_groups: BTreeMap::new(),
    };
    let result = scene.prepare().unwrap();
    assert_eq!(result.layout.layers, order);
    assert_eq!(result.matrices[&right].project([0.0; 2]), [21.0, 14.0]);
    assert_eq!(result.visible, BTreeSet::from([left.as_str().to_owned()]));
    let mut controller = Controller::default();
    let ticket = controller
        .begin(
            scene.name,
            Identity {
                build: "test",
                dictionary_generation: 1,
            },
        )
        .unwrap();
    let visible = result.visible.iter().map(String::as_str).collect();
    let plan = result
        .load_plan(&ticket, Stage::Visible, &visible, &BTreeSet::new(), None)
        .unwrap();
    let texture = &plan.resources()["images/sprite.png"];
    assert_eq!(texture.priority(), Priority::Required);
    assert!(texture.uses.iter().any(|usage| usage.role == Role::On));
    assert!(texture.uses.iter().any(|usage| usage.role == Role::Off));
    assert_eq!(
        plan.resources()["audio/click.hca"].priority(),
        Priority::Required
    );
    assert!(matches!(
        Scene {
            version: 1,
            ..scene
        }
        .prepare(),
        Err(SceneError::Version)
    ));
}

#[test]
fn prepared_scene_rejects_unregistered_sound_and_invalid_transforms() {
    let path = AssetPath::new("./assets/images/sprite.png", PathUse::Runtime).unwrap();
    let image = ImageSource::file(path, None, PathUse::Runtime).unwrap();
    let reference = AssetRef::parse("ui.image.panel").unwrap();
    let bad_sound = Asset {
        placement: None,
        source: Source::Image(image),
        labels: &[],
        se: Some("missing"),
    };
    let bad_position = Asset {
        se: None,
        ..bad_sound
    };
    let order = [reference.clone()];
    for (data, expected) in [
        (&bad_sound, SceneError::Sound(reference.clone())),
        (&bad_position, SceneError::Placement(reference.clone())),
    ] {
        let roots = [Definition {
            reference: reference.clone(),
            data,
            shows: Vec::new(),
        }];
        let scene = Scene {
            version: 2,
            name: SceneName::new("home").unwrap(),
            roots: &roots,
            asset_order: &order,
            critical: &[],
            prefetch: &[],
            scroll_groups: BTreeMap::new(),
        };
        assert_eq!(scene.prepare().err(), Some(expected));
    }
}
