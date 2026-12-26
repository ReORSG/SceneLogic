use super::*;

#[test]
fn inserting_root_registrations_preserves_layers_and_rejects_embedded_collisions() {
    use scene_logic::document::DocumentEditError;
    use scene_logic::edit::{AssetRef, EditError};
    use scene_logic::layout::LoadingFlags;
    use serde_json::json;

    let document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let toggle = AssetRef::new(Kind::Toggle, "details").unwrap();
    let child = AssetRef::new(Kind::Image, "panel").unwrap();
    let toggle_data = json!({"events":[{"type":"show","asset":{
        "group":"image","name":"panel","layer":0,"critical":false,"prefetch":false,"data":{}
    }}]});
    let with_toggle = document
        .insert_root(&toggle, toggle_data, LoadingFlags::default())
        .unwrap();
    assert_eq!(
        with_toggle.layout().unwrap().layers,
        [child.clone(), toggle.clone()]
    );
    assert_eq!(
        with_toggle.insert_root(&child, json!({}), LoadingFlags::default()),
        Err(DocumentEditError::Edit(EditError::NameCollision(
            child.clone()
        )))
    );

    let sound = AssetRef::new(Kind::Se, "tap").unwrap();
    let with_sound = with_toggle
        .insert_root(
            &sound,
            json!({"file":"./assets/tap.hca"}),
            LoadingFlags {
                critical: false,
                prefetch: true,
            },
        )
        .unwrap();
    let layout = with_sound.layout().unwrap();
    assert_eq!(layout.layers, [child, toggle]);
    assert!(layout.nodes[&sound].loading.prefetch);
    assert!(with_toggle.assets.se.is_empty());
}

#[test]
fn editing_a_sound_updates_background_button_references() {
    use scene_logic::edit::AssetRef;

    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    document
        .assets
        .se
        .insert("tap".into(), serde_json::json!({}));
    document.assets.background.insert(
        "main".into(),
        serde_json::json!({"button": {"se": "tap"}, "metadata": {"se": "tap"}}),
    );
    let original = AssetRef::new(Kind::Se, "tap").unwrap();
    let renamed = document.rename_asset(&original, "confirm").unwrap();
    assert_eq!(renamed.assets.background["main"]["button"]["se"], "confirm");

    let selected = [AssetRef::new(Kind::Se, "confirm").unwrap()].into();
    let deleted = renamed
        .delete_assets(&selected, &Default::default())
        .unwrap();
    assert!(
        deleted.assets.background["main"]["button"]
            .get("se")
            .is_none()
    );
    assert_eq!(deleted.assets.background["main"]["metadata"]["se"], "tap");
}

#[test]
fn deleting_a_toggle_removes_its_child_and_compacts_remaining_layers() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    for (name, child, layer, default) in [("a", "first", 0, "on"), ("b", "second", 3, "off")] {
        document
            .asset_order
            .push(format!("ui.toggle button.{name}"));
        document.assets.ui.toggle.insert(
            name.into(),
            serde_json::json!({
                "default": default, "group": "tabs",
                "events": [{"type": "show", "asset": {
                    "group": "image", "name": child, "layer": layer,
                    "critical": false, "prefetch": false, "data": {}
                }}]
            }),
        );
    }
    document.critical.push("ui.toggle button.a".into());
    document.scroll_groups.insert(
        "panels".into(),
        serde_json::json!({
            "px": 0, "py": 0, "width": 100, "height": 90, "scroll_x": false, "scroll_y": true,
            "members": ["ui.image.first", "ui.image.second"]
        }),
    );
    let selected = [scene_logic::edit::AssetRef::parse("ui.toggle button.a").unwrap()].into();
    let next = document
        .delete_assets(&selected, &Default::default())
        .unwrap();
    assert!(next.critical.is_empty());
    assert_eq!(
        next.scroll_groups["panels"]["members"],
        serde_json::json!(["ui.image.second"])
    );
    let survivor = &next.assets.ui.toggle["b"];
    assert!(survivor.get("group").is_none());
    assert_eq!(survivor["default"], "off");
    assert_eq!(survivor["events"][0]["asset"]["layer"], 1);
    let layout = next.layout().unwrap();
    assert!(next.visibility_graph(&layout).is_ok());
}

