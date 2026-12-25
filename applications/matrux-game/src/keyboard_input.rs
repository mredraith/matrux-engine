use std::collections::HashMap;

use crate::{Application, ApplicationCommandError, InputAction};

/// Platform-independent keyboard key identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardKey {
    ArrowLeft,
    ArrowRight,
    ArrowDown,
    ArrowUp,
    Space,
    KeyZ,
    KeyX,
    Escape,
    Enter,
    KeyC,
    KeyA,
    KeyD,
    KeyS,
    KeyJ,
    KeyK,
    KeyL,
}

/// Translates keyboard events into logical application input.
pub struct KeyboardInput {
    bindings: HashMap<KeyboardKey, InputAction>,
    pressed_keys: HashMap<KeyboardKey, InputAction>,
}

impl Default for KeyboardInput {
    fn default() -> Self {
        let mut input = Self {
            bindings: HashMap::new(),
            pressed_keys: HashMap::new(),
        };

        input.bind(KeyboardKey::ArrowLeft, InputAction::MoveLeft);
        input.bind(KeyboardKey::ArrowRight, InputAction::MoveRight);
        input.bind(KeyboardKey::ArrowDown, InputAction::SoftDrop);
        input.bind(KeyboardKey::KeyA, InputAction::MoveLeft);
        input.bind(KeyboardKey::KeyD, InputAction::MoveRight);
        input.bind(KeyboardKey::KeyS, InputAction::SoftDrop);

        input.bind(KeyboardKey::Escape, InputAction::Pause);
        input.bind(KeyboardKey::Enter, InputAction::Resume);

        input.bind(KeyboardKey::ArrowUp, InputAction::RotateClockwise);
        input.bind(KeyboardKey::KeyX, InputAction::RotateClockwise);
        input.bind(KeyboardKey::KeyZ, InputAction::RotateCounterClockwise);
        input.bind(KeyboardKey::KeyJ, InputAction::RotateCounterClockwise);
        input.bind(KeyboardKey::KeyK, InputAction::RotateClockwise);
        input.bind(KeyboardKey::KeyL, InputAction::Hold);

        input.bind(KeyboardKey::Escape, InputAction::Pause);
        input.bind(KeyboardKey::Enter, InputAction::Resume);
        input.bind(KeyboardKey::Space, InputAction::HardDrop);
        input.bind(KeyboardKey::KeyC, InputAction::Hold);

        input
    }
}

impl KeyboardInput {
    /// Creates a keyboard adapter with the default bindings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Associates a keyboard key with a logical input action.
    ///
    /// Returns the previous binding, if one existed.
    pub fn bind(&mut self, key: KeyboardKey, action: InputAction) -> Option<InputAction> {
        self.bindings.insert(key, action)
    }

    /// Removes a key binding and returns its previous action.
    pub fn unbind(&mut self, key: KeyboardKey) -> Option<InputAction> {
        self.bindings.remove(&key)
    }

    /// Processes a keyboard key press.
    ///
    /// Repeated key-down events are ignored. A key is tracked until released,
    /// even if the application currently rejects its action.
    pub fn press_key(
        &mut self,
        application: &mut Application,
        key: KeyboardKey,
    ) -> Result<bool, ApplicationCommandError> {
        if self.pressed_keys.contains_key(&key) {
            return Ok(false);
        }

        let Some(&action) = self.bindings.get(&key) else {
            return Ok(false);
        };

        let accepted = application.press_input(action)?;

        self.pressed_keys.insert(key, action);

        Ok(accepted)
    }

    /// Processes a keyboard key release.
    ///
    /// An action remains held while another pressed key is mapped to it.
    pub fn release_key(&mut self, application: &mut Application, key: KeyboardKey) {
        let Some(action) = self.pressed_keys.remove(&key) else {
            return;
        };

        let action_still_held = self.pressed_keys.values().any(|&held| held == action);

        if !action_still_held {
            application.release_input(action);
        }
    }

