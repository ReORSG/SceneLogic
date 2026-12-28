use scene_logic::asset::{AssetPath, PathUse};
use scene_logic::export::{
    Catalog, ExportDocument, ExportDocumentError, ExportError, Kind, MotionIndex,
    armature_duration, classify, default_armature_atlas,
};

fn path(text: &str) -> AssetPath<'_> {
    AssetPath::new(text, PathUse::Runtime).unwrap()
}

#[test]
fn raw_export_indexes_only_actions_of_the_identified_format() {
    let armature = br#"{
        "armature_data":[{"name":"hero"}],
        "animation_data":[{"name":"hero","mov_data":[{"name":"idle"}]}],
        "animation":{"actionlist":[{"name":"unrelated_widget_action"}]}
    }"#;
    let document = ExportDocument::parse(armature, 4096).unwrap();
    assert_eq!(document.kind(), Kind::Armature);
    let motions = document.armature_motions().unwrap();
    assert_eq!(motions.resolve(None, "idle"), Ok(("hero", "idle")));
    assert_eq!(
        motions.resolve(None, "unrelated_widget_action"),
        Err(ExportError::MissingMotion)
    );
    let widget = br#"{"widgetTree":{},"animation":{"actionlist":[{"name":"open","loop":true}]}}"#;
    let document = ExportDocument::parse(widget, 4096).unwrap();
    assert_eq!(document.kind(), Kind::Widget);
    assert_eq!(document.widget_actions().unwrap()["open"]["loop"], true);
    let value = scene_logic::json::parse_value(std::str::from_utf8(widget).unwrap()).unwrap();
    let existing = ExportDocument::from_value(value).unwrap();
    assert_eq!(existing.kind(), document.kind());
    assert_eq!(
        existing.widget_actions().unwrap(),
        document.widget_actions().unwrap()
    );
    assert!(matches!(
        ExportDocument::parse(widget, 16),
        Err(ExportDocumentError::Size)
    ));
    assert!(matches!(
        ExportDocument::parse(br#"{"widgetTree":{},"armature_data":[]}"#, 4096),
        Err(ExportDocumentError::Structure(ExportError::AmbiguousKind))
    ));
}

#[test]
fn armature_skeleton_preserves_source_order_metadata_and_resolves_parents() {
    let fixture = br#"{"armature_data":[{"name":"hero","bone_data":[
        {"name":"hand","parent":"body","x":3,"dI":-1,"z":2},
        {"name":"body","x":10,"cX":2}
    ]}]}"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let skeleton = document.skeleton("hero").unwrap();
    assert_eq!(skeleton.bones[0].name, "body");
    assert_eq!(skeleton.bones[1].source_index, 0);
    assert_eq!(skeleton.bones[1].parent, Some(0));
    let pose = skeleton.rest_pose().unwrap();
    assert_eq!(pose[1].matrix.project([0.0, 0.0]), [16.0, 0.0]);
    assert_eq!(pose[1].display, None);

    let cyclic = br#"{"armature_data":[{"name":"hero","bone_data":[
        {"name":"hand","parent":"body"},{"name":"body","parent":"hand"}
    ]}]}"#;
    let document = ExportDocument::parse(cyclic, 4096).unwrap();
    assert!(matches!(
        document.skeleton("hero"),
        Err(scene_logic::export::ArmatureError::ParentCycle("hand"))
    ));
}

