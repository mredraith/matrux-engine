use matrux_spatial::RectangularBoard;

use crate::{LineClear, PieceLockResult, ScoreBreakdown, ScoreState, ScoringConfig, ScoringEvent};

/// Drop distances recorded for a completed piece placement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DropDistances {
    pub soft_drop_cells: u32,
    pub hard_drop_cells: u32,
}

impl DropDistances {
    pub const fn new(soft_drop_cells: u32, hard_drop_cells: u32) -> Self {
        Self {
            soft_drop_cells,
            hard_drop_cells,
        }
    }
}

/// Errors that can occur when constructing or scoring a gameplay outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameplayOutcomeError {
    MissingLineClearClassification { cleared_rows: usize },
    UnexpectedLineClearClassification,
    LineClearCountMismatch { expected: u32, actual: usize },
    AlreadyScored,
    PerfectClearWithoutLineClear,
}

impl std::fmt::Display for GameplayOutcomeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingLineClearClassification { cleared_rows } => write!(
                f,
                "{cleared_rows} rows were cleared, but no line-clear classification was supplied"
            ),
            Self::UnexpectedLineClearClassification => {
                write!(
                    f,
                    "A line-clear classification was supplied, but no rows were cleared"
                )
            }
            Self::LineClearCountMismatch { expected, actual } => write!(
                f,
                "Line-clear classification expects {expected} rows, but {actual} rows were cleared"
            ),
            Self::AlreadyScored => {
                write!(f, "This gameplay outcome has already been scored")
            }
            Self::PerfectClearWithoutLineClear => {
                write!(f, "A Perfect Clear requires a line-clear classification")
            }
        }
    }
}

impl std::error::Error for GameplayOutcomeError {}

/// The combined result of locking a piece and processing its gameplay effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameplayOutcome {
    lock_result: PieceLockResult,
    line_clear: Option<LineClear>,
    board_is_empty: bool,
    perfect_clear: bool,
    drop_distances: DropDistances,
    score: Option<ScoreBreakdown>,
}

impl GameplayOutcome {
    /// Creates a gameplay outcome from a completed piece lock.
    ///
    /// `line_clear` must describe the number of rows in `lock_result`.
    /// Perfect Clear is supplied independently from the board's empty state.
    pub fn new(
        lock_result: PieceLockResult,
        board_after_clear: &RectangularBoard,
        line_clear: Option<LineClear>,
        perfect_clear: bool,
        drop_distances: DropDistances,
    ) -> Result<Self, GameplayOutcomeError> {
        if perfect_clear && line_clear.is_none() {
            return Err(GameplayOutcomeError::PerfectClearWithoutLineClear);
        }
        let actual_rows = lock_result.cleared_rows.len();

        match line_clear {
            Some(clear) => {
                if actual_rows == 0 {
                    return Err(GameplayOutcomeError::UnexpectedLineClearClassification);
                }

                let expected_rows = clear.lines_cleared();

                if usize::try_from(expected_rows).ok() != Some(actual_rows) {
                    return Err(GameplayOutcomeError::LineClearCountMismatch {
                        expected: expected_rows,
                        actual: actual_rows,
                    });
                }
            }
            None if actual_rows > 0 => {
                return Err(GameplayOutcomeError::MissingLineClearClassification {
                    cleared_rows: actual_rows,
                });
            }
            None => {}
        }

        let board_is_empty = board_after_clear.is_empty();

        Ok(Self {
            lock_result,
            line_clear,
            board_is_empty,
            perfect_clear,
            drop_distances,
            score: None,
        })
    }

    pub const fn lock_result(&self) -> &PieceLockResult {
        &self.lock_result
    }

    pub const fn line_clear(&self) -> Option<LineClear> {
        self.line_clear
    }

    pub const fn board_is_empty(&self) -> bool {
        self.board_is_empty
    }

    pub const fn is_perfect_clear(&self) -> bool {
        self.perfect_clear
    }

    pub const fn drop_distances(&self) -> DropDistances {
        self.drop_distances
    }

    pub const fn score(&self) -> Option<ScoreBreakdown> {
        self.score
    }

