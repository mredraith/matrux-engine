/// Configuration for how long a grounded piece can remain active
/// before being locked into the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockDelayConfig {
    delay_ms: u64,
    max_resets: u32,
}

impl LockDelayConfig {
    pub fn new(delay_ms: u64, max_resets: u32) -> Result<Self, LockDelayConfigError> {
        if delay_ms == 0 {
            return Err(LockDelayConfigError::ZeroDelay);
        }

        Ok(Self {
            delay_ms,
            max_resets,
        })
    }

    pub fn delay_ms(&self) -> u64 {
        self.delay_ms
    }

    pub fn max_resets(&self) -> u32 {
        self.max_resets
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockDelayConfigError {
    ZeroDelay,
}

impl std::fmt::Display for LockDelayConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroDelay => write!(f, "lock delay must be greater than zero"),
        }
    }
}

impl std::error::Error for LockDelayConfigError {}

/// Tracks the elapsed lock delay and the number of resets used
/// by one active piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockDelayTimer {
    config: LockDelayConfig,
    accumulated_ms: u128,
    resets_used: u32,
}

impl LockDelayTimer {
    pub fn new(config: LockDelayConfig) -> Self {
        Self {
            config,
            accumulated_ms: 0,
            resets_used: 0,
        }
    }

    /// Advances the timer and returns whether the delay has expired.
    pub fn advance(&mut self, elapsed_ms: u64) -> bool {
        self.accumulated_ms = self.accumulated_ms.saturating_add(u128::from(elapsed_ms));

        self.is_expired()
    }

    /// Returns whether the configured lock delay has elapsed.
    pub fn is_expired(&self) -> bool {
        self.accumulated_ms >= u128::from(self.config.delay_ms)
    }

    /// Attempts to reset the timer.
    ///
    /// Returns false if the configured reset limit has been reached.
    pub fn try_reset(&mut self) -> bool {
        if self.resets_used >= self.config.max_resets {
            return false;
        }

        self.accumulated_ms = 0;
        self.resets_used += 1;

        true
    }

    /// Clears elapsed time without consuming a reset.
    ///
    /// This is useful when a piece becomes airborne.
    pub fn clear(&mut self) {
        self.accumulated_ms = 0;
    }

    /// Marks the lock delay as expired immediately.
    pub(crate) fn expire(&mut self) {
        self.accumulated_ms = u128::from(self.config.delay_ms);
    }

    pub fn accumulated_ms(&self) -> u128 {
        self.accumulated_ms
    }

    pub fn resets_used(&self) -> u32 {
        self.resets_used
    }

    pub fn remaining_ms(&self) -> u64 {
        let delay = u128::from(self.config.delay_ms);
        let remaining = delay.saturating_sub(self.accumulated_ms);

        remaining as u64
    }

    pub fn config(&self) -> LockDelayConfig {
        self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> LockDelayConfig {
        LockDelayConfig::new(500, 15).unwrap()
    }

    #[test]
    fn rejects_zero_lock_delay() {
        assert_eq!(
            LockDelayConfig::new(0, 15),
            Err(LockDelayConfigError::ZeroDelay)
        );
    }

    #[test]
    fn creates_timer_with_full_delay_remaining() {
        let timer = LockDelayTimer::new(default_config());

        assert_eq!(timer.remaining_ms(), 500);
        assert_eq!(timer.accumulated_ms(), 0);
        assert_eq!(timer.resets_used(), 0);
        assert!(!timer.is_expired());
    }

    #[test]
    fn does_not_expire_before_delay_elapses() {
        let mut timer = LockDelayTimer::new(default_config());

        assert!(!timer.advance(499));
        assert_eq!(timer.remaining_ms(), 1);
    }

    #[test]
    fn expires_when_delay_elapses() {
        let mut timer = LockDelayTimer::new(default_config());

        assert!(timer.advance(500));
        assert!(timer.is_expired());
        assert_eq!(timer.remaining_ms(), 0);
    }

    #[test]
    fn preserves_elapsed_time_across_updates() {
        let mut timer = LockDelayTimer::new(default_config());

        assert!(!timer.advance(200));
        assert!(!timer.advance(150));

        assert_eq!(timer.accumulated_ms(), 350);
        assert_eq!(timer.remaining_ms(), 150);
    }

    #[test]
    fn successful_reset_clears_elapsed_time_and_consumes_reset() {
        let mut timer = LockDelayTimer::new(default_config());

        timer.advance(300);

        assert!(timer.try_reset());
        assert_eq!(timer.accumulated_ms(), 0);
        assert_eq!(timer.resets_used(), 1);
        assert_eq!(timer.remaining_ms(), 500);
    }

    #[test]
    fn rejects_resets_after_limit_is_reached() {
        let config = LockDelayConfig::new(500, 1).unwrap();
        let mut timer = LockDelayTimer::new(config);

        timer.advance(200);
        assert!(timer.try_reset());

        timer.advance(300);

        assert!(!timer.try_reset());
        assert_eq!(timer.accumulated_ms(), 300);
        assert_eq!(timer.resets_used(), 1);
    }

    #[test]
    fn clear_does_not_consume_a_reset() {
        let mut timer = LockDelayTimer::new(default_config());

        timer.advance(300);
        timer.clear();

        assert_eq!(timer.accumulated_ms(), 0);
        assert_eq!(timer.resets_used(), 0);
    }

    #[test]
    fn zero_reset_limit_prevents_all_resets() {
        let config = LockDelayConfig::new(500, 0).unwrap();
        let mut timer = LockDelayTimer::new(config);

        timer.advance(200);

        assert!(!timer.try_reset());
        assert_eq!(timer.accumulated_ms(), 200);
    }
}
