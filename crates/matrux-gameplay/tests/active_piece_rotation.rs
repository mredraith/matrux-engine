use matrux_gameplay::ActivePiece;
use matrux_pieces::{
    PieceOrientation, PieceShape, RotationDirection, RotationError, RotationPivot, RotationRule,
    RotationSystem, RotationTransition,
};
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(8, 8).unwrap()).unwrap()
}

fn create_l_shape() -> PieceShape {
    PieceShape::new(vec![
        Position::new(0, 0),
        Position::new(0, 1),
        Position::new(1, 1),
    ])
    .unwrap()
}

fn create_pivot() -> RotationPivot {
    // Intersection between the four cells around the shape.
    RotationPivot { x: 2, y: 2 }
}

fn create_rotation_system(direction: RotationDirection, kicks: Vec<Position>) -> RotationSystem {
    let transition = RotationTransition::new(PieceOrientation::Orientation0, direction);

    let rule = RotationRule::new(transition, create_pivot(), kicks);

    RotationSystem::new(vec![rule]).unwrap()
}

#[test]
fn rotates_active_piece_clockwise() {
    let board = create_board();
    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    let rotated = piece
        .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
        .unwrap();

    assert!(rotated);
    assert_eq!(
        piece.shape().cells(),
        &[
            Position::new(1, 0),
            Position::new(0, 0),
            Position::new(0, 1),
        ]
    );
}

#[test]
fn rejects_rotation_when_destination_is_occupied() {
    let mut board = create_board();

    // This cell would be occupied by the piece after rotation.
    board.occupy(Position::new(3, 2)).unwrap();

    let original_shape = create_l_shape();
    let mut piece = ActivePiece::new("test_piece", original_shape.clone(), Position::new(2, 2));

    let rotated = piece
        .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
        .unwrap();

    assert!(!rotated);
    assert_eq!(piece.shape(), &original_shape);
    assert_eq!(*piece.position(), Position::new(2, 2));
}

#[test]
fn four_clockwise_rotations_restore_original_shape() {
    let board = create_board();
    let original_shape = create_l_shape();

    let mut piece = ActivePiece::new("test_piece", original_shape.clone(), Position::new(2, 2));

    for _ in 0..4 {
        let rotated = piece
            .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
            .unwrap();

        assert!(rotated);
    }

    assert_eq!(piece.shape(), &original_shape);
}

#[test]
fn uses_wall_kick_when_basic_rotation_is_blocked() {
    let mut board = create_board();

    // Blocks the piece's destination at its original position.
    board.occupy(Position::new(3, 2)).unwrap();

    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    let system = create_rotation_system(RotationDirection::Clockwise, vec![Position::new(-1, 0)]);

    let rotated = piece
        .try_rotate_with_system(&board, &system, RotationDirection::Clockwise)
        .unwrap();

    assert!(rotated);
    assert_eq!(*piece.position(), Position::new(1, 2));
}

#[test]
fn tries_wall_kicks_in_configured_order() {
    let mut board = create_board();

    board.occupy(Position::new(3, 2)).unwrap();

    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    let system = create_rotation_system(
        RotationDirection::Clockwise,
        vec![Position::new(-1, 0), Position::new(1, 0)],
    );
    let rotated = piece
        .try_rotate_with_system(&board, &system, RotationDirection::Clockwise)
        .unwrap();

    assert!(rotated);

    // The first kick succeeds, so the second is never needed.
    assert_eq!(*piece.position(), Position::new(1, 2));
}

#[test]
fn failed_wall_kicks_leave_piece_unchanged() {
    let mut board = create_board();

    // Block the original rotation position and both kick destinations.
    board.occupy(Position::new(3, 2)).unwrap();
    board.occupy(Position::new(2, 2)).unwrap();
    board.occupy(Position::new(4, 2)).unwrap();

    let original_shape = create_l_shape();
    let mut piece = ActivePiece::new("test_piece", original_shape.clone(), Position::new(2, 2));

    let system = create_rotation_system(
        RotationDirection::Clockwise,
        vec![Position::new(-1, 0), Position::new(1, 0)],
    );

    let rotated = piece
        .try_rotate_with_system(&board, &system, RotationDirection::Clockwise)
        .unwrap();

    assert!(!rotated);
    assert_eq!(piece.shape(), &original_shape);
    assert_eq!(*piece.position(), Position::new(2, 2));
}

#[test]
fn successful_rotation_updates_orientation() {
    let board = create_board();
    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    assert_eq!(piece.orientation(), PieceOrientation::Orientation0);

    let rotated = piece
        .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
        .unwrap();

    assert!(rotated);
    assert_eq!(piece.orientation(), PieceOrientation::Orientation90);
    assert_eq!(piece.piece_id(), "test_piece");
}

#[test]
fn failed_rotation_preserves_orientation() {
    let mut board = create_board();
    board.occupy(Position::new(3, 2)).unwrap();

    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    let original_orientation = piece.orientation();

    let rotated = piece
        .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
        .unwrap();

    assert!(!rotated);
    assert_eq!(piece.orientation(), original_orientation);
}

#[test]
fn four_successful_rotations_restore_orientation() {
    let board = create_board();
    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    for _ in 0..4 {
        let rotated = piece
            .try_rotate(&board, create_pivot(), RotationDirection::Clockwise)
            .unwrap();

        assert!(rotated);
    }

    assert_eq!(piece.orientation(), PieceOrientation::Orientation0);
}

#[test]
fn rejects_rotation_without_a_configured_transition() {
    let board = create_board();
    let mut piece = ActivePiece::new("test_piece", create_l_shape(), Position::new(2, 2));

    let system = RotationSystem::new(vec![]).unwrap();

    let result = piece.try_rotate_with_system(&board, &system, RotationDirection::Clockwise);

    assert_eq!(
        result,
        Err(RotationError::MissingTransition(RotationTransition::new(
            PieceOrientation::Orientation0,
            RotationDirection::Clockwise,
        )))
    );

    assert_eq!(piece.orientation(), PieceOrientation::Orientation0);
}
