use matrux_gameplay::ActivePiece;
use matrux_pieces::{PieceShape, RotationDirection, RotationPivot};
use matrux_spatial::{BoardSize, Position, RectangularBoard};

fn create_board() -> RectangularBoard {
    RectangularBoard::new(BoardSize::new(8, 8).unwrap())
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

#[test]
fn rotates_active_piece_clockwise() {
    let board = create_board();
    let mut piece = ActivePiece::new(
        create_l_shape(),
        Position::new(2, 2),
    );

    let rotated = piece
        .try_rotate(
            &board,
            create_pivot(),
            RotationDirection::Clockwise,
        )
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
    let mut piece = ActivePiece::new(
        original_shape.clone(),
        Position::new(2, 2),
    );

    let rotated = piece
        .try_rotate(
            &board,
            create_pivot(),
            RotationDirection::Clockwise,
        )
        .unwrap();

    assert!(!rotated);
    assert_eq!(piece.shape(), &original_shape);
    assert_eq!(*piece.position(), Position::new(2, 2));
}

#[test]
fn four_clockwise_rotations_restore_original_shape() {
    let board = create_board();
    let original_shape = create_l_shape();

    let mut piece = ActivePiece::new(
        original_shape.clone(),
        Position::new(2, 2),
    );

    for _ in 0..4 {
        let rotated = piece
            .try_rotate(
                &board,
                create_pivot(),
                RotationDirection::Clockwise,
            )
            .unwrap();

        assert!(rotated);
    }

    assert_eq!(piece.shape(), &original_shape);
}