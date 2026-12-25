mod diagnostics;

pub use diagnostics::initialize_diagnostics;

mod application_commands;
mod application_loop;
mod fixed_timestep;
mod game_command;

pub use application_loop::{ApplicationLoop, ApplicationLoopError};

pub use application_commands::{
    ApplicationCommandError, ApplicationCommandFailure, ApplicationCommandResult,
};
pub use game_command::GameCommand;

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use fixed_timestep::{FixedTimestep, GAMEPLAY_STEP_UNITS, MAX_STEPS_PER_ADVANCE};
use std::time::Duration;

use matrux_gameplay::{
    DropDistances, GameSession, GameSessionActionError, GameSessionConfig, GameSessionLockError,
    GameSessionPauseError, GameSessionQueuedSpawnError, GameSessionStatus, GameSessionUpdate,
    GameSessionUpdateError, GameplayEvent, LineClear, LockDelayUpdate, SevenBag,
};
use matrux_pieces::{
    PieceCatalog, PieceDefinition, PieceShape, RotationSystem, standard_srs_rotation_system,
};
use matrux_spatial::Position;

mod game_view;

pub use game_view::{
    ActivePieceView, BoardCellView, BoardView, GameView, GhostPieceView, PiecePreviewView,
};

mod renderer;

pub use renderer::Renderer;

mod wgpu_renderer;

pub use wgpu_renderer::WgpuRenderer;

mod input;

pub use input::{InputAction, InputManager, InputRepeatConfig, InputRepeatConfigError};

mod application_config;

pub use application_config::{
    ApplicationConfig, ApplicationConfigError, ApplicationGameplayConfig,
};

mod keyboard_input;

pub use keyboard_input::{KeyboardInput, KeyboardKey};

mod winit_keyboard_input;

pub use winit_keyboard_input::handle_winit_key_event;

mod window;

pub use window::run_windowed;

const GAME_OVER_RESTART_DELAY: Duration = Duration::from_millis(1_500);

/// Application-level owner of a running Matrux game session.
pub struct Application {
    session: GameSession,
    fixed_timestep: FixedTimestep,
    input_manager: InputManager,
    rotation_systems: HashMap<String, RotationSystem>,
    spawn_position: Position,
    pending_hard_drop_distance: Option<u32>,
    application_config: ApplicationConfig,
    seed: u64,
    game_over_elapsed: Option<Duration>,
    entry_delay_remaining_units: Option<u128>,
}

/// Errors produced while advancing the application.
#[derive(Debug)]
pub enum ApplicationAdvanceError {
    Command(ApplicationCommandFailure),
    Update(GameSessionUpdateError),
    Lock(GameSessionLockError),
    Spawn(GameSessionQueuedSpawnError),
    UnsupportedLineClearCount(usize),
    Restart(String),
}
impl fmt::Display for ApplicationAdvanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Command(error) => write!(f, "input command failed: {error}"),
            Self::Update(error) => write!(f, "gameplay update failed: {error}"),
            Self::Lock(error) => write!(f, "automatic piece locking failed: {error}"),
            Self::Spawn(error) => write!(f, "automatic piece spawning failed: {error}"),
            Self::UnsupportedLineClearCount(count) => {
                write!(f, "unsupported line clear count: {count}")
            }
            Self::Restart(error) => write!(f, "failed to restart game: {error}"),
        }
    }
}

impl Error for ApplicationAdvanceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Command(error) => Some(error),
            Self::Update(error) => Some(error),
            Self::Lock(error) => Some(error),
            Self::Spawn(error) => Some(error),
            Self::UnsupportedLineClearCount(_) => None,
            Self::Restart(_) => None,
        }
    }
}

impl Application {
    /// Creates a new game using the default application configuration.
    pub fn new(seed: u64) -> Result<Self, String> {
        Self::with_config(seed, ApplicationConfig::default())
    }