#[test]
fn armature_movement_samples_fractional_keys_and_retains_raw_duration() {
    assert_eq!(armature_duration(-1.0, 3.5), Some(4.0));
    assert_eq!(armature_duration(0.0, -3.0), Some(1.0));
    assert_eq!(armature_duration(2.0, 3.5), Some(2.0));
    assert_eq!(armature_duration(2.5, 3.5), None);
    assert_eq!(armature_duration(0.0, f64::INFINITY), None);
    assert_eq!(armature_duration(0.0, 9_007_199_254_740_991.0), None);
    let fixture = br#"{"armature_data":[{"name":"hero","bone_data":[{"name":"body","x":10}]}],
        "animation_data":[{"name":"hero","mov_data":[{"name":"idle","dr":-1,"lp":1,
        "mov_bone_data":[{"name":"body","frame_data":[
            {"fi":3.5,"x":10,"dI":2},{"fi":0.5,"x":4,"dI":1}
        ]}]}]}]}"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let movement = document.armature_movement(Some("hero"), "idle").unwrap();
    assert_eq!(movement.source_duration, -1.0);
    assert_eq!(movement.duration, 4.0);
    assert!(movement.looping);
    let pose = movement.pose(2.0 / 60.0).unwrap();
    assert_eq!(pose[0].matrix.project([0.0, 0.0]), [17.0, 0.0]);
    assert_eq!(pose[0].display, Some(1));
    assert_eq!(
        movement.pose(4.0 / 60.0).unwrap()[0]
            .matrix
            .project([0.0, 0.0]),
        [14.0, 0.0]
    );
    let repeated = std::str::from_utf8(fixture)
        .unwrap()
        .replace("\"fi\":3.5", "\"fi\":0.5");
    let repeated = ExportDocument::parse(repeated.as_bytes(), 4096).unwrap();
    assert!(repeated.armature_movement(Some("hero"), "idle").is_err());
    let preview = repeated
        .armature_movement_for_preview(Some("hero"), "idle")
        .unwrap();
    assert!(preview.pose(0.5 / 60.0).is_ok());
}

#[test]
fn armature_draw_uses_selected_skin_and_discrete_blend_in_z_order() {
    let fixture = br#"{"armature_data":[{"name":"hero","bone_data":[
        {"name":"front","z":3,"display_data":[{"name":"front.png"}]},
        {"name":"unsupported","display_data":[{"displayType":99}]},
        {"name":"body","x":10,"display_data":[{"name":"body.png","skin_data":[{"x":2},{"x":99}]}]}
    ]}],"animation_data":[{"name":"hero","mov_data":[{"name":"idle","dr":2,
        "mov_bone_data":[{"name":"body","frame_data":[
            {"fi":0,"z":5,"bd_src":1,"bd_dst":1},{"fi":1,"z":0}
        ]}]}]}]}"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let movement = document.armature_movement(None, "idle").unwrap();
    let first = movement.render_pose(0.0).unwrap();
    assert_eq!(first.draw.len(), 2);
    assert_eq!(first.draw[1].display.name, Some("body.png"));
    assert_eq!(first.draw[1].matrix.project([0.0, 0.0]), [12.0, 0.0]);
    assert_eq!(first.draw[1].blend, [1, 1]);
    let last = movement.render_pose(2.0 / 60.0).unwrap();
    assert!(last.finished);
    assert_eq!(last.draw[0].display.name, Some("body.png"));
    assert_eq!(last.draw[0].blend, [770, 771]);
}

#[test]
fn armature_particle_pose_uses_the_bone_transform_and_visible_interval() {
    use scene_logic::animation::particle::GravityEmitter;

    let fixture = br#"{"armature_data":[{"name":"hero","bone_data":[
        {"name":"body","x":10,"display_data":[
            {"name":"body.png"},{"name":"spark.plist","displayType":2,"skin_data":[{"x":99}]}
        ]}
    ]}],"animation_data":[{"name":"hero","mov_data":[{"name":"flash","dr":300,
        "mov_bone_data":[{"name":"body","frame_data":[
            {"fi":0,"dI":-1},{"fi":30,"dI":0},{"fi":90,"dI":1},
            {"fi":120,"dI":99},{"fi":150,"dI":1}
        ]}]}]}]}"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let movement = document.armature_movement(None, "flash").unwrap();
    let emitter = GravityEmitter::from_json(&serde_json::json!({
        "emitterType":0,"maxParticles":2,"particleLifespan":2
    }))
    .unwrap();
    let visible = movement.render_pose(1.5).unwrap();
    let draw = visible.draw[0];
    assert_eq!(draw.display.name, Some("spark.plist"));
    assert_eq!(draw.matrix.project([0.0, 0.0]), [10.0, 0.0]);
    assert_eq!(draw.particles(&emitter, [16, 16]).unwrap().len(), 1);
    assert!(movement.render_pose(2.0).unwrap().draw.is_empty());
    let restarted = movement.render_pose(2.5).unwrap();
    assert!(
        restarted.draw[0]
            .particles(&emitter, [16, 16])
            .unwrap()
            .is_empty()
    );
    let later = movement.render_pose(3.5).unwrap();
    assert_eq!(
        later.draw[0].particles(&emitter, [16, 16]).unwrap().len(),
        1
    );
}

