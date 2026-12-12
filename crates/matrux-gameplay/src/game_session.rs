use matrux_pieces::{PieceDefinition, RotationDirection, RotationSystem};
use matrux_spatial::{BoardSize, Position, RectangularBoard};

use crate::{
    ActivePieceLockError, ActivePieceLockState, DropDistances, GameplayOutcome,
    GameplayOutcomeError, GravityConfig, GravityTimer, LineClear, LockDelayConfig, LockDelayUpdate,
    PlacementError, ScoreState, ScoringConfig, SpawnError,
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
    ReadyToSpawn,
    Active,
    Paused,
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

/// Errors produced when performing an action on the active piece.
#[derive(Debug)]
pub enum GameSessionActionError {
    NoActivePiece,
    Piece(ActivePieceLockError),
}

impl std::fmt::Display for GameSessionActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoActivePiece => write!(f, "there is no active piece"),
            Self::Piece(error) => write!(f, "active piece action failed: {error:?}"),
        }
    }
}

impl std::error::Error for GameSessionActionError {}

impl From<ActivePieceLockError> for GameSessionActionError {
    fn from(error: ActivePieceLockError) -> Self {
        Self::Piece(error)
    }
}

/// Summary of one gameplay session update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSessionUpdate {
    gravity_steps_attempted: u128,
    gravity_steps_moved: u128,
    grounded: bool,
    lock_delay: LockDelayUpdate,
}

impl GameSessionUpdate {
    pub const fn gravity_steps_attempted(&self) -> u128 {
        self.gravity_steps_attempted
    }

    pub const fn gravity_steps_moved(&self) -> u128 {
        self.gravity_steps_moved
    }

    pub const fn grounded(&self) -> bool {
        self.grounded
    }

    pub const fn lock_delay(&self) -> LockDelayUpdate {
        self.lock_delay
    }
}

/// Errors produced while updating a gameplay session.
#[derive(Debug)]
pub enum GameSessionUpdateError {
    NoActivePiece,
    Piece(ActivePieceLockError),
}

impl std::fmt::Display for GameSessionUpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoActivePiece => write!(f, "there is no active piece"),
            Self::Piece(error) => write!(f, "session update failed: {error:?}"),
        }
    }
}

impl std::error::Error for GameSessionUpdateError {}

impl From<ActivePieceLockError> for GameSessionUpdateError {
    fn from(error: ActivePieceLockError) -> Self {
        Self::Piece(error)
    }
}

/// Errors produced when locking the active piece in a gameplay session.
#[derive(Debug)]
pub enum GameSessionLockError {
    InvalidStatus(GameSessionStatus),
    NoActivePiece,
    Piece(ActivePieceLockError),
    Scoring(GameplayOutcomeError),
}

impl std::fmt::Display for GameSessionLockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidStatus(status) => {
                write!(f, "cannot lock a piece while session is {status:?}")
            }
            Self::NoActivePiece => write!(f, "there is no active piece"),
            Self::Piece(error) => write!(f, "piece locking failed: {error:?}"),
            Self::Scoring(error) => write!(f, "scoring failed: {error}"),
        }
    }
}

impl std::error::Error for GameSessionLockError {}

impl From<ActivePieceLockError> for GameSessionLockError {
    fn from(error: ActivePieceLockError) -> Self {
        Self::Piece(error)
    }
}

impl From<GameplayOutcomeError> for GameSessionLockError {
    fn from(error: GameplayOutcomeError) -> Self {
        Self::Scoring(error)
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

        self.gravity_timer.reset();
        self.active_piece = Some(ActivePieceLockState::new(piece, self.config.lock_delay()));
        self.status = GameSessionStatus::Active;

        Ok(())
    }