    /// Applies the configured scoring rules to this outcome.
    ///
    /// An outcome can only be scored once.
    pub fn apply_scoring(
        &mut self,
        score_state: &mut ScoreState,
        config: &ScoringConfig,
        level: u64,
    ) -> Result<ScoreBreakdown, GameplayOutcomeError> {
        if self.score.is_some() {
            return Err(GameplayOutcomeError::AlreadyScored);
        }

        let mut event = ScoringEvent::new(self.line_clear);
        event.perfect_clear = self.perfect_clear;
        event.soft_drop_cells = self.drop_distances.soft_drop_cells;
        event.hard_drop_cells = self.drop_distances.hard_drop_cells;

        let breakdown = score_state.score_event(config, event, level);
        self.score = Some(breakdown);

        Ok(breakdown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrux_spatial::{BoardSize, Position};

    fn empty_board() -> RectangularBoard {
        RectangularBoard::new(BoardSize::new(10, 20).unwrap()).unwrap()
    }

    fn lock_result(cleared_rows: Vec<usize>) -> PieceLockResult {
        PieceLockResult {
            locked_positions: vec![Position::new(4, 19)],
            cleared_rows,
        }
    }

    #[test]
    fn creates_outcome_without_line_clear() {
        let board = empty_board();

        let outcome = GameplayOutcome::new(
            lock_result(vec![]),
            &board,
            None,
            false,
            DropDistances::default(),
        )
        .unwrap();

        assert_eq!(outcome.line_clear(), None);
        assert!(outcome.board_is_empty());
        assert!(!outcome.is_perfect_clear());
        assert_eq!(outcome.score(), None);
    }

    #[test]
    fn records_empty_board_and_perfect_clear_independently() {
        let board = empty_board();

        let outcome = GameplayOutcome::new(
            lock_result(vec![19]),
            &board,
            Some(LineClear::Single),
            false,
            DropDistances::default(),
        )
        .unwrap();

        assert!(outcome.board_is_empty());
        assert!(!outcome.is_perfect_clear());
    }

    #[test]
    fn records_perfect_clear_independently_of_empty_board() {
        let mut board = empty_board();
        board.occupy(Position::new(0, 0)).unwrap();

        let outcome = GameplayOutcome::new(
            lock_result(vec![19]),
            &board,
            Some(LineClear::Single),
            true,
            DropDistances::default(),
        )
        .unwrap();

        assert!(!outcome.board_is_empty());
        assert!(outcome.is_perfect_clear());
    }

    #[test]
    fn records_drop_distances() {
        let board = empty_board();

        let outcome = GameplayOutcome::new(
            lock_result(vec![]),
            &board,
            None,
            false,
            DropDistances::new(2, 4),
        )
        .unwrap();

        assert_eq!(outcome.drop_distances(), DropDistances::new(2, 4));
    }

    #[test]
    fn rejects_missing_line_clear_classification() {
        let board = empty_board();

        let result = GameplayOutcome::new(
            lock_result(vec![19]),
            &board,
            None,
            false,
            DropDistances::default(),
        );

        assert_eq!(
            result,
            Err(GameplayOutcomeError::MissingLineClearClassification { cleared_rows: 1 })
        );
    }

    #[test]
    fn rejects_unexpected_line_clear_classification() {
        let board = empty_board();

        let result = GameplayOutcome::new(
            lock_result(vec![]),
            &board,
            Some(LineClear::Single),
            false,
            DropDistances::default(),
        );

        assert_eq!(
            result,
            Err(GameplayOutcomeError::UnexpectedLineClearClassification)
        );
    }

    #[test]
    fn rejects_line_clear_count_mismatch() {
        let board = empty_board();

        let result = GameplayOutcome::new(
            lock_result(vec![18, 19]),
            &board,
            Some(LineClear::Single),
            false,
            DropDistances::default(),
        );

        assert_eq!(
            result,
            Err(GameplayOutcomeError::LineClearCountMismatch {
                expected: 1,
                actual: 2,
            })
        );
    }

    #[test]
    fn applies_scoring_to_outcome() {
        let board = empty_board();
        let mut score_state = ScoreState::new();
        let config = ScoringConfig::default();

        let mut outcome = GameplayOutcome::new(
            lock_result(vec![19]),
            &board,
            Some(LineClear::Single),
            true,
            DropDistances::new(3, 4),
        )
        .unwrap();

        let breakdown = outcome.apply_scoring(&mut score_state, &config, 2).unwrap();

        assert_eq!(breakdown.action_points, 1600);
        assert_eq!(breakdown.soft_drop_points, 3);
        assert_eq!(breakdown.hard_drop_points, 8);
        assert_eq!(score_state.total_score(), breakdown.total_points);
        assert_eq!(outcome.score(), Some(breakdown));
    }

    #[test]
    fn rejects_scoring_the_same_outcome_twice() {
        let board = empty_board();
        let mut score_state = ScoreState::new();
        let config = ScoringConfig::default();

        let mut outcome = GameplayOutcome::new(
            lock_result(vec![]),
            &board,
            None,
            false,
            DropDistances::default(),
        )
        .unwrap();

        outcome.apply_scoring(&mut score_state, &config, 1).unwrap();

        let previous_score = score_state.total_score();

        assert_eq!(
            outcome.apply_scoring(&mut score_state, &config, 1),
            Err(GameplayOutcomeError::AlreadyScored)
        );

        assert_eq!(score_state.total_score(), previous_score);
    }
}
