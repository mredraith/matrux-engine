use matrux_pieces::{RotationDirection, RotationError, RotationPivot, RotationSystem};
use matrux_spatial::RectangularBoard;

use crate::{ActivePiece, LockDelayConfig, LockDelayTimer, PlacementError};

/// Errors that can occur while managing an active piece's lock delay.
#[derive(Debug)]
pub enum ActivePieceLockError {
    Placement(PlacementError),
    Rotation(RotationError),
    PieceExpired,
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

/// Result of updating an active piece's lock delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockDelayUpdate {
    Airborne,
    Waiting { remaining_ms: u64 },
    Expired,
}

/// Coordinates an active piece with its lock delay timer.
///
/// This type does not place the piece into the board. It manages
/// movement-related lock resets and reports when the piece is ready
/// to be locked.
pub struct ActivePieceLockState {
    piece: ActivePiece,
    timer: LockDelayTimer,
}

impl ActivePieceLockState {
    pub fn new(piece: ActivePiece, config: LockDelayConfig) -> Self {
        Self {
            piece,
            timer: LockDelayTimer::new(config),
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

    /// Advances the lock timer if the piece is grounded.
    ///
    /// If the piece is airborne, its elapsed lock time is cleared.
    pub fn advance(
        &mut self,
        board: &RectangularBoard,
        elapsed_ms: u64,
    ) -> Result<LockDelayUpdate, PlacementError> {
        if self.timer.is_expired() {
            return Ok(LockDelayUpdate::Expired);
        }

        if !self.piece.is_grounded(board)? {
            self.timer.clear();
            return Ok(LockDelayUpdate::Airborne);
        }

        if self.timer.advance(elapsed_ms) {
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
        if self.timer.is_expired() {
            return Err(ActivePieceLockError::PieceExpired);
        }

        Ok(())
    }
}
