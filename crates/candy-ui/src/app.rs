//! `CandyApp`: Backend-agnostic `egui` application orchestrating the unified visual layout,
//! Win10/11 D3D11+DirectComposition 10-bit HDR video underlay, macOS 13+ native Metal EDR
//! (`CAMetalLayer` RGBA16Float + zero-copy `IOSurface`), Win7/Unix single-window OpenGL stage,
//! Pure-Audio stage, Mini Music Mode, and overlays.

use crate::audio_view::{render_audio_stage, render_mini_bar};
use crate::backdrop::build_backdrop_color_image;
use crate::chrome::cadence_aura::CadenceAuraState;
use crate::chrome::control_bar::render_control_bar;
use crate::chrome::decoder_missing::render_decoder_missing_stage;
use crate::chrome::empty_stage::render_empty_stage;
use crate::chrome::titlebar::render_titlebar;
use crate::components::icons::IconAtlas;
use crate::components::motion;
use crate::overlays::render_overlays;
use crate::renderer::{RendererDiagnostics, RendererKind};
use crate::state::{PlayerState, StageMode, VideoTuneState, upload_texture};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{apply_candy_visuals_ex, setup_candy_fonts};
use crate::video_layer::make_mpv_video_paint_callback;
use candy_core::config::settings::Settings;
use candy_core::state::{LoopMode, PinMode};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::HistoryRepo;
use candy_engine::backend::{EngineTelemetry, PlaybackEngine};
use candy_engine::mpv::client::MpvPlaybackEngine;
#[cfg(not(target_os = "macos"))]
use egui::ResizeDirection;
use egui::{Color32, Frame, Id, Key, Rect, Sense, Vec2, ViewportCommand};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const HUD_IDLE_HIDE_SECS: f32 = 2.8;

/// Immutable Frame-N compositor snapshot captured immediately before `CentralPanel` renders,
/// guaranteeing that `CentralPanel`'s clear fill, Win32 `DualLayerHdrHost`, and macOS Metal
/// video pass agree on the exact same frame state even when a click or `tick_playback()` mutates
/// `stage_mode` or `mini_mode` later in the same frame.
#[derive(Debug, Clone, Copy)]
pub struct FrameRenderSnapshot {
    pub is_active_d3d11_video: bool,
    pub is_active_metal_video: bool,
    pub is_transparent_mini_mode: bool,
    pub is_mini_mode: bool,
    pub is_fullscreen: bool,
    pub is_stealth_cloaked: bool,
    pub frame_clear_rgba: [f32; 4],
    pub metal_video_params: (bool, bool, f32, f32),
}

pub struct CandyApp {
    state: PlayerState,
    last_applied_hdr_dimmed: Option<bool>,
    last_applied_subpixel_binning: Option<bool>,
    frame_snapshot: FrameRenderSnapshot,
}

