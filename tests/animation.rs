use scene_logic::animation::{
    ARMATURE_FPS, AnimationClock, AnimationError, Bone, ClockError, HiddenPlayback, Keyframe,
    PlaybackTime, Timeline, Transform, frame_at, pose, sample_frame,
};

#[test]
fn authored_key_order_retains_legacy_duplicates_and_rejects_runtime_ambiguity() {
    use scene_logic::animation::{TimelinePolicy, keyframe_order};
    assert_eq!(
        keyframe_order(&[5.75, 1.0, 3.0], TimelinePolicy::Strict),
        Ok(vec![1, 2, 0])
    );
    assert_eq!(
        keyframe_order(&[5.75, 0.0, -0.0, -1.0, 0.0], TimelinePolicy::LegacyExport),
        Ok(vec![3, 1, 2, 4, 0])
    );
    for times in [&[0.0, -0.0][..], &[-1.0][..], &[f64::NAN][..]] {
        assert_eq!(
            keyframe_order(times, TimelinePolicy::Strict),
            Err(AnimationError::InvalidTimeline)
        );
    }
    assert_eq!(
        keyframe_order(&[f64::INFINITY], TimelinePolicy::LegacyExport),
        Err(AnimationError::InvalidTimeline)
    );
}

#[test]
fn scene_animation_clock_distinguishes_hidden_policies_and_foreground_pause() {
    for (policy, seconds) in [
        (HiddenPlayback::Continue, 0.75),
        (HiddenPlayback::Pause, 0.25),
        (HiddenPlayback::Restart, 0.0),
    ] {
        let mut clock = AnimationClock::new(policy);
        clock.set_visible("hero", true, 100.0).unwrap();
        assert_eq!(
            clock.sample("hero", 100.0),
            Ok(Some(PlaybackTime {
                first: true,
                seconds: 0.0
            }))
        );
        clock.set_visible("hero", false, 350.0).unwrap();
        assert_eq!(clock.sample("hero", 500.0), Ok(None));
        clock.set_visible("hero", true, 850.0).unwrap();
        assert_eq!(
            clock.sample("hero", 850.0),
            Ok(Some(PlaybackTime {
                first: policy == HiddenPlayback::Restart,
                seconds
            }))
        );
        clock.set_foreground(false, 850.0).unwrap();
        clock.set_foreground(true, 1850.0).unwrap();
        assert_eq!(
            clock.sample("hero", 1850.0).unwrap().unwrap().seconds,
            seconds
        );
        assert_eq!(clock.sample("hero", 1800.0), Err(ClockError::Reversed));
        clock.set_playing("hero", false, 1850.0).unwrap();
        assert_eq!(
            clock.sample("hero", 2000.0).unwrap().unwrap().seconds,
            seconds
        );
        clock.reset();
        assert_eq!(clock.sample("hero", 0.0), Ok(None));
    }
}

#[test]
fn animation_sprite_bounds_include_pivot_rotation_and_all_visible_parts() {
    use scene_logic::animation::{SpriteGeometry, sprite_bounds};
    use scene_logic::geometry::Affine;
    use scene_logic::uv::TextureSize;
    let image = TextureSize::new(10, 4).unwrap();
    let first = SpriteGeometry::new(Affine::IDENTITY, image, [0.0, 0.0], 1.0, 1)
        .unwrap()
        .unwrap();
    let second = SpriteGeometry::new(
        Affine([0.0, 1.0, -1.0, 0.0, 12.0, 4.0]),
        image,
        [0.0, 0.0],
        1.0,
        1,
    )
    .unwrap()
    .unwrap();
    let bounds = sprite_bounds([first, second]).unwrap().unwrap();
    assert_eq!(bounds.origin, [0.0, 0.0]);
    assert_eq!(bounds.size, [12.0, 14.0]);
    assert_eq!(
        SpriteGeometry::new(Affine::IDENTITY, image, [0.5; 2], 0.0, 1),
        Ok(None)
    );
}

