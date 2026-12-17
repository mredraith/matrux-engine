use matrux_gameplay::{
    ActivePiece, ActivePieceLockError, ActivePieceLockState, LockDelayConfig, LockDelayUpdate,
};
use matrux_pieces::PieceShape;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
}

fn create_piece() -> ActivePiece {
    let shape = PieceShape::new(vec![Position::new(0, 0), Position::new(1, 0)]).unwrap();

    ActivePiece::new("test_piece", shape, Position::new(4, 19))
}

fn create_lock_state() -> ActivePieceLockState {
    ActivePieceLockState::new(create_piece(), LockDelayConfig::new(500, 3).unwrap())
}

fn expire_piece(state: &mut ActivePieceLockState, board: &RectangularBoard) {
    assert_eq!(state.advance(board, 500).unwrap(), LockDelayUpdate::Expired);
}

#[test]
fn rejects_locking_before_expiration() {
    let mut board = create_board();
    let mut state = create_lock_state();

    let result = state.lock_into_board(&mut board);

    assert!(matches!(result, Err(ActivePieceLockError::PieceNotExpired)));

    assert!(!board.is_occupied(Position::new(4, 19)).unwrap());
    assert!(!board.is_occupied(Position::new(5, 19)).unwrap());
}

#[test]
fn locks_expired_piece_into_board() {
    let mut board = create_board();
    let mut state = create_lock_state();

    expire_piece(&mut state, &board);

    assert_eq!(state.piece().piece_id(), "test_piece");

    let positions = state.lock_into_board(&mut board).unwrap();

    assert_eq!(positions, vec![Position::new(4, 19), Position::new(5, 19),]);

    assert!(board.is_occupied(Position::new(4, 19)).unwrap());
    assert!(board.is_occupied(Position::new(5, 19)).unwrap());

    assert_eq!(
        board.cell(Position::new(4, 19)).unwrap().tag(),
        Some("test_piece")
    );

    assert_eq!(
        board.cell(Position::new(5, 19)).unwrap().tag(),
        Some("test_piece")
    );
}

#[test]
fn rejects_locking_when_piece_overlaps_occupied_cell() {
    let mut board = create_board();
    let mut state = create_lock_state();

    board.occupy(Position::new(5, 19)).unwrap();

    expire_piece(&mut state, &board);

    let result = state.lock_into_board(&mut board);

    assert!(matches!(result, Err(ActivePieceLockError::Placement(_))));

    assert!(!board.is_occupied(Position::new(4, 19)).unwrap());
    assert!(board.is_occupied(Position::new(5, 19)).unwrap());
}

#[test]
fn rejects_locking_piece_outside_board() {
    let mut board = create_board();

    let shape = PieceShape::new(vec![Position::new(0, 0), Position::new(1, 0)]).unwrap();

    let piece = ActivePiece::new("test_piece", shape, Position::new(9, 19));

    let mut state = ActivePieceLockState::new(piece, LockDelayConfig::new(500, 3).unwrap());

    expire_piece(&mut state, &board);

    let result = state.lock_into_board(&mut board);

    assert!(matches!(result, Err(ActivePieceLockError::Placement(_))));

    assert!(!board.is_occupied(Position::new(9, 19)).unwrap());
}

#[test]
fn rejects_locking_same_piece_twice() {
    let mut board = create_board();
    let mut state = create_lock_state();

    expire_piece(&mut state, &board);

    state.lock_into_board(&mut board).unwrap();

    let result = state.lock_into_board(&mut board);

    assert!(matches!(
        result,
        Err(ActivePieceLockError::PieceAlreadyLocked)
    ));
}

#[test]
fn locked_piece_cannot_be_moved() {
    let mut board = create_board();
    let mut state = create_lock_state();

    expire_piece(&mut state, &board);
    state.lock_into_board(&mut board).unwrap();

    let result = state.try_move_by(&board, 1, 0);

    assert!(matches!(
        result,
        Err(ActivePieceLockError::PieceAlreadyLocked)
    ));

    assert_eq!(*state.piece().position(), Position::new(4, 19));
}

#[test]
fn locked_piece_cannot_be_rotated() {
    let mut board = create_board();
    let mut state = create_lock_state();

    expire_piece(&mut state, &board);
    state.lock_into_board(&mut board).unwrap();

    let result = state.try_rotate(
        &board,
        matrux_pieces::RotationPivot::new(0, 0),
        matrux_pieces::RotationDirection::Clockwise,
    );

    assert!(matches!(
        result,
        Err(ActivePieceLockError::PieceAlreadyLocked)
    ));
}

#[test]
fn locked_piece_reports_locked_on_later_updates() {
    let mut board = create_board();
    let mut state = create_lock_state();

    expire_piece(&mut state, &board);
    state.lock_into_board(&mut board).unwrap();

    assert_eq!(state.advance(&board, 100).unwrap(), LockDelayUpdate::Locked);
}
