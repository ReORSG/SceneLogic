use scene_logic::isometric::{DEFAULT_TILE, Isometric, IsometricError};

#[test]
fn isometric_round_trip_preserves_height_and_unsnapped_world_position() {
    let iso = Isometric::new([2.5, -1.0, 3.0], DEFAULT_TILE, false).unwrap();
    let world = iso.world();
    assert_eq!(world, [224.0, 144.0]);
    assert_eq!(iso.update_from_world(world), Ok((iso, world)));
    assert_eq!(iso.residual([224.0, 144.125]), Ok([0.0, 0.125]));
    assert_eq!(
        Isometric::new([0.0; 3], [0.0, 32.0], false),
        Err(IsometricError::TileSize)
    );
    assert_eq!(
        iso.update_from_world([f64::NAN, 0.0]),
        Err(IsometricError::WorldPosition)
    );
    assert_eq!(
        iso.update_from_world([100_000_000.0, 0.0]),
        Err(IsometricError::Coordinate)
    );
}

#[test]
fn editor_snaps_half_ties_toward_positive_infinity() {
    let iso = Isometric::new([-1.5, 2.5, 3.0], DEFAULT_TILE, false).unwrap();
    let (snapped, world) = iso.set_snap(true, iso.world()).unwrap();
    assert_eq!(snapped.grid(), [-1.0, 3.0, 3.0]);
    assert_eq!(world, [-256.0, 128.0]);
    assert_eq!(snapped.update_from_world(iso.world()), Ok((snapped, world)));
    let original = [world[0], world[1] + 0.125];
    assert_eq!(snapped.set_snap(false, original).unwrap().1, original);
}
