//! `CandyWin7App`: Backend-agnostic `egui` application orchestrating the 1:1 GPUI visual layout,
//! Win10/11 D3D11+DirectComposition transparent HDR video underlay OR Win7/Unix single-window
//! `libmpv` OpenGL video stage, Pure-Audio stage, Mini Music Mode, and overlays.

use crate::audio_view::{paint_audio_backdrop, render_audio_stage, render_mini_bar};
use crate::backdrop::{AudioBackdropPalette, build_backdrop_color_image};
use crate::chrome::cadence_aura::CadenceAuraState;
use crate::chrome::control_bar::render_control_bar;
use crate::chrome::empty_stage::render_empty_stage;
use crate::chrome::titlebar::render_titlebar;
use crate::components::icons::IconAtlas;
use crate::overlays::render_overlays;
use crate::renderer::{RendererDiagnostics, RendererKind};
use crate::state::{PlayerState, StageMode, VideoTuneState, upload_texture};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{apply_candy_visuals, setup_candy_fonts};
use crate::video_layer::make_mpv_video_paint_callback;
use candy_core::config::settings::Settings;
use candy_core::state::{LoopMode, PinMode};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::HistoryRepo;
use candy_engine::backend::{EngineTelemetry, PlaybackEngine};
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
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        egui_ctx: &egui::Context,
        data_dir: PathBuf,
        settings: Settings,
        engine: Arc<dyn PlaybackEngine>,
        mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
        has_d3d11_video: bool,
        mpv_init_error: Option<String>,
        renderer_diag: RendererDiagnostics,
        initial_files: Vec<PathBuf>,
    ) -> Self {
        let loaded_cjk_font = setup_candy_fonts(egui_ctx);
        let i18n = I18nDict::load(settings.general.language);
        let history = LibraryDb::open(&data_dir.join("library.sqlite"))
            .ok()
            .map(HistoryRepo::new);
        let recent_history = history
            .as_ref()
            .and_then(|r| r.list_all().ok())
            .unwrap_or_default();

        let init_vol = u16::from(settings.playback.volume_percent).clamp(1, 100);
        let _ = engine.set_volume(init_vol);

        let default_palette = AudioBackdropPalette::mineral_cobalt();
        let default_backdrop = upload_texture(
            egui_ctx,
            "candy_backdrop_init",
            build_backdrop_color_image(default_palette),
        );

        let platform = candy_platform::create_platform_services();
        let keymaps = candy_core::config::keymaps::KeymapTable::load_or_default(
            &data_dir.join("keymaps.toml"),
        );

        let mut state = PlayerState {
            engine,
            mpv_opengl,
            has_d3d11_video,
            mpv_init_error,
            renderer_diag,
            loaded_cjk_font,
            close_requested: false,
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
            platform,
            keymaps,
            ui: crate::state::OverlayUiState::default(),
        };

        apply_candy_visuals(egui_ctx, &state.tokens());

        if !initial_files.is_empty() {
            state.ingest_paths(egui_ctx, &initial_files, true);
        }

        Self { state }
    }

    pub fn set_initial_window_state(&mut self, w: u32, h: u32, maximized: bool) {
        self.state.saved_normal_size = Vec2::new(w as f32, h as f32);
        self.state.is_maximized = maximized;
    }

    pub fn sync_window_maximized(&mut self, maximized: bool) {
        self.state.is_maximized = maximized;
    }

    pub fn settings(&self) -> &Settings {
        &self.state.settings
    }

    #[cfg(target_family = "windows")]
    pub fn is_fullscreen(&self) -> bool {
        self.state.is_fullscreen
    }

    #[cfg(target_family = "windows")]
    pub fn is_mini_mode(&self) -> bool {
        self.state.mini_mode
    }

    pub fn is_mini_or_fullscreen(&self) -> bool {
        self.state.mini_mode || self.state.is_fullscreen
    }

    pub fn close_requested(&self) -> bool {
        self.state.close_requested
    }

    pub fn mark_close_requested(&mut self) {
        self.state.close_requested = true;
    }

    pub fn update_saved_geometry(
        &mut self,
        pos: Option<(i32, i32)>,
        pos_px: Option<(i32, i32)>,
        size: (u32, u32),
        maximized: bool,
    ) {
        self.state.settings.general.saved_window_pos = pos;
        self.state.settings.general.saved_window_pos_px = pos_px;
        self.state.settings.general.saved_window_size = size;
        self.state.settings.general.saved_window_maximized = maximized;
    }

    pub fn update_saved_maximized(&mut self, maximized: bool) {
        self.state.settings.general.saved_window_maximized = maximized;
    }

    /// True when the Win10/11 `DualLayerHdrHost` `video_hwnd` should be shown strictly underneath
    /// `ui_hwnd` and `ui_hwnd` must clear transparent (`RGBA(0,0,0,0)`) over the video stage.
    pub fn is_active_d3d11_video(&self) -> bool {
        self.state.renderer_diag.kind == RendererKind::D3d11Dcomp
            && self.state.has_d3d11_video
            && self.state.stage_mode == StageMode::Video
            && !self.state.audio_only_mode
            && !self.state.mini_mode
            && !self.state.is_demo_active()
    }

    pub fn frame_clear_rgba(&self) -> [f32; 4] {
        if self.is_active_d3d11_video() {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            let bg = self.state.tokens().l0_stage;
            [
                f32::from(bg.r()) / 255.0,
                f32::from(bg.g()) / 255.0,
                f32::from(bg.b()) / 255.0,
                1.0,
            ]
        }
    }

    /// Returns `(state_code: 0=idle, 1=playing, 2=paused, position_sec, duration_sec)` for Win7+ `ITaskbarList3`.
    #[cfg(target_family = "windows")]
    pub fn taskbar_progress_state(&self) -> (u8, f64, f64) {
        if self.state.current_index.is_none() || self.state.stage_mode == StageMode::Empty {
            return (0, 0.0, 0.0);
        }
        let dur = self.state.active_duration_sec();
        let pos = self.state.active_position_sec();
        if self.state.active_paused() {
            (2, pos, dur)
        } else {
            (1, pos, dur)
        }
    }

    #[cfg(target_family = "windows")]
    pub fn has_prev_next(&self) -> bool {
        self.state.playlist.len() > 1
    }

    #[cfg(target_family = "windows")]
    pub fn taskbar_prev(&mut self, ctx: &egui::Context) {
        self.state.step_playlist(ctx, -1);
    }

    #[cfg(target_family = "windows")]
    pub fn taskbar_toggle_play_pause(&mut self) {
        self.state.toggle_play_pause();
    }

    #[cfg(target_family = "windows")]
    pub fn taskbar_next(&mut self, ctx: &egui::Context) {
        self.state.step_playlist(ctx, 1);
    }

    pub fn tick_while_minimized(&mut self, ctx: &egui::Context) {
        self.state.tick_playback(ctx, true);
    }

    /// Rebuild cached GPU textures after a D3D11 `DXGI_ERROR_DEVICE_REMOVED` recovery.
    pub fn invalidate_gpu_textures(&mut self, ctx: &egui::Context) {
        self.state.icons.clear();
        self.state.cadence.invalidate_texture();
        let backdrop = upload_texture(
            ctx,
            "candy_backdrop_recovered",
            build_backdrop_color_image(self.state.current_palette),
        );
        self.state.backdrop_tex = Some(backdrop);
        self.state.prev_backdrop_tex = None;
        self.state.cover_tex = None;
        self.state.cover_hash = None;
    }

    fn any_modal_open(&self) -> bool {
        self.state.show_settings
            || self.state.show_open_url
            || self.state.show_goto_time
            || self.state.pending_folder_import.is_some()
            || self.state.ui.show_quick_search
            || self.state.ui.show_contact_sheet
            || self.state.ui.show_gif_snap
            || self.state.ui.error_card.is_some()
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
            let vp = ctx.input(|i| i.viewport_rect());
            let split_x = crate::overlays::drop_split_x(vp);
            let ptr_x = ctx.input(|i| i.pointer.hover_pos().map(|p| p.x).unwrap_or(0.0));
            let append_only = vp.width() > 320.0 && ptr_x >= split_x;
            self.state.ingest_paths(ctx, &dropped, !append_only);
        }

        let pointer_moved =
            ctx.input(|i| i.pointer.delta().length_sq() > 0.5 || i.pointer.any_down());
        if pointer_moved {
            self.state.hud_last_activity = Instant::now();
        }

        // While recording a custom hotkey in Settings, let the Settings modal consume ALL keys
        // (including Escape to cancel recording) without firing global playback shortcuts.
        if self.state.ui.recording_hotkey_id.is_some() {
            return;
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);
        let modal_open = self.any_modal_open();

        if ctx.input(|i| i.key_pressed(Key::K)) && ctrl {
            self.state.ui.show_quick_search = !self.state.ui.show_quick_search;
            self.state.ui.quick_search_query.clear();
            self.state.ui.quick_search_selected = 0;
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.state.ui.context_menu.is_some() {
                self.state.ui.context_menu = None;
            } else if self.state.ui.error_card.is_some() {
                self.state.ui.error_card = None;
            } else if self.state.pending_folder_import.is_some() {
                self.state.pending_folder_import = None;
            } else if self.state.ui.show_quick_search {
                self.state.ui.show_quick_search = false;
            } else if self.state.ui.show_contact_sheet {
                self.state.ui.show_contact_sheet = false;
            } else if self.state.ui.show_gif_snap {
                self.state.ui.show_gif_snap = false;
            } else if self.state.ui.playlist_loop_menu_open
                || self.state.ui.playlist_sort_menu_open
                || self.state.ui.playlist_more_menu_open
            {
                self.state.ui.playlist_loop_menu_open = false;
                self.state.ui.playlist_sort_menu_open = false;
                self.state.ui.playlist_more_menu_open = false;
            } else if self.state.active_popover.is_some() {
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
            return;
        }

        if modal_open {
            return;
        }

        let alt = ctx.input(|i| i.modifiers.alt);
        if ctx.input(|i| i.key_pressed(Key::Z)) && ctrl {
            self.state.undo_playlist_delete(ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::Comma)) && ctrl {
            self.state.show_settings = !self.state.show_settings;
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::T)) && ctrl {
            self.state.toggle_pin(ctx);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.state.current_index.is_none() {
                self.state.resume_last_or_open(ctx);
            } else {
                self.state.toggle_play_pause();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            let step = f64::from(self.state.settings.playback.seek_backward_secs);
            self.state.seek_relative(-step);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            let step = f64::from(self.state.settings.playback.seek_forward_secs);
            self.state.seek_relative(step);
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
        if ctx.input(|i| i.key_pressed(Key::OpenBracket))
            || (!ctrl && !alt && ctx.input(|i| i.key_pressed(Key::X)))
        {
            self.state.set_speed(self.state.speed - 0.1);
        }
        if ctx.input(|i| i.key_pressed(Key::CloseBracket))
            || (!ctrl && !alt && ctx.input(|i| i.key_pressed(Key::C)))
        {
            self.state.set_speed(self.state.speed + 0.1);
        }
        if ctx.input(|i| i.key_pressed(Key::Backspace))
            || (!ctrl && !alt && ctx.input(|i| i.key_pressed(Key::Z)))
        {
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
        if ctx.input(|i| i.key_pressed(Key::S)) && ((!ctrl && !alt) || (alt && !ctrl)) {
            self.state.take_screenshot();
        }
        if ctx.input(|i| i.key_pressed(Key::M)) {
            if ctrl {
                self.state.toggle_mini_mode(ctx);
            } else {
                self.state.toggle_mute();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::F11)) && !ctrl && !alt {
            self.state.toggle_fullscreen(ctx);
        }
        if ((ctx.input(|i| i.key_pressed(Key::Q)) && !ctrl && !alt)
            || (ctx.input(|i| i.key_pressed(Key::E)) && ctrl && !alt))
            && self.state.stage_mode == StageMode::Video
            && !self.state.audio_only_mode
        {
            self.state.toggle_popover(crate::state::ActivePopover::Video);
        }
        if ctx.input(|i| i.key_pressed(Key::A)) && alt {
            self.state.toggle_popover(crate::state::ActivePopover::Audio);
        }
        if ctx.input(|i| i.key_pressed(Key::H)) && alt {
            if self.state.is_audio_stage() {
                self.state.toggle_popover(crate::state::ActivePopover::Lyrics);
            } else {
                self.state.toggle_popover(crate::state::ActivePopover::Subtitle);
            }
        }
        if ctx.input(|i| i.key_pressed(Key::L) || i.key_pressed(Key::P)) && !ctrl && !alt {
            self.state.show_playlist = !self.state.show_playlist;
        }
        if ctx.input(|i| i.key_pressed(Key::Tab)) && self.state.stage_mode != StageMode::Empty {
            self.state.show_specs_card = !self.state.show_specs_card;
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
        if self.is_active_d3d11_video() {
            // Win10/11 DirectComposition dual-layer HDR: keep the video canvas strictly transparent
            // so `DualLayerHdrHost`'s 10-bit HDR `video_hwnd` composites cleanly underneath!
        } else if let Some(mpv) = &self.state.mpv_opengl {
            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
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
                                    egui::RichText::new(format!(
                                        "模拟视频舞台 · {}",
                                        self.state.filename
                                    ))
                                    .size(16.0)
                                    .strong()
                                    .color(tokens.fg_primary),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(
                                        "未检测到可用的 libmpv-2.dll，已自动降级为模拟播放模式。",
                                    )
                                    .size(12.0)
                                    .color(tokens.fg_secondary),
                                );
                            });
                        });
                });
            });
        }

        let sense = ui.interact(
            rect,
            Id::unique("candy_video_canvas_click"),
            Sense::click_and_drag(),
        );
        let left_act = if self.state.settings.playback.click_canvas_to_pause {
            candy_core::config::settings::MouseClickAction::TogglePlayPause
        } else {
            self.state.settings.playback.mouse_left_click
        };
        if sense.secondary_clicked()
            && let Some(pos) = sense.interact_pointer_pos()
        {
            self.state.ui.context_menu = Some(crate::state::ContextMenuKind::Canvas { pos });
        } else if sense.middle_clicked() {
            let act = self.state.settings.playback.mouse_middle_click;
            self.execute_mouse_action(act, ui.ctx());
        } else if sense.double_clicked() {
            let act = self.state.settings.playback.mouse_left_double_click;
            self.execute_mouse_action(act, ui.ctx());
        } else if left_act == candy_core::config::settings::MouseClickAction::DragWindow
            && crate::components::widgets::should_start_window_drag(
                ui.ctx(),
                &sense,
                self.state.is_fullscreen,
            )
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        } else if sense.clicked() {
            if self.state.active_popover.is_some() || self.state.ui.context_menu.is_some() {
                self.state.active_popover = None;
                self.state.ui.context_menu = None;
            } else if left_act != candy_core::config::settings::MouseClickAction::DragWindow {
                self.execute_mouse_action(left_act, ui.ctx());
            }
        }
        if sense.hovered()
            && self.state.active_popover.is_none()
            && self.state.ui.context_menu.is_none()
            && !self.any_modal_open()
        {
            let sy = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            if sy.abs() > 1.0 {
                match self.state.settings.playback.mouse_wheel {
                    candy_core::config::settings::MouseWheelAction::Volume => {
                        let delta = if sy > 0.0 { 5i32 } else { -5i32 };
                        let next = (i32::from(self.state.volume) + delta).clamp(0, 500) as u16;
                        self.state.set_volume(next);
                    }
                    candy_core::config::settings::MouseWheelAction::Seek => {
                        let step = if sy > 0.0 {
                            f64::from(self.state.settings.playback.seek_forward_secs)
                        } else {
                            -f64::from(self.state.settings.playback.seek_backward_secs)
                        };
                        self.state.seek_relative(step);
                    }
                    candy_core::config::settings::MouseWheelAction::None => {}
                }
            }
        }
    }

    fn execute_mouse_action(
        &mut self,
        act: candy_core::config::settings::MouseClickAction,
        ctx: &egui::Context,
    ) {
        use candy_core::config::settings::MouseClickAction;
        match act {
            MouseClickAction::TogglePlayPause => self.state.toggle_play_pause(),
            MouseClickAction::ToggleFullscreen => self.state.toggle_fullscreen(ctx),
            MouseClickAction::ToggleMute => self.state.toggle_mute(),
            MouseClickAction::DragWindow | MouseClickAction::None => {}
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        apply_candy_visuals(&ctx, &self.state.tokens());
        self.handle_shortcuts_and_drops(&ctx);

        let stage_bg = if self.is_active_d3d11_video() {
            Color32::TRANSPARENT
        } else {
            self.state.tokens().l0_stage
        };

        let mut d3d11_hud_hidden = false;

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
                    let bg_sense = ui.interact(
                        rect,
                        Id::unique("candy_empty_stage_ctx"),
                        Sense::click_and_drag(),
                    );
                    if bg_sense.secondary_clicked()
                        && let Some(pos) = bg_sense.interact_pointer_pos()
                    {
                        self.state.ui.context_menu =
                            Some(crate::state::ContextMenuKind::Canvas { pos });
                    } else if bg_sense.double_clicked() && !self.state.is_fullscreen {
                        self.state.is_maximized = !self.state.is_maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.state.is_maximized));
                    } else if crate::components::widgets::should_start_window_drag(
                        &ctx,
                        &bg_sense,
                        self.state.is_fullscreen,
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    } else if bg_sense.clicked() {
                        self.state.active_popover = None;
                        self.state.ui.context_menu = None;
                    }
                    render_empty_stage(&mut self.state, ui, &ctx, rect);
                } else if self.state.is_audio_stage() {
                    let bg_sense = ui.interact(
                        rect,
                        Id::unique("candy_audio_stage_ctx"),
                        Sense::click_and_drag(),
                    );
                    if bg_sense.secondary_clicked()
                        && let Some(pos) = bg_sense.interact_pointer_pos()
                    {
                        self.state.ui.context_menu =
                            Some(crate::state::ContextMenuKind::Canvas { pos });
                    } else if bg_sense.double_clicked() {
                        self.state.toggle_fullscreen(&ctx);
                    } else if crate::components::widgets::should_start_window_drag(
                        &ctx,
                        &bg_sense,
                        self.state.is_fullscreen,
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    } else if bg_sense.clicked()
                        && (self.state.active_popover.is_some()
                            || self.state.ui.context_menu.is_some())
                    {
                        self.state.active_popover = None;
                        self.state.ui.context_menu = None;
                    }
                    render_audio_stage(&mut self.state, ui, rect);
                } else {
                    self.render_video_stage(ui, rect);
                }

                let hovering_chrome = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| {
                    p.y <= rect.top() + 56.0 || p.y >= rect.bottom() - 104.0
                });
                let hud_idle_elapsed = self.state.hud_last_activity.elapsed().as_secs_f32();
                let hud_pinned_open = self.state.stage_mode != StageMode::Video
                    || self.state.audio_only_mode
                    || self.state.settings.general.chrome_always_visible
                    || self.state.active_paused()
                    || hovering_chrome
                    || self.state.show_playlist
                    || self.state.active_popover.is_some()
                    || self.state.show_specs_card
                    || self.state.ui.context_menu.is_some()
                    || self.any_modal_open();
                let show_hud = hud_pinned_open || hud_idle_elapsed < HUD_IDLE_HIDE_SECS;

                if !hud_pinned_open && hud_idle_elapsed < HUD_IDLE_HIDE_SECS {
                    let rem = (HUD_IDLE_HIDE_SECS - hud_idle_elapsed).max(0.05);
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(rem));
                }

                let hud_t = crate::components::motion::animate_presence(
                    &ctx,
                    "candy_hud_chrome_presence",
                    show_hud,
                    160.0,
                    220.0,
                );
                self.state.ui.chrome_visible = hud_t > 0.005;
                if hud_t > 0.005 {
                    render_titlebar(&mut self.state, &ctx, rect, hud_t);
                    render_control_bar(&mut self.state, &ctx, rect, hud_t);
                }

                render_overlays(&mut self.state, &ctx, rect);

                d3d11_hud_hidden = self.is_active_d3d11_video()
                    && hud_t <= 0.005
                    && !self.state.show_playlist
                    && self.state.active_popover.is_none()
                    && !self.state.show_specs_card
                    && self.state.toast_message.is_none()
                    && self.state.ui.context_menu.is_none()
                    && !self.any_modal_open();
            });

        self.state.tick_playback(&ctx, d3d11_hud_hidden);
        crate::components::motion::reset_tooltip_if_unused(&ctx);
    }

    pub fn on_exit(&mut self) {
        self.state.persist_current_position();
        self.state.save_settings();
        if let Some(mpv) = &self.state.mpv_opengl {
            mpv.destroy_opengl_render_context();
        }
    }
}

pub fn resolve_portable_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.join("data");
    }
    PathBuf::from("data")
}