#[test]
fn widget_export_resolves_track_tags_and_samples_inherited_pose() {
    let fixture = br#"{
        "designWidth":100,"designHeight":80,
        "widgetTree":{"classname":"Panel","options":{"width":100,"height":80,"opacity":128},
            "children":[{"classname":"LoadingBar","options":{"actiontag":7,"width":20,"height":8,
                          "percent":50,"textureData":{"path":"fill.png"}}}]},
        "animation":{"actionlist":[{"name":"open","unittime":0.5,"actionnodelist":[
            {"ActionTag":7,"actionframelist":[{"frameid":0,"positionx":4},{"frameid":2,"positionx":8}]}
        ]}]}
    }"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let model = document.widget_model().unwrap();
    let action = model.action(&document, "open").unwrap();
    assert_eq!(action.duration, 3);
    let pose = model
        .pose(&action, 0.5, |name| {
            assert_eq!(name, "fill.png");
            Ok(Some([20.0, 8.0]))
        })
        .unwrap();
    assert_eq!(pose.draw.len(), 1);
    assert_eq!(pose.draw[0].matrix.project([0.0, 0.0]), [-94.0, -80.0]);
    assert_eq!(pose.draw[0].fraction, 0.5);
    assert_eq!(pose.draw[0].alpha, 128.0 / 255.0);
    let geometry = pose.draw[0]
        .geometry(scene_logic::uv::TextureSize::new(20, 8).unwrap(), 1)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.patch.uv.edges(), [0.0, 0.0, 0.5, 1.0]);
    assert_eq!(
        scene_logic::animation::sprite_bounds([geometry])
            .unwrap()
            .unwrap()
            .size,
        [10.0, 8.0]
    );
}

#[test]
fn widget_label_preserves_action_and_draw_order() {
    let document = ExportDocument::from_value(serde_json::json!({
        "widgetTree":{"classname":"Panel","options":{"width":100,"height":80},
            "children":[
                {"classname":"Label","options":{"name":"caption","width":40,"height":20,
                    "text":"Loading","fontSize":16,"colorG":12,"ZOrder":2}},
                {"classname":"ImageView","options":{"width":20,"height":10,
                    "fileName":"background.png","ZOrder":1}}
            ]},
        "animation":{"actionlist":[{"name":"action","actionnodelist":[
            {"name":"caption","actionframelist":[{"frameid":0,"opacity":128}]}
        ]}]}
    }))
    .unwrap();
    let model = document.widget_model().unwrap();
    let label = model.nodes[1].label.as_ref().unwrap();
    assert_eq!(label.text, "Loading");
    assert_eq!(label.color, [255, 12, 255, 255]);
    let action = model.action(&document, "action").unwrap();
    let pose = model
        .pose_with_labels(&action, 0., |_, node| {
            Ok((node.image.is_some() || node.label.is_some()).then_some(node.size))
        })
        .unwrap();
    assert_eq!(
        pose.draw.iter().map(|draw| draw.node).collect::<Vec<_>>(),
        vec![2, 1]
    );
    assert_eq!(pose.draw[1].alpha, 128.0 / 255.0);
}

#[test]
fn export_dependencies_prefer_exact_references_and_report_ambiguous_fallback() {
    let export = path("./assets/models/a/export/Hero.ExportJson");
    let a = path("./assets/models/a/textures/Hero0.PLIST");
    let b = path("./assets/models/a/atlas/hero0.plist");
    let catalog = Catalog::new(export, [a, b]).unwrap();
    assert_eq!(default_armature_atlas(export).as_deref(), Ok("Hero0.plist"));
    assert_eq!(catalog.resolve("textures\\hero0.plist"), Ok(Some(a)));
    assert_eq!(catalog.resolve("./textures/hero0.plist"), Ok(Some(a)));
    assert_eq!(
        catalog.resolve("hero0.plist"),
        Err(ExportError::AmbiguousDependency)
    );
    assert_eq!(
        catalog.resolve("../hero0.plist"),
        Err(ExportError::InvalidReference)
    );
    assert_eq!(catalog.resolve("missing.plist"), Ok(None));
}