    /// Clears all tracked keys and application input.
    ///
    /// Call this when keyboard focus is lost or the device disconnects.
    pub fn clear(&mut self, application: &mut Application) {
        self.pressed_keys.clear();
        application.clear_input();
    }

    /// Returns the action currently bound to a key.
    pub fn binding(&self, key: KeyboardKey) -> Option<InputAction> {
        self.bindings.get(&key).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_map_keys_to_actions() {
        let keyboard = KeyboardInput::new();

        assert_eq!(
            keyboard.binding(KeyboardKey::ArrowLeft),
            Some(InputAction::MoveLeft)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::ArrowDown),
            Some(InputAction::SoftDrop)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyZ),
            Some(InputAction::RotateCounterClockwise)
        );
        assert_eq!(keyboard.binding(KeyboardKey::KeyC), Some(InputAction::Hold));
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyA),
            Some(InputAction::MoveLeft)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyD),
            Some(InputAction::MoveRight)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyS),
            Some(InputAction::SoftDrop)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyJ),
            Some(InputAction::RotateCounterClockwise)
        );
        assert_eq!(
            keyboard.binding(KeyboardKey::KeyK),
            Some(InputAction::RotateClockwise)
        );
        assert_eq!(keyboard.binding(KeyboardKey::KeyL), Some(InputAction::Hold));
    }

    #[test]
    fn custom_binding_replaces_default_binding() {
        let mut keyboard = KeyboardInput::new();

        let previous = keyboard.bind(KeyboardKey::ArrowLeft, InputAction::SoftDrop);

        assert_eq!(previous, Some(InputAction::MoveLeft));
        assert_eq!(
            keyboard.binding(KeyboardKey::ArrowLeft),
            Some(InputAction::SoftDrop)
        );
    }

    #[test]
    fn unbind_removes_key_binding() {
        let mut keyboard = KeyboardInput::new();

        assert_eq!(
            keyboard.unbind(KeyboardKey::ArrowLeft),
            Some(InputAction::MoveLeft)
        );
        assert_eq!(keyboard.binding(KeyboardKey::ArrowLeft), None);
    }

    #[test]
    fn unknown_key_does_not_generate_input() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        keyboard.unbind(KeyboardKey::ArrowLeft);

        assert!(
            !keyboard
                .press_key(&mut application, KeyboardKey::ArrowLeft)
                .unwrap()
        );
    }

    #[test]
    fn key_press_moves_piece() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        let initial_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert!(
            keyboard
                .press_key(&mut application, KeyboardKey::ArrowLeft)
                .unwrap()
        );

        application.advance(17).unwrap();

        let new_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(new_x, initial_x - 1);
    }

    #[test]
    fn duplicate_key_press_is_ignored() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        assert!(
            keyboard
                .press_key(&mut application, KeyboardKey::ArrowLeft)
                .unwrap()
        );

        assert!(
            !keyboard
                .press_key(&mut application, KeyboardKey::ArrowLeft)
                .unwrap()
        );
    }

    #[test]
    fn releasing_key_stops_input_repetition() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        keyboard
            .press_key(&mut application, KeyboardKey::ArrowLeft)
            .unwrap();

        application.advance(17).unwrap();

        let position_after_press = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        keyboard.release_key(&mut application, KeyboardKey::ArrowLeft);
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
    fn releasing_one_of_two_keys_does_not_release_shared_action() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        keyboard.bind(KeyboardKey::KeyX, InputAction::MoveLeft);

        keyboard
            .press_key(&mut application, KeyboardKey::ArrowLeft)
            .unwrap();

        keyboard
            .press_key(&mut application, KeyboardKey::KeyX)
            .unwrap();

        keyboard.release_key(&mut application, KeyboardKey::ArrowLeft);

        application.advance(17).unwrap();

        let position = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(position, 2);
    }

    #[test]
    fn clearing_keyboard_input_releases_held_actions() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        keyboard
            .press_key(&mut application, KeyboardKey::ArrowLeft)
            .unwrap();

        keyboard.clear(&mut application);
        application.advance(500).unwrap();

        let position = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(position, 3);
    }
}
