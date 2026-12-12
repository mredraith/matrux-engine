use matrux_pieces::{
    PieceOrientation, PieceShape, RotationDirection, RotationError, RotationPivot, RotationSystem,
    RotationTransition,
};
use matrux_spatial::{BoardError, Position, RectangularBoard};

/// Errors that can occur when placing a piece.
#[derive(Debug)]
pub enum PlacementError {
    /// A piece cell would be outside the board.
    OutOfBounds(Position),

    /// A piece cell would overlap an occupied board cell.
    Occupied(Position),

    /// Calculating a piece cell's board position exceeded i32 limits.
    CoordinateOverflow,

    /// An underlying board operation failed.
    Board(BoardError),
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfBounds(position) => {
                write!(
                    f,
                    "Piece cell is outside the board at ({}, {})",
                    position.x, position.y
                )
            }
            Self::Occupied(position) => {
                write!(
                    f,
                    "Piece cell overlaps an occupied cell at ({}, {})",
                    position.x, position.y
                )
            }
            Self::CoordinateOverflow => {
                write!(f, "Piece position exceeds coordinate limits")
            }
            Self::Board(error) => write!(f, "Board error: {error}"),
        }
    }
}

impl std::error::Error for PlacementError {}

impl From<BoardError> for PlacementError {
    fn from(error: BoardError) -> Self {
        Self::Board(error)
    }
}

/// Converts a piece's local cell coordinates into board coordinates.
fn board_positions(shape: &PieceShape, origin: Position) -> Result<Vec<Position>, PlacementError> {
    shape
        .cells()
        .iter()
        .map(|cell| {
            let x = origin
                .x
                .checked_add(cell.x)
                .ok_or(PlacementError::CoordinateOverflow)?;

            let y = origin
                .y
                .checked_add(cell.y)
                .ok_or(PlacementError::CoordinateOverflow)?;

            Ok(Position::new(x, y))
        })
        .collect()
}

/// Checks whether a piece can be placed without modifying the board.
pub fn can_place_piece(
    board: &RectangularBoard,
    shape: &PieceShape,
    origin: Position,
) -> Result<(), PlacementError> {
    let positions = board_positions(shape, origin)?;

    for position in positions {
        if !board.contains(position) {
            return Err(PlacementError::OutOfBounds(position));
        }

        if board.is_occupied(position)? {
            return Err(PlacementError::Occupied(position));
        }
    }

    Ok(())
}

/// Places a piece on the board if every cell is valid.
///
/// The board is not modified if validation fails.
pub fn place_piece(
    board: &mut RectangularBoard,
    shape: &PieceShape,
    origin: Position,
) -> Result<(), PlacementError> {
    // Validate every cell before modifying the board.
    can_place_piece(board, shape, origin)?;

    let positions = board_positions(shape, origin)?;

    for position in positions {
        board.occupy(position)?;
    }

    Ok(())
}

/// A piece that is currently being controlled and has not been
/// permanently placed on the board.
pub struct ActivePiece {
    shape: PieceShape,
    origin: Position,
    orientation: PieceOrientation,
}

impl ActivePiece {
    /// Creates an active piece at the specified board position.
    ///
    /// This does not modify the board or validate the initial position.
    pub fn new(shape: PieceShape, origin: Position) -> Self {
        Self {
            shape,
            origin,
            orientation: PieceOrientation::Orientation0,
        }
    }

    /// Returns the piece's shape.
    pub fn shape(&self) -> &PieceShape {
        &self.shape
    }

    /// Returns the piece's current board position.
    pub fn position(&self) -> &Position {
        &self.origin
    }

    /// Attempts to move the piece by a relative offset.
    ///
    /// The position changes only if the entire piece can occupy
    /// the destination without colliding or leaving the board.
    pub fn try_move_by(
        &mut self,
        board: &RectangularBoard,
        dx: i32,
        dy: i32,
    ) -> Result<(), PlacementError> {
        let x = self
            .origin
            .x
            .checked_add(dx)
            .ok_or(PlacementError::CoordinateOverflow)?;

        let y = self
            .origin
            .y
            .checked_add(dy)
            .ok_or(PlacementError::CoordinateOverflow)?;

        let destination = Position::new(x, y);

        can_place_piece(board, &self.shape, destination)?;

        self.origin = destination;

        Ok(())
    }