#[test]
fn export_peer_search_respects_the_asset_root_and_conventional_folders() {
    let sibling = path("./assets/textures/hero.png");
    let root_texture = path("./assets/root.png");
    let nested = path("./assets/deep/textures/hidden.png");
    let candidates = [sibling, root_texture, nested];
    let catalog = Catalog::new(path("./assets/animation/hero.ExportJson"), candidates).unwrap();
    assert_eq!(catalog.resolve("hero.png"), Ok(Some(sibling)));
    assert_eq!(catalog.resolve("root.png"), Ok(Some(root_texture)));
    assert_eq!(catalog.resolve("hidden.png"), Ok(None));

    let catalog = Catalog::new(path("./assets/custom/hero.ExportJson"), candidates).unwrap();
    assert_eq!(catalog.resolve("hero.png"), Ok(None));
    assert_eq!(catalog.resolve("root.png"), Ok(None));
}

#[test]
fn export_wire_dependencies_keep_missing_explicit_paths_and_scope_defaults() {
    let export = path("./assets/models/hero/export/hero.ExportJson");
    let nearby = path("./assets/models/hero/export/hero0.plist");
    let sibling = path("./assets/models/hero/textures/hero0.plist");
    let picture = path("./assets/models/hero/textures/hero0.png");
    let catalog = Catalog::new(export, [nearby, sibling, picture]).unwrap();
    let document = ExportDocument::parse(br#"{"armature_data":[]}"#, 4096).unwrap();
    let inferred = document.dependencies(export, &catalog).unwrap();
    assert_eq!(inferred.atlases[0].path, Some(nearby));
    assert_eq!(inferred.images[0].path, Some(picture));
    assert!(inferred.atlases[0].inferred && inferred.images[0].inferred);

    let document = ExportDocument::parse(
        br#"{
        "armature_data":[{"bone_data":[{"display_data":[
            {"displayType":2,"plist":"hero0.plist","name":"ignored.plist"},
            {"displayType":2,"name":"other.plist"},
            {"displayType":2,"plist":"hero0.plist"},
            {"displayType":2,"plist":false,"name":"invalid-fallback.plist"},
            {"displayType":2},
            {"displayType":0,"name":"sprite.png"}
        ]}]}],"config_file_path":"missing.plist","config_png_path":[]
    }"#,
        4096,
    )
    .unwrap();
    assert_eq!(
        document
            .particle_display_references()
            .cloned()
            .collect::<Vec<_>>(),
        vec![
            serde_json::json!("hero0.plist"),
            serde_json::json!("other.plist"),
            serde_json::json!("hero0.plist"),
            serde_json::json!(false),
            serde_json::Value::Null
        ]
    );
    let explicit = document.dependencies(export, &catalog).unwrap();
    assert_eq!(explicit.atlases[0].reference, "missing.plist");
    assert_eq!(explicit.atlases[0].path, None);
    assert!(!explicit.atlases[0].inferred);
    assert!(explicit.images.is_empty());
    assert_eq!(explicit.particles.len(), 2);
    assert_eq!(explicit.particles[0].reference, "hero0.plist");
    assert_eq!(explicit.particles[0].path, Some(nearby));
    assert!(!explicit.particles[0].inferred);
    assert_eq!(explicit.particles[1].reference, "other.plist");
    assert_eq!(explicit.particles[1].path, None);
}

#[test]
fn display_resolver_applies_metadata_scope_and_never_hides_missing_frames() {
    use scene_logic::export::{DisplayAsset, DisplayError, Sprite, SpriteIndex};
    use scene_logic::uv::TextureSize;
    let export = path("./assets/units/hero.ExportJson");
    let atlas = path("./assets/units/atlas.plist");
    let other = path("./assets/units/other.plist");
    let image = path("./assets/units/standalone.png");
    let catalog = Catalog::new(export, [atlas, other, image]).unwrap();
    let sprites = SpriteIndex::new([
        Sprite {
            atlas,
            frame: "facing.png",
        },
        Sprite {
            atlas: other,
            frame: "facing.png",
        },
    ]);
    let fixture = br#"{"armature_data":[],"texture_data":[
        {"name":"facing.jpg","plistFile":"atlas.plist","pX":0.25,"width":16},
        {"name":"standalone.png","plistFile":""}
    ]}"#;
    let document = ExportDocument::parse(fixture, 4096).unwrap();
    let resolver = document.display_resolver().unwrap();
    let binding = resolver
        .resolve(
            "folder\\facing.JPG",
            None,
            &catalog,
            &sprites,
            PathUse::Runtime,
        )
        .unwrap();
    assert_eq!(
        binding.asset,
        DisplayAsset::Atlas(Sprite {
            atlas,
            frame: "facing.png"
        })
    );
    assert_eq!(binding.pivot, [0.25, 0.5]);
    assert_eq!(
        binding.validate_extent(TextureSize::new(15, 32).unwrap()),
        Err(DisplayError::DimensionMismatch)
    );
    assert_eq!(
        resolver
            .resolve(
                "folder\\standalone.jpg",
                Some(""),
                &catalog,
                &sprites,
                PathUse::Runtime
            )
            .unwrap()
            .asset,
        DisplayAsset::File(image)
    );
    assert_eq!(
        resolver.resolve(
            "standalone",
            Some("atlas.plist"),
            &catalog,
            &sprites,
            PathUse::Runtime
        ),
        Err(DisplayError::Reference(ExportError::MissingSprite))
    );
}