    /// Creates a new game using the supplied application configuration.
    pub fn with_config(seed: u64, application_config: ApplicationConfig) -> Result<Self, String> {
        let catalog = create_piece_catalog()?;

        let strategy = SevenBag::new(["I", "O", "T", "S", "Z", "J", "L"])
            .map_err(|error| error.to_string())?;

        let gameplay = application_config.gameplay();

        let session_config = GameSessionConfig::new(
            gameplay.gravity(),
            gameplay.lock_delay(),
            *gameplay.scoring(),
            gameplay.initial_level(),
            gameplay.entry_delay_ms(),
        )
        .map_err(|error| error.to_string())?;

        let mut session = GameSession::with_piece_generation(
            application_config.board_size(),
            session_config,
            catalog,
            seed,
            strategy,
            application_config.queue_size(),
        )
        .map_err(|error| error.to_string())?;

        session
            .spawn_next_piece(application_config.spawn_position())
            .map_err(|error| error.to_string())?;

        let active_piece = session.active_piece().expect("piece was just spawned");

        tracing::info!(
            piece_id = active_piece.piece().piece_id(),
            position = ?active_piece.piece().position(),
            "Initial piece spawned"
        );

        let rotation_systems = ["I", "O", "T", "S", "Z", "J", "L"]
            .into_iter()
            .map(|piece_id| {
                let system = standard_srs_rotation_system(piece_id)
                    .expect("every standard tetromino must have an SRS rotation system");

                (piece_id.to_owned(), system)
            })
            .collect();

        Ok(Self {
            session,
            fixed_timestep: FixedTimestep::new(),
            rotation_systems,
            input_manager: InputManager::new(application_config.input_repeat()),
            spawn_position: application_config.spawn_position(),
            pending_hard_drop_distance: None,
            application_config,
            seed,
            game_over_elapsed: None,
            entry_delay_remaining_units: None,
        })
    }

    /// Advances the application using elapsed milliseconds.
    ///
    /// This compatibility method is convenient for callers that do not
    /// require sub-millisecond timing precision.
    pub fn advance(
        &mut self,
        elapsed_ms: u64,
    ) -> Result<ApplicationUpdate, ApplicationAdvanceError> {
        self.advance_duration(Duration::from_millis(elapsed_ms))
    }

    /// Advances the application using exact elapsed time.
    ///
    /// Simulation updates use a fixed 60 Hz timestep. At most eight
    /// simulation steps are performed per call, with remaining time
    /// preserved for subsequent calls.
    pub fn advance_duration(
        &mut self,
        elapsed: Duration,
    ) -> Result<ApplicationUpdate, ApplicationAdvanceError> {
        if self.session.status() == GameSessionStatus::Paused {
            return Ok(ApplicationUpdate {
                simulation_steps: 0,
                last_session_update: None,
            });
        }

        if self.session.status() == GameSessionStatus::GameOver {
            self.advance_game_over(elapsed)?;

            return Ok(ApplicationUpdate {
                simulation_steps: 0,
                last_session_update: None,
            });
        }

        self.fixed_timestep.accumulate(elapsed);

        let mut simulation_steps = 0;
        let mut last_session_update = None;

        while self.fixed_timestep.has_step() && simulation_steps < MAX_STEPS_PER_ADVANCE {
            if self.session.status() == GameSessionStatus::ReadyToSpawn
                && let Some(remaining_units) = self.entry_delay_remaining_units
            {
                self.fixed_timestep.consume_step();
                simulation_steps += 1;

                let remaining_units = remaining_units.saturating_sub(GAMEPLAY_STEP_UNITS);
                self.entry_delay_remaining_units = Some(remaining_units);

                if remaining_units == 0 {
                    self.entry_delay_remaining_units = None;
                    self.spawn_next_piece()?;
                }

                continue;
            }

            self.input_manager.advance_frame();

            self.session
                .set_soft_drop_active(self.input_manager.soft_drop_held());

            let commands = self.input_manager.drain_commands();
            let mut command_error = None;

            for command in commands {
                if let Err(error) = self.handle_command(command) {
                    match error {
                        ApplicationCommandError::Action(
                            GameSessionActionError::HoldUnavailable,
                        ) => {
                            tracing::debug!(
                                command = ?command,
                                "Hold ignored: already used for this piece"
                            );
                        }

                        error if command_error.is_none() => {
                            command_error = Some(ApplicationCommandFailure::capture(
                                command,
                                error,
                                &self.session,
                            ));
                        }

                        _ => {}
                    }
                }

                if self.pending_hard_drop_distance.is_some() {
                    break;
                }
            }

            if let Some(hard_drop_distance) = self.pending_hard_drop_distance.take() {
                self.fixed_timestep.consume_step();
                simulation_steps += 1;

                self.lock_and_spawn_next_piece(DropDistances::new(0, hard_drop_distance))?;

                if self.session.status() == GameSessionStatus::GameOver {
                    break;
                }

                if let Some(error) = command_error {
                    return Err(ApplicationAdvanceError::Command(error));
                }

                continue;
            }

            let update = self
                .session
                .update_fixed_step()
                .map_err(ApplicationAdvanceError::Update)?;

            self.fixed_timestep.consume_step();

            simulation_steps += 1;
            last_session_update = Some(update);

            if update.lock_delay() == LockDelayUpdate::Expired {
                self.lock_and_spawn_next_piece(DropDistances::default())?;

                if self.session.status() == GameSessionStatus::GameOver {
                    break;
                }
            }

            if let Some(error) = command_error {
                return Err(ApplicationAdvanceError::Command(error));
            }
        }

        if self.session.status() == GameSessionStatus::GameOver && self.game_over_elapsed.is_none()
        {
            self.game_over_elapsed = Some(Duration::ZERO);
        }

        Ok(ApplicationUpdate {
            simulation_steps,
            last_session_update,
        })
    }