#[test]
fn converts_image_to_toggle_and_back_without_leaving_child_references() {
    use scene_logic::document::ImageState;
    use scene_logic::edit::AssetRef;
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    let image = AssetRef::parse("ui.image.banner").unwrap();
    let toggle = AssetRef::parse("ui.toggle button.banner").unwrap();
    document.asset_order.push(image.as_str().into());
    document.prefetch.push(image.as_str().into());
    document.assets.ui.image.insert(
        "banner".into(),
        serde_json::json!({
            "file": "./assets/ui/banner.png", "px": 21, "py": 8, "sx": 2, "sy": 1, "rotate": 0
        }),
    );
    let mut next = document
        .convert_visual_asset(&image, Kind::Toggle, None, &Default::default())
        .unwrap();
    assert_eq!(next.prefetch, [toggle.as_str()]);
    let record = next.assets.ui.toggle.get_mut("banner").unwrap();
    assert_eq!(record["default"], "off");
    assert_eq!(record["state"]["on"]["uv"]["u1"], 1);
    record["state"]["on"]["file"] = "./assets/ui/active.png".into();
    record["events"] = serde_json::json!([{"type":"show", "asset":{
        "group":"image", "name":"child", "layer":1, "critical":false, "prefetch":false, "data":{}
    }}]);
    let next = next
        .convert_visual_asset(
            &toggle,
            Kind::Image,
            Some(ImageState::Pressed),
            &Default::default(),
        )
        .unwrap();
    assert_eq!(next.asset_order, [image.as_str()]);
    assert_eq!(next.prefetch, [image.as_str()]);
    assert_eq!(
        next.assets.ui.image["banner"]["file"],
        "./assets/ui/active.png"
    );
    assert_eq!(next.assets.ui.image["banner"]["sx"], 2);
    assert_eq!(next.layout().unwrap().nodes.len(), 1);
}

#[test]
fn duplicate_toggle_keeps_text_and_appends_a_distinct_show_subtree() {
    use scene_logic::edit::AssetRef;
    let title = SceneName::new("title").unwrap();
    let mut document = resolved_scene(SCENE, title).unwrap();
    document.asset_order.push("ui.toggle button.menu".into());
    document.assets.ui.toggle.insert(
        "menu".into(),
        serde_json::json!({
            "px": 10, "py": 20, "sx": 1, "sy": 1, "rotate": 0, "group": "tabs",
            "texts": [{"text": "Label"}],
            "events": [{"type": "show", "asset": {
                "group": "image", "name": "panel", "layer": 0,
                "critical": false, "prefetch": false, "data": {}
            }}]
        }),
    );
    let root = AssetRef::parse("ui.toggle button.menu").unwrap();
    let child = AssetRef::parse("ui.image.panel").unwrap();
    assert!(
        document
            .duplicate_asset(&root, "copy", &Default::default())
            .is_err()
    );
    let next = document
        .duplicate_asset(&root, "copy", &[(child, "copy_panel".into())].into())
        .unwrap();
    let copy = &next.assets.ui.toggle["copy"];
    assert!(copy.get("group").is_none());
    assert_eq!(copy["px"].as_f64(), Some(42.0));
    assert_eq!(copy["py"].as_f64(), Some(-12.0));
    assert_eq!(copy["texts"], document.assets.ui.toggle["menu"]["texts"]);
    let layout = next.layout().unwrap();
    assert_eq!(
        layout
            .layers
            .iter()
            .map(AssetRef::as_str)
            .collect::<Vec<_>>(),
        [
            "ui.image.panel",
            "ui.toggle button.menu",
            "ui.image.copy_panel",
            "ui.toggle button.copy",
        ]
    );
}

