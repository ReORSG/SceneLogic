use super::*;

fn start_button_scene() -> SceneDocument {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let source = serde_json::json!({"file":"./assets/ui/button.png",
        "uv":{"u0":0,"v0":0,"u1":1,"v1":1}});
    document.asset_order.push("ui.button.start".into());
    document.assets.ui.button.insert(
        "start".into(),
        serde_json::json!({
            "px":0,"py":0,"sx":1,"sy":1,"rotate":0,
            "state":{"idle":source,"on push":source},
            "events":[{"type":"hide_scroll_group","group":"panel"},{"type":"show_scroll_group","group":"reveal"}],
            "transition":{"mode":"conditional","routes":[{"condition":"ready","scene":"home"}]}
        }),
    );
    document.scroll_groups.insert(
        "panel".into(),
        serde_json::json!({
            "px":0,"py":0,"width":20,"height":20,"scroll_x":false,"scroll_y":false,"members":[]
        }),
    );
    document
        .scroll_groups
        .insert("reveal".into(), document.scroll_groups["panel"].clone());
    document
}

#[test]
fn released_button_applies_scroll_then_resolves_allowed_transition() {
    use scene_logic::bindings::{Handler, InteractiveKind};
    use scene_logic::document::{ActionOutcome, ActionTransitionError, ControlIntent};
    use scene_logic::input::{Context, Press, Release, Target};
    use scene_logic::window::OutputLimits;
    let document = start_button_scene();
    let layout = document.layout().unwrap();
    let graph = document.visibility_graph(&layout).unwrap();
    let initial = graph.visibility(&graph.initial_on(), &Default::default());
    assert_eq!(initial.groups, [("panel", true), ("reveal", false)].into());
    let prepared = document
        .prepare(OutputLimits {
            max_side: 8192,
            max_pixels: 16_777_216,
        })
        .unwrap();
    let handlers = [(
        "start_action",
        Handler {
            kind: InteractiveKind::Button,
            scenes: None,
            executable: true,
            same_scene: false,
        },
    )]
    .into();
    let bindings = prepared
        .bind_actions([("start", "start_action")], &handlers)
        .unwrap();
    let press = Press {
        pointer: 1,
        target: Target::Button(&prepared.layout.layers[0]),
        context: Context {
            scene_instance: 1,
            layout_revision: 1,
        },
    };
    assert!(
        bindings
            .intent(Release {
                press,
                activate: false
            })
            .unwrap()
            .is_none()
    );
    let Some(ControlIntent::Button(intent)) = bindings
        .intent(Release {
            press,
            activate: true,
        })
        .unwrap()
    else {
        panic!("expected a button intent")
    };
    let mut overrides = Default::default();
    intent
        .apply_scroll(&initial.groups, &mut overrides)
        .unwrap();
    assert_eq!(overrides.get("panel"), Some(&false));
    assert_eq!(overrides.get("reveal"), Some(&true));
    assert_eq!(intent.action, Some("start_action"));
    let mut delegated = intent.begin_action().unwrap();
    assert_eq!(delegated.delegate(), Ok(()));
    assert_eq!(
        delegated.delegate(),
        Err(ActionTransitionError::DelegationUnavailable)
    );
    assert_eq!(
        intent.next_scene(delegated.complete(true, false).unwrap(), |_| panic!()),
        Ok(None)
    );
    assert_eq!(
        intent.begin_action().unwrap().complete(true, false),
        Err(ActionTransitionError::PermissionRequired)
    );
    assert_eq!(
        intent.next_scene(
            intent
                .begin_action()
                .unwrap()
                .complete(false, true)
                .unwrap(),
            |_| panic!()
        ),
        Ok(None)
    );
    let allowed = intent.begin_action().unwrap().complete(true, true).unwrap();
    assert_eq!(allowed, ActionOutcome::AllowTransition);
    assert_eq!(
        intent.next_scene(allowed, |condition| Some(condition == "ready")),
        Ok(SceneName::new("home"))
    );
    let mut intent = intent;
    intent.transition = Some(scene_logic::transition::Transition::back());
    assert_eq!(
        intent.next_request(ActionOutcome::PreventTransition, |_| panic!()),
        Ok(None)
    );
    assert_eq!(
        intent.next_request(ActionOutcome::AllowTransition, |_| panic!()),
        Ok(Some(scene_logic::document::TransitionRequest::Back))
    );
}