    /// Pauses the current game session.
    ///
    /// Held inputs, pending commands, and accumulated simulation time are cleared.
    pub fn pause(&mut self) -> Result<(), GameSessionPauseError> {
        self.session.pause()?;
        tracing::info!("Game paused");

        self.clear_input();
        self.fixed_timestep.clear();

        Ok(())
    }

    /// Resumes a paused game session.
    pub fn resume(&mut self) -> Result<(), GameSessionPauseError> {
        self.session.resume()?;

        tracing::info!("Game resumed");

        Ok(())
    }

    /// Registers a newly pressed logical input.
    ///
    /// Pause and resume are handled immediately. Other actions are accepted
    /// only while the game session is active and are queued for the next
    /// simulation-step boundary.
    pub fn press_input(&mut self, action: InputAction) -> Result<bool, ApplicationCommandError> {
        match action {
            InputAction::Pause => self
                .pause()
                .map(|()| true)
                .map_err(ApplicationCommandError::Pause),
            InputAction::Resume => self
                .resume()
                .map(|()| true)
                .map_err(ApplicationCommandError::Pause),
            _ if self.session.status() != GameSessionStatus::Active
                && !(self.session.status() == GameSessionStatus::ReadyToSpawn
                    && self.entry_delay_remaining_units.is_some()) =>
            {
                Ok(false)
            }
            _ => Ok(self.input_manager.press(action)),
        }
    }

    /// Registers the release of a logical input.
    pub fn release_input(&mut self, action: InputAction) {
        self.input_manager.release(action);
    }

    /// Clears all held inputs and pending input commands.
    ///
    /// Call this when the application loses window focus or an input device
    /// disconnects.
    pub fn clear_input(&mut self) {
        self.input_manager.clear();
    }

    /// Provides read-only access to the gameplay session.
    pub fn session(&self) -> &GameSession {
        &self.session
    }

    /// Removes and returns pending gameplay events.
    pub fn drain_events(&mut self) -> Vec<GameplayEvent> {
        self.session.drain_events()
    }

    /// Creates an immutable snapshot of the current game state.
    pub fn view(&self) -> GameView {
        GameView::from_session(&self.session)
    }

