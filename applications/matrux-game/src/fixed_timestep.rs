/// Duration of one fixed simulation step, in milliseconds.
pub(super) const STEP_MS: u64 = 16;

/// Maximum number of simulation steps performed by one application update.
pub(super) const MAX_STEPS_PER_ADVANCE: u8 = 8;

/// Accumulates elapsed time for fixed-interval simulation updates.
pub(super) struct FixedTimestep {
    accumulated_ms: u128,
}

impl FixedTimestep {
    pub(super) const fn new() -> Self {
        Self { accumulated_ms: 0 }
    }

    /// Adds elapsed real time to the accumulator.
    pub(super) fn accumulate(&mut self, elapsed_ms: u64) {
        self.accumulated_ms = self.accumulated_ms.saturating_add(u128::from(elapsed_ms));
    }

    /// Discards all accumulated time.
    pub(super) fn clear(&mut self) {
        self.accumulated_ms = 0;
    }

    /// Returns whether at least one complete simulation step is available.
    pub(super) const fn has_step(&self) -> bool {
        self.accumulated_ms >= STEP_MS as u128
    }

    /// Removes one completed simulation step from the accumulator.
    pub(super) fn consume_step(&mut self) {
        debug_assert!(self.has_step());
        self.accumulated_ms -= STEP_MS as u128;
    }

    /// Returns the accumulated time that has not yet been simulated.
    #[cfg(test)]
    const fn accumulated_ms(&self) -> u128 {
        self.accumulated_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_no_accumulated_time() {
        let timestep = FixedTimestep::new();

        assert_eq!(timestep.accumulated_ms(), 0);
        assert!(!timestep.has_step());
    }

    #[test]
    fn does_not_produce_a_step_before_interval_elapses() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(15);

        assert!(!timestep.has_step());
    }

    #[test]
    fn produces_a_step_when_interval_elapses() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(16);

        assert!(timestep.has_step());
    }

    #[test]
    fn preserves_fractional_time_after_consuming_a_step() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(20);
        timestep.consume_step();

        assert_eq!(timestep.accumulated_ms(), 4);
        assert!(!timestep.has_step());
    }

    #[test]
    fn preserves_backlog_after_multiple_steps() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(200);

        for _ in 0..MAX_STEPS_PER_ADVANCE {
            timestep.consume_step();
        }

        assert_eq!(timestep.accumulated_ms(), 72);
        assert!(timestep.has_step());
    }

    #[test]
    fn safely_accumulates_large_elapsed_values() {
        let mut timestep = FixedTimestep::new();

        timestep.accumulate(u64::MAX);
        timestep.accumulate(u64::MAX);

        assert_eq!(timestep.accumulated_ms(), u128::from(u64::MAX) * 2);
    }
}
