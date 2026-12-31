//! `CandyWin7App`: Thin `eframe::App` shell orchestrating the 1:1 GPUI visual layout,
//! single-window `libmpv` OpenGL video stage, Pure-Audio stage, Mini Music Mode, and overlays.

use crate::audio_view::{paint_audio_backdrop, render_audio_stage, render_mini_bar};
use crate::backdrop::{AudioBackdropPalette, build_backdrop_color_image};
use crate::chrome::cadence_aura::CadenceAuraState;
use crate::chrome::control_bar::render_control_bar;
use crate::chrome::empty_stage::render_empty_stage;
use crate::chrome::titlebar::render_titlebar;
use crate::components::icons::IconAtlas;
use crate::overlays::render_overlays;
use crate::state::{PlayerState, StageMode, VideoTuneState, upload_texture};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{apply_candy_visuals, setup_candy_fonts};
use crate::video_layer::{GlDiagnostics, make_mpv_video_paint_callback};
use candy_core::config::settings::Settings;
use candy_core::state::{LoopMode, PinMode};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::HistoryRepo;
use candy_engine::backend::{EngineTelemetry, MockPlaybackEngine, PlaybackEngine};
use candy_engine::mpv::client::MpvPlaybackEngine;
use egui::{Color32, Frame, Id, Key, Rect, ResizeDirection, Sense, Vec2, ViewportCommand};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const HUD_IDLE_HIDE_SECS: f32 = 2.8;

pub struct CandyWin7App {
    state: PlayerState,
}

impl CandyWin7App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_files: Vec<PathBuf>) -> Self {
        let loaded_cjk_font = setup_candy_fonts(&cc.egui_ctx);

        let data_dir = resolve_portable_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = Settings::load_or_default(&data_dir.join("settings.toml"));
        let i18n = I18nDict::load(settings.general.language);
        let history = LibraryDb::open(&data_dir.join("library.sqlite"))
            .ok()
            .map(HistoryRepo::new);
        let recent_history = history
            .as_ref()
            .and_then(|r| r.list_all().ok())
            .unwrap_or_default();

        let gl_diag = cc
            .gl
            .as_deref()
            .map(GlDiagnostics::probe)
            .unwrap_or_default();

        let mut mpv_opengl: Option<Arc<MpvPlaybackEngine>> = None;
        let mut mpv_init_error: Option<String> = None;

