use matrux_pieces::{RotationDirection, RotationError, RotationPivot, RotationSystem};
use matrux_spatial::{Position, RectangularBoard};

use crate::{
    ActivePiece, DropDistances, GameplayOutcome, GameplayOutcomeError, LineClear, LockDelayConfig,
    LockDelayTimer, PlacementError,
};

/// Errors that can occur while managing an active piece's lock delay.
#[derive(Debug)]
pub enum ActivePieceLockError {
    Placement(PlacementError),
    Rotation(RotationError),
    PieceExpired,
    PieceNotExpired,
    PieceAlreadyLocked,
    GameplayOutcome(GameplayOutcomeError),
}

impl From<PlacementError> for ActivePieceLockError {
    fn from(error: PlacementError) -> Self {
        Self::Placement(error)
    }
}

impl From<RotationError> for ActivePieceLockError {
    fn from(error: RotationError) -> Self {
        Self::Rotation(error)
    }
}

impl From<GameplayOutcomeError> for ActivePieceLockError {
    fn from(error: GameplayOutcomeError) -> Self {
        Self::GameplayOutcome(error)
    }
}

/// Result of updating an active piece's lock delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockDelayUpdate {
    Airborne,
    Waiting { remaining_ms: u64 },
    Expired,
    Locked,
}

/// Coordinates an active piece with its lock delay timer.
///
/// This type manages movement-related lock resets and reports when
/// the piece is ready to be locked into the board.
#[derive(Clone)]
pub struct ActivePieceLockState {
    piece: ActivePiece,
    timer: LockDelayTimer,
    locked: bool,
}

/// Result of locking a piece and clearing completed rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceLockResult {
    /// Board positions occupied by the piece before row clearing.
    pub locked_positions: Vec<Position>,

    /// Row indices cleared, measured before rows were removed.
    pub cleared_rows: Vec<usize>,
}

impl ActivePieceLockState {
    pub fn new(piece: ActivePiece, config: LockDelayConfig) -> Self {
        Self {
            piece,
            timer: LockDelayTimer::new(config),
            locked: false,
        }
    }

    pub fn piece(&self) -> &ActivePiece {
        &self.piece
    }

    pub fn lock_timer(&self) -> &LockDelayTimer {
        &self.timer
    }

    pub fn into_piece(self) -> ActivePiece {
        self.piece
    }

    /// Advances the lock timer by elapsed milliseconds.
    ///
    /// If the piece is airborne, its elapsed lock time is cleared.
    pub fn advance(
        &mut self,
        board: &RectangularBoard,
        elapsed_ms: u64,
    ) -> Result<LockDelayUpdate, PlacementError> {
        self.advance_with(board, |timer| timer.advance(elapsed_ms))
    }

    /// Advances the lock timer by exactly one 60 Hz simulation step.
    pub fn advance_fixed_step(
        &mut self,
        board: &RectangularBoard,
    ) -> Result<LockDelayUpdate, PlacementError> {
        self.advance_with(board, |timer| timer.advance_fixed_step())
    }

    fn advance_with(
        &mut self,
        board: &RectangularBoard,
        advance_timer: impl FnOnce(&mut LockDelayTimer) -> bool,
    ) -> Result<LockDelayUpdate, PlacementError> {
        if self.locked {
            return Ok(LockDelayUpdate::Locked);
        }

        if self.timer.is_expired() {
            return Ok(LockDelayUpdate::Expired);
        }

        if !self.piece.is_grounded(board)? {
            self.timer.clear();
            return Ok(LockDelayUpdate::Airborne);
        }

        if advance_timer(&mut self.timer) {
            Ok(LockDelayUpdate::Expired)
        } else {
            Ok(LockDelayUpdate::Waiting {
                remaining_ms: self.timer.remaining_ms(),
            })
        }
    }

    /// Attempts to move the piece and updates its lock timer on success.
    pub fn try_move_by(
        &mut self,
        board: &RectangularBoard,
        dx: i32,
        dy: i32,
    ) -> Result<(), ActivePieceLockError> {
        self.ensure_not_expired()?;

        let was_grounded = self.piece.is_grounded(board)?;

        self.piece.try_move_by(board, dx, dy)?;

        self.update_after_successful_action(board, was_grounded)?;

        Ok(())
    }

    /// Attempts to rotate the piece and updates its lock timer on success.
    ///
    /// Returns false if the rotation is blocked.
    pub fn try_rotate(
        &mut self,
        board: &RectangularBoard,
        pivot: RotationPivot,
        direction: RotationDirection,
    ) -> Result<bool, ActivePieceLockError> {
        self.ensure_not_expired()?;

        let was_grounded = self.piece.is_grounded(board)?;

        let rotated = self.piece.try_rotate(board, pivot, direction)?;

        if rotated {
            self.update_after_successful_action(board, was_grounded)?;
        }

        Ok(rotated)
    }

    /// Attempts rotation using the configured rotation system and wall kicks.
    ///
    /// Returns false if no configured kick permits the rotation.
    pub fn try_rotate_with_system(
        &mut self,
        board: &RectangularBoard,
        system: &RotationSystem,
        direction: RotationDirection,
    ) -> Result<bool, ActivePieceLockError> {
        self.ensure_not_expired()?;

        let was_grounded = self.piece.is_grounded(board)?;

        let rotated = self
            .piece
            .try_rotate_with_system(board, system, direction)?;

        if rotated {
            self.update_after_successful_action(board, was_grounded)?;
        }

        Ok(rotated)
    }

