use crate::{Application, ApplicationCommandError, KeyboardInput, KeyboardKey};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// Translates a Winit keyboard event into the platform-independent
/// keyboard input adapter.
pub fn handle_winit_key_event(
    application: &mut Application,
    keyboard: &mut KeyboardInput,
    event: &KeyEvent,
) -> Result<(), ApplicationCommandError> {
    let PhysicalKey::Code(key_code) = event.physical_key else {
        return Ok(());
    };

    let Some(key) = map_key_code(key_code) else {
        return Ok(());
    };

    match event.state {
        ElementState::Pressed => {
            keyboard.press_key(application, key)?;
        }
        ElementState::Released => {
            keyboard.release_key(application, key);
        }
    }

    Ok(())
}

/// Maps supported Winit physical key codes to platform-independent keys.
fn map_key_code(key_code: KeyCode) -> Option<KeyboardKey> {
    match key_code {
        KeyCode::ArrowLeft => Some(KeyboardKey::ArrowLeft),
        KeyCode::ArrowRight => Some(KeyboardKey::ArrowRight),
        KeyCode::ArrowDown => Some(KeyboardKey::ArrowDown),
        KeyCode::ArrowUp => Some(KeyboardKey::ArrowUp),
        KeyCode::KeyZ => Some(KeyboardKey::KeyZ),
        KeyCode::KeyX => Some(KeyboardKey::KeyX),
        KeyCode::Escape => Some(KeyboardKey::Escape),
        KeyCode::Enter => Some(KeyboardKey::Enter),
        KeyCode::Space => Some(KeyboardKey::Space),
        KeyCode::KeyC => Some(KeyboardKey::KeyC),
        KeyCode::KeyA => Some(KeyboardKey::KeyA),
        KeyCode::KeyD => Some(KeyboardKey::KeyD),
        KeyCode::KeyS => Some(KeyboardKey::KeyS),
        KeyCode::KeyJ => Some(KeyboardKey::KeyJ),
        KeyCode::KeyK => Some(KeyboardKey::KeyK),
        KeyCode::KeyL => Some(KeyboardKey::KeyL),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_supported_physical_keys() {
        assert_eq!(
            map_key_code(KeyCode::ArrowLeft),
            Some(KeyboardKey::ArrowLeft)
        );
        assert_eq!(
            map_key_code(KeyCode::ArrowRight),
            Some(KeyboardKey::ArrowRight)
        );
        assert_eq!(
            map_key_code(KeyCode::ArrowDown),
            Some(KeyboardKey::ArrowDown)
        );
        assert_eq!(map_key_code(KeyCode::ArrowUp), Some(KeyboardKey::ArrowUp));
        assert_eq!(map_key_code(KeyCode::KeyZ), Some(KeyboardKey::KeyZ));
        assert_eq!(map_key_code(KeyCode::KeyX), Some(KeyboardKey::KeyX));
        assert_eq!(map_key_code(KeyCode::Escape), Some(KeyboardKey::Escape));
        assert_eq!(map_key_code(KeyCode::Enter), Some(KeyboardKey::Enter));
        assert_eq!(map_key_code(KeyCode::KeyC), Some(KeyboardKey::KeyC));
    }

    #[test]
    fn ignores_unsupported_physical_keys() {
        assert_eq!(map_key_code(KeyCode::KeyB), None);
        assert_eq!(map_key_code(KeyCode::Space), Some(KeyboardKey::Space));
    }

    #[test]
    fn mapped_keys_use_existing_keyboard_bindings() {
        let mut application = Application::new(12345).unwrap();
        let mut keyboard = KeyboardInput::new();

        let initial_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        keyboard
            .press_key(&mut application, KeyboardKey::ArrowLeft)
            .unwrap();

        application.advance(16).unwrap();

        let new_x = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .position()
            .x;

        assert_eq!(new_x, initial_x - 1);
    }
}
