use crate::{
    config::{Appearance, Interface},
    glass::{self, Backdrop, Material, SurfaceKind},
    icons::Icon,
    playlist::Playlist,
    subtitles::Overlay,
};
use anyhow::Result;
use egui::{
    pos2, vec2, Align2, Color32, Context, FontId, Frame, Id, Rect, Response, RichText, Sense,
    Stroke, StrokeKind,
};
use rlc_core::{StreamInfo, StreamKind, VideoFrame};
use rlc_player::Player;
use std::{
    path::{Path, PathBuf},
    sync::atomic::Ordering::Acquire,
    time::{Duration, Instant},
};
use winit::window::{Theme, Window};

const WINDOW_INSET: f32 = 16.0;
const DOCK_MAX_WIDTH: f32 = 688.0;
const DOCK_COMPACT_WIDTH: f32 = 512.0;

fn dock_size(screen: Rect) -> egui::Vec2 {
    let width = (screen.width() - 2.0 * WINDOW_INSET).min(DOCK_MAX_WIDTH);
    vec2(
        width,
        if width < DOCK_COMPACT_WIDTH {
            123.0
        } else {
            92.0
        },
    )
}

pub enum Action {
    Open(PathBuf),
    Pause(bool),
    Seek(i64),
    Volume(f32),
    Speed(f32),
    Audio(usize),
    Subtitle(Option<usize>),
    Fullscreen,
    Next,
    Previous,
    Playlist(usize),
    LoadSubtitle(PathBuf),
    ClearRecent,
    DismissStatus,
}

pub struct Scene<'a> {
    pub player: Option<&'a Player>,
    pub path: &'a Path,
    pub status: &'a str,
    pub subtitle: Option<usize>,
    pub overlay: Option<&'a Overlay>,
    pub playlist: &'a Playlist,
    pub recent: &'a [PathBuf],
    pub video: Rect,
}

#[derive(Clone, Copy)]
enum Dialog {
    OpenMedia,
    OpenSubtitle,
    Settings,
}

struct Browser {
    directory: PathBuf,
    entries: Vec<(PathBuf, bool)>,
    path: String,
    focus: bool,
}
impl Default for Browser {
    fn default() -> Self {
        let mut browser = Self {
            directory: PathBuf::new(),
            entries: Vec::new(),
            path: String::new(),
            focus: false,
        };
        let directory = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_default();
        browser.go(directory);
        browser
    }
}
impl Browser {
    fn go(&mut self, directory: PathBuf) {
        self.entries.clear();
        self.directory = directory;
        if let Ok(entries) = std::fs::read_dir(&self.directory) {
            self.entries
                .extend(entries.take(1024).flatten().filter_map(|entry| {
                    let path = entry.path();
                    if name(&path).starts_with('.') {
                        return None;
                    }
                    let kind = entry.file_type().ok()?;
                    let folder = kind.is_dir() || (kind.is_symlink() && path.is_dir());
                    (folder || kind.is_file() || kind.is_symlink()).then_some((path, folder))
                }));
            self.entries
                .sort_unstable_by(|(a, dir_a), (b, dir_b)| dir_b.cmp(dir_a).then_with(|| a.cmp(b)));
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    light: bool,
    solid: bool,
    high_contrast: bool,
    motion: bool,
    keyboard_navigation: bool,
    text: Color32,
    muted: Color32,
    accent: Color32,
}
impl Palette {
    fn new(settings: Interface, system: Option<Theme>) -> Self {
        let light = match settings.appearance {
            Appearance::System => system == Some(Theme::Light),
            Appearance::Light => true,
            Appearance::Dark => false,
        };
        let high_contrast = settings.high_contrast;
        let (text, muted, accent) = match (light, high_contrast) {
            (true, true) => (Color32::BLACK, Color32::BLACK, Color32::from_rgb(0, 62, 90)),
            (true, false) => (
                Color32::from_rgb(15, 31, 46),
                Color32::from_rgb(42, 62, 77),
                Color32::from_rgb(0, 82, 110),
            ),
            (false, true) => (
                Color32::WHITE,
                Color32::WHITE,
                Color32::from_rgb(161, 242, 255),
            ),
            (false, false) => (
                Color32::from_rgb(241, 249, 255),
                Color32::from_rgb(177, 199, 213),
                Color32::from_rgb(128, 232, 246),
            ),
        };
        Self {
            light,
            solid: settings.reduce_transparency || high_contrast,
            high_contrast,
            motion: !settings.reduce_motion,
            keyboard_navigation: false,
            text,
            muted,
            accent,
        }
    }

    fn action_ink(self) -> Color32 {
        if self.light {
            Color32::WHITE
        } else {
            Color32::from_rgb(10, 31, 43)
        }
    }

    fn accent_hover(self) -> Color32 {
        if self.light {
            Color32::from_rgb(0, 97, 125)
        } else {
            Color32::from_rgb(174, 242, 250)
        }
    }

    fn divider(self) -> Stroke {
        Stroke::new(
            1.0,
            self.muted
                .gamma_multiply(if self.high_contrast { 0.82 } else { 0.24 }),
        )
    }

    fn material(self, radius: f32, kind: SurfaceKind) -> Material {
        Material {
            radius,
            kind,
            light: self.light,
            solid: self.solid,
            high_contrast: self.high_contrast,
        }
    }

    fn install(self, context: &Context) {
        context.set_theme(if self.light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        });
        let mut visuals = if self.light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        let solid = if self.light {
            Color32::from_rgb(229, 243, 249)
        } else {
            Color32::from_rgb(20, 35, 49)
        };
        visuals.window_fill = solid;
        visuals.panel_fill = solid;
        visuals.override_text_color = Some(self.text);
        visuals.selection.bg_fill = self.accent.gamma_multiply(0.3);
        visuals.selection.stroke = Stroke::new(2.0, self.accent);
        visuals.widgets.noninteractive.fg_stroke.color = self.muted;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.fg_stroke.color = self.text;
            widget.bg_fill = solid;
            widget.weak_bg_fill = solid;
            widget.corner_radius = 9.0.into();
        }
        visuals.widgets.inactive.bg_stroke = Stroke::new(
            1.0,
            if self.light {
                Color32::from_rgb(100, 128, 145)
            } else {
                Color32::from_rgb(116, 144, 163)
            },
        );
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.active.bg_stroke = Stroke::new(2.0, self.accent);
        context.set_visuals(visuals);
        context.global_style_mut(|style| {
            style.animation_time = if self.motion { 0.16 } else { 0.0 };
            style.spacing.item_spacing = vec2(8.0, 6.0);
            style.spacing.interact_size.y = 32.0;
            style.spacing.button_padding = vec2(11.0, 6.0);
            style.interaction.tooltip_delay = 0.50;
        });
    }

    fn animate(
        self,
        ctx: &Context,
        id: impl std::hash::Hash + std::fmt::Debug,
        visible: bool,
        seconds: f32,
    ) -> f32 {
        if !self.motion {
            return f32::from(visible);
        }
        ctx.animate_bool_with_time_and_easing(Id::unique(id), visible, seconds, |t| {
            // Normalized critically damped spring response.
            (1.0 - (1.0 + 8.0 * t) * (-8.0 * t).exp()) / (1.0 - 9.0 * (-8.0_f32).exp())
        })
        .clamp(0.0, 1.0)
    }
}

pub struct Ui {
    pub context: Context,
    pub state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    pub interface: Interface,
    pub backdrop: Backdrop,
    last_activity: Instant,
    keyboard_navigation: bool,
    pub file_hover: bool,
    controls: bool,
    dialog: Option<Dialog>,
    closing_dialog: Option<Dialog>,
    dialog_trigger: Option<Id>,
    focus_dialog: bool,
    browser: Option<Browser>,
    playlist_open: bool,
    playlist_trigger: Option<Id>,
    seek_drag: Option<f64>,
    last_theme: Option<(Interface, Option<Theme>)>,
    muted_volume: Option<f32>,
}