#[test]
fn motion_lookup_uses_structure_and_accepts_an_explicit_armature() {
    assert_eq!(classify(true, false), Ok(Kind::Armature));
    assert_eq!(classify(true, true), Err(ExportError::AmbiguousKind));
    let motions = MotionIndex::new([("a", "idle"), ("b", "idle"), ("b", "attack")]).unwrap();
    assert_eq!(
        motions.resolve(None, "idle"),
        Err(ExportError::AmbiguousMotion)
    );
    assert_eq!(motions.resolve(Some("b"), "idle"), Ok(("b", "idle")));
    assert_eq!(motions.resolve(None, "attack"), Ok(("b", "attack")));
    assert_eq!(
        motions.resolve(Some("a"), "attack"),
        Err(ExportError::MissingMotion)
    );
}

#[test]
fn sprite_names_resolve_uniquely_with_an_explicit_atlas() {
    use scene_logic::export::{Sprite, SpriteIndex};
    let atlas = path("./assets/models/a/hero.plist");
    let first = Sprite {
        atlas,
        frame: "Hero.png",
    };
    let second = Sprite {
        atlas: path("./assets/models/b/hero.plist"),
        frame: "hero.jpg",
    };
    let index = SpriteIndex::new([first, second]);
    assert_eq!(index.resolve("HERO", Some(atlas)), Ok(Some(first)));
    assert_eq!(
        index.resolve("hero", None),
        Err(ExportError::AmbiguousSprite)
    );
    assert_eq!(
        index.resolve("absent", Some(atlas)),
        Err(ExportError::MissingSprite)
    );
}

