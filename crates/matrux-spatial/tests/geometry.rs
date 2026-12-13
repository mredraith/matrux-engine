use matrux_spatial::{
    Board, BoardSize, Geometry, Position, RectangularBoard, RectangularGeometry, RectangularOffset,
    RectangularRotation,
};

#[test]
fn rectangular_geometry_translates_positions() {
    let position = Position::new(2, 3);
    let offset = RectangularOffset::new(-1, 4);

    assert_eq!(
        RectangularGeometry::translate(position, offset),
        Some(Position::new(1, 7))
    );
}

#[test]
fn rectangular_geometry_detects_translation_overflow() {
    let position = Position::new(i32::MAX, 0);
    let offset = RectangularOffset::new(1, 0);

    assert_eq!(RectangularGeometry::translate(position, offset), None);
}

#[test]
fn rectangular_geometry_rotates_offsets_clockwise() {
    let offset = RectangularOffset::new(2, 3);

    assert_eq!(
        RectangularGeometry::transform_offset(offset, RectangularRotation::Clockwise),
        Some(RectangularOffset::new(-3, 2))
    );
}

#[test]
fn rectangular_geometry_rotates_offsets_counterclockwise() {
    let offset = RectangularOffset::new(2, 3);

    assert_eq!(
        RectangularGeometry::transform_offset(offset, RectangularRotation::CounterClockwise),
        Some(RectangularOffset::new(3, -2))
    );
}

#[test]
fn rectangular_geometry_rotates_offsets_half_turn() {
    let offset = RectangularOffset::new(2, 3);

    assert_eq!(
        RectangularGeometry::transform_offset(offset, RectangularRotation::HalfTurn),
        Some(RectangularOffset::new(-2, -3))
    );
}

#[test]
fn rectangular_geometry_detects_rotation_overflow() {
    let offset = RectangularOffset::new(0, i32::MIN);

    assert_eq!(
        RectangularGeometry::transform_offset(offset, RectangularRotation::Clockwise),
        None
    );
}

#[test]
fn rectangular_board_implements_board_interface() {
    let size = BoardSize::new(10, 20).unwrap();
    let mut board = RectangularBoard::new(size).unwrap();
    let position = Position::new(3, 4);

    assert!(Board::contains(&board, position));
    assert!(!Board::is_occupied(&board, position).unwrap());

    Board::occupy(&mut board, position).unwrap();
    assert!(Board::is_occupied(&board, position).unwrap());

    Board::clear_cell(&mut board, position).unwrap();
    assert!(!Board::is_occupied(&board, position).unwrap());
}
