use anyhow::Result;
use rlc_core::StreamKind;
use std::{path::PathBuf, sync::atomic::Ordering::Acquire};
use winit::window::Window;

pub enum Action {
    Open(PathBuf),
    Pause(bool),
    Seek(i64),
    Volume(f32),
    Audio(usize),
    Subtitle(Option<usize>),
    Fullscreen,
    Next,
    Previous,
    LoadSubtitle(PathBuf),
}
pub struct Ui {
    pub context: egui::Context,
    pub state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    path: String,
    seek_drag: Option<f64>,
}
impl Ui {
    pub fn new(window: &Window, video: &rlc_video::Renderer) -> Self {
        let context = egui::Context::default();
        context.set_visuals(egui::Visuals::dark());
        let state = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let renderer =
            egui_wgpu::Renderer::new(&video.device, video.config.format, Default::default());
        Self {
            context,
            state,
            renderer,
            path: String::new(),
            seek_drag: None,
        }
    }
    pub fn frame(
        &mut self,
        window: &Window,
        player: Option<&rlc_player::Player>,
        status: &str,
        subtitle: Option<usize>,
        overlay: Option<&crate::subtitles::Overlay>,
        playlist: (usize, usize),
    ) -> (egui::FullOutput, Vec<Action>) {
        let input = self.state.take_egui_input(window);
        let mut actions = Vec::new();
        let output = self.context.run_ui(input, |root_ui| {
            if let Some(overlay) = overlay {
                root_ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(
                        egui::Order::Background,
                        egui::Id::unique("subtitle raster"),
                    ))
                    .image(
                        overlay.texture,
                        overlay.rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
            }
            egui::Panel::top("open").show(root_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("rlc");
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.path)
                            .hint_text("File path — or drop a media file here")
                            .desired_width(440.0),
                    );
                    let open = ui.button("Open").clicked()
                        || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if open && !self.path.trim().is_empty() {
                        actions.push(Action::Open(PathBuf::from(self.path.trim())));
                    }
                    if ui.button("Load subtitles").clicked() && !self.path.trim().is_empty() {
                        actions.push(Action::LoadSubtitle(PathBuf::from(self.path.trim())));
                    }
                    if ui.button("Fullscreen").clicked() {
                        actions.push(Action::Fullscreen);
                    }
                });
                if !status.is_empty() {
                    ui.label(egui::RichText::new(status).color(egui::Color32::LIGHT_RED));
                }
            });
            egui::Panel::bottom("controls").show(root_ui, |ui| {
                let Some(player) = player else {
                    ui.label("Open a local audio or video file to begin.");
                    return;
                };
                let position = player.position_us();
                let mut seek = self.seek_drag.unwrap_or(position as f64 / 1_000_000.0);
                if let Some(duration) = player.duration_us.filter(|d| *d > 0) {
                    let response = ui
                        .scope(|ui| {
                            ui.spacing_mut().slider_width =
                                (ui.available_width() - 160.0).max(100.0);
                            ui.add(
                                egui::Slider::new(&mut seek, 0.0..=duration as f64 / 1_000_000.0)
                                    .show_value(false)
                                    .text(format!("{} / {}", time(position), time(duration))),
                            )
                        })
                        .inner;
                    if response.dragged() {
                        self.seek_drag = Some(seek);
                    }
                    if response.drag_stopped() || (response.changed() && !response.dragged()) {
                        actions.push(Action::Seek((seek * 1_000_000.0) as i64));
                        self.seek_drag = None;
                    }
                } else {
                    ui.label(time(position));
                }
                ui.horizontal(|ui| {
                    if playlist.1 > 1 {
                        if ui.button("Previous").clicked() {
                            actions.push(Action::Previous);
                        }
                        ui.label(format!("{}/{}", playlist.0 + 1, playlist.1));
                        if ui.button("Next").clicked() {
                            actions.push(Action::Next);
                        }
                    }
                    let paused = player.shared().paused.load(Acquire);
                    if ui
                        .button(if player.finished() {
                            "Replay"
                        } else if paused {
                            "Play"
                        } else {
                            "Pause"
                        })
                        .clicked()
                    {
                        if player.finished() {
                            actions.push(Action::Seek(0));
                        }
                        actions.push(Action::Pause(!paused && !player.finished()));
                    }
                    let mut volume = f32::from_bits(player.shared().volume_bits.load(Acquire));
                    if ui
                        .add(egui::Slider::new(&mut volume, 0.0..=2.0).text("Volume"))
                        .changed()
                    {
                        actions.push(Action::Volume(volume));
                    }
                    let mut audio = player.selected_audio();
                    egui::ComboBox::from_id_salt("audio")
                        .selected_text(audio.map_or("No audio".into(), |i| format!("Audio #{i}")))
                        .show_ui(ui, |ui| {
                            for stream in player
                                .streams
                                .iter()
                                .filter(|s| s.kind == StreamKind::Audio)
                            {
                                ui.selectable_value(
                                    &mut audio,
                                    Some(stream.index),
                                    format!(
                                        "#{} {} {}",
                                        stream.index,
                                        stream.codec,
                                        stream.language.as_deref().unwrap_or("")
                                    ),
                                );
                            }
                        });
                    if audio != player.selected_audio() {
                        if let Some(index) = audio {
                            actions.push(Action::Audio(index));
                        }
                    }
                    let mut selected = subtitle;
                    egui::ComboBox::from_id_salt("subtitle")
                        .selected_text(selected.map_or("Subtitles off".into(), |i| {
                            if i == usize::MAX {
                                "External subtitles".into()
                            } else {
                                format!("Subtitle #{i}")
                            }
                        }))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, None, "Off");
                            if subtitle == Some(usize::MAX) {
                                ui.selectable_value(&mut selected, Some(usize::MAX), "External");
                            }
                            for stream in player
                                .streams
                                .iter()
                                .filter(|s| s.kind == StreamKind::Subtitle)
                            {
                                ui.selectable_value(
                                    &mut selected,
                                    Some(stream.index),
                                    format!(
                                        "#{} {} {}",
                                        stream.index,
                                        stream.codec,
                                        stream.language.as_deref().unwrap_or("")
                                    ),
                                );
                            }
                        });
                    if selected != subtitle {
                        actions.push(Action::Subtitle(selected));
                    }
                    ui.label(format!("{:?}", player.state()));
                });
            });
        });
        self.state
            .handle_platform_output(window, output.platform_output.clone());
        (output, actions)
    }
    pub fn paint(
        &mut self,
        video: &mut rlc_video::Renderer,
        mut output: egui::FullOutput,
    ) -> Result<()> {
        let frame = match video.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                video.resize(video.config.width, video.config.height);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(())
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(anyhow::anyhow!("surface validation failed"))
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [video.config.width, video.config.height],
            pixels_per_point: output.pixels_per_point,
        };
        for (id, deltas) in std::mem::take(&mut output.textures_delta.set) {
            for delta in deltas {
                self.renderer
                    .update_texture(&video.device, &video.queue, id, &delta);
            }
        }
        let mut encoder = video.device.create_command_encoder(&Default::default());
        let buffers = self.renderer.update_buffers(
            &video.device,
            &video.queue,
            &mut encoder,
            &jobs,
            &descriptor,
        );
        video.render_video(&mut encoder, &view);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("controls"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.renderer
                .render(&mut pass.forget_lifetime(), &jobs, &descriptor);
        }
        video
            .queue
            .submit(buffers.into_iter().chain([encoder.finish()]));
        video.queue.present(frame);
        for id in std::mem::take(&mut output.textures_delta.free) {
            self.renderer.free_texture(&id);
        }
        Ok(())
    }
}
fn time(us: i64) -> String {
    let secs = us.max(0) / 1_000_000;
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