#[test]
fn export_json_preserves_number_types_and_rejects_duplicate_fields() {
    let input = br#"{"armature_data":[{"name":"hero","x":1.25,"cX":1e-2,"dI":-1}]}"#;
    let document = ExportDocument::parse(input, input.len()).unwrap();
    let bone = &document.raw()["armature_data"][0];
    assert_eq!(bone["x"].as_f64(), Some(1.25));
    assert_eq!(bone["cX"].as_f64(), Some(0.01));
    assert_eq!(bone["dI"].as_i64(), Some(-1));
    assert!(ExportDocument::parse(input, input.len() - 1).is_err());
    assert!(ExportDocument::parse(br#"{"armature_data":[],"armature_data":[]}"#, 4096).is_err());
}

#[test]
fn dynamic_frames_require_exact_context_and_preserve_static_validation() {
    use scene_logic::{
        atlas::{AnimationFrameGeometry, animation_plist_frame_geometry, plist_frame_geometry},
        export::{DynamicDisplayKind, dynamic_frame_kind},
    };
    let export = path("./assets/chain.ExportJson");
    let atlas = path("./assets/chain0.plist");
    let plist = scene_logic::plist::parse(br#"<plist><dict><key>frames</key><dict>
        <key>card_n_0000.png</key><dict><key>frame</key><string>{{0,0},{1,1}}</string><key>sourceColorRect</key><string>{{-2,-2},{1,1}}</string></dict>
        <key>chain_f09.png</key><dict><key>frame</key><string>{{0,0},{1,1}}</string><key>sourceColorRect</key><string>{{-2,-2},{1,1}}</string></dict>
        <key>normal.png</key><dict><key>frame</key><string>{{2,3},{4,5}}</string></dict>
        </dict></dict></plist>"#).unwrap();
    assert!(plist_frame_geometry(&plist).is_err());
    let frames = animation_plist_frame_geometry(&plist, export, atlas).unwrap();
    assert_eq!(
        frames["card_n_0000.png"],
        AnimationFrameGeometry::Dynamic(DynamicDisplayKind::CharacterImage)
    );
    assert_eq!(
        frames["chain_f09.png"],
        AnimationFrameGeometry::Dynamic(DynamicDisplayKind::ChainCount)
    );
    assert!(matches!(
        frames["normal.png"],
        AnimationFrameGeometry::Static(_)
    ));
    assert!(
        animation_plist_frame_geometry(&plist, path("./assets/other.ExportJson"), atlas).is_err()
    );
    assert!(animation_plist_frame_geometry(&plist, export, path("./assets/other.plist")).is_err());
    assert_eq!(dynamic_frame_kind(export, atlas, "chain_f09"), None);
    assert_eq!(dynamic_frame_kind(export, atlas, "group/name_00.png"), None);
    let invalid = scene_logic::plist::parse(br#"<plist><dict><key>frames</key><dict>
        <key>normal.png</key><dict><key>frame</key><string>{{0,0},{1,1}}</string><key>sourceColorRect</key><string>{{-2,-2},{1,1}}</string></dict>
        </dict></dict></plist>"#).unwrap();
    assert!(animation_plist_frame_geometry(&invalid, export, atlas).is_err());
}

#[test]
fn dynamic_slots_are_independent_and_follow_selected_display_pose() {
    use scene_logic::{
        export::{DynamicDisplayKind, Sprite, SpriteIndex},
        uv::TextureSize,
    };
    let export = path("./assets/chain.ExportJson");
    let atlas = path("./assets/chain0.plist");
    let catalog = Catalog::new(export, [atlas]).unwrap();
    let sprites = SpriteIndex::new([
        Sprite {
            atlas,
            frame: "name_00.png",
        },
        Sprite {
            atlas,
            frame: "normal.png",
        },
    ]);
    let doc = ExportDocument::parse(
        br#"{
      "armature_data":[{"name":"test","bone_data":[
        {"name":"name00","x":12,"display_data":[{"name":"name_00.png"},{"name":"normal.png"}]},
        {"name":"name01","x":24,"display_data":[{"name":"name_00.png"}]}
      ]}],
      "animation_data":[{"name":"test","mov_data":[{"name":"go","dr":60,"mov_bone_data":[
        {"name":"name00","frame_data":[{"fi":0,"dI":0},{"fi":10,"dI":-1},{"fi":20,"dI":1}]}
      ]}]}]
    }"#,
        4096,
    )
    .unwrap();
    let movement = doc.armature_movement(Some("test"), "go").unwrap();
    let resolver = doc.display_resolver().unwrap();
    let slots = movement
        .dynamic_slots(export, &resolver, &catalog, &sprites, PathUse::Runtime)
        .unwrap();
    assert_eq!(
        slots.iter().map(|slot| slot.bone).collect::<Vec<_>>(),
        ["name00", "name01"]
    );
    for slot in slots {
        assert_eq!(slot.kind, DynamicDisplayKind::PlayerName);
    }
    let rendered = movement.render_pose(0.).unwrap();
    let draw = rendered
        .draw
        .iter()
        .find(|draw| draw.bone_name == "name00")
        .unwrap();
    let binding = resolver
        .armature_display_for_export(export, draw.display, &catalog, &sprites, PathUse::Runtime)
        .unwrap();
    assert_eq!(
        draw.dynamic_slot(export, binding).unwrap().unwrap().bone,
        "name00"
    );
    let geometry = draw
        .dynamic_geometry(TextureSize::new(42, 12).unwrap(), [0.5, 0.5], 1)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.matrix, draw.matrix);
    assert!(
        !movement
            .render_pose(0.2)
            .unwrap()
            .draw
            .iter()
            .any(|draw| draw.bone_name == "name00")
    );
    let rendered = movement.render_pose(0.5).unwrap();
    let draw = rendered
        .draw
        .iter()
        .find(|draw| draw.bone_name == "name00")
        .unwrap();
    let binding = resolver
        .armature_display_for_export(export, draw.display, &catalog, &sprites, PathUse::Runtime)
        .unwrap();
    assert!(draw.dynamic_slot(export, binding).unwrap().is_none());
}
