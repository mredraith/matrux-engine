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
            Self::ZeroInterval => {
                write!(f, "Gravity interval must be greater than zero")
            }
        }
    }
}

impl std::error::Error for GravityConfigError {}

/// Tracks elapsed time between automatic gravity steps.
///
/// This type does not move pieces itself. It determines how many
/// downward movement attempts should occur during a time update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GravityTimer {
    config: GravityConfig,
    accumulated_ms: u128,
}

impl GravityTimer {
    /// Creates a gravity timer with no accumulated elapsed time.
    pub fn new(config: GravityConfig) -> Self {
        Self {
            config,
            accumulated_ms: 0,
        }
    }

    /// Advances the timer and returns the number of gravity steps due.
    ///
    /// Any time remaining after complete intervals is preserved.
    pub fn advance(&mut self, elapsed_ms: u64) -> u128 {
        self.accumulated_ms += u128::from(elapsed_ms);

        let interval = u128::from(self.config.interval_ms);
        let steps = self.accumulated_ms / interval;

        self.accumulated_ms %= interval;

        steps
    }

    /// Returns the time remaining until the next gravity step.
    pub fn remaining_ms(&self) -> u64 {
        let interval = u128::from(self.config.interval_ms);
        (interval - self.accumulated_ms) as u64
    }

    /// Discards accumulated time and starts a new interval.
    pub fn reset(&mut self) {
        self.accumulated_ms = 0;
    }

    /// Returns the current gravity configuration.
    pub fn config(&self) -> GravityConfig {
        self.config
    }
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
        let timer = make_timer(1000);

        assert_eq!(timer.remaining_ms(), 1000);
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
}