impl Ui {
    pub fn new(window: &Window, video: &rlc_video::Renderer, interface: Interface) -> Self {
        let context = Context::default();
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
            interface,
            backdrop: Backdrop::default(),
            last_activity: Instant::now(),
            keyboard_navigation: false,
            file_hover: false,
            controls: true,
            dialog: None,
            closing_dialog: None,
            dialog_trigger: None,
            focus_dialog: false,
            browser: None,
            playlist_open: false,
            playlist_trigger: None,
            seek_drag: None,
            last_theme: None,
            muted_volume: None,
        }
    }

    pub fn activity(&mut self) {
        self.last_activity = Instant::now();
    }

    pub fn blocks_playback_shortcuts(&self) -> bool {
        self.dialog.is_some() || self.context.any_popup_open()
    }

    pub fn pointer_activity(&mut self) {
        self.keyboard_navigation = false;
        self.activity();
    }

    pub fn keyboard_activity(&mut self, tab: bool) {
        self.keyboard_navigation |= tab;
        self.activity();
    }

    pub fn observe(&mut self, frame: &VideoFrame) {
        self.backdrop.observe(
            &self.context,
            frame,
            (self.controls || self.dialog.is_some() || self.playlist_open)
                && !self.interface.reduce_transparency
                && !self.interface.high_contrast,
        );
    }

    pub fn media_changed(&mut self) {
        self.backdrop.clear();
        self.seek_drag = None;
        self.activity();
    }

    pub fn open_picker(&mut self) {
        let trigger = self.context.memory(|memory| memory.focused());
        self.show_dialog(Dialog::OpenMedia, trigger);
    }

    pub fn escape(&mut self) -> bool {
        if self.dialog.is_some() {
            self.close_dialog();
            true
        } else if self.context.any_popup_open() {
            // egui receives the key first and closes the menu during the next frame.
            true
        } else {
            let was_open = self.playlist_open;
            self.close_playlist();
            was_open
        }
    }

    fn close_playlist(&mut self) {
        self.playlist_open = false;
        if let Some(trigger) = self.playlist_trigger.take() {
            self.context
                .memory_mut(|memory| memory.request_focus(trigger));
            self.context.request_repaint();
        }
    }

    fn show_dialog(&mut self, dialog: Dialog, trigger: Option<Id>) {
        if self.dialog.is_none() && self.closing_dialog.is_none() {
            self.dialog_trigger = trigger;
        }
        if matches!(dialog, Dialog::OpenMedia | Dialog::OpenSubtitle) {
            let browser = self.browser.get_or_insert_with(Browser::default);
            browser.path.clear();
            browser.focus = true;
        }
        self.dialog = Some(dialog);
        self.closing_dialog = None;
        self.focus_dialog = true;
        self.activity();
    }

    fn close_dialog(&mut self) {
        self.closing_dialog = self.dialog.take();
        self.activity();
    }

    pub fn frame(&mut self, window: &Window, scene: Scene<'_>) -> (egui::FullOutput, Vec<Action>) {
        let theme = window.theme();
        let mut palette = Palette::new(self.interface, theme);
        palette.keyboard_navigation = self.keyboard_navigation;
        if self.last_theme != Some((self.interface, theme)) {
            palette.install(&self.context);
            self.last_theme = Some((self.interface, theme));
        }
        let input = self.state.take_egui_input(window);
        let mut actions = Vec::new();
        let context = self.context.clone();
        let output = context.run_ui(input, |root| {
            let screen = root.max_rect();
            let is_playing = scene
                .player
                .is_some_and(|player| !player.finished() && !player.shared().paused.load(Acquire));
            self.controls = !is_playing
                || self.last_activity.elapsed() < Duration::from_millis(2500)
                || self.dialog.is_some()
                || self.playlist_open
                || !scene.status.is_empty()
                || context.any_popup_open()
                || context.egui_is_using_pointer()
                || (self.keyboard_navigation && context.egui_wants_keyboard_input());
            let visibility = palette.animate(&context, "controls reveal", self.controls, 0.24);
            if !self.controls && visibility < 0.01 && window.fullscreen().is_some() {
                context.set_cursor_icon(egui::CursorIcon::None);
            }
            if scene.player.is_none_or(|player| !player.has_video) {
                glass::paint_welcome(root.painter(), screen, palette.light, palette.solid);
            }
            if let Some(overlay) = scene.overlay {
                let clearance = dock_size(screen).y + WINDOW_INSET + 12.0;
                let bottom = (screen.bottom() - clearance - overlay.rect.bottom())
                    .clamp((screen.top() + 56.0 - overlay.rect.top()).min(0.0), 0.0)
                    * visibility;
                root.painter().image(
                    overlay.texture,
                    overlay.rect.translate(vec2(0.0, bottom)),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            if scene.player.is_none() {
                self.welcome(&context, screen, &scene, palette, &mut actions);
            } else if scene.player.is_some_and(|player| !player.has_video) {
                self.audio_stage(&context, screen, scene.path, palette);
            }
            if visibility > 0.01 {
                self.header(&context, screen, &scene, palette, visibility);
                if let Some(player) = scene.player {
                    self.transport(
                        &context,
                        screen,
                        player,
                        &scene,
                        palette,
                        visibility,
                        window.fullscreen().is_some(),
                        &mut actions,
                    );
                }
            }
            self.playlist(&context, screen, &scene, palette, &mut actions);
            if !scene.status.is_empty() {
                let width = (screen.width() - 32.0).min(540.0);
                egui::Area::new(Id::unique("status"))
                    .fixed_pos(pos2(screen.center().x - width * 0.5, screen.top() + 76.0))
                    .show(&context, |ui| {
                        let rect = surface(
                            ui,
                            &self.backdrop,
                            scene.video,
                            palette,
                            vec2(width, 48.0),
                            14.0,
                            SurfaceKind::Reading,
                        );
                        ui.put(
                            Rect::from_min_max(
                                rect.min + vec2(14.0, 5.0),
                                rect.max - vec2(48.0, 5.0),
                            ),
                            egui::Label::new(RichText::new(scene.status).color(palette.text))
                                .truncate(),
                        )
                        .on_hover_text(scene.status);
                        if icon_at(
                            ui,
                            pos2(rect.right() - 24.0, rect.center().y),
                            Icon::Close,
                            "Dismiss message",
                            palette,
                            false,
                        )
                        .clicked()
                        {
                            actions.push(Action::DismissStatus);
                        }
                    });
            }
            self.dialog(&context, screen, &scene, palette, &mut actions);
            if self.file_hover {
                let painter = context.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    Id::unique("file drop target"),
                ));
                let highlight = screen.shrink(9.0);
                painter.rect_stroke(
                    highlight,
                    22.0,
                    Stroke::new(2.0, palette.accent),
                    StrokeKind::Inside,
                );
                let target = Rect::from_center_size(screen.center(), vec2(196.0, 54.0));
                self.backdrop.paint(
                    &painter,
                    target,
                    scene.video,
                    palette.material(17.0, SurfaceKind::Reading),
                );
                painter.text(
                    target.center(),
                    Align2::CENTER_CENTER,
                    "Drop to open",
                    FontId::proportional(16.0),
                    palette.text,
                );
            }
        });
        self.state
            .handle_platform_output(window, output.platform_output.clone());
        (output, actions)
    }

    fn header(
        &mut self,
        ctx: &Context,
        screen: Rect,
        scene: &Scene<'_>,
        palette: Palette,
        visibility: f32,
    ) {
        let x = screen.left() + WINDOW_INSET;
        let y = screen.top() + WINDOW_INSET - (1.0 - visibility) * 6.0;
        if scene.player.is_some() {
            let title = name(scene.path);
            let font = FontId::proportional(13.0);
            let measured = ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(title.to_string(), font.clone(), palette.text)
                    .size()
                    .x
            });
            let width = (measured + 57.0).min((screen.width() - 175.0).max(80.0));
            egui::Area::new(Id::unique("playing title"))
                .fixed_pos(pos2(x, y))
                .show(ctx, |ui| {
                    ui.set_opacity(visibility);
                    let rect = surface(
                        ui,
                        &self.backdrop,
                        scene.video,
                        palette,
                        vec2(width, 44.0),
                        17.0,
                        SurfaceKind::Overlay,
                    );
                    brand(
                        ui.painter(),
                        pos2(rect.left() + 22.0, rect.center().y),
                        11.0,
                        palette,
                    );
                    let content = Rect::from_min_max(
                        pos2(rect.left() + 42.0, rect.top()),
                        pos2(rect.right() - 12.0, rect.bottom()),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(content)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(title.as_ref()).font(font))
                                    .truncate(),
                            )
                            .on_hover_text(title.as_ref());
                        },
                    );
                });
        }
        let width = if scene.playlist.is_empty() {
            54.0
        } else {
            130.0
        };
        egui::Area::new(Id::unique("window actions"))
            .fixed_pos(pos2(screen.right() - width - 16.0, y))
            .show(ctx, |ui| {
                ui.set_opacity(visibility);
                let rect = surface(
                    ui,
                    &self.backdrop,
                    scene.video,
                    palette,
                    vec2(width, 44.0),
                    17.0,
                    SurfaceKind::Overlay,
                );
                let center = rect.center();
                if !scene.playlist.is_empty() {
                    let open = icon_at(
                        ui,
                        center - vec2(40.0, 0.0),
                        Icon::Open,
                        "Open file",
                        palette,
                        false,
                    );
                    if open.clicked() {
                        self.show_dialog(Dialog::OpenMedia, Some(open.id));
                    }
                    let playlist = icon_at(
                        ui,
                        center,
                        Icon::Playlist,
                        "Playlist",
                        palette,
                        self.playlist_open,
                    );
                    if playlist.clicked() {
                        if self.playlist_open {
                            self.close_playlist();
                        } else {
                            self.playlist_open = true;
                            self.playlist_trigger = Some(playlist.id);
                        }
                    }
                }
                let settings =
                    center + vec2(if scene.playlist.is_empty() { 0.0 } else { 40.0 }, 0.0);
                let settings = icon_at(ui, settings, Icon::Settings, "Settings", palette, false);
                if settings.clicked() {
                    self.show_dialog(Dialog::Settings, Some(settings.id));
                }
            });
    }

    fn welcome(
        &mut self,
        ctx: &Context,
        screen: Rect,
        scene: &Scene<'_>,
        palette: Palette,
        actions: &mut Vec<Action>,
    ) {
        let wide = screen.width() >= 640.0;
        let short = screen.height() < 390.0;
        let inset = if wide {
            (screen.width() * 0.092).clamp(36.0, 118.0)
        } else {
            24.0
        };
        let width = if wide {
            (screen.width() * 0.37).min(376.0)
        } else {
            (screen.width() - 2.0 * inset).min(360.0)
        };
        let top = if short {
            56.0
        } else if scene.recent.is_empty() {
            (screen.height() * 0.32).clamp(88.0, 290.0)
        } else {
            (screen.height() * 0.19).clamp(72.0, 165.0)
        };
        egui::Area::new(Id::unique("welcome"))
            .fixed_pos(screen.min + vec2(inset, top))
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                    brand(ui.painter(), rect.center(), 15.0, palette);
                    ui.label(RichText::new("RLC").size(17.0).strong());
                });
                ui.add_space(if short { 8.0 } else { 24.0 });
                ui.label(
                    RichText::new("Play your media")
                        .size(if short { 28.0 } else { 39.0 })
                        .strong(),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Drop a video or audio file to play it.")
                        .size(if short { 13.0 } else { 15.0 })
                        .color(palette.muted),
                );
                ui.add_space(if short { 12.0 } else { 20.0 });
                let ink = palette.action_ink();
                let open = ui
                    .scope(|ui| {
                        let visuals = ui.visuals_mut();
                        for (widget, fill) in [
                            (&mut visuals.widgets.inactive, palette.accent),
                            (&mut visuals.widgets.hovered, palette.accent_hover()),
                            (&mut visuals.widgets.active, palette.accent),
                            (&mut visuals.widgets.open, palette.accent),
                        ] {
                            widget.weak_bg_fill = fill;
                            widget.bg_stroke = Stroke::NONE;
                        }
                        ui.add(
                            egui::Button::new(
                                RichText::new("Open file…").size(14.0).color(ink).strong(),
                            )
                            .shortcut_text(
                                RichText::new(if cfg!(target_os = "macos") {
                                    "Cmd+O"
                                } else {
                                    "Ctrl+O"
                                })
                                .size(12.0)
                                .color(ink),
                            )
                            .corner_radius(12.0)
                            .min_size(vec2(154.0, 42.0)),
                        )
                    })
                    .inner
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                focus_ring(ui, &open, palette, 12.0);
                if open.clicked() {
                    self.show_dialog(Dialog::OpenMedia, Some(open.id));
                }
                let gap = if short { 15.0 } else { 32.0 };
                let rows = ((screen.bottom() - ui.cursor().top() - gap - 36.0) / 39.0)
                    .floor()
                    .clamp(0.0, 4.0) as usize;
                if rows > 0 && !scene.recent.is_empty() {
                    ui.add_space(gap);
                    ui.label(RichText::new("Recently played").size(14.0).strong());
                    ui.add_space(7.0);
                    for entry in scene.recent.iter().take(rows) {
                        let title = entry
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .map_or_else(|| name(entry), std::borrow::Cow::Borrowed);
                        let format = entry.extension().and_then(|ext| ext.to_str()).unwrap_or("");
                        let response = media_row(
                            ui,
                            &title,
                            &format.to_ascii_uppercase(),
                            vec2(width, 38.0),
                            false,
                            palette,
                        );
                        if response
                            .on_hover_text(entry.display().to_string())
                            .clicked()
                        {
                            actions.push(Action::Open(entry.clone()));
                        }
                    }
                }
            });
    }

    fn audio_stage(&self, ctx: &Context, screen: Rect, path: &Path, palette: Palette) {
        egui::Area::new(Id::unique("audio stage"))
            .anchor(Align2::CENTER_CENTER, vec2(0.0, -25.0))
            .show(ctx, |ui| {
                ui.set_width(screen.width().min(500.0) - 30.0);
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(74.0, 74.0), Sense::hover());
                    brand(ui.painter(), rect.center(), 36.0, palette);
                    ui.add_space(11.0);
                    ui.add(
                        egui::Label::new(RichText::new(name(path)).strong().size(25.0)).truncate(),
                    );
                });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn transport(
        &mut self,
        ctx: &Context,
        screen: Rect,
        player: &Player,
        scene: &Scene<'_>,
        palette: Palette,
        visibility: f32,
        fullscreen: bool,
        actions: &mut Vec<Action>,
    ) {
        let size = dock_size(screen);
        let compact = size.x < DOCK_COMPACT_WIDTH;
        let y = screen.bottom() - size.y - WINDOW_INSET + (1.0 - visibility) * 8.0;
        egui::Area::new(Id::unique("transport"))
            .fixed_pos(pos2(screen.center().x - size.x * 0.5, y))
            .show(ctx, |ui| {
                ui.set_opacity(visibility);
                let rect = surface(
                    ui,
                    &self.backdrop,
                    scene.video,
                    palette,
                    size,
                    23.0,
                    SurfaceKind::Overlay,
                );
                self.timeline(ui, rect, player, palette, actions);
                let y = rect.top() + if compact { 58.0 } else { 63.0 };
                let center = pos2(rect.center().x, y);
                let position = player.position_us();
                let paused = player.shared().paused.load(Acquire);
                let finished = player.finished();
                if icon_at(
                    ui,
                    center - vec2(46.0, 0.0),
                    Icon::Back,
                    "Back 5 seconds",
                    palette,
                    false,
                )
                .clicked()
                {
                    actions.push(Action::Seek(position.saturating_sub(5_000_000)));
                }
                let (icon, label) = if finished {
                    (Icon::Replay, "Replay")
                } else if paused {
                    (Icon::Play, "Play")
                } else {
                    (Icon::Pause, "Pause")
                };
                if icon_at(ui, center, icon, label, palette, true).clicked() {
                    if finished {
                        actions.push(Action::Seek(0));
                    }
                    actions.push(Action::Pause(!paused && !finished));
                }
                if icon_at(
                    ui,
                    center + vec2(46.0, 0.0),
                    Icon::Ahead,
                    "Forward 5 seconds",
                    palette,
                    false,
                )
                .clicked()
                {
                    actions.push(Action::Seek(position.saturating_add(5_000_000)));
                }
                let side_y = if compact { rect.bottom() - 22.0 } else { y };
                self.volume(
                    ui,
                    pos2(rect.left() + 32.0, side_y),
                    size.x,
                    player,
                    palette,
                    actions,
                );
                let mut x = rect.right() - 28.0;
                let (icon, label) = if fullscreen {
                    (Icon::Windowed, "Exit fullscreen")
                } else {
                    (Icon::Fullscreen, "Fullscreen")
                };
                if icon_at(ui, pos2(x, side_y), icon, label, palette, false).clicked() {
                    actions.push(Action::Fullscreen);
                }
                x -= 40.0;
                let subtitles = icon_at(
                    ui,
                    pos2(x, side_y),
                    Icon::Subtitles,
                    "Subtitles",
                    palette,
                    scene.subtitle.is_some(),
                );
                let mut external = false;
                popup(&subtitles, "Subtitles", palette, |ui| {
                    if row(ui, "Off", 190.0, scene.subtitle.is_none(), palette).clicked() {
                        actions.push(Action::Subtitle(None));
                        ui.close();
                    }
                    if scene.subtitle == Some(usize::MAX) {
                        row(ui, "External subtitles", 190.0, true, palette);
                    }
                    for stream in player
                        .streams
                        .iter()
                        .filter(|stream| stream.kind == StreamKind::Subtitle)
                    {
                        if row(
                            ui,
                            stream_name(stream),
                            190.0,
                            scene.subtitle == Some(stream.index),
                            palette,
                        )
                        .clicked()
                        {
                            actions.push(Action::Subtitle(Some(stream.index)));
                            ui.close();
                        }
                    }
                    if row(ui, "Load subtitle file…", 190.0, false, palette).clicked() {
                        external = true;
                        ui.close();
                    }
                });
                if external {
                    self.show_dialog(Dialog::OpenSubtitle, Some(subtitles.id));
                }
                x -= 40.0;
                let audio = icon_at(
                    ui,
                    pos2(x, side_y),
                    Icon::Headphones,
                    "Audio tracks",
                    palette,
                    false,
                );
                popup(&audio, "Audio tracks", palette, |ui| {
                    if player.selected_audio().is_none() {
                        ui.label("No audio tracks");
                    }
                    for stream in player
                        .streams
                        .iter()
                        .filter(|stream| stream.kind == StreamKind::Audio)
                    {
                        if row(
                            ui,
                            stream_name(stream),
                            190.0,
                            player.selected_audio() == Some(stream.index),
                            palette,
                        )
                        .clicked()
                        {
                            actions.push(Action::Audio(stream.index));
                            ui.close();
                        }
                    }
                });
                let rate = player.speed();
                let rate_center = pos2(x - 47.0, side_y);
                let rate_rect = Rect::from_center_size(rate_center, vec2(52.0, 36.0));
                let rate_button = ui
                    .interact(
                        rate_rect,
                        ui.scope_id().with("playback rate"),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                let rate_text = format!("{rate}×");
                rate_button.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        ui.is_enabled(),
                        format!("Playback speed, {rate_text}"),
                    )
                });
                let rate_face = rate_rect.shrink2(vec2(0.0, 5.0));
                ui.painter().rect(
                    rate_face,
                    8.0,
                    palette
                        .text
                        .gamma_multiply(if rate_button.hovered() { 0.13 } else { 0.045 }),
                    palette.divider(),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    rate_center - vec2(4.0, 0.0),
                    Align2::CENTER_CENTER,
                    rate_text,
                    FontId::proportional(12.0),
                    palette.text,
                );
                Icon::Chevron.paint(ui.painter(), rate_center + vec2(18.0, 0.0), palette.muted);
                if rate_button.has_focus() {
                    ui.painter().rect_stroke(
                        rate_face,
                        8.0,
                        Stroke::new(2.0, palette.accent),
                        StrokeKind::Outside,
                    );
                }
                popup(
                    &control_tooltip(rate_button, "Playback speed", palette),
                    "Playback speed",
                    palette,
                    |ui| {
                        for speed in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
                            let label = if speed == 1.0 {
                                "1×  Normal".to_owned()
                            } else {
                                format!("{speed}×")
                            };
                            if row(ui, label, 162.0, rate == speed, palette).clicked() {
                                actions.push(Action::Speed(speed));
                                ui.close();
                            }
                        }
                    },
                );
            });
    }

    fn timeline(
        &mut self,
        ui: &mut egui::Ui,
        dock: Rect,
        player: &Player,
        palette: Palette,
        actions: &mut Vec<Action>,
    ) {
        let position = player.position_us();
        let duration = player.duration_us.filter(|duration| *duration > 0);
        let shown = self
            .seek_drag
            .map_or(position, |drag| (drag * 1_000_000.0) as i64);
        let center_y = dock.top() + 22.0;
        let left = dock.left() + 18.0;
        let right = dock.right() - 18.0;
        let font = FontId::monospace(12.0);
        let (elapsed, remaining) = duration.map_or_else(
            || (time(shown), "–:––".into()),
            |length| {
                let hours = length / 3_600_000_000;
                (
                    timeline_time(shown, hours),
                    format!("−{}", timeline_time(length.saturating_sub(shown), hours)),
                )
            },
        );
        let elapsed_rect = ui.painter().text(
            pos2(left, center_y),
            Align2::LEFT_CENTER,
            elapsed,
            font.clone(),
            palette.text,
        );
        let remaining_rect = ui.painter().text(
            pos2(right, center_y),
            Align2::RIGHT_CENTER,
            remaining,
            font,
            palette.muted,
        );
        if let Some(duration) = duration {
            let mut seek = shown as f64 / 1_000_000.0;
            let slider_rect = Rect::from_min_max(
                pos2(elapsed_rect.right() + 14.0, center_y - 15.0),
                pos2(remaining_rect.left() - 14.0, center_y + 15.0),
            );
            let response = slider(
                ui,
                slider_rect,
                &mut seek,
                duration as f64 / 1_000_000.0,
                "Seek",
                palette,
            );
            if response.hovered() && !response.dragged() {
                if let Some(pointer) = response.hover_pos() {
                    let fraction =
                        ((pointer.x - slider_rect.left()) / slider_rect.width()).clamp(0.0, 1.0);
                    let preview = (f64::from(fraction) * duration as f64) as i64;
                    response
                        .clone()
                        .on_hover_text(timeline_time(preview, duration / 3_600_000_000));
                }
            }
            if response.is_pointer_button_down_on() || response.dragged() {
                self.seek_drag = Some(seek);
            } else if response.drag_stopped() || response.clicked() || response.changed() {
                actions.push(Action::Seek((seek * 1_000_000.0) as i64));
                self.seek_drag = None;
            } else if self.seek_drag.is_some() {
                self.seek_drag = None;
            }
        }
    }

    fn volume(
        &mut self,
        ui: &mut egui::Ui,
        center: egui::Pos2,
        dock_width: f32,
        player: &Player,
        palette: Palette,
        actions: &mut Vec<Action>,
    ) {
        let mut volume = f64::from(f32::from_bits(player.shared().volume_bits.load(Acquire)));
        if icon_at(
            ui,
            center,
            if volume == 0.0 {
                Icon::Muted
            } else {
                Icon::Audio
            },
            if volume == 0.0 { "Unmute" } else { "Mute" },
            palette,
            false,
        )
        .clicked()
        {
            if volume == 0.0 {
                actions.push(Action::Volume(self.muted_volume.take().unwrap_or(1.0)));
            } else {
                self.muted_volume = Some(volume as f32);
                actions.push(Action::Volume(0.0));
            }
        }
        let width = (dock_width * 0.13).clamp(28.0, 82.0);
        let rect = Rect::from_min_size(center + vec2(22.0, -15.0), vec2(width, 30.0));
        if slider(ui, rect, &mut volume, 2.0, "Volume", palette)
            .on_hover_text(format!("Volume {}%", (volume * 100.0).round()))
            .changed()
        {
            actions.push(Action::Volume(volume as f32));
        }
    }

    fn playlist(
        &mut self,
        ctx: &Context,
        screen: Rect,
        scene: &Scene<'_>,
        palette: Palette,
        actions: &mut Vec<Action>,
    ) {
        let visibility = palette.animate(ctx, "playlist reveal", self.playlist_open, 0.24);
        if visibility < 0.01 {
            return;
        }
        let (current, count) = scene.playlist.status();
        let width = (screen.width() * 0.34)
            .clamp(248.0, 340.0)
            .min(screen.width() - 2.0 * WINDOW_INSET);
        let compact = screen.height() < 380.0;
        let header_height = if compact { 43.0 } else { 57.0 };
        let row_height = if compact { 30.0 } else { 38.0 };
        let row_gap = if compact { 1.0 } else { 4.0 };
        let top = screen.top() + if compact { 65.0 } else { 70.0 };
        let dock_gap = if compact { 5.0 } else { WINDOW_INSET };
        let available =
            (screen.bottom() - dock_size(screen).y - WINDOW_INSET - dock_gap - top).max(78.0);
        let footer = count > 1 && available >= 168.0;
        let footer_height = if footer {
            48.0
        } else if compact {
            5.0
        } else {
            8.0
        };
        let height =
            (header_height + footer_height + count.clamp(1, 8) as f32 * (row_height + row_gap))
                .min(available);
        let position = pos2(
            screen.right() - width - WINDOW_INSET + (1.0 - visibility) * 16.0,
            top,
        );
        egui::Area::new(Id::unique("playlist"))
            .fixed_pos(position)
            .constrain(false)
            .interactable(self.playlist_open)
            .show(ctx, |ui| {
                ui.set_opacity(visibility);
                let rect = surface(
                    ui,
                    &self.backdrop,
                    scene.video,
                    palette,
                    vec2(width, height),
                    22.0,
                    SurfaceKind::Reading,
                );
                ui.painter().text(
                    rect.left_top() + vec2(16.0, if compact { 6.0 } else { 12.0 }),
                    Align2::LEFT_TOP,
                    "Playlist",
                    FontId::proportional(18.0),
                    palette.text,
                );
                let status = if count == 0 {
                    "No items".to_owned()
                } else {
                    format!("{} of {count}", current + 1)
                };
                ui.painter().text(
                    rect.left_top() + vec2(16.0, if compact { 25.0 } else { 34.0 }),
                    Align2::LEFT_TOP,
                    status,
                    FontId::proportional(12.0),
                    palette.muted,
                );
                if icon_at(
                    ui,
                    pos2(
                        rect.right() - 24.0,
                        rect.top() + if compact { 21.0 } else { 24.0 },
                    ),
                    Icon::Close,
                    "Close playlist",
                    palette,
                    false,
                )
                .clicked()
                {
                    self.close_playlist();
                }
                let list = Rect::from_min_max(
                    rect.left_top() + vec2(8.0, header_height),
                    rect.right_bottom() - vec2(8.0, footer_height),
                );
                ui.painter().hline(
                    rect.x_range().shrink(16.0),
                    list.top() - 4.0,
                    palette.divider(),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(list));
                    ui.spacing_mut().item_spacing.y = row_gap;
                    egui::ScrollArea::vertical()
                        .max_height(list.height())
                        .show_rows(ui, row_height, count, |ui, range| {
                            let row_width = list.width() - 8.0;
                            for index in range {
                                let path = &scene.playlist.entries()[index];
                                let detail = if current == index { "Current" } else { "" };
                                if media_row(
                                    ui,
                                    &name(path),
                                    detail,
                                    vec2(row_width, row_height),
                                    current == index,
                                    palette,
                                )
                                .on_hover_text(path.display().to_string())
                                .clicked()
                                {
                                    actions.push(Action::Playlist(index));
                                }
                            }
                        });
                });
                if footer {
                    ui.painter().hline(
                        rect.x_range().shrink(16.0),
                        list.bottom() + 2.0,
                        palette.divider(),
                    );
                    let y = rect.bottom() - 22.0;
                    for (x, label, action, enable) in [
                        (
                            rect.left() + 53.0,
                            "Previous",
                            Action::Previous,
                            current > 0 || scene.playlist.repeat,
                        ),
                        (
                            rect.right() - 53.0,
                            "Next",
                            Action::Next,
                            current + 1 < count || scene.playlist.repeat,
                        ),
                    ] {
                        let mut builder = egui::UiBuilder::new().id_salt(label);
                        if !enable {
                            builder = builder.disabled();
                        }
                        let mut child = ui.new_child(builder);
                        if button_at(
                            &mut child,
                            pos2(x, y),
                            vec2(76.0, 36.0),
                            label,
                            palette,
                            false,
                        )
                        .clicked()
                        {
                            actions.push(action);
                        }
                    }
                }
            });
    }

    fn dialog(
        &mut self,
        ctx: &Context,
        screen: Rect,
        scene: &Scene<'_>,
        palette: Palette,
        actions: &mut Vec<Action>,
    ) {
        let visibility = palette.animate(ctx, "dialog reveal", self.dialog.is_some(), 0.24);
        if visibility < 0.01 && self.dialog.is_none() {
            self.closing_dialog = None;
            if let Some(trigger) = self.dialog_trigger.take() {
                ctx.memory_mut(|memory| memory.request_focus(trigger));
                ctx.request_repaint();
            }
            return;
        }
        let Some(dialog) = self.dialog.or(self.closing_dialog) else {
            return;
        };
        let title = match dialog {
            Dialog::Settings => "Settings",
            Dialog::OpenMedia => "Open file",
            Dialog::OpenSubtitle => "Load subtitles",
        };
        let settings = matches!(dialog, Dialog::Settings);
        let width = (screen.width() - 2.0 * WINDOW_INSET).min(if settings { 480.0 } else { 492.0 });
        let preferred_height = if settings {
            if scene.recent.is_empty() {
                332.0
            } else {
                384.0
            }
        } else {
            390.0
        };
        let height = (screen.height() - 2.0 * WINDOW_INSET).min(preferred_height);
        let shown = egui::Modal::new(Id::unique("glass dialog"))
            .area(
                egui::Modal::default_area(Id::unique("glass dialog"))
                    .anchor(Align2::CENTER_CENTER, vec2(0.0, (1.0 - visibility) * 8.0)),
            )
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((visibility * 138.0) as u8))
            .show(ctx, |ui| {
                ui.set_opacity(visibility);
                let rect = surface(
                    ui,
                    &self.backdrop,
                    scene.video,
                    palette,
                    vec2(width, height),
                    24.0,
                    SurfaceKind::Reading,
                );
                ui.painter().text(
                    rect.left_top() + vec2(22.0, 28.0),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(23.0),
                    palette.text,
                );
                ui.painter().hline(
                    rect.x_range().shrink(20.0),
                    rect.top() + 54.0,
                    palette.divider(),
                );
                let close = icon_at(
                    ui,
                    pos2(rect.right() - 26.0, rect.top() + 28.0),
                    Icon::Close,
                    "Close dialog",
                    palette,
                    false,
                );
                if std::mem::take(&mut self.focus_dialog) && matches!(dialog, Dialog::Settings) {
                    close.request_focus();
                }
                if close.clicked() {
                    ui.close();
                }
                let contents = Rect::from_min_max(
                    rect.left_top() + vec2(22.0, 66.0),
                    rect.right_bottom() - vec2(22.0, 14.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(contents), |ui| {
                    ui.set_clip_rect(contents);
                    match dialog {
                        Dialog::Settings => {
                            egui::ScrollArea::vertical()
                                .max_height(contents.height())
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    self.settings(
                                        ui,
                                        scene,
                                        palette,
                                        contents.height() < 248.0,
                                        actions,
                                    )
                                });
                        }
                        Dialog::OpenMedia | Dialog::OpenSubtitle => {
                            let Some(browser) = self.browser.as_mut() else {
                                return;
                            };
                            if let Some(path) = browser_contents(ui, browser, contents, palette) {
                                actions.push(if matches!(dialog, Dialog::OpenSubtitle) {
                                    Action::LoadSubtitle(path)
                                } else {
                                    Action::Open(path)
                                });
                                ui.close();
                            }
                        }
                    }
                });
            });
        if self.dialog.is_some() && shown.should_close() {
            self.close_dialog();
        }
    }

    fn settings(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Scene<'_>,
        palette: Palette,
        compact: bool,
        actions: &mut Vec<Action>,
    ) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let width = ui.available_width();
        ui.label(RichText::new("Appearance").size(14.0).strong());
        ui.add_space(7.0);
        let (selector, _) = ui.allocate_exact_size(
            vec2(width, if compact { 34.0 } else { 38.0 }),
            Sense::hover(),
        );
        let group_fill = palette.text.gamma_multiply(0.045);
        ui.painter().rect(
            selector,
            10.0,
            group_fill,
            palette.divider(),
            StrokeKind::Inside,
        );
        let track = selector.shrink(3.0);
        let segment_width = track.width() / 3.0;
        for (index, (value, label)) in [
            (Appearance::System, "System"),
            (Appearance::Dark, "Dark"),
            (Appearance::Light, "Light"),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::from_min_size(
                track.min + vec2(index as f32 * segment_width, 0.0),
                vec2(segment_width, track.height()),
            );
            let response = ui
                .interact(rect, ui.scope_id().with(label), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                self.interface.appearance = value;
            }
            let selected = self.interface.appearance == value;
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    ui.is_enabled(),
                    selected,
                    label,
                )
            });
            if selected {
                ui.painter().rect(
                    rect,
                    7.0,
                    palette.accent.gamma_multiply(0.18),
                    Stroke::new(
                        1.0,
                        palette.accent.gamma_multiply(if palette.high_contrast {
                            1.0
                        } else {
                            0.48
                        }),
                    ),
                    StrokeKind::Inside,
                );
            } else if response.hovered() {
                ui.painter()
                    .rect_filled(rect, 7.0, palette.accent.gamma_multiply(0.11));
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0),
                if selected {
                    palette.accent
                } else {
                    palette.text
                },
            );
            focus_ring(ui, &response, palette, 7.0);
        }
        ui.add_space(if compact { 10.0 } else { 18.0 });
        ui.label(RichText::new("Accessibility").size(14.0).strong());
        ui.add_space(7.0);
        let row_height = if compact { 39.0 } else { 44.0 };
        let (group, _) = ui.allocate_exact_size(vec2(width, row_height * 3.0), Sense::hover());
        ui.painter().rect(
            group,
            12.0,
            group_fill,
            palette.divider(),
            StrokeKind::Inside,
        );
        for (index, (setting, label, summary)) in [
            (
                &mut self.interface.reduce_motion,
                "Reduce motion",
                "Show controls without sliding or fading",
            ),
            (
                &mut self.interface.reduce_transparency,
                "Reduce transparency",
                "Use solid surfaces behind controls",
            ),
            (
                &mut self.interface.high_contrast,
                "High contrast",
                "Strengthen text and control outlines",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::from_min_size(
                group.min + vec2(0.0, index as f32 * row_height),
                vec2(width, row_height),
            );
            if index > 0 {
                ui.painter()
                    .hline(rect.x_range().shrink(12.0), rect.top(), palette.divider());
            }
            settings_toggle(ui, rect.shrink(2.0), setting, label, summary, palette);
        }
        if !scene.recent.is_empty() {
            ui.add_space(14.0);
            let clear = ui.add_sized(
                vec2(164.0, 35.0),
                row_button("Clear recently played", false, palette),
            );
            focus_ring(ui, &clear, palette, 10.0);
            if clear.clicked() {
                actions.push(Action::ClearRecent);
            }
        }
    }

    pub fn paint(
        &mut self,
        video: &mut rlc_video::Renderer,
        mut output: egui::FullOutput,
    ) -> Result<()> {
        for (id, deltas) in std::mem::take(&mut output.textures_delta.set) {
            for delta in deltas {
                self.renderer
                    .update_texture(&video.device, &video.queue, id, &delta);
            }
        }
        let frame = match video.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                video.resize(video.config.width, video.config.height);
                self.release_textures(&mut output);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                self.release_textures(&mut output);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.release_textures(&mut output);
                return Err(anyhow::anyhow!("surface validation failed"));
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let jobs = self
            .context
            .tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
        let descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [video.config.width, video.config.height],
            pixels_per_point: output.pixels_per_point,
        };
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
        self.release_textures(&mut output);
        Ok(())
    }

    fn release_textures(&mut self, output: &mut egui::FullOutput) {
        for id in std::mem::take(&mut output.textures_delta.free) {
            self.renderer.free_texture(&id);
        }
    }
}

