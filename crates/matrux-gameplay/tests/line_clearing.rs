use matrux_gameplay::{
    ActivePiece, ActivePieceLockError, ActivePieceLockState, DropDistances, GameplayOutcomeError,
    LineClear, LockDelayConfig, LockDelayUpdate,
};
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
}

fn create_piece(cells: Vec<Position>, origin: Position) -> ActivePiece {
    let shape = PieceShape::new(cells).unwrap();
    ActivePiece::new("test_piece", shape, origin)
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
    assert_eq!(state.piece().piece_id(), "test_piece");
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

#[test]
fn locking_piece_creates_gameplay_outcome() {
    let mut board = create_board();

    // Fill the bottom row except for the two cells the piece will occupy.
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
    assert_eq!(state.piece().piece_id(), "test_piece");
    expire_piece(&mut state, &board);

    let outcome = state
        .lock_into_gameplay_outcome(
            &mut board,
            Some(LineClear::Single),
            true,
            DropDistances::new(2, 5),
        )
        .unwrap();

    assert_eq!(
        outcome.lock_result().locked_positions,
        vec![Position::new(4, 19), Position::new(5, 19)]
    );
    assert_eq!(outcome.lock_result().cleared_rows, vec![19]);
    assert_eq!(outcome.line_clear(), Some(LineClear::Single));
    assert!(outcome.board_is_empty());
    assert!(outcome.is_perfect_clear());
    assert_eq!(outcome.drop_distances(), DropDistances::new(2, 5));

    assert!(board.is_empty());
}

#[test]
fn invalid_line_clear_classification_preserves_board_and_piece_state() {
    let mut board = create_board();

    // Fill the bottom row except for the two cells the piece will occupy.
    for x in 0..10 {
        if x != 4 && x != 5 {
            board.occupy(Position::new(x, 19)).unwrap();
        }
    }

    let original_board = board.clone();

    let piece = create_piece(
        vec![Position::new(0, 0), Position::new(1, 0)],
        Position::new(4, 19),
    );

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_gameplay_outcome(
        &mut board,
        Some(LineClear::Double),
        false,
        DropDistances::default(),
    );

    assert!(matches!(
        result,
        Err(ActivePieceLockError::GameplayOutcome(
            GameplayOutcomeError::LineClearCountMismatch {
                expected: 2,
                actual: 1,
            }
        ))
    ));

    assert_eq!(board, original_board);

    // A subsequent valid lock proves the failed attempt did not mark
    // the active piece as locked.
    let outcome = state
        .lock_into_gameplay_outcome(
            &mut board,
            Some(LineClear::Single),
            true,
            DropDistances::default(),
        )
        .unwrap();

    assert_eq!(outcome.line_clear(), Some(LineClear::Single));
    assert!(board.is_empty());
}

#[test]
fn perfect_clear_without_line_clear_preserves_board_and_piece_state() {
    let mut board = create_board();

    for x in 0..10 {
        if x != 4 && x != 5 {
            board.occupy(Position::new(x, 19)).unwrap();
        }
    }

    let original_board = board.clone();

    let piece = create_piece(
        vec![Position::new(0, 0), Position::new(1, 0)],
        Position::new(4, 19),
    );

    let mut state = create_lock_state(piece);
    expire_piece(&mut state, &board);

    let result = state.lock_into_gameplay_outcome(&mut board, None, true, DropDistances::default());

    assert!(matches!(
        result,
        Err(ActivePieceLockError::GameplayOutcome(
            GameplayOutcomeError::PerfectClearWithoutLineClear
        ))
    ));

    assert_eq!(board, original_board);

    // The piece must still be available for a valid lock.
    let outcome = state
        .lock_into_gameplay_outcome(
            &mut board,
            Some(LineClear::Single),
            true,
            DropDistances::default(),
        )
        .unwrap();

    assert!(outcome.is_perfect_clear());
    assert!(board.is_empty());
}

#[test]
fn locking_before_expiration_preserves_board_and_piece_state() {
    let mut board = create_board();

    let piece = create_piece(vec![Position::new(0, 0)], Position::new(4, 19));

    let mut state = create_lock_state(piece);
    let original_board = board.clone();

    let result =
        state.lock_into_gameplay_outcome(&mut board, None, false, DropDistances::default());

    assert!(matches!(result, Err(ActivePieceLockError::PieceNotExpired)));

    assert_eq!(board, original_board);

    // The piece remains usable and can be locked after expiration.
    expire_piece(&mut state, &board);

    let outcome = state
        .lock_into_gameplay_outcome(&mut board, None, false, DropDistances::default())
        .unwrap();

    assert!(outcome.lock_result().cleared_rows.is_empty());
    assert!(board.is_occupied(Position::new(4, 19)).unwrap());
}
