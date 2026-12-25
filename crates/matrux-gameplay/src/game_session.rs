use matrux_pieces::{PieceCatalog, PieceDefinition, RotationDirection, RotationSystem};
use matrux_spatial::{BoardError, BoardSize, Position, RectangularBoard};

use crate::{
    ActivePieceLockError, ActivePieceLockState, DropDistances, GameplayEvent, GameplayOutcome,
    GameplayOutcomeError, GravityConfig, GravityTimer, LineClear, LockDelayConfig, LockDelayUpdate,
    PieceGenerationStrategy, PieceGenerator, PieceQueue, PlacementError, ScoreState, ScoringConfig,
    SessionEndReason, SpawnError,
};

/// Configuration shared by a gameplay session.
pub struct GameSessionConfig {
    gravity: GravityConfig,
    lock_delay: LockDelayConfig,
    scoring: ScoringConfig,
    initial_level: u32,
    entry_delay_ms: u64,
}

impl GameSessionConfig {
    pub fn new(
        gravity: GravityConfig,
        lock_delay: LockDelayConfig,
        scoring: ScoringConfig,
        initial_level: u32,
        entry_delay_ms: u64,
    ) -> Result<Self, GameSessionConfigError> {
        if initial_level == 0 {
            return Err(GameSessionConfigError::ZeroInitialLevel);
        }

        Ok(Self {
            gravity,
            lock_delay,
            scoring,
            initial_level,
            entry_delay_ms,
        })
    }

    pub const fn gravity(&self) -> GravityConfig {
        self.gravity
    }

    pub const fn lock_delay(&self) -> LockDelayConfig {
        self.lock_delay
    }

    pub const fn scoring(&self) -> ScoringConfig {
        self.scoring
    }

    pub const fn initial_level(&self) -> u32 {
        self.initial_level
    }

    pub const fn entry_delay_ms(&self) -> u64 {
        self.entry_delay_ms
    }
}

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

/// Errors produced when configuring piece generation for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameSessionPieceGenerationConfigError {
    EmptyCatalog,
    ZeroQueueSize,
    UnknownPieceId(String),
    Board(BoardError),
}

/// Errors produced when spawning the next generated piece.
#[derive(Debug)]
pub enum GameSessionQueuedSpawnError {
    InvalidStatus(GameSessionStatus),
    GenerationNotConfigured,
    EmptyQueue,
    UnknownPieceId(String),
    Spawn(SpawnError),
}

impl std::fmt::Display for GameSessionQueuedSpawnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidStatus(status) => {
                write!(f, "cannot spawn a piece while session is {status:?}")
            }
            Self::GenerationNotConfigured => {
                write!(f, "piece generation is not configured")
            }
            Self::EmptyQueue => write!(f, "piece queue is empty"),
            Self::UnknownPieceId(id) => {
                write!(f, "piece queue contains unknown piece ID: {id}")
            }
            Self::Spawn(error) => write!(f, "piece spawn failed: {error}"),
        }
    }
}

impl std::error::Error for GameSessionQueuedSpawnError {}

impl From<SpawnError> for GameSessionQueuedSpawnError {
    fn from(error: SpawnError) -> Self {
        Self::Spawn(error)
    }
}

impl std::fmt::Display for GameSessionPieceGenerationConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyCatalog => write!(f, "piece catalog must not be empty"),
            Self::ZeroQueueSize => write!(f, "piece queue size must be greater than zero"),
            Self::UnknownPieceId(id) => {
                write!(f, "piece generator produced unknown piece ID: {id}")
            }
            Self::Board(error) => write!(f, "board creation failed: {error}"),
        }
    }
}

impl From<BoardError> for GameSessionPieceGenerationConfigError {
    fn from(error: BoardError) -> Self {
        Self::Board(error)
    }
}

/// The lifecycle state of a gameplay session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSessionStatus {
    ReadyToSpawn,
    Active,
    Paused,
    GameOver,
}

/// Errors produced when pausing or resuming a gameplay session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameSessionPauseError {
    InvalidStatus(GameSessionStatus),
}

impl std::fmt::Display for GameSessionPauseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidStatus(status) => {
                write!(f, "cannot pause or resume a session while it is {status:?}")
            }
        }
    }
}

impl std::error::Error for GameSessionPauseError {}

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
    InvalidStatus(GameSessionStatus),
    NoActivePiece,
    HoldUnavailable,
    GenerationNotConfigured,
    EmptyQueue,
    UnknownPieceId(String),
    Spawn(SpawnError),
    Piece(ActivePieceLockError),
}

