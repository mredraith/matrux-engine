use matrux_gameplay::{GeometryActivePiece, GeometryPlacementError};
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

fn create_piece(board: &RectangularBoard) -> GeometryActivePiece<RectangularGeometry> {
    GeometryActivePiece::new::<RectangularBoard>(board, create_shape(), Position::new(3, 5))
        .unwrap()
}

#[test]
fn creates_active_piece_at_valid_position() {
    let board = create_board();

    let piece = create_piece(&board);

    assert_eq!(piece.position(), Position::new(3, 5));
    assert_eq!(piece.shape().cell_count(), 2);
}

#[test]
fn moves_piece_by_geometry_offset() {
    let board = create_board();
    let mut piece = create_piece(&board);

    let result = piece.try_move_by(&board, RectangularOffset::new(2, 3));

    assert_eq!(result, Ok(()));
    assert_eq!(piece.position(), Position::new(5, 8));
}

#[test]
fn rejects_movement_outside_board() {
    let board = create_board();
    let mut piece = create_piece(&board);

    let result = piece.try_move_by(&board, RectangularOffset::new(6, 0));

    assert_eq!(
        result,
        Err(GeometryPlacementError::OutOfBounds(Position::new(10, 5)))
    );
    assert_eq!(piece.position(), Position::new(3, 5));
}

#[test]
fn rejects_movement_into_occupied_cell() {
    let mut board = create_board();
    board.occupy(Position::new(5, 5)).unwrap();

    let mut piece = create_piece(&board);

    let result = piece.try_move_by(&board, RectangularOffset::new(1, 0));

    assert_eq!(
        result,
        Err(GeometryPlacementError::Occupied(Position::new(5, 5)))
    );
    assert_eq!(piece.position(), Position::new(3, 5));
}

#[test]
fn rejects_coordinate_overflow() {
    let board = create_board();
    let shape = PieceShape::new(vec![RectangularOffset::new(0, 0)]).unwrap();

    let mut piece =
        GeometryActivePiece::<RectangularGeometry>::new(&board, shape, Position::new(9, 5))
            .unwrap();

    let result = piece.try_move_by(&board, RectangularOffset::new(i32::MAX, 0));

    assert_eq!(result, Err(GeometryPlacementError::CoordinateOverflow));
    assert_eq!(piece.position(), Position::new(9, 5));
}

#[test]
fn failed_movement_preserves_piece_position() {
    let board = create_board();
    let mut piece = create_piece(&board);

    let original_position = piece.position();

    let _ = piece.try_move_by(&board, RectangularOffset::new(i32::MAX, 0));

    assert_eq!(piece.position(), original_position);
}