#[test]
fn external_button_index_distinguishes_embedded_definitions_from_references() {
    use scene_logic::bindings::BindingError;
    use scene_logic::document::ControlIndexError;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    for name in ["already_here", "ambiguous"] {
        document
            .assets
            .ui
            .button
            .insert(name.into(), serde_json::json!({}));
    }
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "events": [
                {"type":"show_existing","target":"ui.button.already_here"},
                {"type":"show","asset":{"group":"button","name":"ambiguous","data":{}}},
                {"type":"show","asset":{"group":"button","name":"embedded","data":{}}}
            ]
        }),
    );
    let index = document.control_index().unwrap();
    let names = index.button_names();
    assert_eq!(names.unique, ["already_here", "embedded"]);
    assert_eq!(names.ambiguous, ["ambiguous"]);
    assert_eq!(
        index
            .external_mapping([("embedded", 42_u32)], |id| *id == 42)
            .unwrap()["embedded"],
        42
    );
    assert_eq!(
        index.external_mapping([("embedded", 41_u32)], |id| *id == 42),
        Err(BindingError::UnknownExternalTarget("embedded"))
    );
    assert_eq!(
        index.external_mapping([("ambiguous", 42_u32)], |_| true),
        Err(BindingError::AmbiguousControl("ambiguous"))
    );
    document
        .assets
        .ui
        .button
        .insert("bad\nname".into(), serde_json::json!({}));
    assert!(matches!(
        document.control_index(),
        Err(ControlIndexError::InvalidControl)
    ));
    document.assets.ui.button.remove("bad\nname");
    document.assets.ui.toggle.get_mut("menu").unwrap()["events"][2]["asset"]["name"] =
        serde_json::json!("bad\tname");
    assert!(matches!(
        document.control_index(),
        Err(ControlIndexError::InvalidControl)
    ));
}

#[test]
fn embedded_button_transition_reads_conditions_in_wire_order() {
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "events": [{"type": "show", "asset": {
                "group": "button", "name": "start", "layer": 1,
                "critical": false, "prefetch": false, "data": {
                    "transition": {"mode": "conditional", "routes": [
                        {"condition": "ready", "scene": "home"},
                        {"condition": "fallback", "scene": "setup"}
                    ]}
                }
            }}]
        }),
    );
    let layout = document.layout().unwrap();
    let transitions = scene_logic::document::button_transitions(&layout).unwrap();
    let (reference, binding) = transitions.first_key_value().unwrap();
    assert_eq!(reference.as_str(), "ui.button.start");
    let mut evaluated = Vec::new();
    let destination = binding
        .as_transition()
        .resolve(|condition| {
            evaluated.push(condition.to_owned());
            Some(true)
        })
        .unwrap();
    assert_eq!(destination, SceneName::new("home"));
    assert_eq!(evaluated, ["ready"]);
}

#[test]
fn wire_toggle_switches_exclusive_group_and_existing_assets() {
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.scroll_groups.insert(
        "panels".into(),
        serde_json::json!({
            "px": 12, "py": 8, "width": 40, "height": 20,
            "scroll_x": false, "scroll_y": false,
            "members": ["ui.image.first", "ui.image.second"]
        }),
    );
    for (toggle, panel, default) in [("a", "first", "on"), ("b", "second", "off")] {
        let target = format!("ui.image.{panel}");
        document
            .asset_order
            .extend([format!("ui.toggle button.{toggle}"), target.clone()]);
        document
            .assets
            .ui
            .image
            .insert(panel.into(), serde_json::json!({}));
        document.assets.ui.toggle.insert(
            toggle.into(),
            serde_json::json!({
                "default": default,
                "group": "tabs",
                "events": [{"type": "show_existing", "target": target}]
            }),
        );
    }
    let layout = document.layout().unwrap();
    let graph = document.visibility_graph(&layout).unwrap();
    let initial = graph.initial_on();
    let visible = graph.visibility(&initial, &Default::default());
    assert!(visible.nodes.contains("ui.image.first"));
    assert!(!visible.nodes.contains("ui.image.second"));
    let next = graph
        .propose_toggle("ui.toggle button.b", true, &initial, &visible)
        .unwrap();
    let visible = graph.visibility(&next, &Default::default());
    assert!(!visible.nodes.contains("ui.image.first"));
    assert!(visible.nodes.contains("ui.image.second"));
    let groups = document.scroll_group_bindings().unwrap();
    assert_eq!(groups["panels"].viewport.rect.origin, [-8.0, -2.0]);
    assert_eq!(groups["panels"].viewport.axes, [false, false]);
    let mut renamed_group = document.clone();
    let viewport = renamed_group.scroll_groups.remove("panels").unwrap();
    renamed_group
        .scroll_groups
        .insert("枠".repeat(128), viewport.clone());
    assert!(renamed_group.scroll_group_bindings().is_ok());
    renamed_group
        .scroll_groups
        .insert("枠".repeat(129), viewport);
    assert_eq!(
        renamed_group.scroll_group_bindings(),
        Err(scene_logic::document::ScrollGroupError::Registry)
    );
    let button = serde_json::json!({"events": [{"type": "hide_scroll_group", "group": "panels"}]});
    let commands = scene_logic::document::scroll_commands(&button).unwrap();
    let mut overrides = Default::default();
    scene_logic::scroll::apply_group_commands(&visible.groups, &mut overrides, None, &commands)
        .unwrap();
    assert!(
        !graph
            .visibility(&next, &overrides)
            .nodes
            .contains("ui.image.second")
    );
    let source = scene_logic::edit::AssetRef::parse("ui.image.second").unwrap();
    let renamed = document.rename_asset(&source, "second_panel").unwrap();
    assert!(
        renamed
            .asset_order
            .contains(&"ui.image.second_panel".into())
    );
    assert_eq!(
        renamed.scroll_groups["panels"]["members"][1],
        "ui.image.second_panel"
    );
    assert_eq!(
        renamed.assets.ui.toggle["b"]["events"][0]["target"],
        "ui.image.second_panel"
    );
    let layout = renamed.layout().unwrap();
    assert!(renamed.visibility_graph(&layout).is_ok());
    let members = ["a"].into();
    let regrouped = renamed
        .configure_toggle_group(
            &members,
            scene_logic::document::ToggleGrouping::Independent,
            &Default::default(),
        )
        .unwrap();
    assert!(
        regrouped
            .assets
            .ui
            .toggle
            .values()
            .all(|toggle| toggle.get("group").is_none())
    );
    assert_eq!(regrouped.assets.ui.toggle["a"]["default"], "on");
}

