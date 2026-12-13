use matrux_pieces::PieceOrientation;
use matrux_spatial::Position;

use crate::ScoreBreakdown;

/// The reason a gameplay session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEndReason {
    SpawnBlocked,
}

/// An event describing a gameplay state transition or outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameplayEvent {
    PieceSpawned {
        piece_id: String,
        position: Position,
        orientation: PieceOrientation,
    },
    PieceLocked {
        piece_id: String,
        locked_positions: Vec<Position>,
    },
    LinesCleared {
        piece_id: String,
        cleared_rows: Vec<usize>,
    },
    PieceScored {
        piece_id: String,
        breakdown: ScoreBreakdown,
        total_score: u64,
    },
    SessionPaused,
    SessionResumed,
    SessionEnded {
        final_score: u64,
        reason: SessionEndReason,
    },
}