#[test]
fn copying_roots_from_a_snapshot_preserves_layer_order_and_remaps_targets() {
    use scene_logic::edit::AssetRef;
    use serde_json::json;

    let title = SceneName::new("title").unwrap();
    let mut destination = resolved_scene(SCENE, title).unwrap();
    let place = json!({"px": 5, "py": 11, "sx": 1, "sy": 1, "rotate": 0});
    destination
        .assets
        .ui
        .image
        .insert("shared".into(), place.clone());
    destination.asset_order.push("ui.image.shared".into());
    let mut source = destination.clone();
    source.scene = "source".into();
    source
        .assets
        .se
        .insert("tap".into(), json!({"file":"./assets/source.hca"}));
    destination
        .assets
        .se
        .insert("tap".into(), json!({"file":"./assets/destination.hca"}));
    source.assets.ui.image.insert("panel".into(), place.clone());
    source
        .assets
        .ui
        .image
        .insert("source_only".into(), place.clone());
    source.assets.ui.toggle.insert(
        "menu".into(),
        json!({
            "px": 5, "py": 11, "sx": 1, "sy": 1, "rotate": 0, "group": "tabs", "se":"tap",
            "events": [
                {"type": "show_existing", "target": "ui.image.panel"},
                {"type": "hide", "target": "ui.image.source_only"},
                {"type": "show_existing", "target": "ui.image.shared"},
                {"type": "show", "asset": {"group":"image", "name":"inner", "layer": 1,
                    "critical": false, "prefetch": false, "data": place}}
            ],
        }),
    );
    source.asset_order = [
        "ui.toggle button.menu",
        "ui.image.panel",
        "ui.image.shared",
        "ui.image.source_only",
    ]
    .map(str::to_owned)
    .into();
    let menu = AssetRef::parse("ui.toggle button.menu").unwrap();
    let panel = AssetRef::parse("ui.image.panel").unwrap();
    let inner = AssetRef::parse("ui.image.inner").unwrap();
    let roots = [panel.clone(), menu.clone()].into();
    let names = [
        (panel, "panel_2".into()),
        (menu, "menu_2".into()),
        (inner, "inner_2".into()),
    ]
    .into();
    let next = destination
        .copy_roots(&source, &roots, &names, [64.0, -64.0])
        .unwrap();
    assert_eq!(destination.asset_order, ["ui.image.shared"]);
    assert_eq!(
        next.asset_order,
        [
            "ui.image.shared",
            "ui.toggle button.menu_2",
            "ui.image.panel_2"
        ]
    );
    let copied = &next.assets.ui.toggle["menu_2"];
    assert_eq!(copied["se"], "tap_2");
    assert_eq!(next.assets.se["tap_2"], source.assets.se["tap"]);
    assert_eq!(copied["events"][0]["target"], "ui.image.panel_2");
    assert_eq!(copied["events"].as_array().unwrap().len(), 3);
    assert_eq!(copied["events"][1]["target"], "ui.image.shared");
    assert_eq!(copied["events"][2]["asset"]["name"], "inner_2");
    assert_eq!(copied["events"][2]["asset"]["layer"], 2);
    assert_eq!(copied["px"], 69.0);
    assert_eq!(copied["py"], -53.0);
    assert!(next.copy_roots(&source, &roots, &names, [0.0; 2]).is_err());
}

#[test]
fn scroll_group_renaming_and_deletion_update_button_commands() {
    let mut document = resolved_scene(SCENE, SceneName::new("title").unwrap()).unwrap();
    document.asset_order.push("ui.button.open".into());
    document.assets.ui.button.insert(
        "open".into(),
        serde_json::json!({
            "events": [{"type": "toggle_scroll_group", "group": "old"}]
        }),
    );
    let settings = serde_json::json!({
        "px": 0, "py": 0, "width": 100, "height": 90,
        "scroll_x": false, "scroll_y": true, "members": []
    });
    let document = document
        .set_scroll_group(None, "old", settings.clone())
        .unwrap();
    let renamed = document
        .set_scroll_group(Some("old"), "new", settings)
        .unwrap();
    assert_eq!(
        renamed.assets.ui.button["open"]["events"][0]["group"],
        "new"
    );
    let removed = renamed.remove_scroll_group("new").unwrap();
    assert!(
        removed.assets.ui.button["open"]["events"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        serde_json::to_value(removed)
            .unwrap()
            .get("scroll_groups")
            .is_none()
    );
}

#[test]
fn draft_root_order_preserves_unplaced_registry_entries() {
    let roots = ["ui.image.a", "ui.image.b", "ui.image.c", "ui.image.d"].map(String::from);
    let order = serde_json::json!(["ui.image.d", null, "ui.image.b", "ui.image.d"]);
    let sorted = scene_logic::document::draft_root_order(&roots, order.as_array().unwrap());
    assert_eq!(sorted, [1, 3, 0, 2]);
}
