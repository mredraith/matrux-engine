/// The type of line clear produced by a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineClear {
    Single,
    Double,
    Triple,
    Quad,
    TSpinMiniSingle,
    TSpinMiniDouble,
    TSpinSingle,
    TSpinDouble,
    TSpinTriple,
}

impl LineClear {
    /// Returns the number of rows cleared.
    pub const fn lines_cleared(self) -> u32 {
        match self {
            Self::Single | Self::TSpinMiniSingle | Self::TSpinSingle => 1,
            Self::Double | Self::TSpinMiniDouble | Self::TSpinDouble => 2,
            Self::Triple | Self::TSpinTriple => 3,
            Self::Quad => 4,
        }
    }

    /// Returns whether this clear qualifies as difficult.
    pub const fn is_difficult(self) -> bool {
        matches!(
            self,
            Self::Quad
                | Self::TSpinMiniSingle
                | Self::TSpinMiniDouble
                | Self::TSpinSingle
                | Self::TSpinDouble
                | Self::TSpinTriple
        )
    }
}

/// Information about the scoring result of a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoringEvent {
    pub line_clear: Option<LineClear>,
    pub perfect_clear: bool,
    pub soft_drop_cells: u32,
    pub hard_drop_cells: u32,
}

impl ScoringEvent {
    pub const fn new(line_clear: Option<LineClear>) -> Self {
        Self {
            line_clear,
            perfect_clear: false,
            soft_drop_cells: 0,
            hard_drop_cells: 0,
        }
    }
}

/// Configurable scoring values.
///
/// The default configuration uses the Apotris scoring values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoringConfig {
    /// Scores for Single, Double, Triple, and Quad.
    pub normal_clear_points: [u64; 4],

    /// Scores for T-Spin Mini Single and Double.
    pub t_spin_mini_points: [u64; 2],

    /// Scores for T-Spin Single, Double, and Triple.
    pub t_spin_points: [u64; 3],

    /// Perfect Clear scores for Single, Double, Triple, and Quad.
    pub perfect_clear_points: [u64; 4],

    /// Score for a Back-to-Back Perfect Clear Quad.
    pub back_to_back_perfect_clear_quad_points: u64,

    /// Points awarded per combo count.
    pub combo_points: u64,

    /// Back-to-Back multiplier numerator.
    pub back_to_back_multiplier_numerator: u64,

    /// Back-to-Back multiplier denominator.
    pub back_to_back_multiplier_denominator: u64,

    /// Points awarded per soft-drop cell.
    pub soft_drop_points_per_cell: u64,

    /// Points awarded per hard-drop cell.
    pub hard_drop_points_per_cell: u64,
}

impl Default for ScoringConfig {
    fn default() -> Self {
        Self {
            normal_clear_points: [100, 300, 500, 800],
            t_spin_mini_points: [200, 400],
            t_spin_points: [800, 1200, 1600],
            perfect_clear_points: [800, 1200, 1800, 2000],
            back_to_back_perfect_clear_quad_points: 3200,
            combo_points: 50,
            back_to_back_multiplier_numerator: 3,
            back_to_back_multiplier_denominator: 2,
            soft_drop_points_per_cell: 1,
            hard_drop_points_per_cell: 2,
        }
    }
}

/// The points awarded by processing a scoring event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScoreBreakdown {
    pub action_points: u64,
    pub combo_points: u64,
    pub soft_drop_points: u64,
    pub hard_drop_points: u64,
    pub total_points: u64,
    pub combo_count: u32,
    pub back_to_back_applied: bool,
}

/// Tracks the scoring state of a game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScoreState {
    total_score: u64,
    combo_count: u32,
    back_to_back_active: bool,
}

impl ScoreState {
    pub const fn new() -> Self {
        Self {
            total_score: 0,
            combo_count: 0,
            back_to_back_active: false,
        }
    }

    pub const fn total_score(&self) -> u64 {
        self.total_score
    }

    /// Returns the current combo count.
    ///
    /// A first consecutive line clear has a combo count of zero.
    pub const fn combo_count(&self) -> u32 {
        self.combo_count
    }

    pub const fn is_back_to_back_active(&self) -> bool {
        self.back_to_back_active
    }