fn settings_toggle(
    ui: &mut egui::Ui,
    rect: Rect,
    value: &mut bool,
    label: &str,
    summary: &str,
    palette: Palette,
) {
    let response = ui
        .interact(rect, ui.scope_id().with(label), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut response = response;
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *value, label);
        info.hint_text = Some(summary.to_owned());
        info
    });
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 9.0, palette.accent.gamma_multiply(0.09));
    }
    let anchor = pos2(rect.left() + 10.0, rect.center().y);
    ui.painter().text(
        anchor - vec2(0.0, 7.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        palette.text,
    );
    ui.painter().text(
        anchor + vec2(0.0, 9.0),
        Align2::LEFT_CENTER,
        summary,
        FontId::proportional(11.5),
        palette.muted,
    );
    let track = Rect::from_center_size(rect.right_center() - vec2(29.0, 0.0), vec2(35.0, 20.0));
    let (fill, border, knob) = if *value {
        (palette.accent, palette.accent, palette.action_ink())
    } else {
        (
            palette.text.gamma_multiply(0.07),
            palette.muted.gamma_multiply(0.84),
            palette.text,
        )
    };
    ui.painter().rect(
        track,
        10.0,
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let progress = palette.animate(ui.ctx(), response.id.with("position"), *value, 0.16);
    let x = egui::lerp(track.left() + 10.0..=track.right() - 10.0, progress);
    ui.painter()
        .circle_filled(pos2(x, track.center().y), 6.0, knob);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            9.0,
            Stroke::new(2.0, palette.accent),
            StrokeKind::Inside,
        );
    }
}