        let engine_conf = data_dir.join("engine.conf");
        let conf_opt = engine_conf.is_file().then_some(engine_conf.as_path());
        let engine: Arc<dyn PlaybackEngine> =
            match MpvPlaybackEngine::try_new_libmpv_opengl(conf_opt) {
                Ok(mpv) => {
                    let mpv = Arc::new(mpv);
                    if let Some(loader) = cc.get_proc_address.clone() {
                        let repaint_ctx = cc.egui_ctx.clone();
                        let wake_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                            repaint_ctx.request_repaint();
                        });
                        // SAFETY: `eframe` guarantees the OpenGL context is current during `CreationContext`.
                        match unsafe { mpv.attach_opengl_render_context(loader, wake_cb) } {
                            Ok(()) => mpv_opengl = Some(Arc::clone(&mpv)),
                            Err(err) => {
                                mpv_init_error =
                                    Some(format!("libmpv OpenGL 渲染上下文挂载失败: {err:#}"));
                            }
                        }
                    } else {
                        mpv_init_error = Some("eframe 未提供 OpenGL get_proc_address 回调".into());
                    }
                    mpv
                }
                Err(err) => {
                    mpv_init_error = Some(format!("{err:#}"));
                    Arc::new(MockPlaybackEngine::new())
                }
            };

        let init_vol = u16::from(settings.playback.volume_percent).clamp(1, 100);
        let _ = engine.set_volume(init_vol);

        let default_palette = AudioBackdropPalette::mineral_cobalt();
        let default_backdrop = upload_texture(
            &cc.egui_ctx,
            "candy_backdrop_init",
            build_backdrop_color_image(default_palette),
        );

        let mut state = PlayerState {
            engine,
            mpv_opengl,
            mpv_init_error,
            gl_diag,
            loaded_cjk_font,
            data_dir,
            settings,
            i18n,
            history,
            recent_history,
            icons: IconAtlas::default(),
            cadence: CadenceAuraState::default(),
            hdr_dimmed: false,
            playlist: Vec::new(),
            current_index: None,
            stage_mode: StageMode::Empty,
            audio_only_mode: false,
            telemetry: EngineTelemetry::default(),
            demo_position_sec: 0.0,
            demo_duration_sec: 0.0,
            demo_paused: true,
            volume: init_vol,
            muted: false,
            speed: 1.0,
            loop_mode: LoopMode::LoopPlaylist,
            ab_loop_a: None,
            ab_loop_b: None,
            video_tune: VideoTuneState::default(),
            sub_delay_sec: 0.0,
            sub_scale: 1.0,
            show_remaining_time: false,
            last_frame_instant: Instant::now(),
            track_title: String::new(),
            track_artist: String::new(),
            track_album: String::new(),
            track_spec_badge: String::new(),
            filename: String::new(),
            lyrics: None,
            show_lyrics_panel: true,
            cover_tex: None,
            cover_hash: None,
            current_palette: default_palette,
            backdrop_tex: Some(default_backdrop),
            prev_backdrop_tex: None,
            backdrop_fade_started: None,
            active_popover: None,
            show_playlist: false,
            playlist_tab: crate::state::PlaylistTab::Current,
            playlist_filter: String::new(),
            show_specs_card: false,
            show_settings: false,
            settings_tab: crate::state::SettingsTab::General,
            show_open_url: false,
            open_url_input: String::new(),
            show_goto_time: false,
            goto_time_input: String::new(),
            pending_folder_import: None,
            mini_mode: false,
            mini_show_playlist: false,
            mini_show_clock: false,
            pin_mode: PinMode::Off,
            saved_normal_size: Vec2::new(1120.0, 680.0),
            is_maximized: false,
            is_fullscreen: false,
            hud_last_activity: Instant::now(),
            toast_message: None,
            last_saved_pos_at: Instant::now(),
        };

        apply_candy_visuals(&cc.egui_ctx, &state.tokens());

        if !initial_files.is_empty() {
            state.ingest_paths(&cc.egui_ctx, &initial_files, true);
        }

        Self { state }
    }

    fn handle_shortcuts_and_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.state.ingest_paths(ctx, &dropped, true);
        }

        let pointer_moved =
            ctx.input(|i| i.pointer.delta().length_sq() > 0.5 || i.pointer.any_down());
        if pointer_moved {
            self.state.hud_last_activity = Instant::now();
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);

        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.state.current_index.is_none() {
                self.state.resume_last_or_open(ctx);
            } else {
                self.state.toggle_play_pause();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            self.state.seek_relative(-5.0);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            self.state.seek_relative(5.0);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.state.set_volume(self.state.volume.saturating_add(5));
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.state.set_volume(self.state.volume.saturating_sub(5));
        }
        if ctx.input(|i| i.key_pressed(Key::PageUp)) {
            self.state.step_playlist(ctx, -1);
        }
        if ctx.input(|i| i.key_pressed(Key::PageDown)) {
            self.state.step_playlist(ctx, 1);
        }
        if ctx.input(|i| i.key_pressed(Key::OpenBracket)) {
            self.state.set_speed(self.state.speed - 0.25);
        }
        if ctx.input(|i| i.key_pressed(Key::CloseBracket)) {
            self.state.set_speed(self.state.speed + 0.25);
        }
        if ctx.input(|i| i.key_pressed(Key::Backspace)) {
            self.state.set_speed(1.0);
        }
        if ctx.input(|i| i.key_pressed(Key::O)) && ctrl {
            if shift {
                self.state.open_folder_dialog(ctx);
            } else {
                self.state.open_files_dialog(ctx);
            }
        }
        if ctx.input(|i| i.key_pressed(Key::U)) && ctrl {
            self.state.show_open_url = true;
        }
        if ctx.input(|i| i.key_pressed(Key::G)) && ctrl {
            self.state.show_goto_time = true;
        }
        if ctx.input(|i| i.key_pressed(Key::S)) && !ctrl {
            self.state.take_screenshot();
        }
        if ctx.input(|i| i.key_pressed(Key::M)) {
            if ctrl {
                self.state.toggle_mini_mode(ctx);
            } else {
                self.state.toggle_mute();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F) || i.key_pressed(Key::F11)) {
            self.state.toggle_fullscreen(ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.state.show_playlist = !self.state.show_playlist;
        }
        if ctx.input(|i| i.key_pressed(Key::Tab)) {
            self.state.show_specs_card = !self.state.show_specs_card;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.state.active_popover.is_some() {
                self.state.active_popover = None;
            } else if self.state.show_open_url {
                self.state.show_open_url = false;
            } else if self.state.show_goto_time {
                self.state.show_goto_time = false;
            } else if self.state.show_settings {
                self.state.show_settings = false;
            } else if self.state.show_specs_card {
                self.state.show_specs_card = false;
            } else if self.state.is_fullscreen {
                self.state.toggle_fullscreen(ctx);
            } else if self.state.show_playlist {
                self.state.show_playlist = false;
            }
        }
    }

    fn draw_window_resize_borders(&self, ctx: &egui::Context, rect: Rect) {
        if self.state.is_maximized || self.state.is_fullscreen {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let m = 6.0;
        let left = (pos.x - rect.left()).abs() <= m;
        let right = (rect.right() - pos.x).abs() <= m;
        let top = (pos.y - rect.top()).abs() <= m;
        let bottom = (rect.bottom() - pos.y).abs() <= m;

        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (_, true, true, _) => Some(ResizeDirection::NorthEast),
            (true, _, _, true) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, _, _, _) => Some(ResizeDirection::West),
            (_, true, _, _) => Some(ResizeDirection::East),
            (_, _, true, _) => Some(ResizeDirection::North),
            (_, _, _, true) => Some(ResizeDirection::South),
            _ => None,
        };

        if let Some(direction) = dir {
            let icon = match direction {
                ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
                ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
                ResizeDirection::NorthWest | ResizeDirection::SouthEast => {
                    egui::CursorIcon::ResizeNwSe
                }
                ResizeDirection::NorthEast | ResizeDirection::SouthWest => {
                    egui::CursorIcon::ResizeNeSw
                }
            };
            ctx.set_cursor_icon(icon);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        }
    }

    fn render_video_stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        if let Some(mpv) = &self.state.mpv_opengl {
            ui.painter()
                .add(make_mpv_video_paint_callback(rect, Arc::clone(mpv)));
        } else {
            paint_audio_backdrop(&self.state, ui.painter(), rect);
            let tokens = self.state.tokens();
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.centered_and_justified(|ui| {
                    Frame::new()
                        .fill(tokens.l2_popover)
                        .stroke(egui::Stroke::new(1.0, tokens.border_glass))
                        .corner_radius(egui::CornerRadius::same(16))
                        .inner_margin(egui::Margin::symmetric(28, 22))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("模拟视频舞台 · {}", self.state.filename))
                                        .size(16.0)
                                        .strong()
                                        .color(tokens.fg_primary),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(
                                        "未检测到可用的 Win7 libmpv-2.dll，已自动降级为模拟播放模式。",
                                    )
                                    .size(12.0)
                                    .color(tokens.fg_secondary),
                                );
                            });
                        });
                });
            });
        }

        let sense = ui.interact(rect, Id::unique("candy_video_canvas_click"), Sense::click());
        if sense.double_clicked() {
            self.state.toggle_fullscreen(ui.ctx());
        } else if sense.clicked() {
            if self.state.active_popover.is_some() {
                self.state.active_popover = None;
            } else {
                self.state.toggle_play_pause();
            }
        }
    }
}

