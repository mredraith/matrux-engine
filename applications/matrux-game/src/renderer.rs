
use crate::GameView;

/// Interface implemented by rendering backends.
///
/// A renderer receives an immutable presentation snapshot. It does not
/// receive access to the application or gameplay session.
pub trait Renderer {
    type Error;

    /// Draws the supplied game state.
    fn render(&mut self, view: &GameView) -> Result<(), Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::Application;
    use std::convert::Infallible;

    struct TestRenderer {
        received_view: Option<GameView>,
    }

    impl Renderer for TestRenderer {
        type Error = Infallible;

        fn render(&mut self, view: &GameView) -> Result<(), Self::Error> {
            self.received_view = Some(view.clone());
            Ok(())
        }
    }

    #[test]
    fn renderer_receives_a_snapshot_without_modifying_gameplay() {
        let mut application = Application::new(12345).unwrap();

        let original_view = application.view();

        let mut renderer = TestRenderer {
            received_view: None,
        };

        renderer.render(&original_view).unwrap();

        assert_eq!(renderer.received_view.as_ref(), Some(&original_view));
        assert_eq!(application.view(), original_view);
    }
}