fn brand(painter: &egui::Painter, center: egui::Pos2, radius: f32, palette: Palette) {
    glass::paint_brand(
        painter,
        Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0)),
        palette.light,
    );
}

fn surface(
    ui: &mut egui::Ui,
    glass: &Backdrop,
    video: Rect,
    palette: Palette,
    size: egui::Vec2,
    radius: f32,
    kind: SurfaceKind,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    glass.paint(ui.painter(), rect, video, palette.material(radius, kind));
    rect
}

fn icon_at(
    ui: &mut egui::Ui,
    center: egui::Pos2,
    icon: Icon,
    label: &str,
    palette: Palette,
    selected: bool,
) -> Response {
    let primary = matches!(icon, Icon::Play | Icon::Pause | Icon::Replay);
    let rect = Rect::from_center_size(
        center,
        if primary {
            vec2(46.0, 42.0)
        } else {
            vec2(38.0, 36.0)
        },
    );
    let id = match icon {
        Icon::Play | Icon::Pause | Icon::Replay => "playback toggle",
        Icon::Audio | Icon::Muted => "mute toggle",
        Icon::Fullscreen | Icon::Windowed => "fullscreen toggle",
        _ => label,
    };
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    response.widget_info(|| {
        if matches!(icon, Icon::Playlist | Icon::Subtitles) {
            egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
        } else {
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label)
        }
    });
    let hover = palette.animate(
        ui.ctx(),
        response.id.with("hover"),
        response.hovered(),
        0.16,
    );
    let pressed = response.is_pointer_button_down_on();
    let color = if primary {
        let face = if palette.light || palette.high_contrast {
            palette.accent
        } else if pressed {
            Color32::from_rgb(196, 218, 234)
        } else {
            Color32::from_rgb(232, 244, 252)
        };
        let face_rect = Rect::from_center_size(center, vec2(40.0, 40.0));
        ui.painter().rect_filled(face_rect, 20.0, face);
        ui.painter().rect_stroke(
            face_rect,
            20.0,
            Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.18 + 0.27 * hover)),
            StrokeKind::Inside,
        );
        palette.action_ink()
    } else {
        let highlight = if selected { 0.15 } else { 0.0 } + 0.13 * hover;
        ui.painter().rect_filled(
            rect.shrink(1.0),
            10.0,
            palette.accent.gamma_multiply(highlight),
        );
        if selected {
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                10.0,
                Stroke::new(
                    1.0,
                    palette
                        .accent
                        .gamma_multiply(if palette.high_contrast { 1.0 } else { 0.49 }),
                ),
                StrokeKind::Inside,
            );
        }
        if selected {
            palette.accent
        } else {
            palette.text
        }
    };
    if response.has_focus() {
        let (focus, radius) = if primary {
            (rect.expand(1.0), 23.0)
        } else {
            (rect.shrink(1.0), 10.0)
        };
        ui.painter().rect_stroke(
            focus,
            radius,
            Stroke::new(2.0, palette.accent),
            StrokeKind::Inside,
        );
    }
    icon.paint(ui.painter(), center, color);
    control_tooltip(response, label, palette).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn control_tooltip(response: Response, label: &str, palette: Palette) -> Response {
    if palette.keyboard_navigation && response.has_focus() && !response.ctx.any_popup_open() {
        egui::Tooltip::for_widget(&response).show(|ui| ui.label(label));
        response
    } else {
        response.on_hover_text(label)
    }
}

