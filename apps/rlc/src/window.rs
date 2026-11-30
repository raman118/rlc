use anyhow::{Context, Result};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering::Acquire, Arc},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

struct App {
    path: PathBuf,
    window: Option<Arc<Window>>,
    renderer: Option<rlc_video::Renderer>,
    player: Option<rlc_player::Player>,
    error: Option<anyhow::Error>,
    presented: u64,
    last_log: Instant,
}
pub fn run(path: &Path) -> Result<()> {
    let event_loop = EventLoop::new()?;
    let mut app = App {
        path: path.to_owned(),
        window: None,
        renderer: None,
        player: None,
        error: None,
        presented: 0,
        last_log: Instant::now(),
    };
    event_loop.run_app(&mut app)?;
    if let Some(e) = app.error {
        return Err(e);
    }
    Ok(())
}
impl App {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("rlc")
                    .with_inner_size(winit::dpi::LogicalSize::new(960, 540)),
            )?,
        );
        let renderer = rlc_video::Renderer::new(window.clone())?;
        let player = rlc_player::Player::open(&self.path)?;
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.player = Some(player);
        Ok(())
    }
    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let player = self.player.as_ref().context("player not initialized")?;
        player.check_error()?;
        let renderer = self.renderer.as_mut().context("renderer not initialized")?;
        if let Some(frame) = player.next_video_frame() {
            renderer.upload(&frame)?;
            self.presented += 1;
        }
        renderer.present()?;
        if self.last_log.elapsed() >= Duration::from_secs(1) {
            let (drift_us, dropped) = player.sync_metrics();
            tracing::info!(
                position_us = player.position_us(),
                drift_us,
                dropped,
                presented = self.presented,
                "presentation"
            );
            self.last_log = Instant::now();
        }
        if player.finished() {
            tracing::info!(presented = self.presented, "playback reached EOF");
            event_loop.exit();
        }
        Ok(())
    }
    fn key(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) -> Result<()> {
        let Some(player) = &self.player else {
            return Ok(());
        };
        match code {
            KeyCode::Escape | KeyCode::KeyQ => event_loop.exit(),
            KeyCode::Space => player.set_paused(!player.shared().paused.load(Acquire)),
            KeyCode::ArrowLeft => player.seek(player.position_us().saturating_sub(5_000_000))?,
            KeyCode::ArrowRight => player.seek(player.position_us().saturating_add(5_000_000))?,
            KeyCode::ArrowUp | KeyCode::ArrowDown => player.set_volume(
                f32::from_bits(player.shared().volume_bits.load(Acquire))
                    + if code == KeyCode::ArrowUp {
                        0.05
                    } else {
                        -0.05
                    },
            ),
            KeyCode::KeyF => {
                if let Some(window) = &self.window {
                    window.set_fullscreen(if window.fullscreen().is_some() {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn fail(&mut self, error: anyhow::Error, event_loop: &ActiveEventLoop) {
        self.error = Some(error);
        event_loop.exit();
    }
}
impl ApplicationHandler for App {
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Drop GPU surfaces while winit still owns the native display connection.
        self.player.take();
        self.renderer.take();
        self.window.take();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(e) = self.start(event_loop) {
                self.fail(e, event_loop);
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let result = match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                Ok(())
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                Ok(())
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.key(code, event_loop)
                } else {
                    Ok(())
                }
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.fail(e, event_loop);
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(8),
        ));
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
