use scene_logic::widget::{Keyframe, Node, State, Track, WidgetError, pose};

const BASE: State = State {
    position: [0.0; 2],
    scale: [1.0; 2],
    rotation_degrees: 0.0,
    opacity: 255.0,
    visible: true,
};

#[test]
fn widget_tracks_interpolate_only_authored_fields_and_hold_discrete_visibility() {
    let first = Keyframe {
        frame: 0,
        position: [Some(4.0), None],
        scale: [None; 2],
        rotation_degrees: None,
        opacity: None,
        visible: Some(true),
        linear: true,
    };
    let last = Keyframe {
        frame: 4,
        position: [Some(12.0), Some(80.0)],
        visible: Some(false),
        ..first
    };
    let base = State {
        position: [0.0, 7.0],
        ..BASE
    };
    let frames = [first, last];
    let track = Track::new(&frames).unwrap();
    assert_eq!(track.sample(base, 2).position, [8.0, 7.0]);
    assert!(track.sample(base, 2).visible);
    assert!(!track.sample(base, 4).visible);
    let held = [
        Keyframe {
            linear: false,
            ..first
        },
        last,
    ];
    assert_eq!(
        Track::new(&held).unwrap().sample(base, 2).position,
        [4.0, 7.0]
    );
    assert!(Track::new(&[first, first]).is_err());
}

#[test]
fn widget_pose_preserves_anchor_opacity_and_loading_bar_width() {
    let nodes = [
        Node {
            state: State {
                position: [50.0, 50.0],
                opacity: 127.5,
                ..BASE
            },
            track: Track::new(&[]).unwrap(),
            size: [40.0, 20.0],
            anchor: [0.5; 2],
            sprite_size: None,
            loading_percent: None,
            children: &[1],
        },
        Node {
            state: State {
                opacity: 127.5,
                ..BASE
            },
            track: Track::new(&[]).unwrap(),
            size: [20.0, 10.0],
            anchor: [0.5; 2],
            sprite_size: Some([20.0, 10.0]),
            loading_percent: Some(50.0),
            children: &[],
        },
    ];
    let result = pose(&nodes, 0, [100.0; 2], 1.0, 0.5, 2, false).unwrap();
    assert!(result.finished);
    assert_eq!(result.draw[0].node, 1);
    assert_eq!(result.draw[0].matrix.project([20.0, 10.0]), [-10.0, 0.0]);
    assert_eq!(result.draw[0].alpha, 0.25);
    assert_eq!(result.draw[0].fraction, 0.5);
    assert!(
        !pose(&nodes, 0, [100.0; 2], 1.0, 0.5, 2, true)
            .unwrap()
            .finished
    );
    assert_eq!(
        pose(&nodes, 9, [100.0; 2], 1.0, 0.5, 2, false),
        Err(WidgetError::InvalidTree)
    );
}