fn focus_ring(ui: &egui::Ui, response: &Response, palette: Palette, radius: f32) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            radius + 2.0,
            Stroke::new(2.0, palette.accent),
            StrokeKind::Outside,
        );
    }
}

fn button_at(
    ui: &mut egui::Ui,
    center: egui::Pos2,
    size: egui::Vec2,
    label: &str,
    palette: Palette,
    selected: bool,
) -> Response {
    let rect = Rect::from_center_size(center, size);
    let response = ui.put(rect, row_button(label, selected, palette));
    focus_ring(ui, &response, palette, 10.0);
    response
}

fn row(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    width: f32,
    selected: bool,
    palette: Palette,
) -> Response {
    let response = ui.add_sized(
        vec2(width, 32.0),
        row_button(label, selected, palette).right_text(()),
    );
    focus_ring(ui, &response, palette, 10.0);
    response
}

fn row_button(label: impl Into<String>, selected: bool, palette: Palette) -> egui::Button<'static> {
    let color = if selected {
        palette.accent
    } else {
        palette.text
    };
    let button = egui::Button::new(RichText::new(label.into()).size(14.0).color(color))
        .truncate()
        .corner_radius(10.0)
        .min_size(vec2(0.0, 32.0));
    if selected {
        button
            .selected(true)
            .fill(palette.accent.gamma_multiply(0.15))
            .stroke(Stroke::new(
                1.0,
                palette
                    .accent
                    .gamma_multiply(if palette.high_contrast { 1.0 } else { 0.43 }),
            ))
    } else {
        button.frame_when_inactive(false)
    }
}

