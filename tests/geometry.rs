use scene_logic::geometry::{Affine, Viewport};

#[test]
fn transformed_content_bounds_feed_scroll_limits_without_partial_updates() {
    use scene_logic::drawing::{ContentBounds, InvalidBounds, Rect};
    use scene_logic::scroll::ScrollViewport;

    let mut bounds = ContentBounds::default();
    assert_eq!(bounds.rect().unwrap(), None);
    bounds
        .include_transformed(
            Rect {
                origin: [-4.0, -2.0],
                size: [8.0, 4.0],
            },
            Affine([0.0, 1.0, -1.0, 0.0, 4.0, 0.0]),
        )
        .unwrap();
    bounds.include([-10.0, 3.0]).unwrap();
    assert_eq!(
        bounds.include_transformed(
            Rect {
                origin: [0.0, 0.0],
                size: [2.0, 2.0]
            },
            Affine([f64::MAX, 0.0, 0.0, 1.0, 0.0, 0.0]),
        ),
        Err(InvalidBounds)
    );
    let content = bounds.rect().unwrap();
    assert_eq!(
        content,
        Some(Rect {
            origin: [-10.0, -4.0],
            size: [16.0, 8.0]
        })
    );
    let viewport = ScrollViewport::new([0.0; 2], [8.0, 4.0], [true, true]).unwrap();
    assert_eq!(viewport.offset_limits(content), [[-6.0, 2.0], [-2.0, 2.0]]);
}

#[test]
fn placement_and_inverse_share_the_scene_axes() {
    let transform = Affine::placement([18.0, -12.0], [2.0, 3.0], 0.0, [true, false]);
    let point = [4.0, 5.0];
    assert_eq!(transform.project(point), [10.0, 3.0]);
    assert_eq!(transform.unproject([10.0, 3.0]), Some(point));
    let local = Affine::placement([2.0, 3.0], [1.0; 2], 0.0, [false; 2]);
    assert_eq!(
        transform.compose(local).project(point),
        transform.project(local.project(point))
    );
    assert_eq!(
        Affine::placement([0.0; 2], [0.0, 1.0], 0.0, [false; 2]).unproject(point),
        None
    );
}

#[test]
fn viewport_centers_inside_asymmetric_safe_area() {
    let viewport = Viewport::show_all([1400.0, 800.0], [70.0, 40.0, 50.0, 20.0]).unwrap();
    assert_eq!(viewport.scale, 1.0);
    assert_eq!(viewport.center, [710.0, 410.0]);
    assert_eq!(viewport.origin, [70.0, 50.0]);
    assert_eq!(viewport.size, [1280.0, 720.0]);
    assert_eq!(
        Viewport::show_all([100.0, 80.0], [55.0, 0.0, 45.0, 0.0]),
        None
    );
}