    /// Locks the expired active piece into the board.
    ///
    /// Returns the world-space positions occupied by the piece.
    /// If placement fails, the board and active-piece state remain unchanged.
    pub fn lock_into_board(
        &mut self,
        board: &mut RectangularBoard,
    ) -> Result<Vec<Position>, ActivePieceLockError> {
        if self.locked {
            return Err(ActivePieceLockError::PieceAlreadyLocked);
        }

        if !self.timer.is_expired() {
            return Err(ActivePieceLockError::PieceNotExpired);
        }

        let positions = crate::board_positions(&self.piece.shape, self.piece.origin)?;

        crate::place_piece_with_tag(
            board,
            &self.piece.shape,
            self.piece.origin,
            self.piece.piece_id(),
        )?;

        self.locked = true;

        Ok(positions)
    }

    /// Moves the active piece to its lowest valid position and expires
    /// its lock timer immediately.
    ///
    /// Returns the number of cells travelled.
    /// The piece and timer remain unchanged if an unexpected placement
    /// error occurs.
    pub fn hard_drop(&mut self, board: &RectangularBoard) -> Result<u32, ActivePieceLockError> {
        self.ensure_not_expired()?;

        let mut staged_piece = self.piece.clone();
        let mut distance = 0_u32;

        loop {
            match staged_piece.try_move_by(board, 0, 1) {
                Ok(()) => {
                    distance = distance.saturating_add(1);
                }

                Err(crate::PlacementError::OutOfBounds(_))
                | Err(crate::PlacementError::Occupied(_)) => {
                    break;
                }

                Err(error) => return Err(ActivePieceLockError::Placement(error)),
            }
        }

        self.piece = staged_piece;
        self.timer.expire();

        Ok(distance)
    }

    /// Calculates the lowest valid position for the active piece
    /// without changing the piece or its lock timer.
    pub fn ghost_positions(
        &self,
        board: &RectangularBoard,
    ) -> Result<Vec<Position>, ActivePieceLockError> {
        let mut ghost_piece = self.piece.clone();

        loop {
            match ghost_piece.try_move_by(board, 0, 1) {
                Ok(()) => {}

                Err(PlacementError::OutOfBounds(_)) | Err(PlacementError::Occupied(_)) => break,

                Err(error) => return Err(ActivePieceLockError::Placement(error)),
            }
        }

        crate::board_positions(&ghost_piece.shape, ghost_piece.origin)
            .map_err(ActivePieceLockError::Placement)
    }

    /// Locks the piece into the board and clears all completed rows.
    ///
    /// The returned locked positions refer to the board before clearing.
    /// Cleared row indices also refer to the board before clearing.
    pub fn lock_into_board_and_clear_rows(
        &mut self,
        board: &mut RectangularBoard,
    ) -> Result<PieceLockResult, ActivePieceLockError> {
        let locked_positions = self.lock_into_board(board)?;
        let cleared_rows = board.clear_full_rows();

        Ok(PieceLockResult {
            locked_positions,
            cleared_rows,
        })
    }

    /// Locks the piece, clears completed rows, and creates a gameplay outcome.
    ///
    /// All board changes are staged on a clone. The original board and active
    /// piece remain unchanged if placement or outcome validation fails.
    pub fn lock_into_gameplay_outcome(
        &mut self,
        board: &mut RectangularBoard,
        line_clear: Option<LineClear>,
        perfect_clear: bool,
        drop_distances: DropDistances,
    ) -> Result<GameplayOutcome, ActivePieceLockError> {
        if self.locked {
            return Err(ActivePieceLockError::PieceAlreadyLocked);
        }

        if !self.timer.is_expired() {
            return Err(ActivePieceLockError::PieceNotExpired);
        }

        // Perform all board modifications on a temporary copy.
        let mut staged_board = board.clone();

        let locked_positions = crate::board_positions(&self.piece.shape, self.piece.origin)?;

        crate::place_piece_with_tag(
            &mut staged_board,
            &self.piece.shape,
            self.piece.origin,
            self.piece.piece_id(),
        )?;

        let cleared_rows = staged_board.clear_full_rows();

        let lock_result = PieceLockResult {
            locked_positions,
            cleared_rows,
        };

        // Validate the outcome before committing any changes.
        let outcome = GameplayOutcome::new(
            lock_result,
            &staged_board,
            line_clear,
            perfect_clear,
            drop_distances,
        )?;

        // Commit only after every operation succeeds.
        *board = staged_board;
        self.locked = true;

        Ok(outcome)
    }

    fn update_after_successful_action(
        &mut self,
        board: &RectangularBoard,
        was_grounded: bool,
    ) -> Result<(), PlacementError> {
        let is_grounded = self.piece.is_grounded(board)?;

        if was_grounded && is_grounded {
            // A grounded move or rotation consumes a reset if one remains.
            // If the limit is reached, the timer remains unchanged.
            self.timer.try_reset();
        } else {
            // Clear elapsed time when airborne, or when newly grounded.
            self.timer.clear();
        }

        Ok(())
    }

    fn ensure_not_expired(&self) -> Result<(), ActivePieceLockError> {
        if self.locked {
            return Err(ActivePieceLockError::PieceAlreadyLocked);
        }

        if self.timer.is_expired() {
            return Err(ActivePieceLockError::PieceExpired);
        }

        Ok(())
    }

    pub(crate) fn advance_units(
        &mut self,
        board: &RectangularBoard,
        elapsed_units: u128,
    ) -> Result<LockDelayUpdate, PlacementError> {
        self.advance_with(board, |timer| timer.advance_units(elapsed_units))
    }
}