    /// Processes a placement and updates the scoring state.
    ///
    /// `level` is the level multiplier supplied by the game rules.
    pub fn score_event(
        &mut self,
        config: &ScoringConfig,
        event: ScoringEvent,
        level: u64,
    ) -> ScoreBreakdown {
        let mut breakdown = ScoreBreakdown::default();

        if let Some(clear) = event.line_clear {
            let was_back_to_back = self.back_to_back_active;
            let difficult = clear.is_difficult();

            let base_points = if event.perfect_clear {
                if clear == LineClear::Quad && was_back_to_back {
                    config.back_to_back_perfect_clear_quad_points
                } else {
                    config.perfect_clear_points[(clear.lines_cleared() - 1) as usize]
                }
            } else {
                match clear {
                    LineClear::Single => config.normal_clear_points[0],
                    LineClear::Double => config.normal_clear_points[1],
                    LineClear::Triple => config.normal_clear_points[2],
                    LineClear::Quad => config.normal_clear_points[3],
                    LineClear::TSpinMiniSingle => config.t_spin_mini_points[0],
                    LineClear::TSpinMiniDouble => config.t_spin_mini_points[1],
                    LineClear::TSpinSingle => config.t_spin_points[0],
                    LineClear::TSpinDouble => config.t_spin_points[1],
                    LineClear::TSpinTriple => config.t_spin_points[2],
                }
            };

            let mut action_points = base_points.saturating_mul(level);

            if difficult && was_back_to_back {
                if event.perfect_clear && clear == LineClear::Quad {
                    action_points = config
                        .back_to_back_perfect_clear_quad_points
                        .saturating_mul(level);
                } else if config.back_to_back_multiplier_denominator != 0 {
                    let numerator = u128::from(config.back_to_back_multiplier_numerator);
                    let denominator = u128::from(config.back_to_back_multiplier_denominator);

                    let multiplied =
                        u128::from(action_points).saturating_mul(numerator) / denominator;

                    action_points = multiplied.min(u128::from(u64::MAX)) as u64;
                }

                breakdown.back_to_back_applied = true;
            }

            breakdown.action_points = action_points;

            breakdown.combo_count = self.combo_count;
            breakdown.combo_points = config
                .combo_points
                .saturating_mul(u64::from(self.combo_count))
                .saturating_mul(level);

            self.combo_count = self.combo_count.saturating_add(1);
            self.back_to_back_active = difficult;
        } else {
            // A placement without a line clear breaks the combo,
            // but does not break the Back-to-Back chain.
            self.combo_count = 0;
        }

        breakdown.soft_drop_points = config
            .soft_drop_points_per_cell
            .saturating_mul(u64::from(event.soft_drop_cells));

        breakdown.hard_drop_points = config
            .hard_drop_points_per_cell
            .saturating_mul(u64::from(event.hard_drop_cells));

        breakdown.total_points = breakdown
            .action_points
            .saturating_add(breakdown.combo_points)
            .saturating_add(breakdown.soft_drop_points)
            .saturating_add(breakdown.hard_drop_points);

        self.total_score = self.total_score.saturating_add(breakdown.total_points);

        breakdown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awards_normal_line_clear_points() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let result = state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 2);

        assert_eq!(result.action_points, 200);
        assert_eq!(result.total_points, 200);
        assert_eq!(state.total_score(), 200);
    }

    #[test]
    fn awards_t_spin_points() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let result = state.score_event(&config, ScoringEvent::new(Some(LineClear::TSpinDouble)), 3);

        assert_eq!(result.action_points, 3600);
    }

    #[test]
    fn combo_starts_at_zero_and_increments() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let first = state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);

        let second = state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);

        let third = state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);

        assert_eq!(first.combo_count, 0);
        assert_eq!(first.combo_points, 0);

        assert_eq!(second.combo_count, 1);
        assert_eq!(second.combo_points, 50);

        assert_eq!(third.combo_count, 2);
        assert_eq!(third.combo_points, 100);

        assert_eq!(state.combo_count(), 3);
    }

    #[test]
    fn placement_without_clear_resets_combo() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);
        state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);

        state.score_event(&config, ScoringEvent::new(None), 1);

        assert_eq!(state.combo_count(), 0);
    }

    #[test]
    fn back_to_back_difficult_clear_receives_bonus() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        state.score_event(&config, ScoringEvent::new(Some(LineClear::Quad)), 1);

        let result = state.score_event(&config, ScoringEvent::new(Some(LineClear::TSpinSingle)), 1);

        assert_eq!(result.action_points, 1200);
        assert!(result.back_to_back_applied);
        assert!(state.is_back_to_back_active());
    }

    #[test]
    fn ordinary_clear_breaks_back_to_back_chain() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        state.score_event(&config, ScoringEvent::new(Some(LineClear::Quad)), 1);
        state.score_event(&config, ScoringEvent::new(Some(LineClear::Single)), 1);

        assert!(!state.is_back_to_back_active());
    }

    #[test]
    fn no_clear_preserves_back_to_back_chain() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        state.score_event(&config, ScoringEvent::new(Some(LineClear::Quad)), 1);
        state.score_event(&config, ScoringEvent::new(None), 1);

        assert!(state.is_back_to_back_active());
    }

    #[test]
    fn perfect_clear_uses_its_own_score() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let mut event = ScoringEvent::new(Some(LineClear::Quad));
        event.perfect_clear = true;

        let result = state.score_event(&config, event, 2);

        assert_eq!(result.action_points, 4000);
    }

    #[test]
    fn back_to_back_perfect_clear_quad_uses_special_score() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        state.score_event(&config, ScoringEvent::new(Some(LineClear::Quad)), 1);

        let mut event = ScoringEvent::new(Some(LineClear::Quad));
        event.perfect_clear = true;

        let result = state.score_event(&config, event, 2);

        assert_eq!(result.action_points, 6400);
        assert!(result.back_to_back_applied);
    }

    #[test]
    fn drop_points_are_added_without_level_multiplier() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let mut event = ScoringEvent::new(None);
        event.soft_drop_cells = 3;
        event.hard_drop_cells = 4;

        let result = state.score_event(&config, event, 10);

        assert_eq!(result.soft_drop_points, 3);
        assert_eq!(result.hard_drop_points, 8);
        assert_eq!(result.total_points, 11);
    }

    #[test]
    fn score_saturates_instead_of_overflowing() {
        let config = ScoringConfig::default();
        let mut state = ScoreState::new();

        let mut event = ScoringEvent::new(Some(LineClear::Quad));
        event.hard_drop_cells = u32::MAX;

        let result = state.score_event(&config, event, u64::MAX);

        assert_eq!(state.total_score(), u64::MAX);
        assert_eq!(result.total_points, u64::MAX);
    }

    #[test]
    fn custom_scoring_configuration_is_supported() {
        let config = ScoringConfig {
            normal_clear_points: [10, 20, 30, 40],
            ..ScoringConfig::default()
        };

        let mut state = ScoreState::new();

        let result = state.score_event(&config, ScoringEvent::new(Some(LineClear::Double)), 1);

        assert_eq!(result.action_points, 20);
    }
}
