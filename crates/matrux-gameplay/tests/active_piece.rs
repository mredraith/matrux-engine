use matrux_gameplay::ActivePiece;
use matrux_gameplay::PlacementError;
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn make_board() -> RectangularBoard {
    let size = BoardSize::new(10, 20).unwrap();
    RectangularBoard::new(size).unwrap()
}

fn make_square() -> PieceShape {
    PieceShape::new(vec![
        Position::new(0, 0),
        Position::new(1, 0),
        Position::new(0, 1),
        Position::new(1, 1),
    ])
    .unwrap()
}

#[test]
fn creates_active_piece_at_position() {
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    assert_eq!(piece.position(), &Position::new(3, 4));
}

#[test]
fn preserves_piece_id() {
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    assert_eq!(piece.piece_id(), "test_piece");
}

#[test]
fn moves_piece_right() {
    let board = make_board();
    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    piece.try_move_by(&board, 1, 0).unwrap();

    assert_eq!(piece.position(), &Position::new(4, 4));
}

#[test]
fn moves_piece_down() {
    let board = make_board();
    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    piece.try_move_by(&board, 0, 1).unwrap();

    assert_eq!(piece.position(), &Position::new(3, 5));
}

#[test]
fn moves_piece_by_multiple_cells() {
    let board = make_board();
    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    piece.try_move_by(&board, 2, 3).unwrap();

    assert_eq!(piece.position(), &Position::new(5, 7));
}

#[test]
fn rejects_movement_outside_board() {
    let board = make_board();
    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(8, 4));

    let result = piece.try_move_by(&board, 1, 0);

    assert!(matches!(result, Err(PlacementError::OutOfBounds(_))));

    assert_eq!(piece.position(), &Position::new(8, 4));
}

#[test]
fn rejects_movement_into_occupied_cell() {
    let mut board = make_board();
    board.occupy(Position::new(4, 4)).unwrap();

    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(2, 4));

    let result = piece.try_move_by(&board, 1, 0);

    assert!(matches!(result, Err(PlacementError::Occupied(_))));

    assert_eq!(piece.position(), &Position::new(2, 4));
}

#[test]
fn rejected_movement_does_not_change_piece_position() {
    let board = make_board();
    let mut piece = ActivePiece::new("test_piece", make_square(), Position::new(8, 4));

    let original_position = Position::new(8, 4);

    let _ = piece.try_move_by(&board, 1, 0);

    assert_eq!(piece.position(), &original_position);
}

#[test]
fn active_piece_does_not_occupy_board_cells() {
    let board = make_board();

    let _piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    assert!(!board.is_occupied(Position::new(3, 4)).unwrap());
    assert!(!board.is_occupied(Position::new(4, 4)).unwrap());
    assert!(!board.is_occupied(Position::new(3, 5)).unwrap());
    assert!(!board.is_occupied(Position::new(4, 5)).unwrap());
}