#[test]
fn sprite_pixel_projection_preserves_pivot_crop_and_uv_reflection() {
    use scene_logic::animation::SpriteGeometry;
    use scene_logic::geometry::Affine;
    use scene_logic::uv::{TextureSize, UvRect};

    let mut sprite = SpriteGeometry::new(
        Affine([0.0, 1.0, -1.0, 0.0, 10.0, 20.0]),
        TextureSize::new(8, 4).unwrap(),
        [0.25, 0.75],
        1.0,
        0,
    )
    .unwrap()
    .unwrap();
    sprite.patch.uv = UvRect::new([0.25, 0.25, 0.75, 0.75]).unwrap();
    let source = TextureSize::new(16, 8).unwrap();
    let normal = sprite.pixel_to_world(source, [false; 2]).unwrap();
    assert_eq!(normal.project([4.0, 2.0]), [9.0, 18.0]);
    assert_eq!(normal.project([12.0, 6.0]), [13.0, 26.0]);
    let flipped = sprite.pixel_to_world(source, [true; 2]).unwrap();
    assert_eq!(flipped.project([4.0, 2.0]), [13.0, 26.0]);
    assert_eq!(flipped.project([12.0, 6.0]), [9.0, 18.0]);
}

#[test]
fn legacy_armature_timeline_samples_preroll_and_repeated_keys() {
    let key = |frame, x, display| Keyframe {
        frame,
        transform: Transform {
            position: [x, 0.0],
            ..Transform::default()
        },
        color: [255.0; 4],
        display: Some(display),
        tween: Some(0.0),
        draw: Default::default(),
    };
    let frames = [
        key(-2.0, 0.0, 0),
        key(-2.0, 2.0, 1),
        key(2.0, 10.0, 2),
        key(2.0, 20.0, 3),
    ];
    assert!(Timeline::new(&frames).is_err());
    let track = Timeline::from_legacy_export(&frames).unwrap();
    assert_eq!(track.sample_at(-3.0), Some(frames[0]));
    assert_eq!(track.sample_at(-2.0), Some(frames[1]));
    let midway = track.sample(0).unwrap();
    assert_eq!(midway.transform.position, [6.0, 0.0]);
    assert_eq!(midway.display, Some(1));
    assert_eq!(track.sample(2), Some(frames[3]));
    assert!(Timeline::from_legacy_export(&[frames[2], frames[0]]).is_err());
    assert!(Timeline::from_legacy_export(&[key(f64::NAN, 0.0, 0)]).is_err());
    let extremes = [key(1.0, f64::MAX, 0), key(2.0, -f64::MAX, 1)];
    let track = Timeline::new(&extremes).unwrap();
    assert_eq!(track.sample_at(0.5), Some(extremes[0]));
    assert_eq!(track.sample_at(1.0), Some(extremes[0]));
}

#[test]
fn armature_frames_loop_or_hold_and_sample_discrete_display() {
    assert_eq!(frame_at(1.0, ARMATURE_FPS, 24, true), Ok(12));
    assert_eq!(frame_at(1.0, ARMATURE_FPS, 24, false), Ok(23));
    for (looping, expected) in [(true, 0.0), (false, 23.0)] {
        let last = sample_frame(0.399, ARMATURE_FPS, 24.0, looping).unwrap();
        assert_eq!(last.frame, 23.0);
        assert!(!last.completed_first_cycle);
        let boundary = sample_frame(0.4, ARMATURE_FPS, 24.0, looping).unwrap();
        assert_eq!(boundary.frame, expected);
        assert!(boundary.completed_first_cycle);
    }
    assert_eq!(
        frame_at(f64::NAN, ARMATURE_FPS, 24, false),
        Err(AnimationError::InvalidTime)
    );
    let first = Keyframe {
        frame: 0.0,
        transform: Transform::default(),
        color: [0.0; 4],
        display: Some(0),
        tween: Some(4.0),
        draw: Default::default(),
    };
    let last = Keyframe {
        frame: 10.0,
        transform: Transform {
            position: [8.0, 4.0],
            ..Transform::default()
        },
        color: [200.0; 4],
        display: Some(-1),
        tween: None,
        draw: Default::default(),
    };
    let frames = [first, last];
    let timeline = Timeline::new(&frames).unwrap();
    assert_eq!(timeline.sample(5).unwrap().transform.position, [2.0, 1.0]);
    assert_eq!(timeline.sample(5).unwrap().display, Some(0));
    assert_eq!(timeline.sample(10).unwrap().display, Some(-1));
    assert!(Timeline::new(&[first, first]).is_err());

    let offset = f64::from(u32::MAX) + 1.0;
    let frames = [
        Keyframe {
            frame: offset,
            ..first
        },
        Keyframe {
            frame: offset + 10.0,
            ..last
        },
    ];
    let timeline = Timeline::new(&frames).unwrap();
    let sampled = timeline.sample_at(offset + 2.5).unwrap();
    assert_eq!(sampled.transform.position, [0.5, 0.25]);
    assert_eq!(sampled.color, [12.5; 4]);
    assert_eq!(sampled.display, Some(0));
    assert_eq!(timeline.sample_at(offset + 10.0).unwrap().display, Some(-1));
    assert_eq!(timeline.sample_at(f64::NAN), None);
    let bones = [Bone {
        parent: None,
        rest: Transform::default(),
        display: 0,
        timeline,
    }];
    let sampled_pose = scene_logic::animation::pose_at(&bones, offset + 2.5).unwrap();
    assert_eq!(sampled_pose[0].matrix.project([0.0, 0.0]), [0.5, 0.25]);
    assert_eq!(
        scene_logic::animation::pose_at(&bones, f64::INFINITY),
        Err(AnimationError::InvalidTime)
    );
}

