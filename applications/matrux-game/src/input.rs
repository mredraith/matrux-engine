use crate::GameCommand;

/// Logical player actions independent of physical input devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAction {
    MoveLeft,
    MoveRight,
    SoftDrop,
    HardDrop,
    Hold,
    RotateClockwise,
    RotateCounterClockwise,
    Pause,
    Resume,
}

impl InputAction {
    const fn command(self) -> GameCommand {
        match self {
            Self::MoveLeft => GameCommand::MoveLeft,
            Self::MoveRight => GameCommand::MoveRight,
            Self::HardDrop => GameCommand::HardDrop,
            Self::Hold => GameCommand::Hold,
            Self::RotateClockwise => GameCommand::RotateClockwise,
            Self::RotateCounterClockwise => GameCommand::RotateCounterClockwise,
            Self::Pause => GameCommand::Pause,
            Self::Resume => GameCommand::Resume,
            Self::SoftDrop => GameCommand::SoftDrop,
        }
    }

    const fn repeatable(self) -> bool {
        matches!(self, Self::MoveLeft | Self::MoveRight)
    }
}

/// Configuration for horizontal input repetition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRepeatConfig {
    das_frames: u32,
    arr_frames: u32,
}

impl InputRepeatConfig {
    pub fn new(das_frames: u32, arr_frames: u32) -> Result<Self, InputRepeatConfigError> {
        if das_frames == 0 {
            return Err(InputRepeatConfigError::ZeroDas);
        }

        if arr_frames == 0 {
            return Err(InputRepeatConfigError::ZeroArr);
        }

        Ok(Self {
            das_frames,
            arr_frames,
        })
    }

    pub const fn das_frames(&self) -> u32 {
        self.das_frames
    }

    pub const fn arr_frames(&self) -> u32 {
        self.arr_frames
    }
}

impl Default for InputRepeatConfig {
    fn default() -> Self {
        Self {
            das_frames: 10,
            arr_frames: 2,
        }
    }
}

/// Errors produced by invalid input repetition configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputRepeatConfigError {
    ZeroDas,
    ZeroArr,
}

/// Tracks a currently held logical input.
#[derive(Debug, Clone, Copy)]
struct HeldInput {
    action: InputAction,
    frames_until_repeat: Option<u32>,
}

/// Tracks player input and generates device-independent game commands.
pub struct InputManager {
    repeat_config: InputRepeatConfig,
    held_inputs: Vec<HeldInput>,
    pending_commands: Vec<GameCommand>,
}

impl InputManager {
    pub fn new(repeat_config: InputRepeatConfig) -> Self {
        Self {
            repeat_config,
            held_inputs: Vec::new(),
            pending_commands: Vec::new(),
        }
    }

    /// Registers a newly pressed action.
    ///
    /// Returns false when the action was already held.
    ///
    /// The most recently pressed horizontal direction takes priority.
    pub fn press(&mut self, action: InputAction) -> bool {
        if self.is_held(action) {
            return false;
        }

        let was_active_direction = self.active_horizontal_direction();

        let frames_until_repeat = if action.repeatable() {
            Some(self.repeat_config.das_frames)
        } else {
            None
        };

        self.held_inputs.push(HeldInput {
            action,
            frames_until_repeat,
        });

        if action.repeatable() {
            let is_active_direction = self.active_horizontal_direction() == Some(action);

            if is_active_direction && was_active_direction != Some(action) {
                self.pending_commands.push(action.command());
            }
        } else {
            self.pending_commands.push(action.command());
        }

        true
    }

    /// Registers the release of an action.
    ///
    /// Releasing the active horizontal direction restores the other held
    /// direction, if any. The restored direction moves immediately and
    /// starts a new DAS interval.
    pub fn release(&mut self, action: InputAction) {
        let was_active_direction = self.active_horizontal_direction() == Some(action);

        self.held_inputs.retain(|input| input.action != action);

        if was_active_direction && let Some(restored_action) = self.active_horizontal_direction() {
            if let Some(input) = self
                .held_inputs
                .iter_mut()
                .find(|input| input.action == restored_action)
            {
                input.frames_until_repeat = Some(self.repeat_config.das_frames);
            }

            self.pending_commands.push(restored_action.command());
        }
    }

    /// Returns whether soft drop is currently held.
    pub fn soft_drop_held(&self) -> bool {
        self.is_held(InputAction::SoftDrop)
    }

    /// Advances horizontal input repetition by one simulation frame.
    pub fn advance_frame(&mut self) {
        let Some(active_action) = self.active_horizontal_direction() else {
            return;
        };

        let Some(input) = self
            .held_inputs
            .iter_mut()
            .find(|input| input.action == active_action)
        else {
            return;
        };

        let Some(remaining) = input.frames_until_repeat.as_mut() else {
            return;
        };

        *remaining = remaining.saturating_sub(1);

        if *remaining == 0 {
            self.pending_commands.push(active_action.command());
            *remaining = self.repeat_config.arr_frames;
        }
    }

    /// Removes and returns all commands waiting to be processed.
    pub fn drain_commands(&mut self) -> Vec<GameCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    /// Clears all held inputs and pending commands.
    pub fn clear(&mut self) {
        self.held_inputs.clear();
        self.pending_commands.clear();
    }