    fn lock_and_spawn_next_piece(
        &mut self,
        drop_distances: DropDistances,
    ) -> Result<(), ApplicationAdvanceError> {
        // Preview the lock on cloned state to determine the line-clear result
        // before committing the actual gameplay operation.
        let mut preview_piece =
            self.session
                .active_piece()
                .cloned()
                .ok_or(ApplicationAdvanceError::Lock(
                    GameSessionLockError::NoActivePiece,
                ))?;

        let mut preview_board = self.session.board().clone();

        let preview_result = preview_piece
            .lock_into_board_and_clear_rows(&mut preview_board)
            .map_err(|error| ApplicationAdvanceError::Lock(GameSessionLockError::Piece(error)))?;

        let cleared_count = preview_result.cleared_rows.len();

        let line_clear = match cleared_count {
            0 => None,
            1 => Some(LineClear::Single),
            2 => Some(LineClear::Double),
            3 => Some(LineClear::Triple),
            4 => Some(LineClear::Quad),
            count => {
                return Err(ApplicationAdvanceError::UnsupportedLineClearCount(count));
            }
        };

        let perfect_clear = preview_board.is_empty();

        let locked_piece_id = preview_piece.piece().piece_id().to_owned();

        self.session
            .lock_active_piece(line_clear, perfect_clear, drop_distances)
            .map_err(ApplicationAdvanceError::Lock)?;

        tracing::info!(
            piece_id = %locked_piece_id,
            lines_cleared = cleared_count,
            perfect_clear,
            "Piece locked"
        );

        let entry_delay_ms = self.application_config.gameplay().entry_delay_ms();

        if entry_delay_ms == 0 {
            self.spawn_next_piece()?;
        } else {
            self.entry_delay_remaining_units = Some(u128::from(entry_delay_ms).saturating_mul(60));
        }

        Ok(())
    }

    fn spawn_next_piece(&mut self) -> Result<(), ApplicationAdvanceError> {
        match self.session.spawn_next_piece(self.spawn_position) {
            Ok(()) => {
                let active_piece = self.session.active_piece().expect("piece was just spawned");

                tracing::info!(
                    piece_id = active_piece.piece().piece_id(),
                    position = ?active_piece.piece().position(),
                    "Next piece spawned"
                );

                Ok(())
            }

            // A blocked spawn is a normal Game Over condition.
            Err(GameSessionQueuedSpawnError::Spawn(_))
                if self.session.status() == GameSessionStatus::GameOver =>
            {
                tracing::warn!(
                    score = ?self.session.score(),
                    "Game over: next piece could not spawn"
                );
                self.clear_input();
                self.fixed_timestep.clear();
                self.entry_delay_remaining_units = None;
                Ok(())
            }

            Err(error) => Err(ApplicationAdvanceError::Spawn(error)),
        }
    }

    fn advance_game_over(&mut self, elapsed: Duration) -> Result<(), ApplicationAdvanceError> {
        let total_elapsed = self
            .game_over_elapsed
            .get_or_insert(Duration::ZERO)
            .saturating_add(elapsed);

        self.game_over_elapsed = Some(total_elapsed);

        if total_elapsed < GAME_OVER_RESTART_DELAY {
            return Ok(());
        }

        self.restart()
    }

    fn restart(&mut self) -> Result<(), ApplicationAdvanceError> {
        let next_seed = self.seed.wrapping_add(1);

        // Construct the replacement before moving custom rotation systems.
        let mut restarted = Self::with_config(next_seed, self.application_config)
            .map_err(ApplicationAdvanceError::Restart)?;

        restarted.rotation_systems = std::mem::take(&mut self.rotation_systems);

        *self = restarted;

        tracing::info!(seed = next_seed, "Game automatically restarted");

        Ok(())
    }
}

/// Summary of one application update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplicationUpdate {
    simulation_steps: u8,
    last_session_update: Option<GameSessionUpdate>,
}

impl ApplicationUpdate {
    /// Returns the number of fixed simulation steps performed.
    pub const fn simulation_steps(&self) -> u8 {
        self.simulation_steps
    }

    /// Returns the result of the most recent simulation step.
    pub const fn last_session_update(&self) -> Option<GameSessionUpdate> {
        self.last_session_update
    }
}