#[test]
fn overlay_options_and_button_commands_are_validated_together() {
    use scene_logic::document::{
        OverlayCommand, OverlayOptions, button_overlay_commands, scroll_commands,
    };
    let mut value: serde_json::Value = serde_json::from_str(SCENE).unwrap();
    value["overlays"] = serde_json::json!(["picker"]);
    value["overlay_options"] = serde_json::json!({"close_on_outside_tap":true,
        "window_bounds":{"px":0,"py":0,"width":640,"height":400},"dim_below":false});
    value["assets"]["ui"]["button"]["open"] = serde_json::json!({"px":0,"py":0,"sx":1,"sy":1,"rotate":0,
        "state":{"idle":{"file":"./assets/a.png"},"on push":{"file":"./assets/a.png"}}});
    value["asset_order"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("ui.button.open"));
    let button = &mut value["assets"]["ui"]["button"]["open"];
    button["events"] =
        serde_json::json!([{"type":"open_overlay","scene":"picker"},{"type":"close_overlay"}]);
    let parsed = SceneDocument::from_resolved_value(value.clone(), None).unwrap();
    let options = parsed.overlay_options.unwrap();
    assert!(!options.dim_below);
    assert!(!options.outside([320., 200.]));
    assert!(options.outside([321., 0.]));
    assert!(OverlayOptions::default().dim_below);
    let button = parsed.assets.ui.button.values().next().unwrap();
    assert_eq!(
        button_overlay_commands(button).unwrap(),
        [
            OverlayCommand::Open(SceneName::new("picker").unwrap()),
            OverlayCommand::Close
        ]
    );
    assert!(scroll_commands(button).unwrap().is_empty());
    let mut invalid = value.clone();
    invalid["overlays"] = serde_json::json!([]);
    assert!(
        SceneDocument::from_resolved_value(invalid, None)
            .unwrap_err()
            .contains("unregistered open_overlay")
    );
    value["overlay_options"] = serde_json::json!({"close_on_outside_tap":true});
    assert!(SceneDocument::from_resolved_value(value, None).is_err());
}
#[test]
fn cycle_visibility_uses_only_the_selected_state_and_keeps_shared_targets() {
    use std::collections::BTreeMap;
    let mut value: serde_json::Value = serde_json::from_str(super::SCENE).unwrap();
    let image = serde_json::json!({"file":"./assets/icon.png","uv":{"u0":0,"v0":0,"u1":1,"v1":1}});
    value["assets"]["ui"]["image"]["shared"] = image.clone();
    value["assets"]["ui"]["image"]["first"] = image.clone();
    value["assets"]["ui"]["cycle button"]["choice"] = serde_json::json!({
        "px":0,"py":0,"sx":1,"sy":1,"rotate":0,
        "states":[
            {"name":"first","image":image,"events":[{"type":"show_existing","target":"ui.image.first"},{"type":"show_existing","target":"ui.image.shared"}]},
            {"name":"second","image":image,"events":[{"type":"show_existing","target":"ui.image.shared"}]}
        ]
    });
    value["asset_order"] = serde_json::json!([
        "ui.image.shared",
        "ui.image.first",
        "ui.cycle button.choice"
    ]);
    let scene = scene_logic::document::SceneDocument::from_resolved_value(value, None).unwrap();
    let layout = scene.layout().unwrap();
    for (name, first_visible) in [("second", false), ("first", true), ("second", false)] {
        let graph = scene
            .visibility_graph_with_cycles(
                &layout,
                &BTreeMap::from([("ui.cycle button.choice".into(), name.into())]),
            )
            .unwrap();
        let visible = graph.visibility(&graph.initial_on(), &BTreeMap::new());
        assert!(visible.nodes.contains("ui.image.shared"));
        assert_eq!(visible.nodes.contains("ui.image.first"), first_visible);
    }
}
