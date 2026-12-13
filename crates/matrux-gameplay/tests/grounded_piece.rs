use matrux_gameplay::ActivePiece;
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn make_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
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
fn piece_is_not_grounded_when_it_can_move_down() {
    let board = make_board();
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    assert!(!piece.is_grounded(&board).unwrap());
}

#[test]
fn piece_is_grounded_at_bottom_of_board() {
    let board = make_board();
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 18));

    assert!(piece.is_grounded(&board).unwrap());
}

#[test]
fn piece_is_grounded_above_an_occupied_cell() {
    let mut board = make_board();
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    board.occupy(Position::new(3, 6)).unwrap();

    assert!(piece.is_grounded(&board).unwrap());
}

#[test]
fn piece_is_not_grounded_when_obstacle_does_not_block_it() {
    let mut board = make_board();
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));

    board.occupy(Position::new(8, 8)).unwrap();

    assert!(!piece.is_grounded(&board).unwrap());
}

#[test]
fn grounded_check_does_not_modify_piece_position() {
    let board = make_board();
    let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 18));

    let original_position = *piece.position();

    assert!(piece.is_grounded(&board).unwrap());
    assert_eq!(*piece.position(), original_position);
}

#[test]
fn treats_unrepresentable_downward_position_as_grounded() {
    let board = make_board();

    let shape = PieceShape::new(vec![Position::new(0, 0)]).unwrap();

    let piece = ActivePiece::new("test_piece", shape, Position::new(0, i32::MAX));

    assert!(matches!(piece.is_grounded(&board), Ok(true)));
}
