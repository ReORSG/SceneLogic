use scene_logic::animation::{
    ARMATURE_FPS, AnimationError, Bone, Keyframe, Timeline, Transform, frame_at, pose,
};

#[test]
fn armature_frames_loop_or_hold_and_sample_discrete_display() {
    assert_eq!(frame_at(1.0, ARMATURE_FPS, 24, true), Ok(12));
    assert_eq!(frame_at(1.0, ARMATURE_FPS, 24, false), Ok(23));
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
