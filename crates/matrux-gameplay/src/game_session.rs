use matrux_pieces::PieceDefinition;
use matrux_spatial::{BoardSize, Position, RectangularBoard};

use crate::{
    ActivePieceLockState, GravityConfig, GravityTimer, LockDelayConfig, ScoreState, ScoringConfig,
    SpawnError,
};

/// Configuration shared by a gameplay session.
pub struct GameSessionConfig {
    gravity: GravityConfig,
    lock_delay: LockDelayConfig,
    scoring: ScoringConfig,
    initial_level: u32,
}

impl GameSessionConfig {
    pub fn new(
        gravity: GravityConfig,
        lock_delay: LockDelayConfig,
        scoring: ScoringConfig,
        initial_level: u32,
    ) -> Result<Self, GameSessionConfigError> {
        if initial_level == 0 {
            return Err(GameSessionConfigError::ZeroInitialLevel);
        }

        Ok(Self {
            gravity,
            lock_delay,
            scoring,
            initial_level,
        })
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
}

/// Errors produced when creating a session configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSessionConfigError {
    ZeroInitialLevel,
}

impl std::fmt::Display for GameSessionConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroInitialLevel => {
                write!(f, "initial level must be greater than zero")
            }
        }
    }
}

impl std::error::Error for GameSessionConfigError {}

/// The lifecycle state of a gameplay session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSessionStatus {
    /// The session is waiting for its first piece.
    ReadyToSpawn,

    /// A piece is currently active.
    Active,

    /// The session is temporarily suspended.
    Paused,

    /// No more pieces can be spawned.
    GameOver,
}

/// Errors produced when spawning a piece in a session.
#[derive(Debug)]
pub enum GameSessionSpawnError {
    InvalidStatus(GameSessionStatus),
    Spawn(SpawnError),
}

impl std::fmt::Display for GameSessionSpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidStatus(status) => {
                write!(f, "cannot spawn a piece while session is {status:?}")
            }
            Self::Spawn(error) => write!(f, "piece spawn failed: {error}"),
        }
    }
}

impl std::error::Error for GameSessionSpawnError {}

impl From<SpawnError> for GameSessionSpawnError {
    fn from(error: SpawnError) -> Self {
        Self::Spawn(error)
    }
}

/// The state and resources owned by one gameplay session.
pub struct GameSession {
    config: GameSessionConfig,
    board: RectangularBoard,
    gravity_timer: GravityTimer,
    score: ScoreState,
    level: u32,
    status: GameSessionStatus,
    active_piece: Option<ActivePieceLockState>,
}

impl GameSession {
    /// Creates a new session with an empty board.
    pub fn new(board_size: BoardSize, config: GameSessionConfig) -> Self {
        let gravity_timer = GravityTimer::new(config.gravity());

        Self {
            board: RectangularBoard::new(board_size),
            gravity_timer,
            score: ScoreState::default(),
            level: config.initial_level(),
            status: GameSessionStatus::ReadyToSpawn,
            active_piece: None,
            config,
        }
    }

    /// Spawns a piece at the specified board position.
    ///
    /// An invalid spawn position ends the session. The board is not modified
    /// by spawning, whether the operation succeeds or fails.
    pub fn spawn_piece(
        &mut self,
        definition: &PieceDefinition,
        origin: Position,
    ) -> Result<(), GameSessionSpawnError> {
        if self.status != GameSessionStatus::ReadyToSpawn {
            return Err(GameSessionSpawnError::InvalidStatus(self.status));
        }

        let piece = match crate::spawn_piece(&self.board, definition, origin) {
            Ok(piece) => piece,
            Err(error) => {
                self.status = GameSessionStatus::GameOver;
                return Err(GameSessionSpawnError::Spawn(error));
            }
        };

        self.active_piece = Some(ActivePieceLockState::new(piece, self.config.lock_delay()));
        self.status = GameSessionStatus::Active;

        Ok(())
    }

    /// Returns the session configuration.
    pub const fn config(&self) -> &GameSessionConfig {
        &self.config
    }

    /// Returns the current board.
    pub const fn board(&self) -> &RectangularBoard {
        &self.board
    }

    /// Returns the current score state.
    pub const fn score(&self) -> &ScoreState {
        &self.score
    }

    /// Returns the current level.
    pub const fn level(&self) -> u32 {
        self.level
    }

    /// Returns the current lifecycle status.
    pub const fn status(&self) -> GameSessionStatus {
        self.status
    }

    /// Returns the gravity timer.
    pub const fn gravity_timer(&self) -> &GravityTimer {
        &self.gravity_timer
    }

    /// Returns the active piece, if one exists.
    pub const fn active_piece(&self) -> Option<&ActivePieceLockState> {
        self.active_piece.as_ref()
    }
}