#[test]
fn animation_blend_factors_validate_integers_and_destination_limits() {
    use scene_logic::animation::{DEFAULT_BLEND, blend_factors};

    assert_eq!(blend_factors(770.0, 771.0), Some(DEFAULT_BLEND));
    assert_eq!(blend_factors(776.0, 775.0), Some([776, 775]));
    assert_eq!(blend_factors(0.0, 1.0), Some([0, 1]));
    for (source, destination) in [
        (775.0, 776.0),
        (767.0, 0.0),
        (770.5, 771.0),
        (f64::NAN, 1.0),
    ] {
        assert_eq!(blend_factors(source, destination), None);
    }
}

mod gravity {
    use super::{Keyframe, Timeline, Transform};
    use scene_logic::animation::particle::{GravityEmitter, ParticleError, raster_samples_json};
    use scene_logic::geometry::Affine;
    use scene_logic::plist::Value;
    use std::rc::Rc;

    fn fields() -> std::collections::BTreeMap<String, Rc<Value>> {
        [
            ("emitterType", 0.0),
            ("maxParticles", 2.0),
            ("particleLifespan", 2.0),
            ("duration", 0.8),
            ("speed", 4.0),
            ("gravityy", -8.0),
            ("startParticleSize", 10.0),
            ("finishParticleSize", 6.0),
            ("finishColorRed", 0.0),
            ("blendFuncDestination", 1.0),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), Rc::new(Value::Real(value))))
        .collect::<std::collections::BTreeMap<_, _>>()
    }

    fn emitter() -> GravityEmitter {
        GravityEmitter::from_plist(&Value::Object(fields())).unwrap()
    }

    const OWNER: Affine = Affine([1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);

    #[test]
    fn duration_limits_emission_and_live_particles_expire() {
        let emitter = emitter();
        let particles = emitter.sample(90.0, 30.0, [20, 10], OWNER).unwrap();
        assert_eq!(particles.len(), 1);
        assert_eq!(particles[0].matrix.0, [0.45, 0.0, 0.0, 0.45, 12.0, 19.0]);
        assert_eq!(particles[0].color, [191, 255, 255, 255]);
        assert_eq!(particles[0].blend, [770, 1]);
        for (duration, count) in [(0.49, 0), (0.5, 1)] {
            let mut boundary = fields();
            boundary.insert("duration".into(), Rc::new(Value::Real(duration)));
            let emitter = GravityEmitter::from_plist(&Value::Object(boundary)).unwrap();
            assert_eq!(
                emitter.sample(90.0, 30.0, [20, 10], OWNER).unwrap().len(),
                count
            );
        }
        assert!(
            emitter
                .sample(210.0, 30.0, [20, 10], OWNER)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn tool_settings_and_raster_samples_match_plist_geometry() {
        let emitter = emitter();
        let particles = emitter.sample(90.0, 30.0, [20, 10], OWNER).unwrap();
        let tool_settings = serde_json::json!({
            "emitterType": false, "maxParticles": 2, "particleLifespan": " 2.0 ",
            "duration": 0.8, "speed": 4, "gravityy": -8, "startParticleSize": 10,
            "finishParticleSize": 6, "finishColorRed": 0, "blendFuncDestination": 1
        });
        assert_eq!(
            GravityEmitter::from_json(&tool_settings)
                .unwrap()
                .sample(90.0, 30.0, [20, 10], OWNER)
                .unwrap(),
            particles
        );
        let mut request = serde_json::json!({
            "settings": tool_settings,
            "texture": [20, 10],
            "default_display": -1,
            "display_count": 2,
            "display_keys": [[0, -1], [30, 0], [90, 1], [100, -1], [100, 1], [180, null]],
            "samples": [
                {"frame": 29, "matrix": OWNER.0, "tint": [255, 255, 255, 255]},
                {"frame": 90, "matrix": OWNER.0, "tint": [128, 255, 0, 128]},
                {"frame": 100, "matrix": OWNER.0, "tint": [255, 255, 255, 255]},
                {"frame": 180, "matrix": OWNER.0, "tint": [255, 255, 255, 255]}
            ]
        });
        let raster = |request: &serde_json::Value| -> serde_json::Value {
            serde_json::from_str(&raster_samples_json(&request.to_string()).unwrap()).unwrap()
        };
        assert_eq!(
            raster(&request),
            serde_json::json!([
                [],
                [[particles[0].matrix.0, [96, 255, 0, 128], [770, 1]]],
                [],
                []
            ])
        );
        for mode in [
            serde_json::json!(2),
            serde_json::json!(0.5),
            serde_json::json!("unknown"),
        ] {
            request["settings"]["emitterType"] = mode;
            assert_eq!(raster(&request), serde_json::json!([[], [], [], []]));
        }
        request["display_keys"] = serde_json::json!([[30, 0], [0, -1]]);
        for mode in [serde_json::json!("unknown"), serde_json::json!(0)] {
            request["settings"]["emitterType"] = mode;
            assert_eq!(
                raster_samples_json(&request.to_string()),
                Err("InvalidTimeline".to_owned())
            );
        }
    }

    #[test]
    fn invalid_settings_time_and_transform_are_distinct_errors() {
        assert!(matches!(
            GravityEmitter::from_json(&serde_json::json!({"emitterType": 0})),
            Err(ParticleError::InvalidSettings)
        ));
        let emitter = emitter();
        assert_eq!(
            emitter.sample(f64::MAX, -f64::MAX, [20, 10], OWNER),
            Err(ParticleError::InvalidTime)
        );
        let oversized_owner = Affine([f64::MAX, 0.0, 0.0, 1.0, 10.0, 20.0]);
        assert_eq!(
            emitter.sample(90.0, 30.0, [20, 10], oversized_owner),
            Err(ParticleError::InvalidTransform)
        );
        let mut fields = fields();
        fields.insert("emitterType".into(), Rc::new(Value::Integer(2)));
        assert!(matches!(
            GravityEmitter::from_plist(&Value::Object(fields)),
            Err(ParticleError::UnsupportedMode)
        ));
    }

    #[test]
    fn visible_time_restarts_after_a_hidden_interval() {
        let emitter = emitter();
        let particles = emitter.sample(90.0, 30.0, [20, 10], OWNER).unwrap();
        let key = |frame, display| Keyframe {
            frame,
            display: Some(display),
            transform: Transform::default(),
            color: [255.0; 4],
            tween: None,
            draw: Default::default(),
        };
        let keys = [
            key(0.0, -1),
            key(30.0, 0),
            key(90.0, 1),
            key(100.0, -1),
            key(100.0, 1),
            key(180.0, -1),
        ];
        let timeline = Timeline::from_legacy_export(&keys).unwrap();
        assert_eq!(timeline.visible_since(90.0, -1, 2), Some(30.0));
        assert_eq!(
            emitter
                .sample_visible(&timeline, -1, 2, 90.0, [20, 10], OWNER)
                .unwrap(),
            particles,
        );
        assert_eq!(timeline.visible_since(100.0, -1, 2), Some(100.0));
        for frame in [0.0, 100.0, 180.0] {
            assert!(
                emitter
                    .sample_visible(&timeline, -1, 2, frame, [20, 10], OWNER)
                    .unwrap()
                    .is_empty()
            );
        }
        let empty = Timeline::new(&[]).unwrap();
        assert_eq!(empty.visible_since(90.0, 0, 1), Some(0.0));
        assert_eq!(empty.visible_since(90.0, -1, 1), None);
        assert_eq!(empty.visible_since(90.0, 1, 1), None);
        assert_eq!(
            emitter.sample(90.0, 30.0, [20, 10], OWNER).unwrap(),
            particles
        );
    }
}

#[test]
fn radius_emitter_interpolates_orbit_independently_of_sprite_rotation() {
    use scene_logic::animation::particle::GravityEmitter;
    use scene_logic::geometry::Affine;
    let settings = serde_json::json!({
        "emitterType": 1, "maxParticles": 2, "particleLifespan": 2,
        "duration": 0.8, "maxRadius": 20, "minRadius": 4,
        "angle": 0, "rotatePerSecond": 180, "rotationStart": 0,
        "rotationEnd": 0, "startParticleSize": 10
    });
    let emitter = GravityEmitter::from_json(&settings).unwrap();
    let owner = Affine([1., 0., 0., 1., 10., 20.]);
    for (frame, expected) in [(60., [-10., 20.]), (90., [10., 4.]), (120., [22., 20.])] {
        let particles = emitter.sample(frame, 30., [10, 10], owner).unwrap();
        assert_eq!(particles.len(), 1);
        let matrix = particles[0].matrix.0;
        assert_eq!(&matrix[..4], &[1., 0., 0., 1.]);
        assert!((matrix[4] - expected[0]).abs() < 1e-10);
        assert!((matrix[5] - expected[1]).abs() < 1e-10);
        assert_eq!(
            particles,
            emitter.sample(frame, 30., [10, 10], owner).unwrap()
        );
    }
    assert!(
        emitter
            .sample(180., 30., [10, 10], owner)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn armature_pose_applies_parent_scale_and_frame_tint() {
    let key = Keyframe {
        frame: 0.0,
        transform: Transform {
            position: [1.0, 2.0],
            ..Transform::default()
        },
        color: [0.0, 255.0, 0.0, 255.0],
        display: None,
        tween: None,
        draw: Default::default(),
    };
    let bones = [
        Bone {
            parent: None,
            rest: Transform {
                position: [10.0, 20.0],
                scale: [2.0, 3.0],
                ..Transform::default()
            },
            display: -1,
            timeline: Timeline::new(&[]).unwrap(),
        },
        Bone {
            parent: Some(0),
            rest: Transform::default(),
            display: 2,
            timeline: Timeline::new(std::slice::from_ref(&key)).unwrap(),
        },
    ];
    let world = pose(&bones, 0).unwrap();
    assert_eq!(world[0].display, None);
    assert_eq!(world[1].matrix.project([1.0, 1.0]), [14.0, 29.0]);
    assert_eq!(world[1].display, Some(2));
    assert_eq!(world[1].tint, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(pose(&bones[1..], 0), Err(AnimationError::InvalidParent));
}

#[test]
fn armature_tint_is_inherited_through_hidden_parents_and_empty_timelines() {
    let base = Keyframe {
        frame: 0.0,
        transform: Transform::default(),
        color: [255.0; 4],
        display: None,
        tween: None,
        draw: Default::default(),
    };
    let parent_keys = [
        Keyframe {
            frame: 0.0,
            color: [128.0, 255.0, 64.0, 0.0],
            tween: Some(0.0),
            ..base
        },
        Keyframe {
            frame: 10.0,
            color: [128.0, 255.0, 64.0, 255.0],
            ..base
        },
    ];
    let child_key = Keyframe {
        color: [255.0, 128.0, 0.0, 128.0],
        ..base
    };
    let bones = [
        Bone {
            parent: None,
            rest: Transform::default(),
            display: -1,
            timeline: Timeline::new(&parent_keys).unwrap(),
        },
        Bone {
            parent: Some(0),
            rest: Transform::default(),
            display: 0,
            timeline: Timeline::new(std::slice::from_ref(&child_key)).unwrap(),
        },
        Bone {
            parent: Some(1),
            rest: Transform::default(),
            display: 0,
            timeline: Timeline::new(&[]).unwrap(),
        },
        Bone {
            parent: None,
            rest: Transform::default(),
            display: 0,
            timeline: Timeline::new(&[]).unwrap(),
        },
    ];
    let result = pose(&bones, 5).unwrap();
    assert_eq!(result[0].display, None);
    assert_eq!(
        result[1].tint,
        [128.0 / 255.0, 128.0 / 255.0, 0.0, 64.0 / 255.0]
    );
    assert_eq!(result[2].tint, result[1].tint);
    assert_eq!(result[3].tint, [1.0; 4]);
    assert_eq!(pose(&bones, 0).unwrap()[2].tint[3], 0.0);
}
