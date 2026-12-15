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

#[test]
fn scene_metadata_preserves_saved_coordinates_until_edited() {
    let mut record = serde_json::json!({"px":224.0,"py":144.125,"isometric":{
        "x":2.5,"y":-1,"z":3,"tile_width":128,"tile_height":64,"snap":false
    }});
    let binding = scene_logic::document::IsometricBinding::parse(&record)
        .unwrap()
        .unwrap();
    assert_eq!(binding.position, [224.0, 144.125]);
    let moved = binding.move_to([224.0, 142.5]).unwrap();
    moved.write(&mut record).unwrap();
    assert_eq!(
        scene_logic::document::IsometricBinding::parse(&record),
        Ok(Some(moved))
    );
    assert_eq!(moved.projection.grid()[2], 3.0);
    assert_eq!(moved.position, [224.0, 142.5]);
}
