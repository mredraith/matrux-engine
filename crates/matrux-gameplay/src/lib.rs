use matrux_pieces::{
    PieceDefinition, PieceOrientation, PieceShape, RotationDirection, RotationError, RotationPivot,
    RotationSystem, RotationTransition,
};
use matrux_spatial::{BoardError, Position, RectangularBoard};

mod gravity;

pub use gravity::{
    GravityConfig, GravityConfigError, GravityTimer, GravityUpdateResult, apply_gravity,
};

mod lock_delay;

pub use lock_delay::{LockDelayConfig, LockDelayConfigError, LockDelayTimer};

mod active_piece_lock;

pub use active_piece_lock::{
    ActivePieceLockError, ActivePieceLockState, LockDelayUpdate, PieceLockResult,
};

mod scoring;
pub use scoring::{LineClear, ScoreBreakdown, ScoreState, ScoringConfig, ScoringEvent};

mod gameplay_outcome;
pub use gameplay_outcome::{DropDistances, GameplayOutcome, GameplayOutcomeError};

mod gameplay_event;
pub use gameplay_event::{GameplayEvent, SessionEndReason};

mod game_session;
pub use game_session::{
    GameSession, GameSessionActionError, GameSessionConfig, GameSessionConfigError,
    GameSessionLockError, GameSessionPauseError, GameSessionPieceGenerationConfigError,
    GameSessionQueuedSpawnError, GameSessionSpawnError, GameSessionStatus, GameSessionUpdate,
    GameSessionUpdateError,
};

mod piece_queue;
pub use piece_queue::PieceQueue;

mod piece_generator;
pub use piece_generator::{
    PieceGenerationStrategy, PieceGenerator, SeededRng, SevenBag, SevenBagError,
};

mod geometry_placement;
pub use geometry_placement::{GeometryPlacementError, can_place_geometry_piece};

mod geometry_active_piece;
pub use geometry_active_piece::GeometryActivePiece;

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

/// Errors that can occur when spawning an active piece.
#[derive(Debug)]
pub enum SpawnError {
    /// The piece cannot occupy its requested spawn position.
    InvalidSpawnPosition(PlacementError),
}

impl std::fmt::Display for SpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSpawnPosition(error) => {
                write!(f, "Unable to spawn piece: {error}")
            }
        }
    }
}

impl std::error::Error for SpawnError {}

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