impl eframe::App for CandyWin7App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_candy_visuals(&ctx, &self.state.tokens());
        self.handle_shortcuts_and_drops(&ctx);
        self.state.tick_playback(&ctx);

        let stage_bg = self.state.tokens().l0_stage;
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(stage_bg))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                self.draw_window_resize_borders(&ctx, rect);

                if self.state.mini_mode {
                    render_mini_bar(&mut self.state, ui, &ctx, rect);
                    return;
                }

                if self.state.stage_mode == StageMode::Empty {
                    render_empty_stage(&mut self.state, ui, &ctx, rect);
                } else if self.state.is_audio_stage() {
                    render_audio_stage(&mut self.state, ui, rect);
                } else {
                    self.render_video_stage(ui, rect);
                }

                let show_hud = self.state.stage_mode != StageMode::Video
                    || self.state.audio_only_mode
                    || self.state.active_paused()
                    || self.state.show_playlist
                    || self.state.active_popover.is_some()
                    || self.state.show_specs_card
                    || self.state.show_settings
                    || self.state.hud_last_activity.elapsed().as_secs_f32() < HUD_IDLE_HIDE_SECS;

                if show_hud {
                    render_titlebar(&mut self.state, &ctx, rect);
                    // 1:1 with GPUI: floating bottom control capsule stays visible across Empty, Video, and Audio!
                    render_control_bar(&mut self.state, &ctx, rect);
                }

                render_overlays(&mut self.state, &ctx, rect);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.state.persist_current_position();
        self.state.save_settings();
        if let Some(mpv) = &self.state.mpv_opengl {
            mpv.destroy_opengl_render_context();
        }
    }
}

fn resolve_portable_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.join("data");
    }
    PathBuf::from("data")
}
