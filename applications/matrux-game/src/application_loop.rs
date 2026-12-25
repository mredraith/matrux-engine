use std::error::Error;
use std::fmt;
use std::time::Duration;

use crate::{Application, ApplicationAdvanceError, ApplicationUpdate, Renderer};

/// Coordinates application updates and rendering.
pub struct ApplicationLoop;

impl ApplicationLoop {
    /// Advances the application and renders its latest state.
    ///
    /// Rendering occurs even when the elapsed time is insufficient
    /// to produce a simulation step.
    pub fn tick<R: Renderer>(
        &mut self,
        application: &mut Application,
        renderer: &mut R,
        elapsed: Duration,
    ) -> Result<ApplicationUpdate, ApplicationLoopError<R::Error>> {
        let update = application
            .advance_duration(elapsed)
            .map_err(ApplicationLoopError::Update)?;

        let view = application.view();

        renderer
            .render(&view)
            .map_err(ApplicationLoopError::Render)?;

        Ok(update)
    }
}

/// Errors produced while coordinating an application update and render.
#[derive(Debug)]
pub enum ApplicationLoopError<E> {
    Update(ApplicationAdvanceError),
    Render(E),
}

impl<E: fmt::Display> fmt::Display for ApplicationLoopError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Update(error) => write!(f, "application update failed: {error}"),
            Self::Render(error) => write!(f, "rendering failed: {error}"),
        }
    }
}

impl<E: Error + 'static> Error for ApplicationLoopError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Update(error) => Some(error),
            Self::Render(error) => Some(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::GameView;
    use crate::{InputAction, Renderer};

    use matrux_pieces::RotationSystem;

    #[derive(Default)]
    struct TestRenderer {
        rendered_views: Vec<GameView>,
        should_fail: bool,
    }

    #[derive(Debug)]
    struct TestRenderError;

    impl fmt::Display for TestRenderError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "test rendering error")
        }
    }

    impl Error for TestRenderError {}

    impl Renderer for TestRenderer {
        type Error = TestRenderError;

        fn render(&mut self, view: &GameView) -> Result<(), Self::Error> {
            if self.should_fail {
                return Err(TestRenderError);
            }

            self.rendered_views.push(view.clone());

            Ok(())
        }
    }

    #[test]
    fn advances_application_before_rendering() {
        let mut application = Application::new(12345).unwrap();
        let mut renderer = TestRenderer::default();
        let mut application_loop = ApplicationLoop;

        let initial_x = application.view().active_piece().unwrap().position().x;

        application.press_input(InputAction::MoveLeft).unwrap();

        application_loop
            .tick(&mut application, &mut renderer, Duration::from_millis(17))
            .unwrap();

        let rendered_x = renderer.rendered_views[0]
            .active_piece()
            .unwrap()
            .position()
            .x;

        assert_eq!(rendered_x, initial_x - 1);
    }

    #[test]
    fn renders_even_when_no_simulation_step_occurs() {
        let mut application = Application::new(12345).unwrap();
        let mut renderer = TestRenderer::default();
        let mut application_loop = ApplicationLoop;

        let update = application_loop
            .tick(&mut application, &mut renderer, Duration::from_millis(1))
            .unwrap();

        assert_eq!(update.simulation_steps(), 0);
        assert_eq!(renderer.rendered_views.len(), 1);
    }

    #[test]
    fn renders_after_multiple_simulation_steps() {
        let mut application = Application::new(12345).unwrap();
        let mut renderer = TestRenderer::default();
        let mut application_loop = ApplicationLoop;

        let update = application_loop
            .tick(&mut application, &mut renderer, Duration::from_millis(34))
            .unwrap();

        assert_eq!(update.simulation_steps(), 2);
        assert_eq!(renderer.rendered_views.len(), 1);
    }

    #[test]
    fn propagates_application_command_errors() {
        let mut application = Application::new(12345).unwrap();
        let mut renderer = TestRenderer::default();
        let mut application_loop = ApplicationLoop;

        let piece_id = application
            .session()
            .active_piece()
            .unwrap()
            .piece()
            .piece_id()
            .to_owned();

        application.set_rotation_system(piece_id, RotationSystem::new(vec![]).unwrap());

        application
            .press_input(InputAction::RotateClockwise)
            .unwrap();

        let result =
            application_loop.tick(&mut application, &mut renderer, Duration::from_millis(17));

        assert!(matches!(result, Err(ApplicationLoopError::Update(_))));
        assert!(renderer.rendered_views.is_empty());
    }

    #[test]
    fn propagates_renderer_errors() {
        let mut application = Application::new(12345).unwrap();
        let mut renderer = TestRenderer {
            should_fail: true,
            ..TestRenderer::default()
        };
        let mut application_loop = ApplicationLoop;

        let result =
            application_loop.tick(&mut application, &mut renderer, Duration::from_millis(17));

        assert!(matches!(result, Err(ApplicationLoopError::Render(_))));
    }
}