    /// Returns whether an action is currently held.
    pub fn is_held(&self, action: InputAction) -> bool {
        self.held_inputs.iter().any(|input| input.action == action)
    }

    /// Returns the currently active horizontal direction.
    ///
    /// The most recently pressed held direction is active.
    pub fn active_horizontal_direction(&self) -> Option<InputAction> {
        self.held_inputs
            .iter()
            .rev()
            .find(|input| input.action.repeatable())
            .map(|input| input.action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_input_manager() -> InputManager {
        InputManager::new(InputRepeatConfig::new(10, 2).unwrap())
    }

    #[test]
    fn press_generates_immediate_command() {
        let mut input = create_input_manager();

        assert!(input.press(InputAction::MoveLeft));

        assert_eq!(input.drain_commands(), vec![GameCommand::MoveLeft]);
    }

    #[test]
    fn duplicate_press_does_not_generate_another_command() {
        let mut input = create_input_manager();

        assert!(input.press(InputAction::MoveLeft));
        assert!(!input.press(InputAction::MoveLeft));

        assert_eq!(input.drain_commands(), vec![GameCommand::MoveLeft]);
    }

    #[test]
    fn release_allows_action_to_be_pressed_again() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.drain_commands();

        input.release(InputAction::MoveLeft);

        assert!(input.press(InputAction::MoveLeft));
        assert_eq!(input.drain_commands(), vec![GameCommand::MoveLeft]);
    }

    #[test]
    fn horizontal_movement_does_not_repeat_before_das() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.drain_commands();

        for _ in 0..9 {
            input.advance_frame();
        }

        assert!(input.drain_commands().is_empty());
    }

    #[test]
    fn horizontal_movement_repeats_after_das() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.drain_commands();

        for _ in 0..10 {
            input.advance_frame();
        }

        assert_eq!(input.drain_commands(), vec![GameCommand::MoveLeft]);
    }

    #[test]
    fn horizontal_movement_repeats_at_arr_intervals() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveRight);
        input.drain_commands();

        for _ in 0..10 {
            input.advance_frame();
        }
        input.drain_commands();

        for _ in 0..4 {
            input.advance_frame();
        }

        assert_eq!(
            input.drain_commands(),
            vec![GameCommand::MoveRight, GameCommand::MoveRight]
        );
    }

    #[test]
    fn releasing_direction_stops_repetition() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.drain_commands();

        input.release(InputAction::MoveLeft);
        for _ in 0..50 {
            input.advance_frame();
        }

        assert!(input.drain_commands().is_empty());
    }

    #[test]
    fn rotation_does_not_repeat_while_held() {
        let mut input = create_input_manager();

        input.press(InputAction::RotateClockwise);
        input.drain_commands();

        for _ in 0..50 {
            input.advance_frame();
        }

        assert!(input.drain_commands().is_empty());
    }

    #[test]
    fn rejects_zero_das() {
        assert_eq!(
            InputRepeatConfig::new(0, 50),
            Err(InputRepeatConfigError::ZeroDas)
        );
    }

    #[test]
    fn rejects_zero_arr() {
        assert_eq!(
            InputRepeatConfig::new(100, 0),
            Err(InputRepeatConfigError::ZeroArr)
        );
    }

    #[test]
    fn most_recently_pressed_horizontal_direction_takes_priority() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.press(InputAction::MoveRight);

        assert_eq!(
            input.active_horizontal_direction(),
            Some(InputAction::MoveRight)
        );

        assert_eq!(
            input.drain_commands(),
            vec![GameCommand::MoveLeft, GameCommand::MoveRight]
        );
    }

    #[test]
    fn releasing_active_direction_restores_other_held_direction() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.press(InputAction::MoveRight);
        input.drain_commands();

        input.release(InputAction::MoveRight);

        assert_eq!(
            input.active_horizontal_direction(),
            Some(InputAction::MoveLeft)
        );

        assert_eq!(input.drain_commands(), vec![GameCommand::MoveLeft]);
    }

    #[test]
    fn inactive_direction_does_not_repeat() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.press(InputAction::MoveRight);
        input.drain_commands();

        for _ in 0..50 {
            input.advance_frame();
        }

        let commands = input.drain_commands();

        assert_eq!(commands.len(), 21);
        assert!(
            commands
                .iter()
                .all(|command| *command == GameCommand::MoveRight)
        );
    }

    #[test]
    fn clearing_input_removes_held_actions_and_pending_commands() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.press(InputAction::RotateClockwise);

        input.clear();

        assert!(!input.is_held(InputAction::MoveLeft));
        assert!(!input.is_held(InputAction::RotateClockwise));
        assert_eq!(input.active_horizontal_direction(), None);
        assert!(input.drain_commands().is_empty());
    }

    #[test]
    fn clearing_input_stops_future_repetition() {
        let mut input = create_input_manager();

        input.press(InputAction::MoveLeft);
        input.drain_commands();

        input.clear();
        for _ in 0..50 {
            input.advance_frame();
        }

        assert!(input.drain_commands().is_empty());
    }

    #[test]
    fn soft_drop_press_generates_immediate_command() {
        let mut input = create_input_manager();

        assert!(input.press(InputAction::SoftDrop));
        assert!(!input.press(InputAction::SoftDrop));

        assert_eq!(input.drain_commands(), vec![GameCommand::SoftDrop]);
    }
}
