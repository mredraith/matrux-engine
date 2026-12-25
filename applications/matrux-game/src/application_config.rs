use std::fmt;

use matrux_gameplay::{GravityConfig, LockDelayConfig, ScoringConfig};
use matrux_spatial::{BoardSize, Position};

use crate::InputRepeatConfig;

/// Gameplay settings used to initialize an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationGameplayConfig {
    gravity: GravityConfig,
    lock_delay: LockDelayConfig,
    scoring: ScoringConfig,
    initial_level: u32,
    entry_delay_ms: u64,
    line_clear_delay_ms: u64,
}

impl ApplicationGameplayConfig {
    pub const fn new(
        gravity: GravityConfig,
        lock_delay: LockDelayConfig,
        scoring: ScoringConfig,
        initial_level: u32,
        entry_delay_ms: u64,
        line_clear_delay_ms: u64,
    ) -> Self {
        Self {
            gravity,
            lock_delay,
            scoring,
            initial_level,
            entry_delay_ms,
            line_clear_delay_ms,
        }
    }

    pub const fn gravity(&self) -> GravityConfig {
        self.gravity
    }

    pub const fn lock_delay(&self) -> LockDelayConfig {
        self.lock_delay
    }

    pub const fn scoring(&self) -> &ScoringConfig {
        &self.scoring
    }

    pub const fn initial_level(&self) -> u32 {
        self.initial_level
    }

    pub const fn entry_delay_ms(&self) -> u64 {
        self.entry_delay_ms
    }

    pub const fn line_clear_delay_ms(&self) -> u64 {
        self.line_clear_delay_ms
    }
}

/// Configuration used to assemble an application and its initial game session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationConfig {
    board_size: BoardSize,
    gameplay: ApplicationGameplayConfig,
    queue_size: usize,
    spawn_position: Position,
    input_repeat: InputRepeatConfig,
}

/// Errors produced by application configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationConfigError {
    ZeroInitialLevel,
    ZeroQueueSize,
}

impl fmt::Display for ApplicationConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroInitialLevel => {
                write!(f, "initial level must be greater than zero")
            }
            Self::ZeroQueueSize => {
                write!(f, "piece queue size must be greater than zero")
            }
        }
    }
}

impl std::error::Error for ApplicationConfigError {}

impl ApplicationConfig {
    pub fn new(
        board_size: BoardSize,
        gameplay: ApplicationGameplayConfig,
        queue_size: usize,
        spawn_position: Position,
        input_repeat: InputRepeatConfig,
    ) -> Result<Self, ApplicationConfigError> {
        if gameplay.initial_level() == 0 {
            return Err(ApplicationConfigError::ZeroInitialLevel);
        }

        if queue_size == 0 {
            return Err(ApplicationConfigError::ZeroQueueSize);
        }

        Ok(Self {
            board_size,
            gameplay,
            queue_size,
            spawn_position,
            input_repeat,
        })
    }

    pub const fn board_size(&self) -> BoardSize {
        self.board_size
    }

    pub const fn gameplay(&self) -> ApplicationGameplayConfig {
        self.gameplay
    }

    pub const fn queue_size(&self) -> usize {
        self.queue_size
    }

    pub const fn spawn_position(&self) -> Position {
        self.spawn_position
    }

    pub const fn input_repeat(&self) -> InputRepeatConfig {
        self.input_repeat
    }
}

impl Default for ApplicationConfig {
    fn default() -> Self {
        let gameplay = ApplicationGameplayConfig::new(
            GravityConfig::new(1000).expect("default gravity interval must be valid"),
            LockDelayConfig::new(500, 15).expect("default lock delay must be valid"),
            ScoringConfig::default(),
            1,
            100,
            0,
        );

        Self {
            board_size: BoardSize::new(10, 40).expect("default board dimensions must be valid"),
            gameplay,
            queue_size: 5,
            spawn_position: Position::new(3, 19),
            input_repeat: InputRepeatConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_configuration_uses_existing_application_defaults() {
        let config = ApplicationConfig::default();
        let gameplay = config.gameplay();

        assert_eq!(config.board_size().width(), 10);
        assert_eq!(config.board_size().height(), 40);
        assert_eq!(gameplay.gravity().interval_ms(), 1000);
        assert_eq!(gameplay.lock_delay().delay_ms(), 500);
        assert_eq!(gameplay.lock_delay().max_resets(), 15);
        assert_eq!(gameplay.initial_level(), 1);
        assert_eq!(config.queue_size(), 5);
        assert_eq!(config.spawn_position(), Position::new(3, 19));
        assert_eq!(config.input_repeat().das_frames(), 10);
        assert_eq!(config.input_repeat().arr_frames(), 2);
    }

    #[test]
    fn rejects_zero_initial_level() {
        let defaults = ApplicationConfig::default();

        let gameplay = ApplicationGameplayConfig::new(
            defaults.gameplay().gravity(),
            defaults.gameplay().lock_delay(),
            ScoringConfig::default(),
            0,
            defaults.gameplay().entry_delay_ms(),
            defaults.gameplay().line_clear_delay_ms(),
        );

        assert_eq!(
            ApplicationConfig::new(
                defaults.board_size(),
                gameplay,
                defaults.queue_size(),
                defaults.spawn_position(),
                defaults.input_repeat(),
            ),
            Err(ApplicationConfigError::ZeroInitialLevel)
        );
    }

    #[test]
    fn rejects_zero_queue_size() {
        let defaults = ApplicationConfig::default();

        assert_eq!(
            ApplicationConfig::new(
                defaults.board_size(),
                defaults.gameplay(),
                0,
                defaults.spawn_position(),
                defaults.input_repeat(),
            ),
            Err(ApplicationConfigError::ZeroQueueSize)
        );
    }
}
