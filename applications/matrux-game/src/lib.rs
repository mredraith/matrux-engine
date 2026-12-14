mod application_commands;
mod fixed_timestep;
mod game_command;

pub use application_commands::{ApplicationCommandError, ApplicationCommandResult};
pub use game_command::GameCommand;

use std::collections::HashMap;

use fixed_timestep::{FixedTimestep, MAX_STEPS_PER_ADVANCE, STEP_MS};

use matrux_gameplay::{
    GameSession, GameSessionConfig, GameSessionPauseError, GameSessionStatus, GameSessionUpdate,
    GameSessionUpdateError, GameplayEvent, GravityConfig, LockDelayConfig, ScoringConfig, SevenBag,
};
use matrux_pieces::{PieceCatalog, PieceDefinition, PieceShape, RotationSystem};
use matrux_spatial::{BoardSize, Position};

mod game_view;

pub use game_view::{ActivePieceView, GameView, PiecePreviewView};

mod input;

pub use input::{InputAction, InputManager, InputRepeatConfig, InputRepeatConfigError};

/// Application-level owner of a running Matrux game session.
pub struct Application {
    session: GameSession,
    fixed_timestep: FixedTimestep,
    rotation_systems: HashMap<String, RotationSystem>,
}

impl Application {
    /// Creates a new game using the supplied deterministic random seed.
    pub fn new(seed: u64) -> Result<Self, String> {
        let catalog = create_piece_catalog()?;

        let strategy = SevenBag::new(["I", "O", "T", "S", "Z", "J", "L"])
            .map_err(|error| error.to_string())?;

        let gravity = GravityConfig::new(1000).map_err(|error| error.to_string())?;

        let lock_delay = LockDelayConfig::new(500, 15).map_err(|error| error.to_string())?;

        let config = GameSessionConfig::new(gravity, lock_delay, ScoringConfig::default(), 1)
            .map_err(|error| error.to_string())?;

        let mut session = GameSession::with_piece_generation(
            BoardSize::new(10, 20).map_err(|error| error.to_string())?,
            config,
            catalog,
            seed,
            strategy,
            5,
        )
        .map_err(|error| error.to_string())?;

        // Spawn the first piece using the first generated queue entry.
        session
            .spawn_next_piece(Position::new(3, 0))
            .map_err(|error| error.to_string())?;

        Ok(Self {
            session,
            fixed_timestep: FixedTimestep::new(),
            rotation_systems: HashMap::new(),
        })
    }

    /// Advances the application using fixed simulation intervals.
    ///
    /// At most eight simulation steps are performed per call.
    /// Remaining accumulated time is preserved for subsequent calls.
    pub fn advance(
        &mut self,
        elapsed_ms: u64,
    ) -> Result<ApplicationUpdate, GameSessionUpdateError> {
        // Paused time must not accumulate.
        if self.session.status() == GameSessionStatus::Paused {
            return Ok(ApplicationUpdate {
                simulation_steps: 0,
                last_session_update: None,
            });
        }

        self.fixed_timestep.accumulate(elapsed_ms);

        let mut simulation_steps = 0;
        let mut last_session_update = None;

        while self.fixed_timestep.has_step() && simulation_steps < MAX_STEPS_PER_ADVANCE {
            // Consume time only after a successful gameplay update.
            let update = self.session.update(STEP_MS)?;

            self.fixed_timestep.consume_step();

            simulation_steps += 1;
            last_session_update = Some(update);
        }

        Ok(ApplicationUpdate {
            simulation_steps,
            last_session_update,
        })
    }

    /// Pauses the current game session.
    pub fn pause(&mut self) -> Result<(), GameSessionPauseError> {
        self.session.pause()
    }

    /// Resumes a paused game session.
    pub fn resume(&mut self) -> Result<(), GameSessionPauseError> {
        self.session.resume()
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
    use matrux_gameplay::GameSessionStatus;

    #[test]
    fn creates_application_with_active_piece() {
        let application = Application::new(12345).unwrap();

        assert_eq!(application.session().status(), GameSessionStatus::Active);

        assert!(application.session().active_piece().is_some());
    }

    #[test]
    fn creates_ten_by_twenty_board() {
        let application = Application::new(12345).unwrap();

        let size = application.session().board().size();

        assert_eq!(size.width(), 10);
        assert_eq!(size.height(), 20);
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

        let first = application.advance(15).unwrap();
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

        let first = application.advance(15).unwrap();
        assert_eq!(first.simulation_steps(), 0);

        let second = application.advance(1).unwrap();
        assert_eq!(second.simulation_steps(), 1);
    }

    #[test]
    fn advance_returns_the_last_session_update() {
        let mut application = Application::new(12345).unwrap();

        let update = application.advance(32).unwrap();

        assert_eq!(update.simulation_steps(), 2);
        assert!(update.last_session_update().is_some());
    }

    #[test]
    fn view_contains_board_dimensions() {
        let application = Application::new(12345).unwrap();

        let view = application.view();

        assert_eq!(view.board_size().width(), 10);
        assert_eq!(view.board_size().height(), 20);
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

        for piece in view.upcoming_pieces() {
            assert!(!piece.piece_id().is_empty());
            assert!(!piece.cells().is_empty());
        }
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
}