impl CandyApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        egui_ctx: &egui::Context,
        data_paths: candy_core::config::DataPaths,
        settings: Settings,
        engine: Arc<dyn PlaybackEngine>,
        mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
        has_d3d11_video: bool,
        mpv_init_error: Option<String>,
        renderer_diag: RendererDiagnostics,
        initial_targets: Vec<String>,
        initial_scale: f32,
    ) -> Self {
        let logger =
            candy_core::logging::LogController::init(&data_paths.root, settings.advanced.debug_logging)
                .ok();
        let loaded_cjk_font = setup_candy_fonts(egui_ctx);
        let i18n = I18nDict::load(settings.general.language);
        let db_path = resolve_migrated_db_path(&data_paths);
        let shared_db = LibraryDb::open(&db_path).ok();
        let history = shared_db.as_ref().cloned().map(HistoryRepo::new);
        let recent_history = Vec::new();

        let init_vol = u16::from(settings.playback.volume_percent).min(100);
        let _ = engine.set_volume(init_vol);

        let platform = candy_platform::create_platform_services();
        if settings.associations.keep_on_startup
            && !settings.associations.selected_extensions.is_empty()
        {
            let _ = platform.apply_file_associations(&settings.associations.selected_extensions);
        }
        let keymaps = candy_core::config::keymaps::KeymapTable::load_or_default(
            &data_paths.keymaps_toml,
        );
        let (bg_tx, bg_rx) = std::sync::mpsc::channel();
        let persisted_playlist = Vec::new();
        let (db_tx, db_worker, startup_library_rx, startup_cancel) =
            crate::state::spawn_db_writer_with_startup_load(shared_db, egui_ctx.clone());
        let init_sub_scale =
            (f64::from(settings.av.subtitle_font_size_px) / 20.0).clamp(0.7, 1.6);

        let init_pin = settings.general.pin_mode;
        let init_on_top = init_pin == PinMode::Always;
        if init_on_top {
            egui_ctx.send_viewport_cmd(ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
        }

        let is_metal = renderer_diag.kind == RendererKind::MacosMetal;
        let mut state = PlayerState {
            egui_ctx: egui_ctx.clone(),
            engine,
            mpv_opengl,
            has_d3d11_video,
            mpv_init_error,
            pending_mpv_reload: None,
            renderer_diag,
            loaded_cjk_font,
            close_requested: false,
            data_dir: data_paths.root,
            is_portable: data_paths.is_portable,
            config_path: data_paths.config_toml,
            keymaps_path: data_paths.keymaps_toml,
            cache_dir: data_paths.cache_dir,
            settings,
            i18n,
            history,
            recent_history,
            icons: IconAtlas::default(),
            cadence: CadenceAuraState::default(),
            hdr_dimmed: false,
            display_hdr_enabled: false,
            force_sdr_map_override: false,
            cached_gpus: None,
            bg_tx,
            bg_rx,
            db_tx: Some(db_tx),
            db_worker,
            track_gen: 0,
            playlist_gen: 0,
            media_loaded: false,
            video_frame_ready: false,
            video_reveal_deadline: None,
            pending_video_surface_reset: false,
            last_persisted_pos_sec: -1.0,
            cached_fingerprint: None,
            playlist: persisted_playlist,
            current_index: None,
            stage_mode: StageMode::Empty,
            audio_only_mode: false,
            telemetry: EngineTelemetry::default(),
            volume: init_vol,
            muted: false,
            speed: 1.0,
            loop_mode: LoopMode::Sequential,
            ab_loop_a: None,
            ab_loop_b: None,
            intro_skipped_for_track: false,
            outro_triggered_for_track: false,
            last_seek_instant: None,
            hardware_fallback_shown: false,
            video_tune: VideoTuneState::default(),
            sub_delay_sec: 0.0,
            sub_scale: init_sub_scale,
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
            prev_cover_tex: None,
            cover_fade_started: None,
            cover_hash: None,
            vinyl_cover_cache: [None, None],
            current_palette: None,
            backdrop_tex: None,
            prev_backdrop_tex: None,
            backdrop_rgba: None,
            prev_backdrop_rgba: None,
            backdrop_fade_started: None,
            backdrop_dirty_while_mini: false,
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
            pending_folder_remaining: Vec::new(),
            pending_folder_auto_play: true,
            mini_mode: false,
            mini_show_playlist: false,
            mini_show_clock: false,
            pin_mode: init_pin,
            last_applied_on_top: init_on_top,
            // Defer stealth arming until cursor enters window bounds so launching via
            // Explorer/Finder outside window bounds never cold-start-cloaks the player.
            stealth_armed: false,
            stealth_hidden: false,
            saved_normal_size: Vec2::new(1120.0, 680.0),
            saved_was_maximized: false,
            is_maximized: false,
            is_fullscreen: false,
            hud_last_activity: Instant::now(),
            toast_message: None,
            last_saved_pos_at: Instant::now(),
            platform,
            logger,
            native_window_raw: None,
            window_center_px: None,
            edr_headroom: 1.0,
            keymaps,
            ui: {
                let mut ui = crate::state::OverlayUiState::default();
                let has_rx = startup_library_rx.is_some();
                ui.startup_library_rx = startup_library_rx;
                ui.startup_cancel = Some(startup_cancel);
                ui.startup_pending
                    .store(has_rx, std::sync::atomic::Ordering::Relaxed);
                ui
            },
        };

        state.apply_engine_smart_policy();
        apply_candy_visuals_ex(egui_ctx, &state.tokens(), is_metal, initial_scale);
        let last_applied_hdr_dimmed = Some(state.hdr_dimmed);
        let last_applied_subpixel_binning = Some(initial_scale >= 1.5);

        if !initial_targets.is_empty() {
            state.open_target_strings(egui_ctx, &initial_targets, true);
        }

        let init_bg = state.tokens().l0_stage;
        let frame_snapshot = FrameRenderSnapshot {
            is_active_d3d11_video: false,
            is_active_metal_video: false,
            is_transparent_mini_mode: false,
            is_mini_mode: false,
            is_fullscreen: false,
            is_stealth_cloaked: false,
            frame_clear_rgba: [
                f32::from(init_bg.r()) / 255.0,
                f32::from(init_bg.g()) / 255.0,
                f32::from(init_bg.b()) / 255.0,
                1.0,
            ],
            metal_video_params: (false, false, 1.0, 1.0),
        };

        Self {
            state,
            last_applied_hdr_dimmed,
            last_applied_subpixel_binning,
            frame_snapshot,
        }
    }

    pub fn set_native_window_raw(&mut self, ctx: &egui::Context, raw: Option<isize>) {
        self.state.native_window_raw = raw;
        if let Some(r) = raw {
            let inside = candy_platform::video_host::is_cursor_inside_window_raw(r);
            self.state.ui.cursor_inside_window = inside;
            if !inside && self.state.stage_mode == StageMode::Video {
                self.state.hud_last_activity =
                    Instant::now() - std::time::Duration::from_secs(10);
            }
        }
        if self.state.desired_window_always_on_top() {
            self.state.sync_window_always_on_top(ctx, true);
        }
    }

    pub fn set_drag_state(&mut self, hovered: bool, cursor_pos: Option<egui::Pos2>) {
        self.state.ui.drag_hovered = hovered;
        if hovered {
            if cursor_pos.is_some() {
                self.state.ui.drag_cursor_pos = cursor_pos;
            }
        } else if cursor_pos.is_some() {
            // Preserve the final cursor pos through the same-frame DroppedFile ingest.
            self.state.ui.drag_cursor_pos = cursor_pos;
        }
    }

    pub fn is_drag_hovered(&self) -> bool {
        self.state.ui.drag_hovered
    }

    pub fn is_mini_lyrics_open(&self) -> bool {
        self.state.ui.mini_lyrics_open
    }

    pub fn is_audio_min_size_mode(&self) -> bool {
        self.state.mini_mode || self.state.is_audio_stage()
    }

    pub fn take_pending_smart_resize(&mut self) -> Option<crate::state::SmartResizeRequest> {
        self.state.ui.pending_smart_resize.take()
    }

    pub fn on_manual_window_resized(&mut self) {
        self.state.ui.window_scale_preset = None;
    }

    pub fn notify_manual_scale_applied(&mut self, factor: f32, clamped: bool) {
        let label = format!("{factor:.1}×");
        let msg = if clamped {
            format!("窗口缩放 {label}（已适配屏幕最大区域）")
        } else {
            format!("窗口缩放 {label}")
        };
        self.state
            .show_toast_kind(msg, crate::state::ToastKind::Success, None);
    }

    pub fn silence_before_exit(&mut self) {
        self.state.silence_before_exit();
    }

    pub fn set_initial_window_state(&mut self, w: u32, h: u32, maximized: bool) {
        self.state.saved_normal_size = Vec2::new(w as f32, h as f32);
        self.state.is_maximized = maximized;
    }

    pub fn take_pending_mpv_reload(&mut self) -> Option<Option<PathBuf>> {
        self.state.pending_mpv_reload.take()
    }

    pub fn take_pending_video_surface_reset(&mut self) -> bool {
        self.state.take_pending_video_surface_reset()
    }

    pub fn frame_snapshot(&self) -> FrameRenderSnapshot {
        self.frame_snapshot
    }

    pub fn desired_mini_size(&self) -> Vec2 {
        self.state.desired_mini_size()
    }

    pub fn saved_normal_size(&self) -> Vec2 {
        self.state.saved_normal_size
    }

    pub fn set_saved_normal_size(&mut self, sz: Vec2) {
        self.state.saved_normal_size = sz;
    }

    pub fn take_saved_was_maximized(&mut self) -> bool {
        std::mem::take(&mut self.state.saved_was_maximized)
    }

    pub fn apply_reloaded_engine(
        &mut self,
        ctx: &egui::Context,
        engine: Arc<dyn PlaybackEngine>,
        mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
        has_d3d11_video: bool,
        init_error: Option<String>,
    ) {
        if let Some(err) = init_error {
            self.state.mpv_init_error = Some(err);
            let msg = self.state.i18n.tr("decoder_reload_failed_toast").to_string();
            self.state
                .show_toast_kind(msg, crate::state::ToastKind::Warning, None);
            return;
        }
        self.state.engine = engine;
        self.state.mpv_opengl = mpv_opengl;
        self.state.has_d3d11_video = has_d3d11_video;
        self.state.mpv_init_error = None;
        self.state.ui.mpv_error_details_open = false;
        self.state.apply_engine_smart_policy();
        let _ = self.state.engine.set_volume(self.state.volume);
        let _ = self.state.engine.set_muted(self.state.muted);
        let _ = self.state.engine.set_speed(self.state.speed);
        let msg = self.state.i18n.tr("decoder_reloaded_toast").to_string();
        self.state
            .show_toast_kind(msg, crate::state::ToastKind::Success, None);
        if let Some(idx) = self.state.current_index {
            self.state.play_index(ctx, idx);
        }
        ctx.request_repaint();
    }

    pub fn sync_window_maximized(&mut self, maximized: bool) {
        self.state.is_maximized = maximized;
    }

    pub fn sync_window_fullscreen(&mut self, ctx: &egui::Context, fullscreen: bool) {
        let was_fs = self.state.is_fullscreen;
        self.state.is_fullscreen = fullscreen;
        if was_fs && !fullscreen {
            self.state.sync_window_always_on_top(ctx, true);
        }
    }

    pub fn on_window_minimized(&mut self) {
        if self.state.settings.playback.pause_on_minimize_or_lock && self.state.is_playing() {
            self.state.toggle_play_pause();
        }
    }

    pub fn on_session_locked(&mut self) {
        self.state.on_session_locked();
    }

    #[cfg(target_family = "windows")]
    pub fn on_audio_endpoint_disconnected(&mut self) {
        self.state.on_audio_endpoint_disconnected();
    }

    #[cfg(target_family = "windows")]
    pub fn handle_system_media_key(
        &mut self,
        ctx: &egui::Context,
        key: candy_platform::windows::media_keys::SystemMediaKey,
    ) {
        use candy_platform::windows::media_keys::SystemMediaKey;
        match key {
            SystemMediaKey::PlayPause => self.state.toggle_play_pause(),
            SystemMediaKey::Stop => self.state.stop_playback(),
            SystemMediaKey::NextTrack => self.state.step_playlist(ctx, 1),
            SystemMediaKey::PrevTrack => self.state.step_playlist(ctx, -1),
        }
    }

    pub fn open_external_targets(&mut self, ctx: &egui::Context, targets: &[String]) {
        self.state.open_target_strings(ctx, targets, true);
    }

    pub fn update_monitor_context(&mut self, center_px: Option<(i32, i32)>, edr_headroom: f32) {
        self.state.update_monitor_context(center_px, edr_headroom);
    }

    pub fn platform(&self) -> &Arc<dyn candy_platform::PlatformServices> {
        &self.state.platform
    }

    pub fn mpv_opengl_engine(&self) -> Option<&MpvPlaybackEngine> {
        self.state.mpv_opengl.as_deref()
    }

    pub fn metal_video_params(&self) -> (bool, bool, f32, f32) {
        self.state.metal_video_params()
    }

    pub fn wants_screen_awake(&self) -> bool {
        self.state.wants_screen_awake()
    }

    pub fn wants_cursor_hidden(&self) -> bool {
        self.state.wants_cursor_hidden()
    }

    pub fn on_window_focused(&mut self, focused: bool) {
        self.state.ui.window_focused = focused;
    }

    pub fn on_cursor_entered(&mut self) {
        self.state.ui.cursor_inside_window = true;
        self.state.hud_last_activity = Instant::now();
        if !self.state.ui.boss_hidden {
            self.state.stealth_hidden = false;
        }
        if self.state.settings.general.stealth_mode {
            self.state.stealth_armed = true;
        }
    }

    pub fn on_cursor_left(&mut self) {
        self.state.ui.cursor_inside_window = false;
        let interactive_open = self.state.ui.dialog_open
            || self.state.active_popover.is_some()
            || self.state.ui.context_menu.is_some()
            || self.state.show_playlist
            || self.state.show_specs_card
            || self.any_modal_open();
        if !interactive_open && self.state.stage_mode == StageMode::Video {
            // Immediately fade video HUD chrome when pointer exits window (matches GPUI).
            self.state.hud_last_activity =
                Instant::now() - std::time::Duration::from_secs(10);
        }
        if self.state.settings.general.stealth_mode && self.state.stealth_armed && !interactive_open
        {
            self.state.stealth_hidden = true;
        }
    }

    pub fn is_stealth_cloaked(&self) -> bool {
        self.state.stealth_hidden
    }

    pub fn settings(&self) -> &Settings {
        &self.state.settings
    }

    pub fn is_fullscreen(&self) -> bool {
        self.state.is_fullscreen
    }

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
            && self.state.video_frame_ready
            && !self.state.audio_only_mode
            && !self.state.mini_mode
            && !self.state.stealth_hidden
    }

    /// True when Mini Mode is active on a per-pixel alpha compositor (`D3D11 + DirectComposition`
    /// or `macOS Metal CAMetalLayer`), so areas outside the floating rounded capsule clear transparent.
    pub fn is_transparent_mini_mode(&self) -> bool {
        self.state.mini_mode
            && !self.state.stealth_hidden
            && matches!(
                self.state.renderer_diag.kind,
                RendererKind::D3d11Dcomp | RendererKind::MacosMetal
            )
    }

    pub fn frame_clear_rgba(&self) -> [f32; 4] {
        if self.is_active_d3d11_video() || self.is_transparent_mini_mode() {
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

    /// Refresh derived textures after a D3D11 `DXGI_ERROR_DEVICE_REMOVED` recovery.
    /// `D3d11DcompRenderer::texture_shadows` already re-uploads active egui textures (including
    /// `cover_tex`), so we preserve `cover_tex` and only rebuild icons & active backdrop!
    pub fn invalidate_gpu_textures(&mut self, ctx: &egui::Context) {
        self.state.icons.clear();
        self.state.cadence.invalidate_texture();
        self.state.vinyl_cover_cache = [None, None];
        if self.state.backdrop_tex.is_some()
            && let Some(pal) = self.state.current_palette
        {
            let backdrop = upload_texture(
                ctx,
                "candy_backdrop_recovered",
                build_backdrop_color_image(pal),
            );
            self.state.backdrop_tex = Some(backdrop);
        }
        self.state.prev_backdrop_tex = None;
        self.state.prev_backdrop_rgba = None;
        self.state.backdrop_fade_started = None;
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
            self.state.ui.drag_hovered = false;
            if self.state.is_decoder_missing()
                && let Some(lib_path) = dropped
                    .iter()
                    .find(|p| candy_engine::mpv::ffi::is_candidate_libmpv_file(p))
                    .cloned()
            {
                self.state.install_or_load_libmpv(ctx, lib_path);
            } else if !self.any_modal_open() {
                let vp = ctx.input(|i| i.viewport_rect());
                let split_x = crate::overlays::drop_split_x(vp);
                let ptr_x = self
                    .state
                    .ui
                    .drag_cursor_pos
                    .or_else(|| ctx.input(|i| i.pointer.hover_pos()))
                    .map(|p| p.x)
                    .unwrap_or(0.0);
                let append_only = vp.width() > 320.0 && ptr_x >= split_x;
                self.state.ingest_paths(ctx, &dropped, !append_only);
            }
            self.state.ui.drag_cursor_pos = None;
        }

        // 4px pointer wake deadzone (`delta^2 >= 16.0`, matches GPUI `exceeds_wake_deadzone`) so
        // high-DPI mouse micro-jitter does not continuously keep video chrome and cursor awake.
        let pointer_activity = ctx.input(|i| {
            i.pointer.delta().length_sq() >= 16.0
                || i.pointer.any_down()
                || i.smooth_scroll_delta.length_sq() > 0.1
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::MouseWheel { .. }))
        });
        if pointer_activity {
            self.state.hud_last_activity = Instant::now();
        }

        // Process active Hold-Right-Arrow accelerate speed state every frame (even before key events).
        // Never mutate `self.state.speed` directly so switching tracks mid-hold never leaks 2.0x speed.
        if let Some(pressed_at) = self.state.ui.hold_right_pressed_at {
            let hold_key = self.state.ui.hold_right_key.unwrap_or(Key::ArrowRight);
            let target_speed = self.state.settings.playback.hold_right_speed.clamp(1.25, 4.0);
            if !self.any_modal_open()
                && self.state.is_playing()
                && ctx.input(|i| i.key_down(hold_key))
            {
                if !self.state.ui.hold_right_triggered && pressed_at.elapsed().as_millis() >= 250 {
                    self.state.ui.hold_right_triggered = true;
                    self.state.ui.hold_speed_active = Some(target_speed);
                    let _ = self.state.engine.set_speed(target_speed);
                } else if !self.state.ui.hold_right_triggered {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
            } else {
                self.state.ui.hold_right_pressed_at = None;
                self.state.ui.hold_right_key = None;
                let _ = self.state.ui.hold_right_pre_speed.take();
                let was_triggered = std::mem::take(&mut self.state.ui.hold_right_triggered);
                self.state.ui.hold_speed_active = None;
                if was_triggered {
                    let _ = self.state.engine.set_speed(self.state.speed);
                } else if !self.any_modal_open() {
                    if self.state.settings.playback.pause_arrow_frame_step
                        && self.state.active_paused()
                    {
                        self.state.frame_step(true);
                    } else {
                        let step = f64::from(self.state.settings.playback.seek_forward_secs);
                        self.state.seek_relative(step);
                    }
                }
            }
        }

        // While recording a custom hotkey in Settings, let the Settings modal consume ALL keys
        // (including Escape to cancel recording) without firing global playback shortcuts.
        if self.state.ui.recording_hotkey_id.is_some() {
            return;
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let modal_open = self.any_modal_open();

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if crate::components::widgets::has_active_dropdown(ctx) {
                crate::components::widgets::close_active_dropdown(ctx);
            } else if self.state.ui.context_menu.is_some() {
                self.state.ui.context_menu = None;
            } else if self.state.ui.error_card.is_some() {
                self.state.ui.error_card = None;
                if !self.state.media_loaded {
                    self.state.stop_playback();
                }
            } else if self.state.pending_folder_import.is_some() {
                self.state.ui.folder_import_remember = false;
                self.state.pending_folder_import = None;
                self.state.advance_pending_folder_queue(ctx);
            } else if self.state.ui.show_quick_search {
                self.state.ui.show_quick_search = false;
            } else if self.state.ui.show_contact_sheet {
                if !self.state.ui.export_busy {
                    self.state.ui.show_contact_sheet = false;
                }
            } else if self.state.ui.show_gif_snap {
                if !self.state.ui.export_busy {
                    self.state.ui.show_gif_snap = false;
                }
            } else if self.state.ui.power_countdown_until.is_some() {
                self.state.cancel_power_countdown();
                self.state.show_toast("已取消倒计时操作");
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
            } else if self.state.show_playlist && self.state.ui.playlist_search_open {
                if !self.state.playlist_filter.is_empty() {
                    self.state.playlist_filter.clear();
                } else {
                    self.state.ui.playlist_search_open = false;
                }
            } else if self.state.show_playlist {
                self.state.show_playlist = false;
            }
            return;
        }

        let key_events: Vec<(Key, bool, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|ev| match ev {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat,
                        modifiers,
                        ..
                    } => Some((*key, *repeat, *modifiers)),
                    _ => None,
                })
                .collect()
        });

        let preset = self.state.settings.keymap_preset;
        for (key, repeat, modifiers) in key_events {
            #[cfg(target_os = "macos")]
            if !repeat && modifiers.mac_cmd && !modifiers.ctrl && !modifiers.alt && key == Key::Q {
                self.state.close_requested = true;
                return;
            }
            let Some(chord) = egui_key_to_chord(key, modifiers, false) else {
                continue;
            };
            let mut action = self.state.keymaps.lookup_action(preset, &chord);
            if action.is_none()
                && preset == candy_core::config::keymaps::KeymapPreset::Iina
                && modifiers.ctrl
                && !modifiers.mac_cmd
                && let Some(cmd_chord) = egui_key_to_chord(key, modifiers, true)
            {
                action = self.state.keymaps.lookup_action(preset, &cmd_chord);
            }
            #[cfg(target_os = "macos")]
            if action.is_none()
                && preset != candy_core::config::keymaps::KeymapPreset::Iina
                && modifiers.mac_cmd
                && !modifiers.ctrl
                && let Some(ctrl_chord) = chord.strip_prefix("cmd+").map(|r| format!("ctrl+{r}"))
            {
                action = self.state.keymaps.lookup_action(preset, &ctrl_chord);
            }

            if modal_open {
                if !repeat {
                    if self.state.ui.show_quick_search
                        && action == Some(candy_core::config::keymaps::ShortcutAction::QuickSearch)
                    {
                        self.state.ui.show_quick_search = false;
                    } else if self.state.show_settings {
                        if action == Some(candy_core::config::keymaps::ShortcutAction::Preferences)
                        {
                            self.state.show_settings = false;
                        } else if key == Key::Tab && !modifiers.ctrl && !modifiers.alt && !modifiers.mac_cmd {
                            use crate::state::SettingsTab;
                            const TABS: [SettingsTab; 6] = [
                                SettingsTab::General,
                                SettingsTab::Playback,
                                SettingsTab::Av,
                                SettingsTab::Hotkeys,
                                SettingsTab::Associations,
                                SettingsTab::Advanced,
                            ];
                            let idx = TABS
                                .iter()
                                .position(|t| *t == self.state.settings_tab)
                                .unwrap_or(0);
                            let next = if modifiers.shift {
                                (idx + TABS.len() - 1) % TABS.len()
                            } else {
                                (idx + 1) % TABS.len()
                            };
                            self.state.settings_tab = TABS[next];
                        }
                    } else if self.state.pending_folder_import.is_some() && key == Key::Enter {
                        self.state.confirm_folder_import(ctx, true);
                    } else if self.state.ui.show_contact_sheet && !self.state.ui.export_busy {
                        if key == Key::Tab && !modifiers.ctrl && !modifiers.alt && !modifiers.mac_cmd {
                            self.state.ui.contact_sheet_grid =
                                (self.state.ui.contact_sheet_grid + 1) % 3;
                        } else if key == Key::Enter {
                            self.state.export_contact_sheet_async();
                        }
                    } else if self.state.ui.show_gif_snap
                        && !self.state.ui.export_busy
                        && key == Key::Enter
                    {
                        self.state.export_gif_clip_async();
                    }
                }
                continue;
            }

            // Coarse 30-second seek on Shift+Left / Shift+Right (matches GPUI across all presets).
            if modifiers.shift
                && !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.mac_cmd
                && matches!(key, Key::ArrowLeft | Key::ArrowRight)
                && self.state.current_index.is_some()
            {
                let delta = if key == Key::ArrowRight { 30.0 } else { -30.0 };
                self.state.seek_relative(delta);
                continue;
            }

            if let Some(act) = action {
                // Intercept unmodified SeekForward5s for Hold-to-accelerate speed strictly when PLAYING
                // so paused Right-Arrow always performs crisp frame-step repeats instead of 2x speed!
                if act == candy_core::config::keymaps::ShortcutAction::SeekForward5s
                    && self.state.settings.playback.hold_right_speed > 1.01
                    && !modifiers.ctrl
                    && !modifiers.alt
                    && !modifiers.shift
                    && !modifiers.mac_cmd
                    && self.state.current_index.is_some()
                    && self.state.is_playing()
                {
                    if !repeat && self.state.ui.hold_right_pressed_at.is_none() {
                        self.state.ui.hold_right_pressed_at = Some(Instant::now());
                        self.state.ui.hold_right_key = Some(key);
                        self.state.ui.hold_right_pre_speed = Some(self.state.speed);
                        self.state.ui.hold_right_triggered = false;
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    continue;
                }
                if repeat && !shortcut_allows_repeat(act) {
                    continue;
                }
                self.dispatch_shortcut_action(ctx, act);
                continue;
            }

            // Secondary app-level convenience bindings that never override custom KeymapTable bindings.
            if repeat {
                continue;
            }
            let c = modifiers.ctrl || modifiers.command;
            let a = modifiers.alt;
            let s = modifiers.shift;
            match key {
                Key::F if c && !a && !s && self.state.show_playlist => {
                    self.state.ui.playlist_search_open = !self.state.ui.playlist_search_open;
                    if !self.state.ui.playlist_search_open {
                        self.state.playlist_filter.clear();
                    }
                }
                Key::A if c && !a && !s && self.state.show_playlist => {
                    let visible = self.state.visible_playlist_indices();
                    if !visible.is_empty() {
                        self.state.ui.playlist_select_mode = true;
                        self.state.ui.playlist_selected.clear();
                        self.state.ui.playlist_selected.extend(visible);
                    }
                }
                Key::Delete | Key::Backspace
                    if !c
                        && !a
                        && !s
                        && self.state.show_playlist
                        && !self.state.ui.playlist_selected.is_empty() =>
                {
                    self.state.remove_selected_playlist_items();
                }
                Key::O if c && !a => {
                    if s {
                        self.state.open_folder_dialog(ctx);
                    } else {
                        self.state.open_files_dialog(ctx);
                    }
                }
                Key::U if c && !a && !s => {
                    if self.state.mini_mode {
                        self.state.toggle_mini_mode(ctx);
                    }
                    self.state.show_open_url = true;
                }
                Key::G if c && !a && !s => {
                    if self.state.stage_mode != StageMode::Empty {
                        if self.state.mini_mode {
                            self.state.toggle_mini_mode(ctx);
                        }
                        self.state.goto_time_input.clear();
                        self.state.show_goto_time = true;
                    }
                }
                Key::Z if c && !a && !s => {
                    self.state.undo_playlist_delete(ctx);
                }
                Key::F11 if !c && !a && !s => {
                    self.state.toggle_fullscreen(ctx);
                }
                _ => {}
            }
        }
    }

    fn dispatch_shortcut_action(
        &mut self,
        ctx: &egui::Context,
        action: candy_core::config::keymaps::ShortcutAction,
    ) {
        use candy_core::config::keymaps::ShortcutAction;
        match action {
            ShortcutAction::PlayPause => {
                if self.state.current_index.is_none() {
                    self.state.resume_last_or_open(ctx);
                } else {
                    self.state.toggle_play_pause();
                }
            }
            ShortcutAction::PrevItem => self.state.step_playlist(ctx, -1),
            ShortcutAction::NextItem => self.state.step_playlist(ctx, 1),
            ShortcutAction::SeekBack5s => {
                if self.state.settings.playback.pause_arrow_frame_step
                    && self.state.active_paused()
                {
                    self.state.frame_step(false);
                } else {
                    let step = f64::from(self.state.settings.playback.seek_backward_secs);
                    self.state.seek_relative(-step);
                }
            }
            ShortcutAction::SeekForward5s => {
                if self.state.settings.playback.pause_arrow_frame_step
                    && self.state.active_paused()
                {
                    self.state.frame_step(true);
                } else {
                    let step = f64::from(self.state.settings.playback.seek_forward_secs);
                    self.state.seek_relative(step);
                }
            }
            ShortcutAction::VolumeUp => {
                self.state.set_volume(self.state.volume.saturating_add(5));
            }
            ShortcutAction::VolumeDown => {
                self.state.set_volume(self.state.volume.saturating_sub(5));
            }
            ShortcutAction::ToggleMute => self.state.toggle_mute(),
            ShortcutAction::Fullscreen | ShortcutAction::FullscreenNextMonitor => {
                self.state.toggle_fullscreen(ctx);
            }
            ShortcutAction::WindowScale05x => self.state.apply_window_scale_preset(ctx, 0),
            ShortcutAction::WindowScale10x => self.state.apply_window_scale_preset(ctx, 1),
            ShortcutAction::WindowScale15x => self.state.apply_window_scale_preset(ctx, 2),
            ShortcutAction::WindowScale20x => self.state.apply_window_scale_preset(ctx, 3),
            ShortcutAction::FrameStepForward => self.state.frame_step(true),
            ShortcutAction::FrameStepBackward => self.state.frame_step(false),
            ShortcutAction::SpeedUp => self.state.set_speed(self.state.speed + 0.1),
            ShortcutAction::SpeedDown => self.state.set_speed(self.state.speed - 0.1),
            ShortcutAction::SpeedReset => self.state.set_speed(1.0),
            ShortcutAction::AudioPanel => {
                if !self.state.mini_mode {
                    self.state.toggle_popover(crate::state::ActivePopover::Audio);
                }
            }
            ShortcutAction::SubtitlePanel => {
                if !self.state.mini_mode {
                    if self.state.is_audio_stage() {
                        self.state.toggle_popover(crate::state::ActivePopover::Lyrics);
                    } else {
                        self.state.toggle_popover(crate::state::ActivePopover::Subtitle);
                    }
                }
            }
            ShortcutAction::VideoPanel => {
                if !self.state.mini_mode
                    && self.state.stage_mode == StageMode::Video
                    && !self.state.audio_only_mode
                {
                    self.state.toggle_popover(crate::state::ActivePopover::Video);
                }
            }
            ShortcutAction::PlaylistToggle => {
                if self.state.mini_mode {
                    self.state.mini_show_playlist = !self.state.mini_show_playlist;
                    self.state.sync_mini_window_size(ctx);
                } else {
                    self.state.show_playlist = !self.state.show_playlist;
                }
            }
            ShortcutAction::QuickSearch => {
                if self.state.mini_mode {
                    self.state.toggle_mini_mode(ctx);
                }
                self.state.ui.show_quick_search = !self.state.ui.show_quick_search;
                self.state.ui.quick_search_query.clear();
                self.state.ui.quick_search_selected = 0;
            }
            ShortcutAction::TogglePin => self.state.toggle_pin(ctx),
            ShortcutAction::ScreenshotWithSub => self.state.take_screenshot_with_sub(true),
            ShortcutAction::ScreenshotNoSub => self.state.take_screenshot_with_sub(false),
            ShortcutAction::SaveContactSheet => {
                if self.state.stage_mode == StageMode::Video && !self.state.audio_only_mode {
                    if self.state.mini_mode {
                        self.state.toggle_mini_mode(ctx);
                    }
                    self.state.ui.show_contact_sheet = true;
                }
            }
            ShortcutAction::MiniAudioMode => self.state.toggle_mini_mode(ctx),
            ShortcutAction::SpecsPanel => {
                if self.state.stage_mode != StageMode::Empty {
                    if self.state.mini_mode {
                        self.state.toggle_mini_mode(ctx);
                    }
                    self.state.show_specs_card = !self.state.show_specs_card;
                }
            }
            ShortcutAction::ToggleHwdec => self.state.toggle_hwdec_quick(),
            ShortcutAction::Preferences => {
                if self.state.mini_mode {
                    self.state.toggle_mini_mode(ctx);
                }
                self.state.show_settings = !self.state.show_settings;
            }
            ShortcutAction::BossKey => self.state.toggle_boss_key(ctx),
        }
    }

    fn draw_window_resize_borders(&self, ctx: &egui::Context, rect: Rect) {
        #[cfg(target_os = "macos")]
        {
            let _ = (ctx, rect);
        }
        #[cfg(not(target_os = "macos"))]
        {
            if self.state.mini_mode
                || self.state.is_maximized
                || self.state.is_fullscreen
                || self.any_modal_open()
                || self.state.active_popover.is_some()
                || self.state.ui.context_menu.is_some()
            {
                return;
            }
            let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
                return;
            };
            let m = 6.0;
            let top_m = 4.0;
            let left = (pos.x - rect.left()).abs() <= m;
            let right = (rect.right() - pos.x).abs() <= m;
            let top = (pos.y - rect.top()).abs() <= top_m;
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
                    ResizeDirection::North | ResizeDirection::South => {
                        egui::CursorIcon::ResizeVertical
                    }
                    ResizeDirection::East | ResizeDirection::West => {
                        egui::CursorIcon::ResizeHorizontal
                    }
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
    }

    fn handle_media_stage_pointer(&mut self, ctx: &egui::Context, sense: &egui::Response) {
        let ptr_in_lyrics = self.state.ui.lyrics_panel_rect.is_some_and(|lr| {
            ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
                .is_some_and(|p| lr.contains(p))
        });
        let left_act = if self.state.settings.playback.click_canvas_to_pause {
            candy_core::config::settings::MouseClickAction::TogglePlayPause
        } else {
            self.state.settings.playback.mouse_left_click
        };
        let overlay_open = self.state.active_popover.is_some()
            || self.state.ui.context_menu.is_some()
            || self.state.show_specs_card;
        if sense.secondary_clicked()
            && let Some(pos) = sense.interact_pointer_pos()
        {
            self.state.active_popover = None;
            self.state.show_specs_card = false;
            self.state.ui.context_menu = Some(crate::state::ContextMenuKind::Canvas { pos });
        } else if overlay_open && (sense.clicked() || sense.double_clicked()) {
            self.state.active_popover = None;
            self.state.ui.context_menu = None;
            self.state.show_specs_card = false;
        } else if sense.middle_clicked() && !ptr_in_lyrics {
            let act = self.state.settings.playback.mouse_middle_click;
            self.execute_mouse_action(act, ctx);
        } else if sense.double_clicked() && !ptr_in_lyrics {
            let act = self.state.settings.playback.mouse_left_double_click;
            self.execute_mouse_action(act, ctx);
        } else if !overlay_open
            && left_act == candy_core::config::settings::MouseClickAction::DragWindow
            && !ptr_in_lyrics
            && crate::components::widgets::should_start_window_drag(
                ctx,
                sense,
                self.state.is_fullscreen,
            )
        {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        } else if sense.clicked() {
            if self.state.ui.suppress_next_stage_click {
                self.state.ui.suppress_next_stage_click = false;
            } else if !ptr_in_lyrics
                && left_act != candy_core::config::settings::MouseClickAction::DragWindow
            {
                self.execute_mouse_action(left_act, ctx);
            }
        }
        if sense.hovered()
            && !ptr_in_lyrics
            && self.state.active_popover.is_none()
            && self.state.ui.context_menu.is_none()
            && !self.any_modal_open()
        {
            let sy = crate::components::widgets::raw_wheel_delta_y(ctx);
            if sy.abs() > 0.01 {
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

    fn render_video_stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        if self.frame_snapshot.is_active_d3d11_video || self.frame_snapshot.is_active_metal_video {
            // Win10/11 DirectComposition dual-layer HDR OR macOS native Metal EDR single-pass:
            // keep the video canvas strictly transparent so the hardware video layer composites underneath!
        } else if self.state.renderer_diag.kind == RendererKind::D3d11Dcomp
            && self.state.has_d3d11_video
        {
            // Video frame not ready yet on D3D11: hold crisp l0_stage curtain until first frame is ready.
            ui.painter()
                .rect_filled(rect, 0.0, self.state.tokens().l0_stage);
        } else if self.state.renderer_diag.kind == RendererKind::MacosMetal
            && self.state.mpv_opengl.is_some()
        {
            // Video frame not ready yet on Metal: hold crisp l0_stage curtain.
            ui.painter()
                .rect_filled(rect, 0.0, self.state.tokens().l0_stage);
        } else if let Some(mpv) = &self.state.mpv_opengl {
            ui.painter()
                .rect_filled(rect, 0.0, self.state.tokens().l0_stage);
            if self.state.video_frame_ready {
                ui.painter()
                    .add(make_mpv_video_paint_callback(rect, Arc::clone(mpv)));
            }
        } else {
            let ctx = ui.ctx().clone();
            render_decoder_missing_stage(&mut self.state, ui, &ctx, rect);
            return;
        }

        let sense = ui.interact(
            rect,
            Id::unique("candy_video_canvas_click"),
            Sense::click_and_drag(),
        );
        self.handle_media_stage_pointer(ui.ctx(), &sense);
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
        let ppp = ctx.pixels_per_point();
        let want_subpixel = ppp >= 1.5;
        if self.last_applied_hdr_dimmed != Some(self.state.hdr_dimmed)
            || self.last_applied_subpixel_binning != Some(want_subpixel)
        {
            let is_metal = self.state.renderer_diag.kind == RendererKind::MacosMetal;
            apply_candy_visuals_ex(&ctx, &self.state.tokens(), is_metal, ppp);
            self.last_applied_hdr_dimmed = Some(self.state.hdr_dimmed);
            self.last_applied_subpixel_binning = Some(want_subpixel);
        }
        self.handle_shortcuts_and_drops(&ctx);

        // Reset stage entrance timers whenever we are not in that stage so re-entry animates cleanly.
        if !self.state.is_audio_stage() {
            motion::reset_enter(&ctx, "candy_audio_stage_enter");
        }
        if self.state.stage_mode != StageMode::Empty {
            motion::reset_enter(&ctx, "candy_empty_stage_enter");
        }

        // Freeze the Frame-N compositor snapshot BEFORE rendering CentralPanel so egui's background,
        // D3D11 DualLayerHdrHost, and macOS Metal video pass stay 100% synchronized for this frame.
        let snap_stage_mode = self.state.stage_mode;
        let snap_audio_only = self.state.audio_only_mode;
        let snap_mini = self.state.mini_mode;
        let snap_video_ready = self.state.video_frame_ready;
        self.frame_snapshot = FrameRenderSnapshot {
            is_active_d3d11_video: self.is_active_d3d11_video(),
            is_active_metal_video: self.state.is_active_metal_video(),
            is_transparent_mini_mode: self.is_transparent_mini_mode(),
            is_mini_mode: self.state.mini_mode,
            is_fullscreen: self.state.is_fullscreen,
            is_stealth_cloaked: self.state.stealth_hidden,
            frame_clear_rgba: self.frame_clear_rgba(),
            metal_video_params: self.state.metal_video_params(),
        };

        let stage_bg = if self.frame_snapshot.is_active_d3d11_video
            || self.frame_snapshot.is_active_metal_video
            || self.frame_snapshot.is_transparent_mini_mode
        {
            Color32::TRANSPARENT
        } else {
            self.state.tokens().l0_stage
        };

        let mut d3d11_hud_hidden = false;

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(stage_bg))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                if self.state.stealth_hidden {
                    ui.painter()
                        .rect_filled(rect, 0.0, self.state.tokens().l0_stage);
                    return;
                }
                if self.state.mini_mode {
                    render_mini_bar(&mut self.state, ui, &ctx, rect);
                    render_overlays(&mut self.state, &ctx, rect, 0.0);
                    return;
                }
                self.draw_window_resize_borders(&ctx, rect);

                if self.state.is_decoder_missing() {
                    self.state.ui.lyrics_panel_rect = None;
                    let bg_sense = ui.interact(
                        rect,
                        Id::unique("candy_decoder_missing_bg_drag"),
                        Sense::click_and_drag(),
                    );
                    if bg_sense.double_clicked() && !self.state.is_fullscreen {
                        self.state.is_maximized = !self.state.is_maximized;
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(self.state.is_maximized));
                    } else if crate::components::widgets::should_start_window_drag(
                        &ctx,
                        &bg_sense,
                        self.state.is_fullscreen,
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    } else if bg_sense.clicked() {
                        if self.state.ui.suppress_next_stage_click {
                            self.state.ui.suppress_next_stage_click = false;
                        } else {
                            self.state.active_popover = None;
                            self.state.ui.context_menu = None;
                        }
                    }
                    render_decoder_missing_stage(&mut self.state, ui, &ctx, rect);
                    self.state.ui.chrome_visible = true;
                    render_titlebar(&mut self.state, &ctx, rect, 1.0);
                    render_overlays(&mut self.state, &ctx, rect, 1.0);
                    return;
                }

                if self.state.stage_mode == StageMode::Empty {
                    self.state.ui.lyrics_panel_rect = None;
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
                        if self.state.ui.suppress_next_stage_click {
                            self.state.ui.suppress_next_stage_click = false;
                        } else {
                            self.state.active_popover = None;
                            self.state.ui.context_menu = None;
                        }
                    }
                    render_empty_stage(&mut self.state, ui, &ctx, rect);
                } else if self.state.is_audio_stage() {
                    let bg_sense = ui.interact(
                        rect,
                        Id::unique("candy_audio_stage_ctx"),
                        Sense::click_and_drag(),
                    );
                    self.handle_media_stage_pointer(&ctx, &bg_sense);
                    render_audio_stage(&mut self.state, ui, rect);
                } else {
                    self.state.ui.lyrics_panel_rect = None;
                    self.render_video_stage(ui, rect);
                }

                let hovering_chrome = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| {
                    p.y <= rect.top() + 56.0 || p.y >= rect.bottom() - 104.0
                });
                let vol_hover_alive = self
                    .state
                    .ui
                    .volume_popover_hover_until
                    .is_some_and(|u| Instant::now() < u);
                let hud_idle_elapsed = self.state.hud_last_activity.elapsed().as_secs_f32();
                let hud_pinned_open = self.state.stage_mode != StageMode::Video
                    || self.state.audio_only_mode
                    || self.state.settings.general.chrome_always_visible
                    || self.state.active_paused()
                    || hovering_chrome
                    || vol_hover_alive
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

                let hud_t = motion::animate_presence(
                    &ctx,
                    "candy_hud_chrome_presence",
                    show_hud,
                    180.0,
                    240.0,
                );
                self.state.ui.chrome_visible = hud_t > 0.005;
                if hud_t > 0.005 {
                    render_titlebar(&mut self.state, &ctx, rect, hud_t);
                    render_control_bar(&mut self.state, &ctx, rect, hud_t);
                }

                render_overlays(&mut self.state, &ctx, rect, hud_t);

                d3d11_hud_hidden = self.is_active_d3d11_video()
                    && hud_t <= 0.005
                    && !self.state.show_playlist
                    && self.state.active_popover.is_none()
                    && !self.state.show_specs_card
                    && self.state.toast_message.is_none()
                    && self.state.ui.context_menu.is_none()
                    && !self.any_modal_open();
            });

        if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.state.ui.suppress_next_stage_click = false;
        }
        self.state.tick_playback(&ctx, d3d11_hud_hidden);
        if self.state.stage_mode != snap_stage_mode
            || self.state.audio_only_mode != snap_audio_only
            || self.state.mini_mode != snap_mini
            || self.state.video_frame_ready != snap_video_ready
        {
            ctx.request_repaint();
        }
        motion::reset_tooltip_if_unused(&ctx);
    }

    pub fn on_exit(&mut self) {
        // Ephemeral volume boost (>100%) resets to 100% ceiling on exit (`prepare_exit_persistence`).
        self.state.settings.playback.volume_percent = self.state.volume.min(100) as u8;
        // Drain & join background SQLite writer FIRST so queued async writes can never race
        // with `clear_history_on_exit` or overwrite the final synchronous resume position!
        self.state.shutdown_db_writer();
        if self.state.settings.general.clear_history_on_exit {
            self.state.clear_history_on_exit_if_configured();
        } else {
            self.state.persist_current_position_sync();
        }
        self.state.save_settings();
        if let Some(mpv) = &self.state.mpv_opengl {
            mpv.destroy_opengl_render_context();
        }
    }
}

