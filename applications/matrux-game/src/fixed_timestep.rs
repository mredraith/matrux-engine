use std::time::Duration;

/// Scaled time represented by one 60 Hz simulation step.
pub(super) const STEP_UNITS: u128 = 1_000_000_000;

/// Scaled time advanced by one simulation step in gameplay timers.
pub(super) const GAMEPLAY_STEP_UNITS: u128 = 1_000;

/// Maximum number of simulation steps performed by one application update.
pub(super) const MAX_STEPS_PER_ADVANCE: u8 = 8;

/// Accumulates elapsed time for exact 60 Hz simulation updates.
///
/// Elapsed nanoseconds are multiplied by 60, so one simulation step
/// is represented by exactly one billion units.
pub(super) struct FixedTimestep {
    accumulated_units: u128,
}

impl FixedTimestep {
    pub(super) const fn new() -> Self {
        Self {
            accumulated_units: 0,
        }
    }

    /// Adds elapsed real time to the accumulator.
    pub(super) fn accumulate(&mut self, elapsed: Duration) {
        let elapsed_units = elapsed.as_nanos().saturating_mul(60);

        self.accumulated_units = self.accumulated_units.saturating_add(elapsed_units);
    }

    /// Discards all accumulated time.
    pub(super) fn clear(&mut self) {
        self.accumulated_units = 0;
    }

    /// Returns whether at least one complete simulation step is available.
    pub(super) const fn has_step(&self) -> bool {
        self.accumulated_units >= STEP_UNITS
    }

    /// Removes one completed simulation step from the accumulator.
    pub(super) fn consume_step(&mut self) {
        debug_assert!(self.has_step());
        self.accumulated_units -= STEP_UNITS;
    }

    #[cfg(test)]
    const fn accumulated_units(&self) -> u128 {
        self.accumulated_units
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn starts_with_no_accumulated_time() {
        let timestep = FixedTimestep::new();

        assert_eq!(timestep.accumulated_units(), 0);
        assert!(!timestep.has_step());
    }

    #[test]
    fn does_not_produce_a_step_before_sixtieth_of_a_second() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(Duration::from_nanos(16_666_666));

        assert!(!timestep.has_step());
    }

    #[test]
    fn produces_a_step_at_exact_sixtieth_of_a_second() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(Duration::from_nanos(16_666_666));
        timestep.accumulate(Duration::from_nanos(1));

        assert!(timestep.has_step());
    }

    #[test]
    fn preserves_fractional_time_after_consuming_a_step() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(Duration::from_millis(20));
        timestep.consume_step();

        assert_eq!(timestep.accumulated_units(), 200_000_000);
        assert!(!timestep.has_step());
    }

    #[test]
    fn preserves_backlog_after_multiple_steps() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(Duration::from_millis(200));

        for _ in 0..MAX_STEPS_PER_ADVANCE {
            timestep.consume_step();
        }

        assert_eq!(timestep.accumulated_units(), 4_000_000_000);
        assert!(timestep.has_step());
    }

    #[test]
    fn safely_accumulates_large_elapsed_values() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(Duration::MAX);
        timestep.accumulate(Duration::MAX);

        assert_eq!(
            timestep.accumulated_units(),
            Duration::MAX.as_nanos() * 60 * 2
        );
    }
}