impl std::fmt::Display for GameSessionActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidStatus(status) => {
                write!(
                    f,
                    "cannot perform an active piece action while the session is {status:?}"
                )
            }
            Self::NoActivePiece => write!(f, "there is no active piece"),
            Self::Piece(error) => write!(f, "active piece action failed: {error:?}"),
            Self::HoldUnavailable => write!(f, "the current piece has already been held"),
            Self::GenerationNotConfigured => {
                write!(f, "piece generation is not configured")
            }
            Self::EmptyQueue => write!(f, "piece queue is empty"),
            Self::UnknownPieceId(id) => {
                write!(f, "piece catalog does not contain piece ID: {id}")
            }
            Self::Spawn(error) => write!(f, "held piece could not spawn: {error}"),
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
    InvalidStatus(GameSessionStatus),
}

impl std::fmt::Display for GameSessionUpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoActivePiece => write!(f, "there is no active piece"),
            Self::InvalidStatus(status) => {
                write!(f, "cannot update the session while it is {status:?}")
            }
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

struct SessionPieceGeneration {
    catalog: PieceCatalog,
    queue: PieceQueue,
    generator: PieceGenerator<Box<dyn PieceGenerationStrategy>>,
    queue_size: usize,
}

/// The state and resources owned by one gameplay session.
pub struct GameSession {
    config: GameSessionConfig,
    board: RectangularBoard,
    gravity_timer: GravityTimer,
    soft_drop_active: bool,
    score: ScoreState,
    level: u32,
    status: GameSessionStatus,
    active_piece: Option<ActivePieceLockState>,
    held_piece_id: Option<String>,
    hold_available: bool,
    piece_generation: Option<SessionPieceGeneration>,
    events: Vec<GameplayEvent>,
}

impl GameSession {
    /// Creates a new session with an empty board.
    pub fn new(board_size: BoardSize, config: GameSessionConfig) -> Result<Self, BoardError> {
        let gravity_timer = GravityTimer::new(config.gravity());
        let board = RectangularBoard::new(board_size)?;

        Ok(Self {
            board,
            gravity_timer,
            soft_drop_active: false,
            score: ScoreState::default(),
            level: config.initial_level(),
            status: GameSessionStatus::ReadyToSpawn,
            active_piece: None,
            held_piece_id: None,
            hold_available: true,
            config,
            piece_generation: None,
            events: Vec::new(),
        })
    }

    /// Creates a session with seeded, automatic piece generation.
    ///
    /// The queue is initially filled to `queue_size`. After each successful
    /// queued spawn, it is replenished to that size.
    pub fn with_piece_generation<S>(
        board_size: BoardSize,
        config: GameSessionConfig,
        catalog: PieceCatalog,
        seed: u64,
        strategy: S,
        queue_size: usize,
    ) -> Result<Self, GameSessionPieceGenerationConfigError>
    where
        S: PieceGenerationStrategy + 'static,
    {
        if catalog.is_empty() {
            return Err(GameSessionPieceGenerationConfigError::EmptyCatalog);
        }

        if queue_size == 0 {
            return Err(GameSessionPieceGenerationConfigError::ZeroQueueSize);
        }

        let strategy: Box<dyn PieceGenerationStrategy> = Box::new(strategy);
        let mut generator = PieceGenerator::new(seed, strategy);
        let mut queue = PieceQueue::new();

        generator.fill_queue(&mut queue, queue_size);

        // Validate the initially generated queue before creating the session.
        for id in queue.preview(queue_size) {
            if catalog.get(id).is_none() {
                return Err(GameSessionPieceGenerationConfigError::UnknownPieceId(
                    id.to_owned(),
                ));
            }
        }

        let mut session = Self::new(board_size, config)?;

        session.piece_generation = Some(SessionPieceGeneration {
            catalog,
            queue,
            generator,
            queue_size,
        });

        Ok(session)
    }

    /// Pauses the session without changing its active piece or timers.
    ///
    /// Sessions in the ReadyToSpawn and Active states can be paused.
    /// A paused session must be resumed before gameplay can continue.
    pub fn pause(&mut self) -> Result<(), GameSessionPauseError> {
        match self.status {
            GameSessionStatus::ReadyToSpawn | GameSessionStatus::Active => {
                self.status = GameSessionStatus::Paused;
                self.events.push(GameplayEvent::SessionPaused);
                Ok(())
            }
            status => Err(GameSessionPauseError::InvalidStatus(status)),
        }
    }