fn media_row(
    ui: &mut egui::Ui,
    title: &str,
    detail: &str,
    size: egui::Vec2,
    current: bool,
    palette: Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), current, title)
    });
    if current || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect.shrink2(vec2(1.0, 2.0)),
            9.0,
            palette
                .accent
                .gamma_multiply(if current { 0.17 } else { 0.10 }),
        );
    } else if !detail.is_empty() {
        ui.painter()
            .hline(rect.x_range().shrink(8.0), rect.bottom(), palette.divider());
    }
    let icon_center = pos2(rect.left() + 19.0, rect.center().y);
    Icon::Play.paint(
        ui.painter(),
        icon_center,
        if current {
            palette.accent
        } else {
            palette.muted
        },
    );
    let detail_width = if detail.is_empty() {
        8.0
    } else {
        ui.painter()
            .text(
                rect.right_center() - vec2(10.0, 0.0),
                Align2::RIGHT_CENTER,
                detail,
                FontId::monospace(11.0),
                palette.muted,
            )
            .width()
            + 20.0
    };
    let content = Rect::from_min_max(
        rect.left_top() + vec2(36.0, 0.0),
        rect.right_bottom() - vec2(detail_width, 0.0),
    );
    let galley = ui.fonts_mut(|fonts| {
        let mut job = egui::text::LayoutJob::simple_singleline(
            title.to_owned(),
            FontId::proportional(14.0),
            palette.text,
        );
        job.wrap.max_width = content.width();
        job.wrap.max_rows = 1;
        fonts.layout_job(job)
    });
    ui.painter()
        .with_clip_rect(ui.clip_rect().intersect(content))
        .galley(
            pos2(content.left(), content.center().y - galley.size().y * 0.5),
            galley,
            palette.text,
        );
    focus_ring(ui, &response, palette, 9.0);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn slider(
    ui: &mut egui::Ui,
    rect: Rect,
    value: &mut f64,
    max: f64,
    label: &str,
    palette: Palette,
) -> Response {
    ui.scope(|ui| {
        let before = *value;
        let responsive = ui.interact(rect, ui.scope_id().with(label), Sense::click_and_drag());
        let pointer = responsive.interact_pointer_pos().filter(|_| {
            responsive.is_pointer_button_down_on()
                || responsive.clicked()
                || responsive.drag_stopped()
        });
        if let Some(pointer) = pointer {
            *value = (f64::from((pointer.x - rect.left()) / rect.width()) * max).clamp(0.0, max);
        }
        if responsive.has_focus() {
            let step = if label == "Seek" { 5.0 } else { 0.05 };
            let offset = ui.input(|input| {
                input.num_presses(egui::Key::ArrowRight) as i32
                    - input.num_presses(egui::Key::ArrowLeft) as i32
            });
            if offset != 0 {
                *value = (*value + step * f64::from(offset)).clamp(0.0, max);
            }
        }
        responsive.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), *value, label));
        let progress = (*value / max).clamp(0.0, 1.0) as f32;
        let progress = if palette.motion && label == "Volume" && !responsive.dragged() {
            ui.ctx()
                .animate_value_with_time(responsive.id.with("volume"), progress, 0.16)
        } else {
            progress
        };
        let timeline = label == "Seek";
        let thickness = if timeline { 5.0 } else { 3.0 };
        let track = Rect::from_center_size(rect.center(), vec2(rect.width(), thickness));
        let track_color =
            palette
                .muted
                .gamma_multiply(if palette.high_contrast { 0.86 } else { 0.46 });
        let active = if timeline || palette.high_contrast {
            palette.accent
        } else {
            palette.muted
        };
        ui.painter().rect_filled(track, 3.0, track_color);
        let x = rect.left() + rect.width() * progress;
        if x > rect.left() {
            ui.painter().rect_filled(
                Rect::from_min_max(track.min, pos2(x, track.bottom())),
                3.0,
                active,
            );
        }
        let engaged = responsive.hovered() || responsive.has_focus() || responsive.dragged();
        ui.painter().circle_filled(
            pos2(x, track.center().y),
            if engaged {
                6.0
            } else if timeline {
                4.5
            } else {
                3.5
            },
            if engaged { palette.text } else { active },
        );
        if responsive.has_focus() {
            ui.painter().rect_stroke(
                rect.shrink2(vec2(0.0, 5.0)),
                8.0,
                Stroke::new(2.0, palette.accent),
                StrokeKind::Inside,
            );
        }
        let mut response = responsive.on_hover_cursor(egui::CursorIcon::PointingHand);
        if (*value - before).abs() > f64::EPSILON {
            response.mark_changed();
        }
        response
    })
    .inner
}

