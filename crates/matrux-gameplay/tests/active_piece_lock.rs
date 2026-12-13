use matrux_gameplay::{ActivePiece, ActivePieceLockState, LockDelayConfig, LockDelayUpdate};
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

use matrux_pieces::{RotationDirection, RotationPivot};

fn make_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
}

fn single_cell_piece(x: i32, y: i32) -> ActivePiece {
    let shape = PieceShape::new(vec![Position::new(0, 0)]).unwrap();

    ActivePiece::new("test_piece", shape, Position::new(x, y))
}

fn grounded_square_piece(x: i32) -> ActivePiece {
    let shape = PieceShape::new(vec![
        Position::new(0, 0),
        Position::new(1, 0),
        Position::new(0, 1),
        Position::new(1, 1),
    ])
    .unwrap();

    ActivePiece::new("test_piece", shape, Position::new(x, 18))
}

fn default_config() -> LockDelayConfig {
    LockDelayConfig::new(500, 15).unwrap()
}

#[test]
fn airborne_piece_does_not_accumulate_lock_time() {
    let board = make_board();
    let piece = single_cell_piece(4, 5);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 200).unwrap(),
        LockDelayUpdate::Airborne
    );

    assert_eq!(state.lock_timer().accumulated_ms(), 0);
}

#[test]
fn grounded_piece_accumulates_lock_time() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 200).unwrap(),
        LockDelayUpdate::Waiting { remaining_ms: 300 }
    );

    assert_eq!(state.lock_timer().accumulated_ms(), 200);
}

#[test]
fn grounded_piece_expires_after_configured_delay() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 300).unwrap(),
        LockDelayUpdate::Waiting { remaining_ms: 200 }
    );

    assert_eq!(
        state.advance(&board, 200).unwrap(),
        LockDelayUpdate::Expired
    );
}

#[test]
fn successful_grounded_movement_resets_lock_timer() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    state.advance(&board, 300).unwrap();

    state.try_move_by(&board, 1, 0).unwrap();

    assert_eq!(*state.piece().position(), Position::new(5, 18));
    assert_eq!(state.lock_timer().accumulated_ms(), 0);
    assert_eq!(state.lock_timer().resets_used(), 1);
}

#[test]
fn movement_does_not_reset_timer_after_reset_limit() {
    let board = make_board();
    let piece = grounded_square_piece(3);
    let config = LockDelayConfig::new(500, 1).unwrap();
    let mut state = ActivePieceLockState::new(piece, config);

    state.advance(&board, 200).unwrap();
    state.try_move_by(&board, 1, 0).unwrap();

    assert_eq!(state.lock_timer().resets_used(), 1);
    assert_eq!(state.lock_timer().accumulated_ms(), 0);

    state.advance(&board, 200).unwrap();
    state.try_move_by(&board, 1, 0).unwrap();

    assert_eq!(*state.piece().position(), Position::new(5, 18));
    assert_eq!(state.lock_timer().resets_used(), 1);
    assert_eq!(state.lock_timer().accumulated_ms(), 200);
}

#[test]
fn moving_off_support_clears_lock_time() {
    let mut board = make_board();
    board.occupy(Position::new(4, 10)).unwrap();

    let piece = single_cell_piece(4, 9);
    let mut state = ActivePieceLockState::new(piece, default_config());

    state.advance(&board, 300).unwrap();
    assert_eq!(state.lock_timer().accumulated_ms(), 300);

    state.try_move_by(&board, 1, 0).unwrap();

    assert_eq!(*state.piece().position(), Position::new(5, 9));
    assert_eq!(state.lock_timer().accumulated_ms(), 0);
    assert_eq!(state.lock_timer().resets_used(), 0);

    assert_eq!(
        state.advance(&board, 100).unwrap(),
        LockDelayUpdate::Airborne
    );
}

#[test]
fn becoming_grounded_starts_lock_timer_from_zero() {
    let mut board = make_board();
    board.occupy(Position::new(4, 10)).unwrap();

    let piece = single_cell_piece(4, 8);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 300).unwrap(),
        LockDelayUpdate::Airborne
    );

    state.try_move_by(&board, 0, 1).unwrap();

    assert_eq!(*state.piece().position(), Position::new(4, 9));
    assert_eq!(state.lock_timer().accumulated_ms(), 0);

    assert_eq!(
        state.advance(&board, 100).unwrap(),
        LockDelayUpdate::Waiting { remaining_ms: 400 }
    );
}

#[test]
fn successful_grounded_rotation_resets_lock_timer() {
    let board = make_board();

    // A single-cell piece at the bottom remains in the same position
    // when rotated around its own origin.
    let piece = single_cell_piece(4, 19);
    let mut state = ActivePieceLockState::new(piece, default_config());

    state.advance(&board, 300).unwrap();

    let rotated = state
        .try_rotate(
            &board,
            RotationPivot::new(0, 0),
            RotationDirection::Clockwise,
        )
        .unwrap();

    assert!(rotated);
    assert_eq!(state.lock_timer().accumulated_ms(), 0);
    assert_eq!(state.lock_timer().resets_used(), 1);
}

#[test]
fn blocked_grounded_rotation_does_not_reset_lock_timer() {
    let mut board = make_board();
    board.occupy(Position::new(7, 18)).unwrap();

    // This L-shaped piece is grounded at the bottom of the board.
    let shape = PieceShape::new(vec![
        Position::new(0, 0),
        Position::new(1, 0),
        Position::new(0, 1),
    ])
    .unwrap();

    let piece = ActivePiece::new("test_piece", shape, Position::new(8, 18));
    let mut state = ActivePieceLockState::new(piece, default_config());

    state.advance(&board, 200).unwrap();

    let rotated = state
        .try_rotate(
            &board,
            RotationPivot::new(1, 1),
            RotationDirection::Clockwise,
        )
        .unwrap();

    assert!(!rotated);
    assert_eq!(state.lock_timer().accumulated_ms(), 200);
    assert_eq!(state.lock_timer().resets_used(), 0);
}

#[test]
fn expired_piece_rejects_movement() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 500).unwrap(),
        LockDelayUpdate::Expired
    );

    let result = state.try_move_by(&board, 1, 0);

    assert!(matches!(
        result,
        Err(matrux_gameplay::ActivePieceLockError::PieceExpired)
    ));

    assert_eq!(*state.piece().position(), Position::new(4, 18));
}

#[test]
fn expired_piece_rejects_rotation() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 500).unwrap(),
        LockDelayUpdate::Expired
    );

    let result = state.try_rotate(
        &board,
        RotationPivot::new(1, 1),
        RotationDirection::Clockwise,
    );

    assert!(matches!(
        result,
        Err(matrux_gameplay::ActivePieceLockError::PieceExpired)
    ));

    assert_eq!(*state.piece().position(), Position::new(4, 18));
}

#[test]
fn expired_piece_remains_expired_on_later_updates() {
    let board = make_board();
    let piece = grounded_square_piece(4);
    let mut state = ActivePieceLockState::new(piece, default_config());

    assert_eq!(
        state.advance(&board, 500).unwrap(),
        LockDelayUpdate::Expired
    );

    assert_eq!(
        state.advance(&board, 100).unwrap(),
        LockDelayUpdate::Expired
    );
}