/// Creates an active piece at the requested spawn position.
///
/// The board is not modified. Spawning fails if any piece cell
/// is outside the board or overlaps an occupied cell.
pub fn spawn_piece(
    board: &RectangularBoard,
    definition: &PieceDefinition,
    origin: Position,
) -> Result<ActivePiece, SpawnError> {
    can_place_piece(board, definition.shape(), origin).map_err(SpawnError::InvalidSpawnPosition)?;

    Ok(ActivePiece::new(
        definition.id().to_owned(),
        definition.shape().clone(),
        origin,
    ))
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

/// Places a piece on the board and associates its identifier with every cell.
///
/// The board is not modified if validation fails.
pub fn place_piece_with_tag(
    board: &mut RectangularBoard,
    shape: &PieceShape,
    origin: Position,
    tag: &str,
) -> Result<(), PlacementError> {
    // Validate every cell before modifying the board.
    can_place_piece(board, shape, origin)?;

    let positions = board_positions(shape, origin)?;

    for position in positions {
        board.occupy_with_tag(position, tag.to_owned())?;
    }

    Ok(())
}

/// A piece that is currently being controlled and has not been
/// permanently placed on the board.
#[derive(Clone)]
pub struct ActivePiece {
    piece_id: String,
    shape: PieceShape,
    origin: Position,
    orientation: PieceOrientation,
}

impl ActivePiece {
    pub fn new(piece_id: impl Into<String>, shape: PieceShape, origin: Position) -> Self {
        Self {
            piece_id: piece_id.into(),
            shape,
            origin,
            orientation: PieceOrientation::Orientation0,
        }
    }

    pub fn piece_id(&self) -> &str {
        &self.piece_id
    }

    // Keep the existing methods below this point unchanged.

    /// Returns the piece's shape.
    pub fn shape(&self) -> &PieceShape {
        &self.shape
    }

    /// Returns the piece's current board position.
    pub fn position(&self) -> &Position {
        &self.origin
    }

    /// Returns whether the piece cannot move down by one cell.
    ///
    /// This does not modify the piece or board.
    pub fn is_grounded(&self, board: &RectangularBoard) -> Result<bool, PlacementError> {
        match self.origin.y.checked_add(1) {
            Some(_) => {}
            None => return Ok(true),
        }

        match can_place_piece(
            board,
            &self.shape,
            Position::new(self.origin.x, self.origin.y + 1),
        ) {
            Ok(()) => Ok(false),
            Err(PlacementError::OutOfBounds(_)) | Err(PlacementError::Occupied(_)) => Ok(true),
            Err(error) => Err(error),
        }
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
        RectangularBoard::new(size).unwrap()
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

    fn make_piece_definition() -> PieceDefinition {
        PieceDefinition::new(
            "test_piece".to_string(),
            "Test Piece".to_string(),
            make_square(),
        )
        .expect("valid piece definition")
    }

    #[test]
    fn spawns_piece_at_valid_position() {
        let board = make_board();
        let definition = make_piece_definition();

        let piece = spawn_piece(&board, &definition, Position::new(3, 4)).unwrap();

        assert_eq!(piece.piece_id(), "test_piece");
        assert_eq!(*piece.position(), Position::new(3, 4));
        assert_eq!(piece.shape().cell_count(), 4);
        assert_eq!(piece.orientation(), PieceOrientation::Orientation0);
    }

    #[test]
    fn spawned_piece_does_not_occupy_board_cells() {
        let board = make_board();
        let definition = make_piece_definition();

        spawn_piece(&board, &definition, Position::new(3, 4)).unwrap();

        assert!(!board.is_occupied(Position::new(3, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(4, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(3, 5)).unwrap());
        assert!(!board.is_occupied(Position::new(4, 5)).unwrap());
    }

    #[test]
    fn rejects_spawn_when_piece_overlaps_occupied_cell() {
        let mut board = make_board();
        let definition = make_piece_definition();

        board.occupy(Position::new(4, 5)).unwrap();

        let result = spawn_piece(&board, &definition, Position::new(3, 4));

        assert!(matches!(
            result,
            Err(SpawnError::InvalidSpawnPosition(PlacementError::Occupied(
                _
            )))
        ));
    }

    #[test]
    fn rejects_spawn_outside_board() {
        let board = make_board();
        let definition = make_piece_definition();

        let result = spawn_piece(&board, &definition, Position::new(9, 4));

        assert!(matches!(
            result,
            Err(SpawnError::InvalidSpawnPosition(
                PlacementError::OutOfBounds(_)
            ))
        ));
    }

    #[test]
    fn rejects_spawn_with_coordinate_overflow() {
        let board = make_board();

        let definition = PieceDefinition::new(
            "overflow_piece".to_string(),
            "Overflow Piece".to_string(),
            PieceShape::new(vec![Position::new(1, 0)]).unwrap(),
        )
        .expect("valid piece definition");

        let result = spawn_piece(&board, &definition, Position::new(i32::MAX, 0));

        assert!(matches!(
            result,
            Err(SpawnError::InvalidSpawnPosition(
                PlacementError::CoordinateOverflow
            ))
        ));
    }

    #[test]
    fn failed_spawn_does_not_modify_board() {
        let mut board = make_board();
        let definition = make_piece_definition();

        board.occupy(Position::new(4, 5)).unwrap();

        let result = spawn_piece(&board, &definition, Position::new(3, 4));

        assert!(result.is_err());

        assert!(!board.is_occupied(Position::new(3, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(4, 4)).unwrap());
        assert!(!board.is_occupied(Position::new(3, 5)).unwrap());
        assert!(board.is_occupied(Position::new(4, 5)).unwrap());
    }

    #[test]
    fn hard_drop_moves_piece_to_bottom_and_expires_timer() {
        let board = make_board();
        let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));
        let config = LockDelayConfig::new(500, 15).unwrap();
        let mut state = ActivePieceLockState::new(piece, config);

        let distance = state.hard_drop(&board).unwrap();

        assert_eq!(distance, 14);
        assert!(state.piece().is_grounded(&board).unwrap());
        assert!(state.lock_timer().is_expired());
    }

    #[test]
    fn hard_drop_reports_zero_when_piece_is_already_grounded() {
        let board = make_board();
        let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 18));
        let config = LockDelayConfig::new(500, 15).unwrap();
        let mut state = ActivePieceLockState::new(piece, config);

        let distance = state.hard_drop(&board).unwrap();

        assert_eq!(distance, 0);
        assert!(state.lock_timer().is_expired());
    }

    #[test]
    fn hard_dropped_piece_can_be_locked_immediately() {
        let mut board = make_board();
        let piece = ActivePiece::new("test_piece", make_square(), Position::new(3, 4));
        let config = LockDelayConfig::new(500, 15).unwrap();
        let mut state = ActivePieceLockState::new(piece, config);

        state.hard_drop(&board).unwrap();

        assert!(state.lock_into_board(&mut board).is_ok());
    }
}