fn popup(
    response: &Response,
    title: &str,
    palette: Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let fill = match (palette.light, palette.solid) {
        (true, true) => Color32::from_rgb(237, 249, 255),
        (true, false) => Color32::from_rgba_unmultiplied(237, 249, 255, 242),
        (false, true) => Color32::from_rgb(15, 29, 43),
        (false, false) => Color32::from_rgba_unmultiplied(15, 29, 43, 242),
    };
    let menu = egui::Popup::menu(response)
        .accessible_name(title)
        .align(egui::RectAlign::TOP_START)
        .gap(9.0)
        .frame(
            Frame::new()
                .fill(fill)
                .corner_radius(16.0)
                .inner_margin(8.0)
                .stroke(Stroke::new(
                    1.0,
                    palette
                        .accent
                        .gamma_multiply(if palette.high_contrast { 1.0 } else { 0.38 }),
                ))
                .shadow(egui::Shadow {
                    offset: [0, 7],
                    blur: 20,
                    spread: 0,
                    color: Color32::from_black_alpha(88),
                }),
        );
    let opacity = palette.animate(&response.ctx, menu.get_id(), menu.is_open(), 0.20);
    let shown = menu.show(|ui| {
        ui.set_opacity(opacity);
        ui.label(
            RichText::new(title)
                .size(13.0)
                .strong()
                .color(palette.muted),
        );
        egui::ScrollArea::vertical()
            .max_height(211.0)
            .show(ui, add_contents);
    });
    if let Some(shown) = shown {
        let escaped = response
            .ctx
            .input(|input| input.key_pressed(egui::Key::Escape));
        if escaped || (palette.keyboard_navigation && shown.response.should_close()) {
            response.request_focus();
        }
    }
}

