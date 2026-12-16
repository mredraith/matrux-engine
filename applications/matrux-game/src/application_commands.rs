use std::error::Error;
use std::fmt;

use matrux_gameplay::{
    ActivePieceLockError, GameSession, GameSessionActionError, GameSessionPauseError,
    GameSessionStatus, PlacementError,
};
use matrux_pieces::{RotationDirection, RotationSystem};
use matrux_spatial::Position;

use crate::{Application, GameCommand};

/// Outcome of successfully processing a player command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationCommandResult {
    /// The requested action was performed.
    Applied,

    /// The action was valid but could not be performed because of a collision
    /// or board boundary.
    Blocked,
}

/// Errors produced while processing an application-level player command.
#[derive(Debug)]
pub enum ApplicationCommandError {
    Action(GameSessionActionError),
    Pause(GameSessionPauseError),
    RotationSystemNotConfigured { piece_id: String },
}

/// An application command failure with the game state captured at failure time.
#[derive(Debug)]
pub struct ApplicationCommandFailure {
    command: GameCommand,
    status: GameSessionStatus,
    piece_id: Option<String>,
    position: Option<Position>,
    source: ApplicationCommandError,
}

impl ApplicationCommandFailure {
    pub(crate) fn capture(
        command: GameCommand,
        source: ApplicationCommandError,
        session: &GameSession,
    ) -> Self {
        let active_piece = session.active_piece();

        let failure = Self {
            command,
            status: session.status(),
            piece_id: active_piece.map(|active| active.piece().piece_id().to_owned()),
            position: active_piece.map(|active| *active.piece().position()),
            source,
        };

        tracing::error!(
            command = ?failure.command,
            status = ?failure.status,
            piece_id = ?failure.piece_id,
            position = ?failure.position,
            error = %failure.source,
            "Player command failed"
        );

        failure
    }
}

impl fmt::Display for ApplicationCommandFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "command {:?} failed in status {:?} (piece: {:?}, position: {:?}): {}",
            self.command, self.status, self.piece_id, self.position, self.source
        )
    }
}

impl Error for ApplicationCommandFailure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

impl fmt::Display for ApplicationCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Action(error) => write!(f, "game command failed: {error}"),
            Self::Pause(error) => write!(f, "game lifecycle command failed: {error}"),
            Self::RotationSystemNotConfigured { piece_id } => {
                write!(f, "no rotation system is configured for piece '{piece_id}'")
            }
        }
    }
}

impl Error for ApplicationCommandError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Action(error) => Some(error),
            Self::Pause(error) => Some(error),
            Self::RotationSystemNotConfigured { .. } => None,
        }
    }
}

impl Application {
    /// Registers or replaces the rotation system for a piece ID.
    ///
    /// Returns the previous system if one was already registered.
    pub fn set_rotation_system(
        &mut self,
        piece_id: impl Into<String>,
        system: RotationSystem,
    ) -> Option<RotationSystem> {
        self.rotation_systems.insert(piece_id.into(), system)
    }

    /// Processes a device-independent player command.
    pub fn handle_command(
        &mut self,
        command: GameCommand,
    ) -> Result<ApplicationCommandResult, ApplicationCommandError> {
        tracing::debug!(
            command = ?command,
            status = ?self.session.status(),
            "Processing player command"
        );
        match command {
            GameCommand::MoveLeft => self.move_active_piece(-1, 0),
            GameCommand::MoveRight => self.move_active_piece(1, 0),
            GameCommand::SoftDrop => self.move_active_piece(0, 1),

            GameCommand::RotateClockwise => self.rotate_active_piece(RotationDirection::Clockwise),

            GameCommand::RotateCounterClockwise => {
                self.rotate_active_piece(RotationDirection::CounterClockwise)
            }

            GameCommand::Pause => self
                .pause()
                .map(|()| ApplicationCommandResult::Applied)
                .map_err(ApplicationCommandError::Pause),

            GameCommand::Resume => self
                .resume()
                .map(|()| ApplicationCommandResult::Applied)
                .map_err(ApplicationCommandError::Pause),
            GameCommand::HardDrop => {
                let distance = self
                    .session
                    .hard_drop_active_piece()
                    .map_err(ApplicationCommandError::Action)?;

                self.pending_hard_drop_distance = Some(distance);

                Ok(ApplicationCommandResult::Applied)
            }
            GameCommand::Hold => {
                self.session
                    .hold_active_piece(self.spawn_position)
                    .map_err(ApplicationCommandError::Action)?;

                tracing::info!(
                    held_piece_id = ?self.session.held_piece_id(),
                    active_piece_id = self
                        .session
                        .active_piece()
                        .map(|active| active.piece().piece_id()),
                    "Piece held"
                );

                Ok(ApplicationCommandResult::Applied)
            }
        }
    }

    fn move_active_piece(
        &mut self,
        dx: i32,
        dy: i32,
    ) -> Result<ApplicationCommandResult, ApplicationCommandError> {
        match self.session.try_move_active_piece(dx, dy) {
            Ok(()) => Ok(ApplicationCommandResult::Applied),

            Err(error) if is_blocked_movement(&error) => {
                tracing::debug!(
                    dx,
                    dy,
                    "Movement blocked by board boundary or occupied cell"
                );
                Ok(ApplicationCommandResult::Blocked)
            }

            Err(error) => Err(ApplicationCommandError::Action(error)),
        }
    }

