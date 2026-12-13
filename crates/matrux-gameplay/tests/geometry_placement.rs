use matrux_gameplay::{GeometryPlacementError, can_place_geometry_piece};
use matrux_pieces::PieceShape;
use matrux_spatial::{
    BoardSize, Position, RectangularBoard, RectangularGeometry, RectangularOffset,
};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
}

fn create_shape() -> PieceShape<RectangularOffset> {
    PieceShape::new(vec![
        RectangularOffset::new(0, 0),
        RectangularOffset::new(1, 0),
    ])
    .unwrap()
}

#[test]
fn valid_piece_can_be_placed() {
    let board = create_board();
    let shape = create_shape();

    let result =
        can_place_geometry_piece::<RectangularGeometry, _>(&board, &shape, Position::new(3, 5));

    assert_eq!(result, Ok(()));
}

#[test]
fn piece_outside_board_is_rejected() {
    let board = create_board();
    let shape = create_shape();

    let result =
        can_place_geometry_piece::<RectangularGeometry, _>(&board, &shape, Position::new(9, 5));

    assert_eq!(
        result,
        Err(GeometryPlacementError::OutOfBounds(Position::new(10, 5),)),
    );
}

#[test]
fn piece_overlapping_occupied_cell_is_rejected() {
    let mut board = create_board();
    board.occupy(Position::new(4, 5)).unwrap();

    let shape = create_shape();

    let result =
        can_place_geometry_piece::<RectangularGeometry, _>(&board, &shape, Position::new(3, 5));

    assert_eq!(
        result,
        Err(GeometryPlacementError::Occupied(Position::new(4, 5),)),
    );
}

#[test]
fn coordinate_overflow_is_rejected() {
    let board = create_board();

    let shape = PieceShape::new(vec![RectangularOffset::new(1, 0)]).unwrap();

    let result = can_place_geometry_piece::<RectangularGeometry, _>(
        &board,
        &shape,
        Position::new(i32::MAX, 5),
    );

    assert_eq!(result, Err(GeometryPlacementError::CoordinateOverflow),);
}

#[test]
fn validation_does_not_modify_board() {
    let board = create_board();
    let shape = create_shape();

    let before = board.clone();

    let _ = can_place_geometry_piece::<RectangularGeometry, _>(&board, &shape, Position::new(3, 5));

    assert_eq!(board, before);
}
