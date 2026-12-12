use matrux_gameplay::{ActivePiece, ActivePieceLockState, LockDelayConfig, LockDelayUpdate};
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap())
}

fn create_piece(cells: Vec<Position>, origin: Position) -> ActivePiece {
    let shape = PieceShape::new(cells).unwrap();
    ActivePiece::new(shape, origin)
}

fn create_lock_state(piece: ActivePiece) -> ActivePieceLockState {
    ActivePieceLockState::new(piece, LockDelayConfig::new(500, 3).unwrap())
}

fn expire_piece(state: &mut ActivePieceLockState, board: &RectangularBoard) {
    assert_eq!(state.advance(board, 500).unwrap(), LockDelayUpdate::Expired);
}

#[test]
fn locking_piece_completes_and_clears_a_row() {
    let mut board = create_board();

    // Fill every cell in the bottom row except the two cells
    // that will be occupied by the active piece.
    for x in 0..10 {
        if x != 4 && x != 5 {
            board.occupy(Position::new(x, 19)).unwrap();
        }
    }

    let piece = create_piece(
        vec![Position::new(0, 0), Position::new(1, 0)],
        Position::new(4, 19),
    );

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_board_and_clear_rows(&mut board).unwrap();

    assert_eq!(
        result.locked_positions,
        vec![Position::new(4, 19), Position::new(5, 19)]
    );
    assert_eq!(result.cleared_rows, vec![19]);

    for x in 0..10 {
        assert!(!board.is_occupied(Position::new(x, 19)).unwrap());
    }
}

#[test]
fn locking_piece_without_completing_a_row_clears_nothing() {
    let mut board = create_board();

    let piece = create_piece(
        vec![Position::new(0, 0), Position::new(1, 0)],
        Position::new(4, 19),
    );

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_board_and_clear_rows(&mut board).unwrap();

    assert!(result.cleared_rows.is_empty());
    assert!(board.is_occupied(Position::new(4, 19)).unwrap());
    assert!(board.is_occupied(Position::new(5, 19)).unwrap());
}

#[test]
fn locking_piece_can_clear_multiple_rows() {
    let mut board = create_board();

    // Fill rows 18 and 19 except for the cells occupied by the piece.
    for y in [18, 19] {
        for x in 0..10 {
            if x != 4 {
                board.occupy(Position::new(x, y)).unwrap();
            }
        }
    }

    let piece = create_piece(
        vec![Position::new(0, 0), Position::new(0, 1)],
        Position::new(4, 18),
    );

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_board_and_clear_rows(&mut board).unwrap();

    assert_eq!(result.cleared_rows, vec![18, 19]);

    for y in 0..20 {
        for x in 0..10 {
            assert!(!board.is_occupied(Position::new(x, y)).unwrap());
        }
    }
}

#[test]
fn failed_lock_does_not_clear_completed_rows() {
    let mut board = create_board();

    // Create a completed row.
    for x in 0..10 {
        board.occupy(Position::new(x, 19)).unwrap();
    }

    // This piece overlaps the completed row.
    let piece = create_piece(vec![Position::new(0, 0)], Position::new(4, 19));

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_board_and_clear_rows(&mut board);

    assert!(result.is_err());

    // The failed lock must not trigger row clearing.
    for x in 0..10 {
        assert!(board.is_occupied(Position::new(x, 19)).unwrap());
    }
}