    pub fn try_rotate(
        &mut self,
        board: &RectangularBoard,
        pivot: RotationPivot,
        direction: RotationDirection,
    ) -> Result<bool, RotationError> {
        let rotated_shape = self.shape.rotated(pivot, direction)?;

        if can_place_piece(board, &rotated_shape, self.origin).is_err() {
            return Ok(false);
        }

        self.shape = rotated_shape;
        self.orientation = self.orientation.rotated(direction);

        Ok(true)
    }

    pub fn try_rotate_with_system(
        &mut self,
        board: &RectangularBoard,
        system: &RotationSystem,
        direction: RotationDirection,
    ) -> Result<bool, RotationError> {
        let transition = RotationTransition::new(self.orientation, direction);

        let rule = system
            .rule(transition)
            .ok_or(RotationError::MissingTransition(transition))?;

        let rotated_shape = self.shape.rotated(rule.pivot(), direction)?;

        // Always test the original position first, followed by configured kicks.
        let zero_offset = Position::new(0, 0);

        for offset in std::iter::once(zero_offset).chain(rule.kicks().iter().copied()) {
            let Some(x) = self.origin.x.checked_add(offset.x) else {
                continue;
            };

            let Some(y) = self.origin.y.checked_add(offset.y) else {
                continue;
            };

            let candidate_origin = Position::new(x, y);

            if can_place_piece(board, &rotated_shape, candidate_origin).is_ok() {
                self.shape = rotated_shape;
                self.origin = candidate_origin;
                self.orientation = transition.destination();

                return Ok(true);
            }
        }

        Ok(false)
    }

    pub fn orientation(&self) -> PieceOrientation {
        self.orientation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_square() -> PieceShape {
        PieceShape::new(vec![
            Position::new(0, 0),
            Position::new(1, 0),
            Position::new(0, 1),
            Position::new(1, 1),
        ])
        .unwrap()
    }

    fn make_board() -> RectangularBoard {
        let size = matrux_spatial::BoardSize::new(10, 20).unwrap();
        RectangularBoard::new(size)
    }

    #[test]
    fn allows_valid_piece_placement() {
        let board = make_board();
        let shape = make_square();

        assert!(can_place_piece(&board, &shape, Position::new(3, 4)).is_ok());
    }

    #[test]
    fn detects_piece_out_of_bounds() {
        let board = make_board();
        let shape = make_square();

        let result = can_place_piece(&board, &shape, Position::new(9, 4));

        assert!(matches!(result, Err(PlacementError::OutOfBounds(_))));
    }

    #[test]
    fn detects_collision_with_occupied_cell() {
        let mut board = make_board();
        let shape = make_square();

        board.occupy(Position::new(4, 5)).unwrap();

        let result = can_place_piece(&board, &shape, Position::new(3, 4));

        assert!(matches!(result, Err(PlacementError::Occupied(_))));
    }

    #[test]
    fn places_all_piece_cells() {
        let mut board = make_board();
        let shape = make_square();

        place_piece(&mut board, &shape, Position::new(3, 4)).unwrap();

        assert!(board.is_occupied(Position::new(3, 4)).unwrap());
        assert!(board.is_occupied(Position::new(4, 4)).unwrap());
        assert!(board.is_occupied(Position::new(3, 5)).unwrap());
        assert!(board.is_occupied(Position::new(4, 5)).unwrap());
    }

    #[test]
    fn failed_placement_does_not_modify_board() {
        let mut board = make_board();
        let shape = make_square();

        board.occupy(Position::new(4, 5)).unwrap();

        let result = place_piece(&mut board, &shape, Position::new(3, 4));

        assert!(result.is_err());

        // The other cells must remain empty.
        assert!(!board.is_occupied(Position::new(3, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(4, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(3, 5)).unwrap());

        // The original occupied cell must remain occupied.
        assert!(board.is_occupied(Position::new(4, 5)).unwrap());
    }

    #[test]
    fn supports_negative_local_coordinates() {
        let mut board = make_board();

        let shape = PieceShape::new(vec![Position::new(-1, 0), Position::new(0, 0)]).unwrap();

        place_piece(&mut board, &shape, Position::new(5, 5)).unwrap();

        assert!(board.is_occupied(Position::new(4, 5)).unwrap());
        assert!(board.is_occupied(Position::new(5, 5)).unwrap());
    }

    #[test]
    fn detects_coordinate_overflow() {
        let board = make_board();

        let shape = PieceShape::new(vec![Position::new(1, 0)]).unwrap();

        let result = can_place_piece(&board, &shape, Position::new(i32::MAX, 0));

        assert!(matches!(result, Err(PlacementError::CoordinateOverflow)));
    }
}