fn browser_contents(
    ui: &mut egui::Ui,
    browser: &mut Browser,
    area: Rect,
    palette: Palette,
) -> Option<PathBuf> {
    let mut selected = None;
    ui.horizontal(|ui| {
        let parent = browser.directory.parent().map(Path::to_owned);
        if let Some(parent) = parent.filter(|parent| {
            ui.add_enabled(!parent.as_os_str().is_empty(), egui::Button::new("Up"))
                .clicked()
        }) {
            browser.go(parent);
        } else if browser.directory.parent().is_none() {
            ui.add_enabled(false, egui::Button::new("Up"));
        }
        ui.add(
            egui::Label::new(
                RichText::new(browser.directory.display().to_string()).color(palette.muted),
            )
            .truncate(),
        );
    });
    let mut new_directory = None;
    let width = area.width() - 10.0;
    let height = (area.height() - 89.0).max(42.0);
    egui::ScrollArea::vertical()
        .max_height(height)
        .min_scrolled_height(height)
        .show_rows(ui, 32.0, browser.entries.len(), |ui, range| {
            for index in range {
                let (entry, folder) = &browser.entries[index];
                let label = if *folder {
                    format!("{}/", name(entry))
                } else {
                    name(entry).into_owned()
                };
                if row(ui, label, width, false, palette).clicked() {
                    if *folder {
                        new_directory = Some(entry.clone());
                    } else {
                        selected = Some(entry.clone());
                    }
                }
            }
        });
    ui.horizontal(|ui| {
        let edit = ui.add(
            egui::TextEdit::singleline(&mut browser.path)
                .hint_text("File or folder path")
                .desired_width((area.width() - 83.0).max(70.0)),
        );
        if std::mem::take(&mut browser.focus) {
            edit.request_focus();
        }
        let open = ui.button("Open").clicked()
            || (edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
        if open && !browser.path.trim().is_empty() {
            let path = browser.directory.join(browser.path.trim());
            if path.is_dir() {
                new_directory = Some(path);
            } else {
                selected = Some(path);
            }
        }
    });
    if let Some(directory) = new_directory {
        browser.go(directory);
        browser.path.clear();
    }
    selected
}

fn stream_name(stream: &StreamInfo) -> String {
    match &stream.language {
        Some(language) => format!("{language}  ·  {} #{}", stream.codec, stream.index),
        None => format!("{} #{}", stream.codec, stream.index),
    }
}

fn name(path: &Path) -> std::borrow::Cow<'_, str> {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
}

fn timeline_time(us: i64, duration_hours: i64) -> String {
    let seconds = us.max(0) / 1_000_000;
    let minutes = seconds / 60 % 60;
    let seconds_in_minute = seconds % 60;
    if duration_hours > 0 {
        let digits = duration_hours.to_string().len();
        let hours = seconds / 3600;
        format!("{hours:0digits$}:{minutes:02}:{seconds_in_minute:02}")
    } else {
        format!("{minutes:02}:{seconds_in_minute:02}")
    }
}

fn time(us: i64) -> String {
    let secs = us.max(0) / 1_000_000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}