    /// Resumes a paused session.
    ///
    /// The previous state is inferred from whether an active piece exists.
    /// Timers are preserved and do not advance while the session is paused.
    pub fn resume(&mut self) -> Result<(), GameSessionPauseError> {
        if self.status != GameSessionStatus::Paused {
            return Err(GameSessionPauseError::InvalidStatus(self.status));
        }

        self.status = if self.active_piece.is_some() {
            GameSessionStatus::Active
        } else {
            GameSessionStatus::ReadyToSpawn
        };
        self.events.push(GameplayEvent::SessionResumed);

        Ok(())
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
                self.events.push(GameplayEvent::SessionEnded {
                    final_score: self.score.total_score(),
                    reason: SessionEndReason::SpawnBlocked,
                });
                return Err(GameSessionSpawnError::Spawn(error));
            }
        };

        let spawned_event = GameplayEvent::PieceSpawned {
            piece_id: piece.piece_id().to_owned(),
            position: *piece.position(),
            orientation: piece.orientation(),
        };

        self.gravity_timer.reset();
        self.active_piece = Some(ActivePieceLockState::new(piece, self.config.lock_delay()));
        self.status = GameSessionStatus::Active;
        self.events.push(spawned_event);

        Ok(())
    }

    /// Spawns the next piece from the configured piece queue.
    ///
    /// The queue entry is consumed only after the piece has spawned successfully.
    /// The queue is then replenished to its configured size.
    pub fn spawn_next_piece(
        &mut self,
        origin: Position,
    ) -> Result<(), GameSessionQueuedSpawnError> {
        if self.status != GameSessionStatus::ReadyToSpawn {
            return Err(GameSessionQueuedSpawnError::InvalidStatus(self.status));
        }

        let generation = self
            .piece_generation
            .as_ref()
            .ok_or(GameSessionQueuedSpawnError::GenerationNotConfigured)?;

        let piece_id = generation
            .queue
            .front()
            .ok_or(GameSessionQueuedSpawnError::EmptyQueue)?
            .to_owned();

        let definition = generation
            .catalog
            .get(&piece_id)
            .ok_or_else(|| GameSessionQueuedSpawnError::UnknownPieceId(piece_id.clone()))?;

        let piece = match crate::spawn_piece(&self.board, definition, origin) {
            Ok(piece) => piece,
            Err(error) => {
                self.status = GameSessionStatus::GameOver;
                self.events.push(GameplayEvent::SessionEnded {
                    final_score: self.score.total_score(),
                    reason: SessionEndReason::SpawnBlocked,
                });
                return Err(GameSessionQueuedSpawnError::Spawn(error));
            }
        };

        let spawned_event = GameplayEvent::PieceSpawned {
            piece_id: piece.piece_id().to_owned(),
            position: *piece.position(),
            orientation: piece.orientation(),
        };

        // Commit the successful spawn and update the generation queue.
        let generation = self
            .piece_generation
            .as_mut()
            .ok_or(GameSessionQueuedSpawnError::GenerationNotConfigured)?;

        generation.queue.pop();

        let missing_entries = generation.queue_size - generation.queue.len();

        generation
            .generator
            .fill_queue(&mut generation.queue, missing_entries);

        self.gravity_timer.reset();
        self.active_piece = Some(ActivePieceLockState::new(piece, self.config.lock_delay()));
        self.status = GameSessionStatus::Active;
        self.events.push(spawned_event);

        Ok(())
    }

    /// Holds the active piece or swaps it with the previously held piece.
    ///
    /// A piece can only be held once until the next piece is locked.
    /// Held pieces spawn at the configured position in their default orientation.
    pub fn hold_active_piece(&mut self, origin: Position) -> Result<(), GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::InvalidStatus(self.status));
        }

        if !self.hold_available {
            return Err(GameSessionActionError::HoldUnavailable);
        }

        let outgoing_piece_id = self
            .active_piece
            .as_ref()
            .ok_or(GameSessionActionError::NoActivePiece)?
            .piece()
            .piece_id()
            .to_owned();

        let consume_queue = self.held_piece_id.is_none();

        let spawn_result = {
            let generation = self
                .piece_generation
                .as_ref()
                .ok_or(GameSessionActionError::GenerationNotConfigured)?;

            let replacement_id = match self.held_piece_id.as_deref() {
                Some(id) => id,
                None => generation
                    .queue
                    .front()
                    .ok_or(GameSessionActionError::EmptyQueue)?,
            };

            let definition = generation
                .catalog
                .get(replacement_id)
                .ok_or_else(|| GameSessionActionError::UnknownPieceId(replacement_id.to_owned()))?;

            crate::spawn_piece(&self.board, definition, origin)
        };

        let replacement_piece = match spawn_result {
            Ok(piece) => piece,

            Err(error) => {
                self.active_piece = None;
                self.status = GameSessionStatus::GameOver;

                self.events.push(GameplayEvent::SessionEnded {
                    final_score: self.score.total_score(),
                    reason: SessionEndReason::SpawnBlocked,
                });

                return Err(GameSessionActionError::Spawn(error));
            }
        };

        if consume_queue {
            let generation = self
                .piece_generation
                .as_mut()
                .expect("piece generation was checked before spawning");

            generation.queue.pop();

            let missing_entries = generation.queue_size - generation.queue.len();

            generation
                .generator
                .fill_queue(&mut generation.queue, missing_entries);
        }

        let spawned_event = GameplayEvent::PieceSpawned {
            piece_id: replacement_piece.piece_id().to_owned(),
            position: *replacement_piece.position(),
            orientation: replacement_piece.orientation(),
        };

        self.held_piece_id = Some(outgoing_piece_id);
        self.active_piece = Some(ActivePieceLockState::new(
            replacement_piece,
            self.config.lock_delay(),
        ));
        self.gravity_timer.reset();
        self.hold_available = false;
        self.events.push(spawned_event);

        Ok(())
    }

    /// Attempts to move the active piece by the specified offset.
    pub fn try_move_active_piece(
        &mut self,
        dx: i32,
        dy: i32,
    ) -> Result<(), GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::InvalidStatus(self.status));
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionActionError::NoActivePiece)?;

        active_piece.try_move_by(&self.board, dx, dy)?;

        Ok(())
    }

    /// Drops the active piece to its lowest valid position.
    /// Returns the number of cells moved.
    pub fn hard_drop_active_piece(&mut self) -> Result<u32, GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::InvalidStatus(self.status));
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionActionError::NoActivePiece)?;

        active_piece.hard_drop(&self.board).map_err(Into::into)
    }

    /// Attempts to rotate the active piece using the supplied rotation system.
    pub fn try_rotate_active_piece(
        &mut self,
        rotation_system: &RotationSystem,
        direction: RotationDirection,
    ) -> Result<bool, GameSessionActionError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionActionError::InvalidStatus(self.status));
        }

        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionActionError::NoActivePiece)?;

        Ok(active_piece.try_rotate_with_system(&self.board, rotation_system, direction)?)
    }

    /// Enables or disables accelerated gravity.
    ///
    /// Changing modes resets the gravity timer so elapsed time from the
    /// previous mode cannot trigger an unexpected movement.
    pub fn set_soft_drop_active(&mut self, active: bool) {
        if self.soft_drop_active == active {
            return;
        }

        let interval_ms = if active {
            (self.config.gravity.interval_ms() / 20).max(1)
        } else {
            self.config.gravity.interval_ms()
        };

        self.gravity_timer
            .set_interval(interval_ms)
            .expect("gravity intervals must be greater than zero");

        self.soft_drop_active = active;
    }

    /// Returns whether accelerated gravity is active.
    pub const fn soft_drop_active(&self) -> bool {
        self.soft_drop_active
    }

    /// Advances gravity and lock-delay timers for the specified elapsed time.
    ///
    /// Time is processed in intervals ending at each gravity step. This
    /// ensures that lock delay only accumulates while the piece is grounded.
    ///
    /// A piece that expires remains active until it is explicitly locked.
    pub fn update(&mut self, elapsed_ms: u64) -> Result<GameSessionUpdate, GameSessionUpdateError> {
        self.update_units(u128::from(elapsed_ms).saturating_mul(60))
    }

    /// Advances gameplay timers by exactly one 60 Hz simulation step.
    pub fn update_fixed_step(&mut self) -> Result<GameSessionUpdate, GameSessionUpdateError> {
        self.update_units(1_000)
    }

    fn update_units(
        &mut self,
        elapsed_units: u128,
    ) -> Result<GameSessionUpdate, GameSessionUpdateError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionUpdateError::InvalidStatus(self.status));
        }

        let board = &self.board;
        let gravity_timer = &mut self.gravity_timer;
        let active_piece = self
            .active_piece
            .as_mut()
            .ok_or(GameSessionUpdateError::NoActivePiece)?;

        let mut remaining_units = elapsed_units;
        let mut gravity_steps_attempted = 0_u128;
        let mut gravity_steps_moved = 0_u128;
        let mut lock_delay = LockDelayUpdate::Airborne;

        while remaining_units > 0 {
            let step_elapsed = remaining_units.min(gravity_timer.remaining_units());

            lock_delay = active_piece
                .advance_units(board, step_elapsed)
                .map_err(|error| {
                    GameSessionUpdateError::Piece(ActivePieceLockError::Placement(error))
                })?;

            if lock_delay == LockDelayUpdate::Expired {
                break;
            }

            let steps_due = gravity_timer.advance_units(step_elapsed);
            remaining_units -= step_elapsed;

            if steps_due > 0 {
                gravity_steps_attempted += 1;

                match active_piece.try_move_by(board, 0, 1) {
                    Ok(()) => gravity_steps_moved += 1,
                    Err(ActivePieceLockError::Placement(
                        PlacementError::OutOfBounds(_)
                        | PlacementError::Occupied(_)
                        | PlacementError::CoordinateOverflow,
                    )) => {}
                    Err(error) => return Err(GameSessionUpdateError::Piece(error)),
                }
            }
        }

        if lock_delay != LockDelayUpdate::Expired {
            lock_delay = active_piece.advance_units(board, 0).map_err(|error| {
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
    /// updates the session score, and publishes the resulting events.
    ///
    /// Board, score, session state, and events are committed only after
    /// locking, outcome validation, and scoring have all succeeded.
    pub fn lock_active_piece(
        &mut self,
        line_clear: Option<LineClear>,
        perfect_clear: bool,
        drop_distances: DropDistances,
    ) -> Result<GameplayOutcome, GameSessionLockError> {
        if self.status != GameSessionStatus::Active {
            return Err(GameSessionLockError::InvalidStatus(self.status));
        }

        // Clone the active piece state so a failed operation cannot
        // leave the session's actual active piece locked.
        let mut staged_active_piece = self
            .active_piece
            .as_ref()
            .cloned()
            .ok_or(GameSessionLockError::NoActivePiece)?;

        let piece_id = staged_active_piece.piece().piece_id().to_owned();

        // Stage board modifications independently of the session board.
        let mut staged_board = self.board.clone();

        let mut outcome = staged_active_piece.lock_into_gameplay_outcome(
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

        // Prepare event data before committing session state.
        let locked_positions = outcome.lock_result().locked_positions.clone();
        let cleared_rows = outcome.lock_result().cleared_rows.clone();

        let score_breakdown = outcome
            .score()
            .expect("successfully scored outcome must contain a score breakdown");

        let total_score = staged_score.total_score();

        // Commit only after every operation succeeds.
        self.board = staged_board;
        self.score = staged_score;
        self.active_piece = None;
        self.status = GameSessionStatus::ReadyToSpawn;
        self.hold_available = true;

        // Publish events only after the state transition is committed.
        self.events.push(GameplayEvent::PieceLocked {
            piece_id: piece_id.clone(),
            locked_positions,
        });

        if !cleared_rows.is_empty() {
            self.events.push(GameplayEvent::LinesCleared {
                piece_id: piece_id.clone(),
                cleared_rows,
            });
        }

        self.events.push(GameplayEvent::PieceScored {
            piece_id,
            breakdown: score_breakdown,
            total_score,
        });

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

    /// Returns the ID of the currently held piece, if one exists.
    pub fn held_piece_id(&self) -> Option<&str> {
        self.held_piece_id.as_deref()
    }

    /// Returns whether the current piece can be held.
    pub const fn hold_available(&self) -> bool {
        self.hold_available
    }

    /// Returns the piece queue, if piece generation is configured.
    pub fn piece_queue(&self) -> Option<&PieceQueue> {
        self.piece_generation
            .as_ref()
            .map(|generation| &generation.queue)
    }

    /// Returns the piece catalog, if piece generation is configured.
    pub fn piece_catalog(&self) -> Option<&PieceCatalog> {
        self.piece_generation
            .as_ref()
            .map(|generation| &generation.catalog)
    }

    /// Returns and removes all events accumulated by the session.
    pub fn drain_events(&mut self) -> Vec<GameplayEvent> {
        std::mem::take(&mut self.events)
    }
}
