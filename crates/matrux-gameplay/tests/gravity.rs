use matrux_gameplay::{GravityConfig, GravityTimer, apply_gravity, spawn_piece};
use matrux_pieces::{PieceDefinition, PieceShape};
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn make_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
}

fn make_piece() -> PieceDefinition {
    PieceDefinition::new(
        "single_cell".to_string(),
        "Single Cell".to_string(),
        PieceShape::new(vec![Position::new(0, 0)]).unwrap(),
    )
    .expect("valid piece definition")
}

fn make_timer(interval_ms: u64) -> GravityTimer {
    GravityTimer::new(GravityConfig::new(interval_ms).unwrap())
}

#[test]
fn moves_piece_down_after_gravity_interval() {
    let board = make_board();
    let definition = make_piece();
    let mut piece = spawn_piece(&board, &definition, Position::new(4, 4)).unwrap();
    let mut timer = make_timer(1000);

    let result = apply_gravity(&board, &mut piece, &mut timer, 1000).unwrap();

    assert_eq!(*piece.position(), Position::new(4, 5));
    assert_eq!(result.steps_attempted(), 1);
    assert_eq!(result.steps_moved(), 1);
    assert!(!result.blocked());
}

#[test]
fn does_not_move_before_interval_elapses() {
    let board = make_board();
    let definition = make_piece();
    let mut piece = spawn_piece(&board, &definition, Position::new(4, 4)).unwrap();
    let mut timer = make_timer(1000);

    let result = apply_gravity(&board, &mut piece, &mut timer, 500).unwrap();

    assert_eq!(*piece.position(), Position::new(4, 4));
    assert_eq!(result.steps_attempted(), 0);
    assert_eq!(result.steps_moved(), 0);
    assert!(!result.blocked());
}

#[test]
fn applies_multiple_gravity_steps() {
    let board = make_board();
    let definition = make_piece();
    let mut piece = spawn_piece(&board, &definition, Position::new(4, 4)).unwrap();
    let mut timer = make_timer(100);

    let result = apply_gravity(&board, &mut piece, &mut timer, 350).unwrap();

    assert_eq!(*piece.position(), Position::new(4, 7));
    assert_eq!(result.steps_attempted(), 3);
    assert_eq!(result.steps_moved(), 3);
    assert!(!result.blocked());
}

#[test]
fn stops_when_piece_reaches_bottom_of_board() {
    let board = make_board();
    let definition = make_piece();
    let mut piece = spawn_piece(&board, &definition, Position::new(4, 18)).unwrap();
    let mut timer = make_timer(100);

    let result = apply_gravity(&board, &mut piece, &mut timer, 300).unwrap();

    assert_eq!(*piece.position(), Position::new(4, 19));
    assert_eq!(result.steps_attempted(), 2);
    assert_eq!(result.steps_moved(), 1);
    assert!(result.blocked());
}

#[test]
fn stops_when_piece_hits_an_occupied_cell() {
    let mut board = make_board();
    let definition = make_piece();

    board.occupy(Position::new(4, 6)).unwrap();

    let mut piece = spawn_piece(&board, &definition, Position::new(4, 4)).unwrap();
    let mut timer = make_timer(100);

    let result = apply_gravity(&board, &mut piece, &mut timer, 300).unwrap();

    assert_eq!(*piece.position(), Position::new(4, 5));
    assert_eq!(result.steps_attempted(), 2);
    assert_eq!(result.steps_moved(), 1);
    assert!(result.blocked());
}

#[test]
fn preserves_partial_time_after_gravity_update() {
    let board = make_board();
    let definition = make_piece();
    let mut piece = spawn_piece(&board, &definition, Position::new(4, 4)).unwrap();
    let mut timer = make_timer(1000);

    let first = apply_gravity(&board, &mut piece, &mut timer, 600).unwrap();
    let second = apply_gravity(&board, &mut piece, &mut timer, 400).unwrap();

    assert_eq!(first.steps_moved(), 0);
    assert_eq!(second.steps_moved(), 1);
    assert_eq!(*piece.position(), Position::new(4, 5));
}

#[test]
fn treats_coordinate_overflow_as_blocked_gravity() {
    let board = make_board();

    // The local coordinate offsets the large origin so that the
    // piece occupies a valid board cell at spawn time.
    let definition = PieceDefinition::new(
        "overflow_piece",
        "Overflow Piece",
        PieceShape::new(vec![Position::new(0, i32::MIN + 1)]).unwrap(),
    )
    .unwrap();

    let mut piece = spawn_piece(&board, &definition, Position::new(4, i32::MAX)).unwrap();

    let mut timer = make_timer(1000);

    let result = apply_gravity(&board, &mut piece, &mut timer, 1000).unwrap();

    assert_eq!(result.steps_attempted(), 1);
    assert_eq!(result.steps_moved(), 0);
    assert!(result.blocked());

    assert_eq!(*piece.position(), Position::new(4, i32::MAX));
}
