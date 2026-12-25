use crate::{ActivePiece, PlacementError};
use matrux_spatial::RectangularBoard;

/// One millisecond represented in the timer's scaled units.
const UNITS_PER_MILLISECOND: u128 = 60;

/// Elapsed time represented by one 60 Hz simulation step.
const FIXED_STEP_UNITS: u128 = 1_000;

/// Configuration for automatic downward movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GravityConfig {
    interval_ms: u64,
}

impl GravityConfig {
    /// Creates a gravity configuration.
    ///
    /// The interval must be greater than zero.
    pub fn new(interval_ms: u64) -> Result<Self, GravityConfigError> {
        if interval_ms == 0 {
            return Err(GravityConfigError::ZeroInterval);
        }

        Ok(Self { interval_ms })
    }

    /// Returns the interval between gravity steps.
    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }
}

/// Errors encountered while configuring gravity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GravityConfigError {
    ZeroInterval,
}

impl std::fmt::Display for GravityConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroInterval => write!(f, "Gravity interval must be greater than zero"),
        }
    }
}

impl std::error::Error for GravityConfigError {}

/// Tracks elapsed time between automatic gravity steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GravityTimer {
    config: GravityConfig,
    accumulated_units: u128,
}

impl GravityTimer {
    /// Creates a gravity timer with no accumulated elapsed time.
    pub fn new(config: GravityConfig) -> Self {
        Self {
            config,
            accumulated_units: 0,
        }
    }

    /// Advances the timer by elapsed milliseconds.
    ///
    /// Any time remaining after complete intervals is preserved.
    pub fn advance(&mut self, elapsed_ms: u64) -> u128 {
        self.advance_units(u128::from(elapsed_ms).saturating_mul(UNITS_PER_MILLISECOND))
    }

    /// Advances the timer by exactly one 60 Hz simulation step.
    pub fn advance_fixed_step(&mut self) -> u128 {
        self.advance_units(FIXED_STEP_UNITS)
    }

    pub(crate) fn advance_units(&mut self, elapsed_units: u128) -> u128 {
        self.accumulated_units = self.accumulated_units.saturating_add(elapsed_units);

        let interval = u128::from(self.config.interval_ms).saturating_mul(UNITS_PER_MILLISECOND);
        let steps = self.accumulated_units / interval;

        self.accumulated_units %= interval;

        steps
    }

    /// Returns the time remaining until the next gravity step, rounded up.
    pub fn remaining_ms(&self) -> u64 {
        let interval = u128::from(self.config.interval_ms).saturating_mul(UNITS_PER_MILLISECOND);
        let remaining = interval.saturating_sub(self.accumulated_units);

        remaining.div_ceil(UNITS_PER_MILLISECOND) as u64
    }

    /// Discards accumulated time and starts a new interval.
    pub fn reset(&mut self) {
        self.accumulated_units = 0;
    }

    /// Changes the gravity interval and discards accumulated time.
    pub fn set_interval(&mut self, interval_ms: u64) -> Result<(), GravityConfigError> {
        self.config = GravityConfig::new(interval_ms)?;
        self.reset();
        Ok(())
    }

    /// Returns the current gravity configuration.
    pub fn config(&self) -> GravityConfig {
        self.config
    }

    pub(crate) fn remaining_units(&self) -> u128 {
        let interval = u128::from(self.config.interval_ms).saturating_mul(UNITS_PER_MILLISECOND);

        interval.saturating_sub(self.accumulated_units)
    }
}

/// Result of applying gravity to an active piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GravityUpdateResult {
    steps_attempted: u128,
    steps_moved: u128,
    blocked: bool,
}

impl GravityUpdateResult {
    pub fn steps_attempted(&self) -> u128 {
        self.steps_attempted
    }

    pub fn steps_moved(&self) -> u128 {
        self.steps_moved
    }

    pub fn blocked(&self) -> bool {
        self.blocked
    }
}

/// Advances gravity and applies the resulting downward movement attempts.
pub fn apply_gravity(
    board: &RectangularBoard,
    piece: &mut ActivePiece,
    timer: &mut GravityTimer,
    elapsed_ms: u64,
) -> Result<GravityUpdateResult, PlacementError> {
    let steps_due = timer.advance(elapsed_ms);

    let mut result = GravityUpdateResult {
        steps_attempted: 0,
        steps_moved: 0,
        blocked: false,
    };

    for _ in 0..steps_due {
        result.steps_attempted += 1;

        match piece.try_move_by(board, 0, 1) {
            Ok(()) => result.steps_moved += 1,
            Err(PlacementError::OutOfBounds(_))
            | Err(PlacementError::Occupied(_))
            | Err(PlacementError::CoordinateOverflow) => {
                result.blocked = true;
                break;
            }
            Err(error) => return Err(error),
        }
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_timer(interval_ms: u64) -> GravityTimer {
        GravityTimer::new(GravityConfig::new(interval_ms).unwrap())
    }

    #[test]
    fn rejects_zero_gravity_interval() {
        assert_eq!(GravityConfig::new(0), Err(GravityConfigError::ZeroInterval));
    }

    #[test]
    fn creates_timer_with_full_interval_remaining() {
        assert_eq!(make_timer(1000).remaining_ms(), 1000);
    }

    #[test]
    fn does_not_trigger_before_interval_elapses() {
        let mut timer = make_timer(1000);

        assert_eq!(timer.advance(999), 0);
        assert_eq!(timer.remaining_ms(), 1);
    }

    #[test]
    fn triggers_after_interval_elapses() {
        let mut timer = make_timer(1000);

        assert_eq!(timer.advance(1000), 1);
        assert_eq!(timer.remaining_ms(), 1000);
    }

    #[test]
    fn preserves_partial_elapsed_time() {
        let mut timer = make_timer(1000);

        assert_eq!(timer.advance(400), 0);
        assert_eq!(timer.advance(400), 0);
        assert_eq!(timer.advance(200), 1);
    }

    #[test]
    fn supports_multiple_steps_in_one_update() {
        let mut timer = make_timer(100);

        assert_eq!(timer.advance(350), 3);
        assert_eq!(timer.remaining_ms(), 50);
    }

    #[test]
    fn fixed_steps_accumulate_without_fractional_millisecond_rounding() {
        let mut timer = make_timer(1000);

        for _ in 0..59 {
            assert_eq!(timer.advance_fixed_step(), 0);
        }

        assert_eq!(timer.remaining_ms(), 17);
        assert_eq!(timer.advance_fixed_step(), 1);
        assert_eq!(timer.remaining_ms(), 1000);
    }

    #[test]
    fn reset_discards_accumulated_time() {
        let mut timer = make_timer(1000);

        timer.advance(750);
        timer.reset();

        assert_eq!(timer.remaining_ms(), 1000);
        assert_eq!(timer.advance(250), 0);
    }

    #[test]
    fn handles_large_elapsed_time() {
        let mut timer = make_timer(1);

        assert_eq!(timer.advance(u64::MAX), u128::from(u64::MAX));
    }

    #[test]
    fn changing_interval_resets_accumulated_time() {
        let mut timer = make_timer(1000);

        timer.advance(750);
        timer.set_interval(50).unwrap();

        assert_eq!(timer.remaining_ms(), 50);
    }

    #[test]
    fn changing_interval_rejects_zero() {
        let mut timer = make_timer(1000);

        assert_eq!(timer.set_interval(0), Err(GravityConfigError::ZeroInterval));
        assert_eq!(timer.remaining_ms(), 1000);
    }
}