fn shortcut_allows_repeat(action: candy_core::config::keymaps::ShortcutAction) -> bool {
    use candy_core::config::keymaps::ShortcutAction;
    matches!(
        action,
        ShortcutAction::SeekBack5s
            | ShortcutAction::SeekForward5s
            | ShortcutAction::VolumeUp
            | ShortcutAction::VolumeDown
            | ShortcutAction::SpeedUp
            | ShortcutAction::SpeedDown
            | ShortcutAction::FrameStepForward
            | ShortcutAction::FrameStepBackward
    )
}

fn egui_key_to_chord(key: Key, modifiers: egui::Modifiers, ctrl_as_cmd: bool) -> Option<String> {
    // Normalize `Shift+=` and `Shift++` on main keyboards to `"+"` so VLC's `"+"` SpeedUp matches.
    let shifted_plus = matches!(key, Key::Plus | Key::Equals) && modifiers.shift;
    let key_name = if shifted_plus {
        "+"
    } else {
        match key {
            Key::A => "a",
            Key::B => "b",
            Key::C => "c",
            Key::D => "d",
            Key::E => "e",
            Key::F => "f",
            Key::G => "g",
            Key::H => "h",
            Key::I => "i",
            Key::J => "j",
            Key::K => "k",
            Key::L => "l",
            Key::M => "m",
            Key::N => "n",
            Key::O => "o",
            Key::P => "p",
            Key::Q => "q",
            Key::R => "r",
            Key::S => "s",
            Key::T => "t",
            Key::U => "u",
            Key::V => "v",
            Key::W => "w",
            Key::X => "x",
            Key::Y => "y",
            Key::Z => "z",
            Key::Num0 => "0",
            Key::Num1 => "1",
            Key::Num2 => "2",
            Key::Num3 => "3",
            Key::Num4 => "4",
            Key::Num5 => "5",
            Key::Num6 => "6",
            Key::Num7 => "7",
            Key::Num8 => "8",
            Key::Num9 => "9",
            Key::F1 => "f1",
            Key::F2 => "f2",
            Key::F3 => "f3",
            Key::F4 => "f4",
            Key::F5 => "f5",
            Key::F6 => "f6",
            Key::F7 => "f7",
            Key::F8 => "f8",
            Key::F9 => "f9",
            Key::F10 => "f10",
            Key::F11 => "f11",
            Key::F12 => "f12",
            Key::Space => "space",
            Key::Enter => "enter",
            Key::Escape => "escape",
            Key::Tab => "tab",
            Key::Backspace => "backspace",
            Key::ArrowLeft => "left",
            Key::ArrowRight => "right",
            Key::ArrowUp => "up",
            Key::ArrowDown => "down",
            Key::PageUp => "pageup",
            Key::PageDown => "pagedown",
            Key::Home => "home",
            Key::End => "end",
            Key::Comma => ",",
            Key::Period => ".",
            Key::OpenBracket => "[",
            Key::CloseBracket => "]",
            Key::Backslash => "\\",
            Key::Plus => "+",
            Key::Equals => "=",
            Key::Minus => "-",
            Key::Slash => "/",
            Key::Semicolon => ";",
            Key::Quote => "'",
            Key::Backtick => "`",
            _ => return None,
        }
    };

    let mut out = String::with_capacity(24);
    if ctrl_as_cmd {
        if modifiers.ctrl || modifiers.mac_cmd {
            out.push_str("cmd+");
        }
    } else {
        if modifiers.ctrl {
            out.push_str("ctrl+");
        }
        if modifiers.mac_cmd {
            out.push_str("cmd+");
        }
    }
    if modifiers.alt {
        out.push_str("alt+");
    }
    if modifiers.shift && !shifted_plus {
        out.push_str("shift+");
    }
    out.push_str(key_name);
    Some(out)
}