    fn rotate_active_piece(
        &mut self,
        direction: RotationDirection,
    ) -> Result<ApplicationCommandResult, ApplicationCommandError> {
        let status = self.session.status();

        if status != GameSessionStatus::Active {
            return Err(ApplicationCommandError::Action(
                GameSessionActionError::InvalidStatus(status),
            ));
        }

        let piece_id = self
            .session
            .active_piece()
            .ok_or(ApplicationCommandError::Action(
                GameSessionActionError::NoActivePiece,
            ))?
            .piece()
            .piece_id()
            .to_owned();

        let system = self.rotation_systems.get(&piece_id).ok_or_else(|| {
            ApplicationCommandError::RotationSystemNotConfigured {
                piece_id: piece_id.clone(),
            }
        })?;

        let rotated = self
            .session
            .try_rotate_active_piece(system, direction)
            .map_err(ApplicationCommandError::Action)?;

        if rotated {
            Ok(ApplicationCommandResult::Applied)
        } else {
            Ok(ApplicationCommandResult::Blocked)
        }
    }
}

/// Determines whether a movement failure represents an ordinary collision
/// or board-boundary restriction rather than a gameplay error.
fn is_blocked_movement(error: &GameSessionActionError) -> bool {
    matches!(
        error,
        GameSessionActionError::Piece(ActivePieceLockError::Placement(
            PlacementError::OutOfBounds(_) | PlacementError::Occupied(_)
        ))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use matrux_pieces::RotationError;

    #[test]
    fn move_left_moves_active_piece_one_cell() {
        let mut application = Application::new(12345).unwrap();

        let initial_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        let result = application.handle_command(GameCommand::MoveLeft).unwrap();

        let new_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(result, ApplicationCommandResult::Applied);
        assert_eq!(new_x, initial_x - 1);
    }

    #[test]
    fn soft_drop_moves_active_piece_down_one_cell() {
        let mut application = Application::new(12345).unwrap();

        let initial_y = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .y;

        let result = application.handle_command(GameCommand::SoftDrop).unwrap();

        let new_y = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .y;

        assert_eq!(result, ApplicationCommandResult::Applied);
        assert_eq!(new_y, initial_y + 1);
    }

    #[test]
    fn blocked_movement_returns_blocked_without_moving_piece() {
        let mut application = Application::new(12345).unwrap();

        let mut blocked = false;

        for _ in 0..10 {
            let result = application.handle_command(GameCommand::MoveLeft).unwrap();

            if result == ApplicationCommandResult::Blocked {
                blocked = true;
                break;
            }
        }

        let final_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert!(blocked);
        assert_eq!(final_x, 0);
    }

    #[test]
    fn pause_and_resume_commands_work() {
        let mut application = Application::new(12345).unwrap();

        let pause = application.handle_command(GameCommand::Pause).unwrap();

        assert_eq!(pause, ApplicationCommandResult::Applied);
        assert_eq!(application.session().status(), GameSessionStatus::Paused);

        let resume = application.handle_command(GameCommand::Resume).unwrap();

        assert_eq!(resume, ApplicationCommandResult::Applied);
        assert_eq!(application.session().status(), GameSessionStatus::Active);
    }

    #[test]
    fn default_rotation_system_is_available() {
        let mut application = Application::new(12345).unwrap();

        let result = application.handle_command(GameCommand::RotateClockwise);

        assert!(!matches!(
            result,
            Err(ApplicationCommandError::RotationSystemNotConfigured { .. })
        ));
    }

    #[test]
    fn registered_rotation_system_is_used() {
        let mut application = Application::new(12345).unwrap();

        let piece_id = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .piece_id()
            .to_owned();

        application.set_rotation_system(piece_id, RotationSystem::new(vec![]).unwrap());

        let result = application.handle_command(GameCommand::RotateClockwise);

        assert!(matches!(
            result,
            Err(ApplicationCommandError::Action(
                GameSessionActionError::Piece(ActivePieceLockError::Rotation(
                    RotationError::MissingTransition(_)
                ))
            ))
        ));
    }

    #[test]
    fn movement_while_paused_returns_an_action_error() {
        let mut application = Application::new(12345).unwrap();

        application.handle_command(GameCommand::Pause).unwrap();

        let result = application.handle_command(GameCommand::MoveLeft);

        assert!(matches!(
            result,
            Err(ApplicationCommandError::Action(
                GameSessionActionError::InvalidStatus(GameSessionStatus::Paused)
            ))
        ));
    }
    #[test]
    fn hold_command_swaps_active_piece_and_stores_outgoing_piece() {
        let mut application = Application::new(12345).unwrap();

        let outgoing_id = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .piece_id()
            .to_owned();

        let incoming_id = application
            .session()
            .piece_queue()
            .unwrap()
            .front()
            .unwrap()
            .to_owned();

        let result = application.handle_command(GameCommand::Hold).unwrap();

        assert_eq!(result, ApplicationCommandResult::Applied);
        assert_eq!(
            application.session().held_piece_id(),
            Some(outgoing_id.as_str())
        );

        assert_eq!(
            application
                .session()
                .active_piece()
                .unwrap()
                .piece()
                .piece_id(),
            incoming_id
        );
    }

    #[test]
    fn hold_command_cannot_be_used_twice_before_locking() {
        let mut application = Application::new(12345).unwrap();

        application.handle_command(GameCommand::Hold).unwrap();

        let result = application.handle_command(GameCommand::Hold);

        assert!(matches!(
            result,
            Err(ApplicationCommandError::Action(
                GameSessionActionError::HoldUnavailable
            ))
        ));
    }
}
