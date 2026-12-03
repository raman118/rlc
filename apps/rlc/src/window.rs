use crate::subtitles::{Request, Subtitles};
use crate::ui::{Action, Scene, Ui};
use crate::{
    config::{Config, Recent},
    playlist::Playlist,
};
use anyhow::{Context, Result};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering::Acquire, Arc},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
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
    first_frame_logged: bool,
    ui: Option<Ui>,
    status: String,
    subtitle: Option<usize>,
    exit_at_eof: bool,
    subtitles: Subtitles,
    initial_subtitle: Option<PathBuf>,
    playlist: Playlist,
    config: Config,
    recent: Recent,
    modifiers: ModifiersState,
    repaint_at: Option<Instant>,
}
pub fn run(
    playlist: Result<Playlist>,
    exit_at_eof: bool,
    initial_subtitle: Option<PathBuf>,
    config: Config,
) -> Result<()> {
    let (playlist, status) = match playlist {
        Ok(playlist) => (playlist, String::new()),
        Err(error) => (Playlist::empty(config.repeat), format!("{error:#}")),
    };
    let event_loop = EventLoop::new()?;
    let mut app = App {
        path: PathBuf::new(),
        window: None,
        renderer: None,
        player: None,
        error: None,
        presented: 0,
        last_log: Instant::now(),
        first_frame_logged: false,
        ui: None,
        status,
        subtitle: None,
        exit_at_eof,
        subtitles: Subtitles::new(),
        initial_subtitle,
        playlist,
        config,
        recent: Recent::load(),
        modifiers: ModifiersState::empty(),
        repaint_at: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(e) = app.error {
        return Err(e);
    }
    Ok(())
}
impl App {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let icon = winit::window::Icon::from_rgba(
            include_bytes!("../../../packaging/assets/rlc-32.rgba").to_vec(),
            32,
            32,
        )?;
        let attributes = Window::default_attributes()
            .with_title("RLC")
            .with_window_icon(Some(icon))
            .with_min_inner_size(winit::dpi::LogicalSize::new(360, 320))
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.config.window_width,
                self.config.window_height,
            ));
        #[cfg(target_os = "linux")]
        let attributes = {
            let attributes = winit::platform::wayland::WindowAttributesExtWayland::with_name(
                attributes,
                "io.github.raman118.rlc",
                "RLC",
            );
            winit::platform::x11::WindowAttributesExtX11::with_name(
                attributes,
                "io.github.raman118.rlc",
                "RLC",
            )
        };
        let window = Arc::new(event_loop.create_window(attributes)?);
        let renderer = rlc_video::Renderer::new(window.clone())?;
        let interface = self
            .config
            .interface
            .or(self.recent.interface)
            .unwrap_or_default();
        self.ui = Some(Ui::new(&window, &renderer, interface));
        window.request_redraw();
        self.window = Some(window);
        self.renderer = Some(renderer);
        if !self.playlist.is_empty() {
            let path = self.playlist.current().to_owned();
            if let Err(error) = self.open_media(path) {
                if self.exit_at_eof {
                    return Err(error);
                }
                self.status = error.to_string();
            } else if let Some(path) = self.initial_subtitle.take() {
                self.action(Action::LoadSubtitle(path))?;
            }
        }
        Ok(())
    }
    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let renderer = self.renderer.as_mut().context("renderer not initialized")?;
        let ui = self.ui.as_mut().context("UI not initialized")?;
        let window = self.window.as_ref().context("window not initialized")?;
        let player = self.player.as_ref();
        let overlay = if let Some(player) = player {
            player.check_error()?;
            if let Some(frame) = player.next_video_frame() {
                renderer.upload(&frame)?;
                ui.observe(&frame);
                self.presented += 1;
                if !self.first_frame_logged {
                    tracing::info!("first video frame ready for presentation");
                    self.first_frame_logged = true;
                }
            }
            match self.subtitles.update(
                &ui.context,
                player.position_us(),
                renderer.viewport(),
                window.scale_factor() as f32,
            ) {
                Ok(overlay) => overlay,
                Err(error) => {
                    self.status = error.to_string();
                    self.subtitles.clear();
                    None
                }
            }
        } else {
            None
        };
        let scale = ui.context.pixels_per_point();
        let (x, y, width, height) = renderer.viewport();
        let viewport = egui::Rect::from_min_size(
            egui::pos2(x / scale, y / scale),
            egui::vec2(width / scale, height / scale),
        );
        let previous_interface = ui.interface;
        let (output, actions) = ui.frame(
            window,
            Scene {
                player,
                path: &self.path,
                status: &self.status,
                subtitle: self.subtitle,
                overlay: overlay.as_ref(),
                playlist: &self.playlist,
                recent: &self.recent.entries,
                video: viewport,
            },
        );
        let egui_delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        let player_delay = player.map_or(Duration::MAX, |player| {
            if player.finished() || player.shared().paused.load(Acquire) {
                Duration::from_millis(40)
            } else {
                Duration::from_millis(8)
            }
        });
        let delay = egui_delay.min(player_delay);
        self.repaint_at = Instant::now().checked_add(delay);
        ui.paint(renderer, output)?;
        if previous_interface != ui.interface {
            self.recent.remember_interface(ui.interface);
        }
        let was_idle = player.is_none();
        if was_idle && !actions.is_empty() {
            window.request_redraw();
        }
        for action in actions {
            if let Err(error) = self.action(action) {
                self.status = error.to_string();
            }
        }
        let Some(player) = self.player.as_ref() else {
            return Ok(());
        };
        if self.last_log.elapsed() >= Duration::from_secs(1) {
            let (drift_us, dropped) = player.sync_metrics();
            tracing::info!(
                position_us = player.position_us(),
                drift_us,
                dropped,
                presented = self.presented,
                device_latency_us = player.shared().latency_us.load(Acquire),
                "presentation"
            );
            self.last_log = Instant::now();
        }
        if player.finished()
            && (self.playlist.status().0 + 1 < self.playlist.status().1 || self.playlist.repeat)
        {
            if let Err(error) = self.action(Action::Next) {
                if self.exit_at_eof {
                    return Err(error);
                }
                self.status = error.to_string();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            return Ok(());
        }
        if self.exit_at_eof && player.finished() {
            let (drift_us, dropped) = player.sync_metrics();
            tracing::info!(
                presented = self.presented,
                dropped,
                drift_us,
                "playback reached EOF"
            );
            event_loop.exit();
        }
        Ok(())
    }
    fn action(&mut self, action: Action) -> Result<()> {
        match action {
            Action::ClearRecent => self.recent.clear(),
            Action::DismissStatus => self.status.clear(),
            Action::LoadSubtitle(path) => {
                self.subtitles.request(Request::External(path))?;
                self.subtitle = Some(usize::MAX);
            }
            Action::Open(path) => {
                self.playlist = if path.extension().is_some_and(|s| {
                    s.eq_ignore_ascii_case("m3u") || s.eq_ignore_ascii_case("m3u8")
                }) {
                    Playlist::load(&path, self.config.repeat)?
                } else {
                    Playlist::single(path, self.config.repeat)
                };
                self.open_media(self.playlist.current().to_owned())?;
            }
            Action::Next | Action::Previous => {
                if let Some(path) = self.playlist.advance(matches!(action, Action::Next)) {
                    self.open_media(path)?;
                }
            }
            Action::Playlist(index) => {
                if let Some(path) = self.playlist.select(index) {
                    self.open_media(path)?;
                }
            }
            Action::Fullscreen => {
                if let Some(window) = &self.window {
                    window.set_fullscreen(if window.fullscreen().is_some() {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    });
                }
            }
            Action::Subtitle(index) => {
                self.subtitles.clear();
                self.subtitle = index;
                if let Some(index) = index {
                    self.subtitles
                        .request(Request::Embedded(self.path.clone(), index))?;
                }
            }
            action => {
                if let Some(player) = &self.player {
                    match action {
                        Action::Pause(paused) => player.set_paused(paused),
                        Action::Speed(speed) => player.set_speed(speed),
                        Action::Seek(target) => player.seek(target)?,
                        Action::Volume(volume) => {
                            self.config.volume = volume;
                            player.set_volume(volume);
                        }
                        Action::Audio(index) => player.select_audio(index)?,
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
    fn open_media(&mut self, path: PathBuf) -> Result<()> {
        self.subtitles.clear();
        self.subtitle = None;
        self.player.take();
        if let Some(ui) = &mut self.ui {
            ui.media_changed();
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.clear();
        }
        self.path = path;
        let player = match rlc_player::Player::open(&self.path) {
            Ok(player) => player,
            Err(error) => {
                if let Some(window) = &self.window {
                    window.set_title("RLC");
                }
                return Err(error.into());
            }
        };
        player.set_volume(self.config.volume);
        player.set_paused(self.config.start_paused);
        self.player = Some(player);
        if !self.exit_at_eof {
            self.recent.remember(&self.path);
        }
        self.status.clear();
        self.presented = 0;
        self.first_frame_logged = false;
        if let Some(window) = &self.window {
            window.set_title(&format!("RLC · {}", media_name(&self.path)));
        }
        Ok(())
    }
    fn key(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) -> Result<()> {
        if let Some(ui) = &mut self.ui {
            ui.activity();
            let command = if cfg!(target_os = "macos") {
                self.modifiers.super_key()
            } else {
                self.modifiers.control_key()
            };
            if command && code == KeyCode::KeyO {
                ui.open_picker();
                return Ok(());
            }
            if code == KeyCode::Escape && ui.escape() {
                return Ok(());
            }
            if ui.blocks_playback_shortcuts() {
                return Ok(());
            }
        }
        if code == KeyCode::Escape {
            if self
                .window
                .as_ref()
                .is_some_and(|window| window.fullscreen().is_some())
            {
                return self.action(Action::Fullscreen);
            }
            event_loop.exit();
            return Ok(());
        }
        if code == KeyCode::KeyQ {
            event_loop.exit();
            return Ok(());
        }
        let Some(player) = &self.player else {
            return Ok(());
        };
        match code {
            KeyCode::Space => {
                if player.finished() {
                    player.seek(0)?;
                    player.set_paused(false);
                } else {
                    player.set_paused(!player.shared().paused.load(Acquire));
                }
            }
            KeyCode::ArrowLeft => player.seek(player.position_us().saturating_sub(5_000_000))?,
            KeyCode::ArrowRight => player.seek(player.position_us().saturating_add(5_000_000))?,
            KeyCode::ArrowUp | KeyCode::ArrowDown => self.action(Action::Volume(
                (f32::from_bits(player.shared().volume_bits.load(Acquire))
                    + if code == KeyCode::ArrowUp {
                        0.05
                    } else {
                        -0.05
                    })
                .clamp(0.0, 2.0),
            ))?,
            KeyCode::KeyF => self.action(Action::Fullscreen)?,
            _ => {}
        }
        Ok(())
    }
    fn fail(&mut self, error: anyhow::Error, event_loop: &ActiveEventLoop) {
        self.error.get_or_insert(error);
        event_loop.exit();
    }
}
impl ApplicationHandler for App {
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Drop GPU surfaces while winit still owns the native display connection.
        self.player.take();
        self.subtitles.clear();
        self.ui.take();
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
        let consumed = match (&mut self.ui, &self.window) {
            (Some(ui), Some(window)) => {
                match &event {
                    WindowEvent::CursorMoved { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. } => ui.pointer_activity(),
                    WindowEvent::KeyboardInput { event, .. } => {
                        ui.keyboard_activity(event.physical_key == PhysicalKey::Code(KeyCode::Tab));
                    }
                    WindowEvent::HoveredFile(_) => {
                        ui.file_hover = true;
                        ui.activity();
                    }
                    WindowEvent::HoveredFileCancelled | WindowEvent::DroppedFile(_) => {
                        ui.file_hover = false;
                        ui.activity();
                    }
                    _ => {}
                }
                let response = ui.state.on_window_event(window, &event);
                if response.repaint
                    || matches!(
                        &event,
                        WindowEvent::HoveredFile(_)
                            | WindowEvent::HoveredFileCancelled
                            | WindowEvent::DroppedFile(_)
                    )
                {
                    window.request_redraw();
                }
                response.consumed
            }
            _ => false,
        };
        let result = match event {
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                Ok(())
            }
            WindowEvent::DroppedFile(path) => {
                let sub = path.extension().is_some_and(|s| {
                    ["srt", "ass", "ssa"]
                        .iter()
                        .any(|ext| s.eq_ignore_ascii_case(ext))
                });
                if let Err(error) = self.action(if sub {
                    Action::LoadSubtitle(path)
                } else {
                    Action::Open(path)
                }) {
                    self.status = error.to_string();
                }
                Ok(())
            }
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
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                match event.physical_key {
                    PhysicalKey::Code(code)
                        if !consumed
                            || matches!(code, KeyCode::Escape | KeyCode::KeyF | KeyCode::KeyQ)
                            || (code == KeyCode::KeyO
                                && (self.modifiers.control_key()
                                    || self.modifiers.super_key())) =>
                    {
                        self.key(code, event_loop)
                    }
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.fail(e, event_loop);
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match self.repaint_at {
            Some(deadline) if deadline <= Instant::now() => {
                self.repaint_at = None;
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

fn media_name(path: &std::path::Path) -> std::borrow::Cow<'_, str> {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
}