/// Load `config.toml` from `DataPaths`, migrating legacy `settings.toml` cleanly on first run.
pub fn load_settings_with_migration(paths: &candy_core::config::DataPaths) -> Settings {
    if paths.config_toml.is_file() {
        return Settings::load_or_default(&paths.config_toml);
    }
    let legacy = paths.root.join("settings.toml");
    if legacy.is_file() {
        let s = Settings::load_or_default(&legacy);
        let _ = s.save_atomic(&paths.config_toml);
        return s;
    }
    Settings::load_or_default(&paths.config_toml)
}

/// Use canonical `library.db` from `DataPaths`, copying legacy `library.sqlite` (+ `-wal` sidecar) if needed.
fn resolve_migrated_db_path(paths: &candy_core::config::DataPaths) -> PathBuf {
    if !paths.library_db.is_file() {
        let legacy = paths.root.join("library.sqlite");
        if legacy.is_file() {
            if std::fs::copy(&legacy, &paths.library_db).is_ok() {
                let legacy_wal = paths.root.join("library.sqlite-wal");
                if legacy_wal.is_file() {
                    let target_wal = paths.root.join("library.db-wal");
                    let _ = std::fs::copy(&legacy_wal, &target_wal);
                }
            } else {
                let _ = std::fs::remove_file(&paths.library_db);
            }
        }
    }
    paths.library_db.clone()
}