/// Creates the seven standard tetromino definitions.
fn create_piece_catalog() -> Result<PieceCatalog, String> {
    let definitions = vec![
        make_piece("I", "I Piece", &[(0, 1), (1, 1), (2, 1), (3, 1)])?,
        make_piece("O", "O Piece", &[(0, 0), (1, 0), (0, 1), (1, 1)])?,
        make_piece("T", "T Piece", &[(1, 0), (0, 1), (1, 1), (2, 1)])?,
        make_piece("S", "S Piece", &[(1, 0), (2, 0), (0, 1), (1, 1)])?,
        make_piece("Z", "Z Piece", &[(0, 0), (1, 0), (1, 1), (2, 1)])?,
        make_piece("J", "J Piece", &[(0, 0), (0, 1), (1, 1), (2, 1)])?,
        make_piece("L", "L Piece", &[(2, 0), (0, 1), (1, 1), (2, 1)])?,
    ];

    PieceCatalog::new(definitions).map_err(|error| format!("{error:?}"))
}

/// Creates a piece definition from rectangular cell offsets.
fn make_piece(id: &str, name: &str, cells: &[(i32, i32)]) -> Result<PieceDefinition, String> {
    let positions = cells.iter().map(|&(x, y)| Position::new(x, y)).collect();

    let shape = PieceShape::new(positions).map_err(|error| error.to_string())?;

    PieceDefinition::new(id, name, shape).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    use matrux_gameplay::{GameSessionStatus, GravityConfig, LockDelayConfig, ScoringConfig};
    use matrux_spatial::BoardSize;

    #[test]
    fn creates_ten_by_forty_board() {
        let application = Application::new(12345).unwrap();

        let size = application.session().board().size();

        assert_eq!(size.width(), 10);
        assert_eq!(size.height(), 40);
    }

    #[test]
    fn creates_queue_with_five_entries() {
        let application = Application::new(12345).unwrap();

        assert_eq!(application.session().piece_queue().unwrap().len(), 5);
    }

    #[test]
    fn same_seed_produces_same_initial_piece() {
        let first = Application::new(12345).unwrap();
        let second = Application::new(12345).unwrap();

        let first_id = first.session().active_piece().unwrap().piece().piece_id();
        let second_id = second.session().active_piece().unwrap().piece().piece_id();

        assert_eq!(first_id, second_id);
    }

    #[test]
    fn pause_and_resume_work() {
        let mut application = Application::new(12345).unwrap();

        application.pause().unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Paused);

        application.resume().unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);
    }

    #[test]
    fn initial_spawn_event_is_available() {
        let mut application = Application::new(12345).unwrap();

        let events = application.drain_events();

        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], GameplayEvent::PieceSpawned { .. }));
    }

    #[test]
    fn advance_waits_for_a_complete_simulation_step() {
        let mut application = Application::new(12345).unwrap();

        let first = application.advance(16).unwrap();
        assert_eq!(first.simulation_steps(), 0);

        let second = application.advance(1).unwrap();
        assert_eq!(second.simulation_steps(), 1);
    }

    #[test]
    fn advance_limits_steps_per_call() {
        let mut application = Application::new(12345).unwrap();

        let first = application.advance(200).unwrap();
        assert_eq!(first.simulation_steps(), MAX_STEPS_PER_ADVANCE);

        let second = application.advance(0).unwrap();
        assert_eq!(second.simulation_steps(), 4);
    }

    #[test]
    fn advance_does_not_accumulate_time_while_paused() {
        let mut application = Application::new(12345).unwrap();

        application.pause().unwrap();

        let paused_update = application.advance(100).unwrap();
        assert_eq!(paused_update.simulation_steps(), 0);

        application.resume().unwrap();

        let first = application.advance(16).unwrap();
        assert_eq!(first.simulation_steps(), 0);

        let second = application.advance(1).unwrap();
        assert_eq!(second.simulation_steps(), 1);
    }

    #[test]
    fn advance_returns_the_last_session_update() {
        let mut application = Application::new(12345).unwrap();

        let update = application.advance(34).unwrap();

        assert_eq!(update.simulation_steps(), 2);
        assert!(update.last_session_update().is_some());
    }

    #[test]
    fn view_contains_board_dimensions() {
        let application = Application::new(12345).unwrap();

        let view = application.view();

        assert_eq!(view.board_size().width(), 10);
        assert_eq!(view.board_size().height(), 40);
    }

    #[test]
    fn view_contains_active_piece() {
        let application = Application::new(12345).unwrap();

        let view = application.view();
        let active_piece = view.active_piece().unwrap();

        assert!(!active_piece.piece_id().is_empty());
        assert_eq!(active_piece.cells().len(), 4);
    }

    #[test]
    fn view_contains_upcoming_piece_previews() {
        let application = Application::new(12345).unwrap();

        let view = application.view();

        assert_eq!(view.upcoming_pieces().len(), 5);
    }

    #[test]
    fn view_contains_score_level_and_status() {
        let application = Application::new(12345).unwrap();

        let view = application.view();

        assert_eq!(view.score(), 0);
        assert_eq!(view.level(), 1);
        assert_eq!(view.status(), GameSessionStatus::Active);
    }

    #[test]
    fn view_does_not_change_when_gameplay_changes() {
        let mut application = Application::new(12345).unwrap();

        let original_view = application.view();

        application.handle_command(GameCommand::MoveLeft).unwrap();

        let updated_view = application.view();

        assert_ne!(
            original_view.active_piece().unwrap().position(),
            updated_view.active_piece().unwrap().position()
        );

        assert_eq!(original_view.active_piece().unwrap().position().x, 3);
    }

    #[test]
    fn input_is_processed_at_the_next_simulation_step() {
        let mut application = Application::new(12345).unwrap();

        let initial_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert!(application.press_input(InputAction::MoveLeft).unwrap());

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .position()
                .x,
            initial_x
        );

        application.advance(16).unwrap();

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .position()
                .x,
            initial_x
        );

        application.advance(1).unwrap();

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .position()
                .x,
            initial_x - 1
        );
    }

    #[test]
    fn releasing_input_stops_repetition() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::MoveLeft).unwrap();
        application.advance(17).unwrap();

        let position_after_press = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        application.release_input(InputAction::MoveLeft);
        application.advance(500).unwrap();

        let final_position = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(final_position, position_after_press);
    }

    #[test]
    fn clearing_input_discards_pending_commands() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::MoveLeft).unwrap();
        application.clear_input();

        application.advance(17).unwrap();

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .position()
                .x,
            3
        );
    }

    #[test]
    fn pause_clears_held_inputs_and_accumulated_time() {
        let mut application = Application::new(12345).unwrap();

        application.advance(16).unwrap();
        application.press_input(InputAction::MoveLeft).unwrap();

        application.pause().unwrap();

        assert!(!application.input_manager.is_held(InputAction::MoveLeft));

        application.resume().unwrap();

        let update = application.advance(1).unwrap();
        assert_eq!(update.simulation_steps(), 0);

        let update = application.advance(16).unwrap();
        assert_eq!(update.simulation_steps(), 1);

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .position()
                .x,
            3
        );
    }

    #[test]
    fn pause_input_is_handled_immediately() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::Pause).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Paused);
    }

    #[test]
    fn resume_input_is_handled_immediately() {
        let mut application = Application::new(12345).unwrap();

        application.pause().unwrap();
        application.press_input(InputAction::Resume).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);
    }

    #[test]
    fn rotation_input_does_not_report_missing_configuration() {
        let mut application = Application::new(12345).unwrap();

        application
            .press_input(InputAction::RotateClockwise)
            .unwrap();

        let result = application.advance(17);

        assert!(result.is_ok());
    }

    #[test]
    fn gameplay_input_is_rejected_while_paused() {
        let mut application = Application::new(12345).unwrap();

        application.pause().unwrap();

        assert!(!application.press_input(InputAction::MoveLeft).unwrap());
        assert!(!application.input_manager.is_held(InputAction::MoveLeft));
    }

    #[test]
    fn input_received_while_paused_does_not_execute_after_resume() {
        let mut application = Application::new(12345).unwrap();

        application.pause().unwrap();

        assert!(!application.press_input(InputAction::MoveLeft).unwrap());

        application.resume().unwrap();
        application.advance(17).unwrap();

        let position = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position();

        assert_eq!(position.x, 3);
    }

    #[test]
    fn creates_application_with_custom_configuration() {
        let gameplay = ApplicationGameplayConfig::new(
            GravityConfig::new(1000).expect("default gravity interval must be valid"),
            LockDelayConfig::new(500, 15).expect("default lock delay must be valid"),
            ScoringConfig::default(),
            3,
            0,
            0,
        );

        let config = ApplicationConfig::new(
            BoardSize::new(12, 24).unwrap(),
            gameplay,
            7,
            Position::new(4, 0),
            InputRepeatConfig::new(200, 30).unwrap(),
        )
        .unwrap();

        let application = Application::with_config(12345, config).unwrap();

        let view = application.view();

        assert_eq!(view.board_size().width(), 12);
        assert_eq!(view.board_size().height(), 24);
        assert_eq!(view.level(), 3);
        assert_eq!(view.upcoming_pieces().len(), 5);

        let queue = application.session().piece_queue().unwrap();
        assert_eq!(queue.preview(7).count(), 7);

        let position = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position();

        assert_eq!(position, &Position::new(4, 0));
    }

    #[test]
    fn view_contains_ghost_piece() {
        let application = Application::new(12345).unwrap();

        let view = application.view();
        let ghost_piece = view.ghost_piece().unwrap();

        assert_eq!(ghost_piece.positions().len(), 4);
        assert_eq!(
            ghost_piece.piece_id(),
            view.active_piece().unwrap().piece_id()
        );

        for position in ghost_piece.positions() {
            assert!(view.board().cell_at(*position).is_some());
        }
    }

    #[test]
    fn repeated_hold_input_does_not_fail_application_update() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::Hold).unwrap();
        application.advance(17).unwrap();

        let active_piece_id = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .piece_id()
            .to_owned();

        application.release_input(InputAction::Hold);
        application.press_input(InputAction::Hold).unwrap();

        let update = application.advance(17);

        assert!(update.is_ok());

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .piece_id(),
            active_piece_id
        );
    }

    #[test]
    fn view_starts_with_an_empty_available_hold_slot() {
        let application = Application::new(12345).unwrap();
        let view = application.view();

        assert!(view.held_piece().is_none());
        assert!(view.hold_available());
    }

    #[test]
    fn view_contains_held_piece_after_hold_command() {
        let mut application = Application::new(12345).unwrap();

        let outgoing_piece_id = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .piece_id()
            .to_owned();

        application.handle_command(GameCommand::Hold).unwrap();

        let view = application.view();
        let held_piece = view.held_piece().unwrap();

        assert_eq!(held_piece.piece_id(), outgoing_piece_id);
        assert_eq!(held_piece.cells().len(), 4);
        assert!(!view.hold_available());
    }

    #[test]
    fn soft_drop_immediately_moves_piece_down_one_cell() {
        let mut application = Application::new(12345).unwrap();

        let initial_y = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .y;

        application.press_input(InputAction::SoftDrop).unwrap();
        application.advance(17).unwrap();

        let updated_y = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .y;

        assert_eq!(updated_y, initial_y + 1);
        assert!(application.session().soft_drop_active());
        assert_eq!(
            application.session().gravity_timer().config().interval_ms(),
            50
        );
    }

    #[test]
    fn soft_drop_remains_active_while_held() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::SoftDrop).unwrap();
        application.advance(17).unwrap();
        application.advance(17).unwrap();

        assert!(application.session().soft_drop_active());
        assert_eq!(application.session().gravity_timer().remaining_ms(), 17);
    }

    #[test]
    fn releasing_soft_drop_restores_normal_gravity() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::SoftDrop).unwrap();
        application.advance(17).unwrap();

        application.release_input(InputAction::SoftDrop);
        application.advance(17).unwrap();

        assert!(!application.session().soft_drop_active());
        assert_eq!(
            application.session().gravity_timer().config().interval_ms(),
            1000
        );
        assert_eq!(application.session().gravity_timer().remaining_ms(), 984);
    }

    #[test]
    fn clearing_input_disables_soft_drop() {
        let mut application = Application::new(12345).unwrap();

        application.press_input(InputAction::SoftDrop).unwrap();
        application.advance(17).unwrap();

        application.clear_input();
        application.advance(17).unwrap();

        assert!(!application.session().soft_drop_active());
        assert_eq!(
            application.session().gravity_timer().config().interval_ms(),
            1000
        );
    }

    #[test]
    fn game_over_countdown_does_not_restart_early() {
        let defaults = ApplicationConfig::default();

        let gameplay = ApplicationGameplayConfig::new(
            defaults.gameplay().gravity(),
            defaults.gameplay().lock_delay(),
            *defaults.gameplay().scoring(),
            defaults.gameplay().initial_level(),
            0,
            0,
        );

        let config = ApplicationConfig::new(
            BoardSize::new(4, 2).unwrap(),
            gameplay,
            defaults.queue_size(),
            Position::new(0, 0),
            defaults.input_repeat(),
        )
        .unwrap();

        let mut application = Application::with_config(12345, config).unwrap();

        application.press_input(InputAction::HardDrop).unwrap();
        application.advance(17).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::GameOver);

        application.advance(1_499).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::GameOver);

        application.advance(1).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);

        assert!(application.session().board().is_empty());
    }

    #[test]
    fn entry_delay_prevents_immediate_next_piece_spawn() {
        let defaults = ApplicationConfig::default();

        let gameplay = ApplicationGameplayConfig::new(
            defaults.gameplay().gravity(),
            defaults.gameplay().lock_delay(),
            *defaults.gameplay().scoring(),
            defaults.gameplay().initial_level(),
            32,
            0,
        );

        let config = ApplicationConfig::new(
            defaults.board_size(),
            gameplay,
            defaults.queue_size(),
            defaults.spawn_position(),
            defaults.input_repeat(),
        )
        .unwrap();

        let mut application = Application::with_config(12345, config).unwrap();

        application.press_input(InputAction::HardDrop).unwrap();
        application.advance(17).unwrap();

        assert_eq!(
            application.session().status(),
            GameSessionStatus::ReadyToSpawn
        );

        assert!(application.session().active_piece().is_none());
    }

    #[test]
    fn entry_delay_spawns_next_piece_after_expiration() {
        let defaults = ApplicationConfig::default();

        let gameplay = ApplicationGameplayConfig::new(
            defaults.gameplay().gravity(),
            defaults.gameplay().lock_delay(),
            *defaults.gameplay().scoring(),
            defaults.gameplay().initial_level(),
            32,
            0,
        );

        let config = ApplicationConfig::new(
            defaults.board_size(),
            gameplay,
            defaults.queue_size(),
            defaults.spawn_position(),
            defaults.input_repeat(),
        )
        .unwrap();

        let mut application = Application::with_config(12345, config).unwrap();

        application.press_input(InputAction::HardDrop).unwrap();
        application.advance(17).unwrap();

        application.advance(17).unwrap();

        assert_eq!(
            application.session().status(),
            GameSessionStatus::ReadyToSpawn
        );

        application.advance(17).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);

        assert!(application.session().active_piece().is_some());
    }

    #[test]
    fn pausing_preserves_entry_delay() {
        let defaults = ApplicationConfig::default();

        let gameplay = ApplicationGameplayConfig::new(
            defaults.gameplay().gravity(),
            defaults.gameplay().lock_delay(),
            *defaults.gameplay().scoring(),
            defaults.gameplay().initial_level(),
            32,
            0,
        );

        let config = ApplicationConfig::new(
            defaults.board_size(),
            gameplay,
            defaults.queue_size(),
            defaults.spawn_position(),
            defaults.input_repeat(),
        )
        .unwrap();

        let mut application = Application::with_config(12345, config).unwrap();

        application.press_input(InputAction::HardDrop).unwrap();
        application.advance(17).unwrap();

        application.advance(17).unwrap();

        application.pause().unwrap();
        application.advance(100).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Paused);

        application.resume().unwrap();

        assert_eq!(
            application.session().status(),
            GameSessionStatus::ReadyToSpawn
        );

        application.advance(17).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);
    }
}
