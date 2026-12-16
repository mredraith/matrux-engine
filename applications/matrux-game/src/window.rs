use std::error::Error;
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::{Application, KeyboardInput, Renderer, WgpuRenderer, handle_winit_key_event};

/// Runs Matrux Engine inside a native desktop window.
pub fn run_windowed(seed: u64) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let application = Application::new(seed)?;

    let mut handler = WindowApplication {
        application,
        keyboard: KeyboardInput::new(),
        window: None,
        renderer: None,
        last_update: Instant::now(),
    };

    event_loop.run_app(&mut handler)?;

    Ok(())
}

struct WindowApplication {
    application: Application,
    keyboard: KeyboardInput,
    window: Option<Arc<Window>>,
    renderer: Option<WgpuRenderer>,
    last_update: Instant,
}

impl ApplicationHandler for WindowApplication {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Matrux Engine")
            .with_inner_size(LogicalSize::new(640.0, 720.0));

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                tracing::error!(error = %error, "Failed to create window");
                event_loop.exit();
                return;
            }
        };

        let renderer = match pollster::block_on(WgpuRenderer::new(window.clone())) {
            Ok(renderer) => renderer,
            Err(error) => {
                tracing::error!(error = %error, "Failed to initialize graphics");
                event_loop.exit();
                return;
            }
        };

        self.last_update = Instant::now();
        self.renderer = Some(renderer);
        self.window = Some(window);

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().map(|window| window.id()) != Some(window_id) {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                tracing::info!("Window close requested");
            }

            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
            }

            WindowEvent::Focused(false) => {
                self.keyboard.clear(&mut self.application);
                self.last_update = Instant::now();
            }

            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                if let Err(error) =
                    handle_winit_key_event(&mut self.application, &mut self.keyboard, &event)
                {
                    tracing::error!(error = %error, "Keyboard input failed");
                    event_loop.exit();
                }
            }

            WindowEvent::RedrawRequested => {
                let Some(renderer) = &mut self.renderer else {
                    return;
                };

                let view = self.application.view();

                if let Err(error) = renderer.render(&view) {
                    tracing::error!(error = %error, "Rendering failed");
                    event_loop.exit();
                }
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        let elapsed = now
            .saturating_duration_since(self.last_update)
            .as_millis()
            .min(u64::MAX as u128) as u64;

        self.last_update = now;

        if let Err(error) = self.application.advance(elapsed) {
            tracing::error!(error = %error, "Application update failed");
            event_loop.exit();
            return;
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