    /// Attempts to move the active piece by the specified offset.
    pub fn try_move_active_piece(
        &mut self,
        dx: i32,
        dy: i32,
    ) -> Result<(), GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::NoActivePiece);
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionActionError::NoActivePiece)?;

        active_piece.try_move_by(&self.board, dx, dy)?;

        Ok(())
    }

    /// Attempts to rotate the active piece using the supplied rotation system.
    pub fn try_rotate_active_piece(
        &mut self,
        rotation_system: &RotationSystem,
        direction: RotationDirection,
    ) -> Result<bool, GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::NoActivePiece);
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionActionError::NoActivePiece)?;

        Ok(active_piece.try_rotate_with_system(&self.board, rotation_system, direction)?)
    }

    /// Advances gravity and lock-delay timers for the specified elapsed time.
    ///
    /// Time is processed in intervals ending at each gravity step. This
    /// ensures that lock delay only accumulates while the piece is grounded.
    ///
    /// A piece that expires remains active until it is explicitly locked.
    pub fn update(&mut self, elapsed_ms: u64) -> Result<GameSessionUpdate, GameSessionUpdateError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionUpdateError::NoActivePiece);
        }

        let board = &self.board;
        let gravity_timer = &mut self.gravity_timer;
        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionUpdateError::NoActivePiece)?;

        let mut remaining_ms = elapsed_ms;
        let mut gravity_steps_attempted = 0_u128;
        let mut gravity_steps_moved = 0_u128;
        let mut lock_delay = LockDelayUpdate::Airborne;

        // Process time up to each gravity event separately.
        while remaining_ms > 0 {
            let step_elapsed = remaining_ms.min(gravity_timer.remaining_ms());

            lock_delay = active_piece.advance(board, step_elapsed).map_err(|error| {
                GameSessionUpdateError::Piece(ActivePieceLockError::Placement(error))
            })?;

            if lock_delay == LockDelayUpdate::Expired {
                break;
            }

            let steps_due = gravity_timer.advance(step_elapsed);
            remaining_ms -= step_elapsed;

            if steps_due > 0 {
                gravity_steps_attempted += 1;

                match active_piece.try_move_by(board, 0, 1) {
                    Ok(()) => {
                        gravity_steps_moved += 1;
                    }
                    Err(ActivePieceLockError::Placement(
                        PlacementError::OutOfBounds(_) | PlacementError::Occupied(_),
                    )) => {
                        // A blocked gravity step leaves the piece in place.
                    }
                    Err(error) => {
                        return Err(GameSessionUpdateError::Piece(error));
                    }
                }
            }
        }

        // Refresh grounded status even when no time elapsed or the final
        // gravity step occurred exactly at the end of this update.
        if lock_delay != LockDelayUpdate::Expired {
            lock_delay = active_piece.advance(board, 0).map_err(|error| {
                GameSessionUpdateError::Piece(ActivePieceLockError::Placement(error))
            })?;
        }

        let grounded = lock_delay != LockDelayUpdate::Airborne;

        Ok(GameSessionUpdate {
            gravity_steps_attempted,
            gravity_steps_moved,
            grounded,
            lock_delay,
        })
    }

    /// Locks the expired active piece, processes its gameplay outcome,
    /// and updates the session score.
    ///
    /// Board, score, and session state are committed only after locking,
    /// outcome validation, and scoring have all succeeded.
    pub fn lock_active_piece(
        &mut self,
        line_clear: Option<LineClear>,
        perfect_clear: bool,
        drop_distances: DropDistances,
    ) -> Result<GameplayOutcome, GameSessionLockError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionLockError::InvalidStatus(self.status));
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionLockError::NoActivePiece)?;

        // Stage board modifications independently of the session board.
        let mut staged_board = self.board.clone();

        let mut outcome = active_piece.lock_into_gameplay_outcome(
            &mut staged_board,
            line_clear,
            perfect_clear,
            drop_distances,
        )?;

        // Stage scoring independently of the session score.
        let mut staged_score = self.score.clone();

        outcome.apply_scoring(
            &mut staged_score,
            &self.config.scoring,
            u64::from(self.level),
        )?;

        // Commit only after every operation succeeds.
        self.board = staged_board;
        self.score = staged_score;
        self.active_piece = None;
        self.status = GameSessionStatus::ReadyToSpawn;

        Ok(outcome)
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
