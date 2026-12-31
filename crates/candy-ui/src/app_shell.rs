//! Root window shell: Dual-Layer 10-bit HDR transparent composition, `3.6s` auto-hide (`>=4px` wake deadzone),
//! and `70%/30%` split drag-and-drop. Keyboard shortcuts live in `hotkey_router.rs`.

use crate::audio_view::{
    album_stage::render_audio_album_stage,
    mini_bar::render_mini_audio_bar,
};
use crate::child_window::{
    CHILD_CLOSE_ANIM_MS, ChildModalWindow, ChildWindowKind, build_child_window_options,
    restore_owner_focus_before_close, sync_child_window_topmost,
};
use crate::chrome::{
    control_bar::render_control_bar, empty_stage::render_empty_stage, titlebar::render_titlebar,
};
use crate::components::motion::{snappy_spring, soft_chrome_spring};
use crate::controller::{ActivePopover, AppController, PlaylistTab};
use crate::overlays::{
    audio_popover::render_audio_popover, canvas_loader::render_canvas_loader,
    context_menu::{
        render_context_menu, render_playlist_row_menu, render_timeline_context_menu,
    },
    drop_zones::render_drop_zones,
    error_card::{
        render_error_recovery_card, render_power_countdown_banner, render_undo_toast,
    },
    format_osd::render_format_osd,
    quick_search::render_quick_search_modal,
    speed_popover::render_speed_popover, sub_popover::render_sub_popover,
    tab_specs::render_specs_card,
    toast_hud::{render_hold_speed_pill, render_status_hud},
    tools_popover::render_tools_popover, video_popover::render_video_popover,
};
use crate::playlist::drawer::render_playlist_drawer;
use candy_core::config::settings::{
    MouseClickAction, MouseWheelAction, compute_auto_video_client_px,
};
use candy_core::state::MediaKind;
use candy_platform::VideoHost;
use gpui::{
    Animation, AnimationExt as _, AnyWindowHandle, AppContext as _, Bounds, Context, ExternalPaths,
    FocusHandle, Focusable, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Render, ScrollEvent, SharedString,
    StatefulInteractiveElement, Styled, Window, div, ease_out_quint, px, rgba,
};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

static PENDING_OPEN_URLS: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();

/// Queue URLs/file paths received from OS file-association open events (e.g. macOS `application:openURLs:`).
pub fn push_pending_open_urls(urls: Vec<String>) {
    if urls.is_empty() {
        return;
    }
    let q = PENDING_OPEN_URLS.get_or_init(|| Mutex::new(VecDeque::new()));
    let mut guard = q.lock();
    for u in urls {
        if !u.trim().is_empty() {
            guard.push_back(u);
        }
    }
}

fn drain_pending_open_urls() -> Vec<String> {
    let Some(q) = PENDING_OPEN_URLS.get() else {
        return Vec::new();
    };
    q.lock().drain(..).collect()
}

/// Convert a `file://` URL (with percent-encoding) into a local `PathBuf`, or return `None` for network URLs.
pub fn decode_file_url_to_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("file://localhost") {
        r
    } else if let Some(r) = trimmed.strip_prefix("file://") {
        r
    } else if !trimmed.contains("://") {
        return Some(PathBuf::from(trimmed));
    } else {
        return None;
    };
    let path_str = candy_core::util::percent_decode(rest);
    #[cfg(target_os = "windows")]
    let path_str = path_str
        .strip_prefix('/')
        .filter(|s| s.as_bytes().get(1) == Some(&b':'))
        .map(str::to_string)
        .unwrap_or(path_str);
    Some(PathBuf::from(path_str))
}

#[cfg(target_os = "windows")]
use candy_platform::windows::{
    audio_endpoints::AudioEndpointWatchdog,
    media_keys::{SystemMediaKey, poll_pressed_media_key},
    taskbar::{TaskbarCommand, drain_taskbar_commands, update_taskbar_state},
    touch::exceeds_wake_deadzone,
    window_anim,
};

pub struct PlayerShell {
    pub ctrl: AppController,
    pub focus_handle: FocusHandle,
    pub video_host: Option<Arc<dyn VideoHost>>,
    #[cfg(target_os = "windows")]
    pub audio_watchdog: AudioEndpointWatchdog,
    pub last_mini_geom: (bool, bool, bool),
    pub last_synced_pinned: Option<bool>,
    pub child_windows: HashMap<ChildWindowKind, AnyWindowHandle>,
    pub opening_child_windows: HashSet<ChildWindowKind>,
    pub closing_child_windows: HashSet<ChildWindowKind>,
    pub skip_child_window_observe: bool,
    pub last_main_bounds: Option<Bounds<Pixels>>,
    pub last_viewport_size: (f32, f32),
    pub video_layer_shown_at: Option<Instant>,
    pub video_frame_ready_at: Option<Instant>,
    pub video_layer_hide_deadline: Option<Instant>,
    pub last_video_media_path: Option<std::path::PathBuf>,
    pub main_hwnd: Option<isize>,
}

impl PlayerShell {
    pub fn new(
        mut ctrl: AppController,
        video_host: Option<Arc<dyn VideoHost>>,
        main_hwnd: Option<isize>,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(host) = &video_host {
            ctrl.window_center_px = host.query_window_center_px();
            ctrl.refresh_display_hdr_state();
        }
        let focus_handle = cx.focus_handle();
        let initial_pin = ctrl.is_pinned();
        let shell = Self {
            ctrl,
            focus_handle,
            video_host,
            #[cfg(target_os = "windows")]
            audio_watchdog: AudioEndpointWatchdog::new(),
            last_mini_geom: (false, true, false),
            last_synced_pinned: Some(initial_pin),
            child_windows: HashMap::new(),
            opening_child_windows: HashSet::new(),
            closing_child_windows: HashSet::new(),
            skip_child_window_observe: false,
            last_main_bounds: None,
            last_viewport_size: (0.0, 0.0),
            video_layer_shown_at: None,
            video_frame_ready_at: None,
            video_layer_hide_deadline: None,
            last_video_media_path: None,
            main_hwnd,
        };
        if initial_pin {
            shell.sync_host_pin_state();
        }
        shell.spawn_telemetry_loop(cx);
        shell
    }

    pub fn handle_pointer_inside_change(&mut self, inside: bool) -> bool {
        if self.ctrl.pointer_inside_window == inside {
            return false;
        }
        self.ctrl.pointer_inside_window = inside;
        if inside {
            self.ctrl.stealth_armed = true;
            self.ctrl.stealth_hidden = false;
            self.ctrl.last_pointer_activity = Instant::now();
            self.ctrl.platform.set_cursor_visible(true);
            self.ctrl.set_chrome_visible(true);
            return true;
        }

        // Restore OS cursor & close hover-only popups; Empty Welcome Stage keeps chrome resident (no startup flash-and-vanish!)
        self.ctrl.platform.set_cursor_visible(true);
        self.clear_hover_transients();
        if self.ctrl.settings.general.stealth_mode
            && self.ctrl.stealth_armed
            && self.ctrl.active_popover.is_none()
            && self.ctrl.open_child_windows.is_empty()
        {
            self.ctrl.stealth_hidden = true;
        }
        if self.ctrl.snapshot.media_kind == MediaKind::Video
            && !self.ctrl.snapshot.audio_only_mode
            && !self.ctrl.settings.general.chrome_always_visible
            && self.ctrl.open_child_windows.is_empty()
            && self.ctrl.active_popover.is_none()
            && self.ctrl.context_menu_pos.is_none()
            && self.ctrl.playlist_row_menu.is_none()
            && self.ctrl.timeline_menu.is_none()
            && !self.ctrl.specs_card_open
            && !self.ctrl.timeline_dragging
            && self.ctrl.chrome_visible
        {
            self.ctrl.set_chrome_visible(false);
        }
        true
    }

    pub fn clear_hover_transients(&mut self) {
        self.ctrl.hovered_tooltip = None;
        self.ctrl.tooltip_ready_at = None;
        self.ctrl.volume_hover_open = false;
        self.ctrl.volume_btn_hovered = false;
        self.ctrl.volume_card_hovered = false;
        self.ctrl.volume_leave_close_at = None;
        self.ctrl.timeline_hovered = false;
        self.ctrl.timeline_hover_ratio = None;
        self.ctrl.control_bar_hovered = false;
        self.ctrl.titlebar_hovered = false;
    }

    pub fn on_child_window_closed_by_os(&mut self, kind: ChildWindowKind) {
        self.child_windows.remove(&kind);
        self.opening_child_windows.remove(&kind);
        self.ctrl.close_child_window(kind);
    }

    pub fn needs_child_window_sync(&self) -> bool {
        if self.ctrl.pending_focus_child.is_some() {
            return true;
        }
        if self
            .child_windows
            .keys()
            .any(|k| !self.ctrl.open_child_windows.contains(k))
        {
            return true;
        }
        self.ctrl
            .open_child_windows
            .iter()
            .any(|k| !self.child_windows.contains_key(k) && !self.opening_child_windows.contains(k))
    }

    pub fn sync_child_windows_topmost(&mut self, pinned: bool, cx: &mut Context<Self>) {
        let mut stale = Vec::new();
        for (&kind, &handle) in &self.child_windows {
            if handle
                .update(cx, |_, win, _| sync_child_window_topmost(win, pinned))
                .is_err()
            {
                stale.push(kind);
            }
        }
        for kind in stale {
            self.child_windows.remove(&kind);
            self.ctrl.close_child_window(kind);
        }
    }

    pub fn sync_child_windows(&mut self, cx: &mut Context<Self>) {
        let to_close: Vec<(ChildWindowKind, AnyWindowHandle)> = self
            .child_windows
            .iter()
            .filter(|(k, _)| !self.ctrl.open_child_windows.contains(k))
            .map(|(&k, &h)| (k, h))
            .collect();
        let closing_any = !to_close.is_empty();
        if closing_any && self.ctrl.open_child_windows.is_empty() {
            restore_owner_focus_before_close(self.main_hwnd);
        }
        for (kind, handle) in to_close {
            self.child_windows.remove(&kind);
            self.closing_child_windows.insert(kind);
            // Trigger repaint on the closing child window so its GPU exit animation starts immediately,
            // then remove the OS window right after `CHILD_CLOSE_ANIM_MS` completes.
            let _ = handle.update(cx, |_, win, _| win.refresh());
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(CHILD_CLOSE_ANIM_MS + 15))
                    .await;
                cx.update(|cx| {
                    let _ = handle.update(cx, |_, win, _| win.remove_window());
                });
                let _ = weak.update(cx, |this, cx| {
                    this.closing_child_windows.remove(&kind);
                    if kind == ChildWindowKind::FolderImport
                        && !this.ctrl.open_child_windows.contains(&kind)
                    {
                        this.ctrl.pending_folder_import = None;
                        let (prompt_opened, auto_batches) =
                            this.ctrl.advance_queued_folder_import();
                        for batch in auto_batches {
                            this.ingest_grouped_media_async(
                                batch.items,
                                batch.play_first,
                                batch.hud_message,
                                false,
                                cx,
                            );
                        }
                        if prompt_opened {
                            cx.notify();
                        }
                    }
                    if this.ctrl.open_child_windows.contains(&kind) {
                        this.sync_child_windows(cx);
                    }
                });
            })
            .detach();
        }

        let desired: Vec<ChildWindowKind> = self.ctrl.open_child_windows.iter().copied().collect();
        let focus_target = self.ctrl.pending_focus_child.take();
        let main_bounds = self.last_main_bounds;
        let shell_entity = cx.entity().clone();

        for kind in desired {
            if let Some(&handle) = self.child_windows.get(&kind) {
                if focus_target == Some(kind) {
                    if handle
                        .update(cx, |_, win, _| win.activate_window())
                        .is_err()
                    {
                        self.child_windows.remove(&kind);
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
            }

            if self.opening_child_windows.contains(&kind)
                || self.closing_child_windows.contains(&kind)
            {
                continue;
            }
            self.opening_child_windows.insert(kind);
            let options = build_child_window_options(kind, main_bounds, cx);
            let shell_for_win = shell_entity.clone();
            let open_task = cx.open_window(options, move |win, cx| {
                cx.new(|cx| ChildModalWindow::new(kind, shell_for_win, win, cx))
            });
            cx.spawn(async move |weak, cx| {
                let res = open_task.await;
                let _ = weak.update(cx, |this, cx| {
                    this.opening_child_windows.remove(&kind);
                    match res {
                        Ok(handle) => {
                            let any_handle: AnyWindowHandle = handle.into();
                            if this.ctrl.open_child_windows.contains(&kind) {
                                this.child_windows.insert(kind, any_handle);
                            } else {
                                let _ = any_handle.update(cx, |_, win, _| win.remove_window());
                            }
                        }
                        Err(_) => {
                            this.ctrl.close_child_window(kind);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn spawn_telemetry_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let keep_going = weak
                    .update(cx, |this, cx| {
                        this.on_periodic_tick(cx);
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
                let _ = weak.update(cx, |this, _cx| {
                    this.skip_child_window_observe = false;
                });
            }
        })
        .detach();
    }

    fn on_periodic_tick(&mut self, cx: &mut Context<Self>) {
        let mut dirty = false;
        let mut child_dirty = false;

        if self.ctrl.snapshot.media_path.is_some() && self.ctrl.sync_from_engine() {
            dirty = true;
        }

        // Keep OS HWND_TOPMOST strictly in sync with `PinMode::Always` / `PinMode::WhilePlaying`.
        let want_pinned = self.ctrl.is_pinned();
        if self.last_synced_pinned != Some(want_pinned) {
            self.last_synced_pinned = Some(want_pinned);
            self.sync_host_pin_state();
            self.sync_child_windows_topmost(want_pinned, cx);
        }
        if self.needs_child_window_sync() {
            self.sync_child_windows(cx);
        }

        if let Some(save_at) = self.ctrl.settings_dirty_save_at
            && Instant::now() >= save_at
        {
            self.ctrl.settings_dirty_save_at = None;
            let _ = self.ctrl.settings.save_atomic(&self.ctrl.paths.config_toml);
        }

        if self.ctrl.last_battery_poll.elapsed() >= Duration::from_secs(15) {
            self.ctrl.last_battery_poll = Instant::now();
            let next_bat = self.ctrl.platform.read_battery_status();
            if next_bat != self.ctrl.cached_battery {
                self.ctrl.cached_battery = next_bat;
                if self.ctrl.is_fullscreen {
                    dirty = true;
                }
            }
        }

        if self.ctrl.is_fullscreen {
            let next_clock = self.ctrl.platform.local_clock_hhmm();
            if !next_clock.is_empty() && next_clock != self.ctrl.cached_clock_hhmm {
                self.ctrl.cached_clock_hhmm = next_clock;
                dirty = true;
            }
        }

        // Sleep timer expiration -> arm 15s safe countdown before quitting
        if let Some(deadline) = self.ctrl.sleep_timer_deadline
            && Instant::now() >= deadline
        {
            self.ctrl.sleep_timer_deadline = None;
            self.ctrl.pending_power_countdown = Some((
                candy_core::state::AfterPlayAction::QuitPlayer,
                Instant::now() + Duration::from_secs(15),
            ));
            dirty = true;
        }

        // Pending power action countdown banner tick & execution
        if let Some((act, deadline)) = self.ctrl.pending_power_countdown {
            if Instant::now() >= deadline {
                self.ctrl.pending_power_countdown = None;
                self.execute_after_play_action(act, cx);
                return;
            }
            dirty = true;
        }

        // Pause on window minimize or OS session lock (when enabled)
        if self.ctrl.settings.playback.pause_on_minimize_or_lock
            && self.ctrl.snapshot.is_playing
        {
            let locked = self.ctrl.platform.is_session_locked();
            let minimized = self.video_host.as_ref().is_some_and(|h| h.is_iconic());
            if locked || minimized {
                let _ = self.ctrl.engine.set_paused(true);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl.auto_paused_by_system = true;
                dirty = true;
            }
        }

        // Drain OS file-association / URL open events (e.g. macOS Finder double-click or Dock drop)
        let incoming_urls = drain_pending_open_urls();
        if !incoming_urls.is_empty() {
            for (idx, raw) in incoming_urls.into_iter().enumerate() {
                if let Some(path) = decode_file_url_to_path(&raw) {
                    self.ctrl.open_path(path, idx == 0);
                } else {
                    self.ctrl.open_url(&raw);
                }
            }
            dirty = true;
        }

        let cursor_must_be_visible = !self.ctrl.open_child_windows.is_empty()
            || self.ctrl.active_popover.is_some()
            || self.ctrl.context_menu_pos.is_some()
            || self.ctrl.playlist_row_menu.is_some()
            || self.ctrl.timeline_menu.is_some()
            || !self.ctrl.snapshot.is_playing
            || self.ctrl.snapshot.media_kind != MediaKind::Video
            || self.ctrl.snapshot.audio_only_mode
            || self.ctrl.snapshot.mini_audio_mode
            || !self.ctrl.pointer_inside_window;
        if cursor_must_be_visible {
            self.ctrl.platform.set_cursor_visible(true);
        } else if !self.ctrl.settings.general.chrome_always_visible
            && !self.ctrl.specs_card_open
            && !self.ctrl.volume_hover_open
            && !self.ctrl.timeline_hovered
            && !self.ctrl.timeline_dragging
            && !self.ctrl.control_bar_hovered
            && !self.ctrl.titlebar_hovered
            && self.ctrl.hovered_tooltip.is_none()
            && self.ctrl.chrome_visible
            && self.ctrl.last_pointer_activity.elapsed() >= Duration::from_millis(3600)
        {
            self.ctrl.set_chrome_visible(false);
            self.ctrl.hovered_tooltip = None;
            self.ctrl.platform.set_cursor_visible(false);
            dirty = true;
        }

        let now = Instant::now();
        if let Some(shown_at) = self.video_layer_shown_at
            && shown_at.elapsed() < Duration::from_millis(2600)
            && (self.ctrl.loading_latch.is_visible()
                || self
                    .video_frame_ready_at
                    .is_none_or(|t| t.elapsed() < Duration::from_millis(160)))
        {
            dirty = true;
        }
        if let Some(deadline) = self.video_layer_hide_deadline {
            if now >= deadline {
                self.video_layer_hide_deadline = None;
                if let Some(host) = &self.video_host {
                    host.set_video_layer_active(false);
                }
                dirty = true;
            } else {
                dirty = true;
            }
        }
        if let Some(u) = self.ctrl.mini_lyrics_closing_until {
            if now >= u {
                self.ctrl.mini_lyrics_closing_until = None;
            }
            dirty = true;
        }
        if let Some(u) = self.ctrl.mini_playlist_closing_until {
            if now >= u {
                self.ctrl.mini_playlist_closing_until = None;
            }
            dirty = true;
        }
        if self.ctrl.timeline_hovered
            && self.ctrl.settings.playback.scrub_thumbnails
            && self.ctrl.snapshot.media_kind == MediaKind::Video
            && !self.ctrl.snapshot.audio_only_mode
            && self.ctrl.snapshot.duration_sec > 1.0
            && self.ctrl.scrub_thumb.is_none()
            && self.ctrl.scrub_thumb_pending_bucket.is_none()
            && let Some(ratio) = self.ctrl.timeline_hover_ratio
        {
            let hover_sec = f64::from(ratio) * self.ctrl.snapshot.duration_sec;
            let bucket = ((hover_sec / 2.0).floor() as u32) * 2;
            self.request_scrub_thumbnail_async(bucket, cx);
        }
        if let Some(t) = self.ctrl.status_hud.as_ref() {
            if now >= t.expires_at {
                self.ctrl.status_hud = None;
                dirty = true;
            } else if now >= t.fade_out_at {
                dirty = true;
            }
        }
        if let Some(u) = self.ctrl.format_osd_until {
            if now >= u {
                self.ctrl.format_osd_until = None;
                dirty = true;
            } else if u.saturating_duration_since(now) <= Duration::from_millis(260) {
                dirty = true;
            }
        }
        if self.ctrl.closing_hold_speed_until.is_some_and(|u| now >= u) {
            self.ctrl.closing_hold_speed_until = None;
            dirty = true;
        }
        if self.ctrl.factory_reset_confirm_until.is_some_and(|u| now >= u) {
            self.ctrl.factory_reset_confirm_until = None;
            dirty = true;
            child_dirty = true;
        }
        if self.ctrl.playlist_clear_confirm_until.is_some_and(|u| now >= u) {
            self.ctrl.playlist_clear_confirm_until = None;
            dirty = true;
        }
        if self
            .ctrl
            .audio_backdrop_fade_started_at
            .is_some_and(|t| {
                t.elapsed()
                    >= Duration::from_millis(crate::audio_view::backdrop::AUDIO_BACKDROP_CLEANUP_MS)
            })
        {
            if let Some(old_prev) = self.ctrl.prev_audio_backdrop.take() {
                self.ctrl.pending_drop_images.push(old_prev);
            }
            self.ctrl.audio_backdrop_fade_started_at = None;
            dirty = true;
        }
        if self.ctrl.volume_leave_close_at.is_some_and(|u| now >= u) {
            self.ctrl.volume_leave_close_at = None;
            if self.ctrl.volume_hover_open {
                self.ctrl.volume_hover_open = false;
                self.ctrl.volume_closing_until = Some(now + Duration::from_millis(135));
                dirty = true;
            }
        }
        if self.ctrl.volume_closing_until.is_some_and(|u| now >= u) {
            self.ctrl.volume_closing_until = None;
            dirty = true;
        }
        if self.ctrl.tooltip_ready_at.is_some_and(|u| now >= u) {
            self.ctrl.tooltip_ready_at = None;
            if self.ctrl.hovered_tooltip.is_some() {
                self.ctrl.tooltip_last_visible_at = Some(now);
                dirty = true;
            }
        }
        if self.ctrl.undo_banner.as_ref().is_some_and(|u| now >= u.expires_at) {
            self.ctrl.undo_banner = None;
            dirty = true;
        }
        if self.ctrl.closing_popover.is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(150)) {
            self.ctrl.closing_popover = None;
            dirty = true;
        }
        if self
            .ctrl
            .playlist_search_closing_at
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(165))
        {
            self.ctrl.playlist_search_closing_at = None;
            dirty = true;
        }
        for slot in &mut self.ctrl.assoc_cat_closing_at {
            if slot.is_some_and(|t| t.elapsed() >= Duration::from_millis(180)) {
                *slot = None;
                dirty = true;
                child_dirty = true;
            }
        }
        if self.ctrl.closing_specs_until.is_some_and(|u| now >= u) {
            self.ctrl.closing_specs_until = None;
            dirty = true;
        }

        #[cfg(target_os = "windows")]
        {
            if self.audio_watchdog.check_headphone_unplugged()
                && self.ctrl.settings.playback.pause_on_headphone_unplug
                && self.ctrl.snapshot.is_playing
            {
                let _ = self.ctrl.engine.set_paused(true);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl
                    .show_hud("耳机已断开 · 已自动暂停防外放", None, true);
                dirty = true;
            }

            if let Some(mk) = poll_pressed_media_key() {
                match mk {
                    SystemMediaKey::PlayPause => self.ctrl.toggle_play_pause(),
                    SystemMediaKey::NextTrack => self.ctrl.step_playlist(1),
                    SystemMediaKey::PrevTrack => self.ctrl.step_playlist(-1),
                    SystemMediaKey::Stop => {
                        let _ = self.ctrl.engine.stop();
                    }
                }
                dirty = true;
            }

            if let Some(host) = &self.video_host {
                if window_anim::is_close_requested() && !self.ctrl.close_fade_pump_started {
                    self.begin_graceful_window_close(cx);
                    return;
                }
                let mut geom_saved = false;
                if let Some((lw, lh)) = window_anim::take_user_manual_resized() {
                    self.ctrl.window_scale_preset = None;
                    self.ctrl.settings.general.saved_window_size = (lw, lh);
                    self.ctrl.settings.general.saved_window_maximized = false;
                    geom_saved = true;
                    dirty = true;
                }
                if let Some((lx, ly)) = window_anim::take_user_manual_moved() {
                    self.ctrl.settings.general.saved_window_pos = Some((lx, ly));
                    self.ctrl.settings.general.saved_window_maximized = false;
                    geom_saved = true;
                    self.ctrl.window_center_px = host.query_window_center_px();
                    let prev_hdr = self.ctrl.display_hdr_enabled;
                    if self.ctrl.refresh_display_hdr_state() != prev_hdr {
                        self.ctrl.apply_engine_smart_policy();
                        dirty = true;
                    }
                }
                if geom_saved {
                    let _ = self.ctrl.settings.save_atomic(&self.ctrl.paths.config_toml);
                }

                for tb_cmd in drain_taskbar_commands() {
                    match tb_cmd {
                        TaskbarCommand::Prev => {
                            self.ctrl.step_playlist(-1);
                            dirty = true;
                        }
                        TaskbarCommand::TogglePlayPause => {
                            self.ctrl.toggle_play_pause();
                            dirty = true;
                        }
                        TaskbarCommand::Next => {
                            self.ctrl.step_playlist(1);
                            dirty = true;
                        }
                    }
                }

                if let Some(ui_hwnd) = host.ui_window_raw() {
                    let tb_state = if self.ctrl.snapshot.media_kind == MediaKind::Empty {
                        candy_platform::TaskbarPlaybackState::NoProgress
                    } else if self.ctrl.snapshot.is_playing {
                        candy_platform::TaskbarPlaybackState::NormalPlaying
                    } else {
                        candy_platform::TaskbarPlaybackState::PausedAmber
                    };
                    update_taskbar_state(
                        ui_hwnd,
                        tb_state,
                        self.ctrl.snapshot.position_sec,
                        self.ctrl.snapshot.duration_sec,
                        self.ctrl.playlist_items.len() > 1,
                    );
                }
            }
        }

        if let Some(host) = self.video_host.clone() {
            if self.ctrl.fit_video_pending
                && self.ctrl.video_source_size.0 >= 64
                && self.ctrl.video_source_size.1 >= 64
            {
                self.ctrl.fit_video_pending = false;
                if !self.ctrl.is_fullscreen
                    && !host.is_zoomed_or_iconic()
                    && let Some((cur_cw, _, max_cw, max_ch, dpi_scale)) =
                        host.query_client_and_work_metrics()
                    && let Some((cw, ch)) = compute_auto_video_client_px(
                        self.ctrl.settings.general.open_window_behavior,
                        self.ctrl.video_source_size.0,
                        self.ctrl.video_source_size.1,
                        cur_cw,
                        max_cw,
                        max_ch,
                        dpi_scale,
                    )
                {
                    host.resize_client_centered(cw, ch, false);
                }
            }

            let inside = host.is_cursor_inside_window();
            if self.handle_pointer_inside_change(inside) {
                dirty = true;
            }

            #[cfg(not(target_os = "windows"))]
            {
                let cur_center = host.query_window_center_px();
                if cur_center != self.ctrl.window_center_px {
                    self.ctrl.window_center_px = cur_center;
                    let prev_hdr = self.ctrl.display_hdr_enabled;
                    if self.ctrl.refresh_display_hdr_state() != prev_hdr {
                        self.ctrl.apply_engine_smart_policy();
                        dirty = true;
                    }
                }
            }
        }

        if dirty {
            // Avoid waking Settings / modal child windows at 8.3Hz during normal playback telemetry
            // when no child-window-relevant async job or timer expired.
            let child_relevant = child_dirty
                || self.ctrl.gif_exporting
                || self.ctrl.contact_sheet_exporting
                || self.ctrl.factory_reset_confirm_until.is_some()
                || self.ctrl.assoc_cat_closing_at.iter().any(|s| s.is_some());
            self.skip_child_window_observe = !child_relevant;
            cx.notify();
        }
    }

    pub fn execute_after_play_action(
        &mut self,
        action: candy_core::state::AfterPlayAction,
        cx: &mut Context<Self>,
    ) {
        use candy_core::state::AfterPlayAction as A;
        use candy_platform::SystemPowerAction as P;
        match action {
            A::None => {}
            A::QuitPlayer => self.begin_graceful_window_close(cx),
            A::SystemSleep => {
                let _ = self.ctrl.engine.set_paused(true);
                self.ctrl.snapshot.is_playing = false;
                let _ = self.ctrl.platform.execute_system_power_action(P::Sleep);
            }
            A::LockScreen => {
                let _ = self.ctrl.engine.set_paused(true);
                self.ctrl.snapshot.is_playing = false;
                let _ = self.ctrl.platform.execute_system_power_action(P::LockScreen);
            }
            A::Shutdown => {
                self.ctrl.on_app_shutdown();
                let _ = self.ctrl.platform.execute_system_power_action(P::Shutdown);
            }
        }
    }

    /// Probe audio metadata off the UI thread, append to playlist, optionally start playback, and show HUD.
    fn ingest_grouped_media_async(
        &mut self,
        items: Vec<(PathBuf, String)>,
        play_first: bool,
        hud_message: String,
        always_show_hud: bool,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        let first_path = play_first
            .then(|| items.first().map(|(p, _)| p.clone()))
            .flatten();
        cx.spawn(async move |weak, cx| {
            let built = cx
                .background_executor()
                .spawn(async move { AppController::build_playlist_items_from_grouped(&items) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.ctrl.append_built_playlist_items(built);
                let started = if let Some(first) = first_path {
                    this.ctrl.start_single_media(first);
                    true
                } else {
                    false
                };
                if always_show_hud || !started {
                    this.ctrl.show_hud(hud_message, None, false);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Confirm folder import asynchronously: starts the smooth 140ms modal fade-out immediately
    /// (with dialog content intact) while probing audio metadata off the UI thread.
    pub fn confirm_folder_import_async(
        &mut self,
        include_subfolders: bool,
        cx: &mut Context<Self>,
    ) {
        let Some((items, play_first)) = self.ctrl.take_folder_import_job(include_subfolders) else {
            return;
        };
        cx.notify();
        let total = items.len();
        self.ingest_grouped_media_async(
            items,
            play_first,
            format!("已导入 {total} 个媒体文件"),
            true,
            cx,
        );
    }

    /// Scan one or more directories off the UI thread, then open/queue prompts or ingest media asynchronously.
    pub fn enqueue_directories_async(
        &mut self,
        dirs: Vec<PathBuf>,
        play_first: bool,
        cx: &mut Context<Self>,
    ) {
        if dirs.is_empty() {
            return;
        }
        cx.spawn(async move |weak, cx| {
            let scans: Vec<candy_core::playlist::FolderMediaScan> = cx
                .background_executor()
                .spawn(async move {
                    dirs.into_iter()
                        .map(|d| candy_core::playlist::scan_folder_media(&d))
                        .collect()
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                let mut played_first = !play_first;
                for scan in scans {
                    let has_media =
                        !scan.direct_files.is_empty() || !scan.subdir_files.is_empty();
                    let want_play = !played_first;
                    match this.ctrl.resolve_folder_scan(scan, want_play) {
                        crate::controller_ops::FolderScanAction::Ingest(batch) => {
                            this.ingest_grouped_media_async(
                                batch.items,
                                batch.play_first,
                                batch.hud_message,
                                false,
                                cx,
                            );
                        }
                        crate::controller_ops::FolderScanAction::Handled => {}
                    }
                    if has_media {
                        played_first = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn enqueue_directory_async(
        &mut self,
        dir: PathBuf,
        play_first: bool,
        cx: &mut Context<Self>,
    ) {
        self.enqueue_directories_async(vec![dir], play_first, cx);
    }

    /// Non-blocking OS drag-and-drop handler: handles direct files immediately and scans any
    /// dropped folders off the UI thread (sequentially queueing prompts when multiple folders drop).
    pub fn handle_dropped_paths_async(
        &mut self,
        paths: &[PathBuf],
        play_now: bool,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let mut files = Vec::new();
        let mut dirs = Vec::new();
        for p in paths {
            if p.is_dir() {
                dirs.push(p.clone());
            } else {
                files.push(p.clone());
            }
        }
        let mut played_first = false;
        if !files.is_empty() {
            if play_now {
                self.ctrl.open_path(files[0].clone(), true);
                played_first = true;
                if files.len() > 1 {
                    self.ctrl.enqueue_paths(&files[1..], "");
                }
            } else {
                self.ctrl.enqueue_paths(&files, "");
                self.ctrl
                    .show_hud(format!("已加入队列 ({} 项)", files.len()), None, false);
            }
        }
        if !dirs.is_empty() {
            self.enqueue_directories_async(dirs, play_now && !played_first, cx);
        }
    }

    /// Shared mouse-wheel handler for both Video and Audio stages.
    pub fn handle_stage_scroll(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        self.ctrl.last_pointer_activity = Instant::now();
        self.ctrl.platform.set_cursor_visible(true);
        if self.ctrl.has_modal_open() {
            return;
        }
        let dy = f32::from(ev.delta.pixel_delta(px(24.0)).y);
        if dy.abs() < 0.5 {
            return;
        }
        match self.ctrl.settings.playback.mouse_wheel {
            MouseWheelAction::Volume => {
                let delta = if dy > 0.0 { 5 } else { -5 };
                self.ctrl.adjust_volume(delta, dy > 0.0);
                cx.notify();
            }
            MouseWheelAction::Seek => {
                let step = if dy > 0.0 {
                    f64::from(self.ctrl.settings.playback.seek_forward_secs)
                } else {
                    -f64::from(self.ctrl.settings.playback.seek_backward_secs)
                };
                let _ = self.ctrl.engine.seek_relative(step);
                self.ctrl.show_hud_typed(
                    crate::controller::HudKind::Seek,
                    if step > 0.0 {
                        format!("快进 +{step:.0}s")
                    } else {
                        format!("快退 {step:.0}s")
                    },
                    None,
                    false,
                );
                cx.notify();
            }
            MouseWheelAction::None => {}
        }
    }

    /// Asynchronously extract a 160x90 timeline scrub preview frame via `ffmpeg`, cached per 2s bucket.
    /// Strict concurrency cap (max 1 in-flight ffmpeg) with latest-bucket coalescing to avoid process storms.
    pub fn request_scrub_thumbnail_async(&mut self, bucket_sec: u32, cx: &mut Context<Self>) {
        let Some(src) = self.ctrl.snapshot.media_path.clone().filter(|p| p.is_file()) else {
            return;
        };
        let key = (src.to_string_lossy().into_owned(), bucket_sec);
        if let Some(cached) = self.ctrl.scrub_thumb_cache.get(&key) {
            self.ctrl.scrub_thumb = Some((bucket_sec, std::sync::Arc::clone(cached)));
            self.ctrl.scrub_thumb_queued_bucket = None;
            return;
        }
        if let Some(in_flight) = self.ctrl.scrub_thumb_pending_bucket {
            if in_flight != bucket_sec {
                self.ctrl.scrub_thumb_queued_bucket = Some(bucket_sec);
            }
            return;
        }
        self.ctrl.scrub_thumb_pending_bucket = Some(bucket_sec);
        self.ctrl.scrub_thumb_queued_bucket = None;
        let key_clone = key.clone();
        let src_check = src.clone();
        let cache = self.ctrl.cache.clone();
        cx.spawn(async move |weak, cx| {
            let img = cx
                .background_executor()
                .spawn(async move { extract_scrub_frame_render_image(&src, bucket_sec, &cache) })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.ctrl.scrub_thumb_pending_bucket == Some(bucket_sec) {
                    this.ctrl.scrub_thumb_pending_bucket = None;
                }
                if let Some(frame) = img {
                    this.ctrl
                        .insert_scrub_thumb(key_clone, std::sync::Arc::clone(&frame));
                    if this.ctrl.snapshot.media_path.as_ref() == Some(&src_check) {
                        this.ctrl.scrub_thumb = Some((bucket_sec, frame));
                        cx.notify();
                    }
                }
                if let Some(next_bucket) = this.ctrl.scrub_thumb_queued_bucket.take()
                    && this.ctrl.timeline_hovered
                    && this.ctrl.snapshot.media_path.as_ref() == Some(&src_check)
                {
                    this.request_scrub_thumbnail_async(next_bucket, cx);
                }
            });
        })
        .detach();
    }

    /// Lazily load and disk-cache playlist thumbnails strictly for the visible + overscan viewport.
    /// Loading only the active viewport prevents >cap playlists from thrashing LRU eviction and
    /// causing visible covers to flicker during playback, and prioritizes scrolled-to rows first.
    fn ensure_playlist_thumbnails(&mut self, cx: &mut Context<Self>) {
        if self.ctrl.active_popover != Some(ActivePopover::Playlist)
            || self.ctrl.playlist_tab != PlaylistTab::Queue
            || !self.ctrl.settings.general.playlist_thumbnail_view
        {
            return;
        }

        let filtered = self.ctrl.playlist_filter.filter_items_with_watched(
            &self.ctrl.playlist_items,
            &self.ctrl.watched_paths,
        );
        let total = filtered.len();
        if total == 0 {
            self.ctrl.playlist_visible_thumb_paths.clear();
            return;
        }

        let row_stride = 63.0f32;
        let raw_scroll_top = (-f32::from(self.ctrl.scrolls.playlist_queue.offset().y)).max(0.0);
        let viewport_h =
            f32::from(self.ctrl.scrolls.playlist_queue.bounds().size.height).max(320.0);
        let max_scroll = ((total as f32) * row_stride - viewport_h).max(0.0);
        let scroll_top = raw_scroll_top.clamp(0.0, max_scroll);
        let visible_start = ((scroll_top / row_stride).floor() as usize).min(total);
        let visible_end = (visible_start + (viewport_h / row_stride).ceil() as usize + 2).min(total);
        let overscan = 16usize;
        let prefetch_start = visible_start.saturating_sub(overscan);
        let prefetch_end = (visible_end + overscan).min(total);

        self.ctrl.playlist_visible_thumb_paths.clear();
        for it in &filtered[prefetch_start..prefetch_end] {
            self.ctrl.playlist_visible_thumb_paths.insert(it.path.clone());
        }

        if self.ctrl.thumb_loading.len() >= 4 {
            return;
        }
        let budget = 4 - self.ctrl.thumb_loading.len();
        // Prioritize strictly visible rows first, then prefetch overscan rows above/below.
        let ordered_candidates = filtered[visible_start..visible_end]
            .iter()
            .chain(filtered[prefetch_start..visible_start].iter().rev())
            .chain(filtered[visible_end..prefetch_end].iter());
        let pending: Vec<(String, MediaKind)> = ordered_candidates
            .filter(|it| {
                !self.ctrl.playlist_thumbs.contains_key(&it.path)
                    && !self.ctrl.thumb_loading.contains(&it.path)
            })
            .take(budget)
            .map(|it| (it.path.clone(), it.media_kind))
            .collect();

        for (path_str, kind) in pending {
            self.ctrl.thumb_loading.insert(path_str.clone());
            let cache = self.ctrl.cache.clone();
            let platform = std::sync::Arc::clone(&self.ctrl.platform);
            cx.spawn(async move |weak, cx| {
                let path_for_bg = path_str.clone();
                let maybe_img = cx
                    .background_executor()
                    .spawn(async move {
                        load_or_extract_playlist_thumb(&path_for_bg, kind, &cache, platform.as_ref())
                    })
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.thumb_loading.remove(&path_str);
                    this.ctrl.insert_playlist_thumb(path_str, maybe_img);
                    cx.notify();
                });
            })
            .detach();
        }
    }
}

fn load_or_extract_playlist_thumb(
    path_str: &str,
    kind: MediaKind,
    cache: &candy_core::cache::lru_cache::DiskLruCache,
    platform: &dyn candy_platform::PlatformServices,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    use candy_core::audio_meta::cover::{CoverSource, resolve_album_cover};
    use image::{Frame, ImageBuffer, RgbaImage};
    use smallvec::SmallVec;
    use std::path::Path;

    let path = Path::new(path_str);
    if !path.is_file() {
        return None;
    }

    let key = candy_core::cache::lru_cache::DiskLruCache::make_key("pl_thumb", path, "160x90.png");
    if let Some(png_bytes) = cache.get(&key)
        && let Ok(dyn_img) = image::load_from_memory(&png_bytes)
    {
        return rgba_to_render_image(dyn_img.to_rgba8());
    }

    if kind == MediaKind::Audio {
        match resolve_album_cover(path, Some(cache)) {
            CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => {
                if let Ok(bytes) = std::fs::read(&p)
                    && let Ok(dyn_img) = image::load_from_memory(&bytes)
                {
                    let thumb = dyn_img.thumbnail(160, 160).to_rgba8();
                    return rgba_to_render_image(thumb);
                }
            }
            CoverSource::VinylVectorFallback => {}
        }
    }

    let (w, h, bgra) = platform.extract_media_thumbnail_bgra(path, 160, 90)?;
    // Persist PNG copy into DiskLruCache (swap BGRA -> RGBA for PNG encoder)
    let mut rgba_bytes = bgra.clone();
    for px in rgba_bytes.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    if let Some(rgba_img) = RgbaImage::from_raw(w, h, rgba_bytes) {
        let mut cursor = std::io::Cursor::new(Vec::new());
        if rgba_img.write_to(&mut cursor, image::ImageFormat::Png).is_ok() {
            let _ = cache.put(&key, &cursor.into_inner());
        }
    }

    let buf = ImageBuffer::from_raw(w, h, bgra)?;
    Some(std::sync::Arc::new(gpui::RenderImage::new(
        SmallVec::from_const([Frame::new(buf)]),
    )))
}

fn rgba_to_render_image(mut rgba_img: image::RgbaImage) -> Option<std::sync::Arc<gpui::RenderImage>> {
    use image::Frame;
    use smallvec::SmallVec;
    for px in rgba_img.as_mut().as_chunks_mut::<4>().0 {
        gpui::swap_rgba_pa_to_bgra(px);
    }
    Some(std::sync::Arc::new(gpui::RenderImage::new(
        SmallVec::from_const([Frame::new(rgba_img)]),
    )))
}

static SCRUB_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn extract_scrub_frame_render_image(
    src: &std::path::Path,
    bucket_sec: u32,
    cache: &candy_core::cache::lru_cache::DiskLruCache,
) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let key = candy_core::cache::lru_cache::DiskLruCache::make_key(
        "scrub",
        src,
        &format!("{bucket_sec}s.jpg"),
    );
    if let Some(bytes) = cache.get(&key)
        && let Ok(dyn_img) = image::load_from_memory(&bytes)
    {
        return rgba_to_render_image(dyn_img.to_rgba8());
    }

    let seq = SCRUB_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!(
        "candy_scrub_{}_{seq}_{bucket_sec}.jpg",
        std::process::id()
    ));
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-ss",
        &bucket_sec.to_string(),
        "-i",
    ])
    .arg(src)
    .args([
        "-frames:v",
        "1",
        "-vf",
        "scale=160:90:force_original_aspect_ratio=decrease,pad=160:90:(ow-iw)/2:(oh-ih)/2:color=#0B0E14",
        "-q:v",
        "5",
    ])
    .arg(&tmp);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let ok = cmd.status().is_ok_and(|s| s.success());
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    let out = std::fs::read(&tmp).ok().and_then(|bytes| {
        let _ = cache.put(&key, &bytes);
        image::load_from_memory(&bytes)
            .ok()
            .and_then(|dyn_img| rgba_to_render_image(dyn_img.to_rgba8()))
    });
    let _ = std::fs::remove_file(&tmp);
    out
}

impl Focusable for PlayerShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle { self.focus_handle.clone() }
}

impl Render for PlayerShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.ctrl.pending_drop_images.is_empty() {
            for img in self.ctrl.pending_drop_images.drain(..) {
                let _ = window.drop_image(img);
            }
        }
        self.last_main_bounds = Some(window.bounds());
        if self.needs_child_window_sync() {
            let entity = cx.entity().clone();
            cx.defer(move |cx| {
                entity.update(cx, |this, cx| this.sync_child_windows(cx));
            });
        }
        if !self.ctrl.focus_initialized {
            self.ctrl.focus_initialized = true;
            self.focus_handle.focus(window, cx);
        }
        // Keep `is_fullscreen` strictly synced with OS window fullscreen state (prevents clock/battery lingering when windowed).
        let os_fs = window.is_fullscreen();
        if self.ctrl.is_fullscreen != os_fs {
            self.ctrl.is_fullscreen = os_fs;
            if let Some(host) = &self.video_host {
                host.set_fullscreen_chrome(os_fs);
            }
        }

        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(320.0);
        let win_h = f32::from(vp.height).max(200.0);
        if (self.last_viewport_size.0 - win_w).abs() > 1.0
            || (self.last_viewport_size.1 - win_h).abs() > 1.0
        {
            if self.last_viewport_size.0 > 0.0 {
                self.clear_hover_transients();
                if let Some(host) = &self.video_host {
                    host.sync_video_bounds();
                }
            }
            self.last_viewport_size = (win_w, win_h);
        }
        let tokens = self.ctrl.tokens();
        let kind = self.ctrl.snapshot.media_kind;
        let is_audio_stage = kind == MediaKind::Audio || self.ctrl.snapshot.audio_only_mode;
        let mini_active = self.ctrl.snapshot.mini_audio_mode && is_audio_stage;
        let want_video_underlay = kind == MediaKind::Video
            && !is_audio_stage
            && self.ctrl.engine.is_live_mpv()
            && !self.ctrl.boss_hidden
            && !self.ctrl.stealth_hidden;

        if let Some(host) = &self.video_host {
            host.set_stealth_cloaked(self.ctrl.stealth_hidden || self.ctrl.boss_hidden);
        }

        let now_mini = Instant::now();
        let mini_lrc_vis = self.ctrl.mini_lyrics_dock_open
            || self
                .ctrl
                .mini_lyrics_closing_until
                .is_some_and(|u| now_mini < u);
        let mini_pl_vis = self.ctrl.mini_playlist_dock_open
            || self
                .ctrl
                .mini_playlist_closing_until
                .is_some_and(|u| now_mini < u);
        let cur_mini_geom = (mini_active, mini_lrc_vis, mini_pl_vis);
        if self.last_mini_geom != cur_mini_geom {
            self.last_mini_geom = cur_mini_geom;
            if let Some(host) = &self.video_host {
                host.sync_mini_audio_window(mini_active, mini_lrc_vis, mini_pl_vis);
            }
        }

        // Two-phase dual-layer handoff so `ui_hwnd` transparent + unpresented `video_hwnd` NEVER overlap:
        // - Entering Video (from Stop/Empty/Audio) or switching Video: show `video_hwnd` FIRST while keeping
        //   `ui_hwnd` opaque (`l0_stage`) until mpv reports live `video_source_size` (VO configured) + 60ms
        //   for Frame 1 D3D11 Flip presentation (with a 1.2s safety fallback), eliminating random desktop bleed-through!
        // - Leaving Video (to Audio/Empty): paint `ui_hwnd` opaque FIRST and defer hiding `video_hwnd` by 45ms.
        if want_video_underlay {
            self.video_layer_hide_deadline = None;
            let switched_video = self.last_video_media_path != self.ctrl.snapshot.media_path;
            if self.video_layer_shown_at.is_none() || switched_video {
                self.last_video_media_path = self.ctrl.snapshot.media_path.clone();
                self.video_layer_shown_at = Some(Instant::now());
                self.video_frame_ready_at = None;
                if let Some(host) = &self.video_host {
                    host.set_video_layer_active(true);
                }
            }
            let has_live_video_dims = !self.ctrl.snapshot.is_loading
                && self.ctrl.video_source_size.0 > 0
                && self.ctrl.video_source_size.1 > 0;
            if has_live_video_dims {
                if self.video_frame_ready_at.is_none() {
                    self.video_frame_ready_at = Some(Instant::now());
                }
            } else {
                self.video_frame_ready_at = None;
            }
        } else {
            self.last_video_media_path = None;
            if self.video_layer_shown_at.take().is_some() {
                self.video_frame_ready_at = None;
                self.video_layer_hide_deadline = Some(Instant::now() + Duration::from_millis(45));
            }
        }

        // Never drop `ui_hwnd` to transparent while mpv is still loading or presenting Frame 1
        // (`60ms` settle after `video_source_size` arrives, with a `1.2s` safety fallback).
        let video_underlay_active = want_video_underlay
            && !self.ctrl.snapshot.is_loading
            && self.video_layer_shown_at.is_some_and(|t| {
                let shown_ms = t.elapsed();
                (shown_ms >= Duration::from_millis(40)
                    && self
                        .video_frame_ready_at
                        .is_some_and(|r| r.elapsed() >= Duration::from_millis(60)))
                    || shown_ms >= Duration::from_millis(1200)
            });

        #[cfg(target_os = "windows")]
        let close_opacity = window_anim::close_fade_progress().map_or(1.0, |p| (1.0 - p).clamp(0.0, 1.0));
        #[cfg(not(target_os = "windows"))]
        let close_opacity = 1.0f32;

        if mini_active {
            let mut mini_root = div()
                .id("player-mini-root")
                .relative()
                .font_family(crate::theme::tokens::ui_font_family())
                .track_focus(&self.focus_handle)
                .size_full()
                .bg(rgba(0x00000000))
                .opacity(close_opacity)
                .on_key_down(cx.listener(Self::handle_key_down))
                .on_key_up(cx.listener(Self::handle_key_up))
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                    if let Some(ref handle) = this.ctrl.active_scrollbar_handle {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            crate::components::scrollbar::scroll_handle_to_pointer_y(
                                handle,
                                f32::from(ev.position.y),
                            );
                            cx.notify();
                            return;
                        } else {
                            this.ctrl.active_scrollbar = None;
                            this.ctrl.active_scrollbar_handle = None;
                            cx.notify();
                        }
                    }
                    if let Some((sx, sy)) = this.ctrl.pending_window_drag {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            let nx = f32::from(ev.position.x);
                            let ny = f32::from(ev.position.y);
                            if (nx - sx).hypot(ny - sy) >= 4.0 {
                                this.ctrl.pending_window_drag = None;
                                this.ctrl.hovered_tooltip = None;
                                this.begin_native_drag();
                            }
                        } else {
                            this.ctrl.pending_window_drag = None;
                        }
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| {
                        this.ctrl.pending_window_drag = None;
                        if this.ctrl.active_scrollbar.take().is_some()
                            || this.ctrl.active_scrollbar_handle.take().is_some()
                        {
                            cx.notify();
                        }
                    }),
                )
                .child(render_mini_audio_bar(self, cx));

            // Render floating hover tooltips strictly inside the unclipped `SetWindowRgn` capsule band!
            let mini_tip_ready = self
                .ctrl
                .tooltip_ready_at
                .is_none_or(|u| Instant::now() >= u);
            if !self.ctrl.mini_loop_menu_open
                && mini_tip_ready
                && let Some(tip) = self.ctrl.hovered_tooltip.as_ref()
            {
                use crate::components::tooltip::{
                    TooltipHorizontalAnchor, estimate_tooltip_width,
                    resolve_tooltip_horizontal_anchor,
                };
                let pill = crate::components::tooltip::tooltip_pill(
                    tip.label.clone(),
                    tip.shortcut.clone().map(SharedString::from),
                    tokens,
                );
                let mini_w = win_w.max(320.0);
                let est_w = estimate_tooltip_width(
                    &tip.label,
                    tip.shortcut.as_deref(),
                    (mini_w - 16.0).clamp(120.0, 260.0),
                );
                let cx_pos = tip.anchor_x.unwrap_or(mini_w * 0.5);
                let is_loop_btn = tip.anchor_id.as_ref() == "mini-loop-btn";
                let (h_anchor, top_px, below) = if is_loop_btn {
                    let a = resolve_tooltip_horizontal_anchor(cx_pos, est_w, mini_w, 8.0);
                    let t = tip.anchor_y.unwrap_or(152.0).clamp(116.0, 254.0);
                    (a, t, true)
                } else if mini_lrc_vis {
                    let a = resolve_tooltip_horizontal_anchor(cx_pos, est_w, mini_w, 6.0);
                    let t = (tip.anchor_y.unwrap_or(52.0) - 32.0).clamp(6.0, 20.0);
                    (a, t, false)
                } else if mini_pl_vis {
                    let a = resolve_tooltip_horizontal_anchor(cx_pos, est_w, mini_w, 6.0);
                    let t = tip.anchor_y.unwrap_or(108.0).clamp(110.0, 254.0);
                    (a, t, true)
                } else {
                    // Both lyrics & playlist docks closed -> `SetWindowRgn` exposes `y = 50..108`;
                    // anchor cleanly inside `main_bar` just left of the control cluster so it never clips!
                    let right_clear = (mini_w - 196.0).max(6.0);
                    let a = if est_w + 8.0 <= 196.0 {
                        TooltipHorizontalAnchor::Right(right_clear)
                    } else {
                        TooltipHorizontalAnchor::Left(6.0)
                    };
                    (a, 66.0, false)
                };
                let anim_id = SharedString::from(format!("mini-tip-fade-{}", tip.seq));
                let mut tip_el = div()
                    .id(anim_id.clone())
                    .absolute()
                    .top(px(top_px))
                    .rounded(px(8.0));
                tip_el = match h_anchor {
                    TooltipHorizontalAnchor::Left(l) => tip_el.left(px(l)),
                    TooltipHorizontalAnchor::Right(r) => tip_el.right(px(r)),
                };
                mini_root = mini_root.child(
                    tip_el.child(pill).with_animation(
                        anim_id,
                        Animation::new(Duration::from_millis(135))
                            .with_easing(ease_out_quint()),
                        move |el, t| {
                            let dy = if below {
                                -3.0 * (1.0 - t)
                            } else {
                                3.0 * (1.0 - t)
                            };
                            el.opacity(t).mt(px(dy))
                        },
                    ),
                );
            }

            return mini_root.into_any_element();
        }

        let stage_bg = if video_underlay_active || self.ctrl.stealth_hidden || self.ctrl.boss_hidden {
            rgba(0x00000000)
        } else {
            tokens.l0_stage
        };
        let shell_opacity = if self.ctrl.stealth_hidden || self.ctrl.boss_hidden {
            0.0
        } else {
            close_opacity
        };

        let mut root = div()
            .id("player-shell-root")
            .font_family(crate::theme::tokens::ui_font_family())
            .track_focus(&self.focus_handle)
            .size_full().bg(stage_bg).opacity(shell_opacity).relative().overflow_hidden()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.handle_pointer_inside_change(*hovered) { cx.notify(); }
            }))
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_key_up(cx.listener(Self::handle_key_up))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                this.ctrl.last_pointer_activity = Instant::now();
                this.ctrl.platform.set_cursor_visible(true);
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some(ref handle) = this.ctrl.active_scrollbar_handle {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.ctrl.last_pointer_activity = Instant::now();
                        crate::components::scrollbar::scroll_handle_to_pointer_y(
                            handle,
                            f32::from(ev.position.y),
                        );
                        cx.notify();
                        return;
                    } else {
                        this.ctrl.active_scrollbar = None;
                        this.ctrl.active_scrollbar_handle = None;
                        cx.notify();
                    }
                }
                let nx = f32::from(ev.position.x);
                let ny = f32::from(ev.position.y);
                if let Some((sx, sy)) = this.ctrl.pending_window_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        if (nx - sx).hypot(ny - sy) >= 4.0 {
                            this.ctrl.pending_window_drag = None;
                            this.begin_native_drag();
                        }
                    } else {
                        this.ctrl.pending_window_drag = None;
                    }
                }
                let (lx, ly) = this.ctrl.last_pointer_pos;
                let woke = {
                    #[cfg(target_os = "windows")]
                    {
                        exceeds_wake_deadzone(lx, ly, nx, ny)
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        ((nx - lx).hypot(ny - ly)) >= 4.0
                    }
                };
                if woke {
                    this.ctrl.stealth_armed = true;
                    this.ctrl.last_pointer_pos = (nx, ny);
                    this.ctrl.last_pointer_activity = Instant::now();
                    this.ctrl.platform.set_cursor_visible(true);
                    if !this.ctrl.chrome_visible {
                        this.ctrl.set_chrome_visible(true);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.ctrl.pending_window_drag = None;
                    if this.ctrl.active_scrollbar.take().is_some()
                        || this.ctrl.active_scrollbar_handle.take().is_some()
                    {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    if this.ctrl.has_modal_open() {
                        return;
                    }
                    this.ctrl.close_active_popover();
                    this.ctrl.playlist_row_menu = None;
                    this.ctrl.timeline_menu = None;
                    this.ctrl.context_menu_seq = this.ctrl.context_menu_seq.wrapping_add(1);
                    this.ctrl.context_menu_pos =
                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                    cx.notify();
                }),
            )
            .on_drop(cx.listener(move |this, dropped: &ExternalPaths, win, cx| {
                this.ctrl.drag_hover_active = false;
                if this.ctrl.has_modal_open() {
                    return;
                }
                let width = f32::from(win.viewport_size().width).max(320.0);
                let play_now = this.ctrl.last_pointer_pos.0 <= width * 0.70;
                this.handle_dropped_paths_async(dropped.paths(), play_now, cx);
                cx.notify();
            }));

        if kind == MediaKind::Empty {
            root = root.child(render_empty_stage(self, window, cx));
        } else if is_audio_stage {
            root = root.child(render_audio_album_stage(self, win_w, win_h, cx));
        } else {
            root = root.child(
                div()
                    .id("video-interactive-stage")
                    .size_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, win, cx| {
                            if this.ctrl.context_menu_pos.take().is_some()
                                || this.ctrl.playlist_row_menu.take().is_some()
                                || this.ctrl.timeline_menu.take().is_some()
                                || this.ctrl.close_active_popover()
                            {
                                cx.notify();
                                return;
                            }
                            if ev.click_count == 2 {
                                this.ctrl.pending_window_drag = None;
                                let act = this.ctrl.settings.playback.mouse_left_double_click;
                                this.execute_mouse_action(act, win);
                                cx.notify();
                            } else {
                                let act = if this.ctrl.settings.playback.click_canvas_to_pause {
                                    MouseClickAction::TogglePlayPause
                                } else {
                                    this.ctrl.settings.playback.mouse_left_click
                                };
                                if act == MouseClickAction::DragWindow {
                                    if !this.ctrl.is_fullscreen {
                                        this.ctrl.pending_window_drag =
                                            Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                                    }
                                } else {
                                    this.execute_mouse_action(act, win);
                                    cx.notify();
                                }
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, _, win, cx| {
                            if this.ctrl.has_modal_open() {
                                return;
                            }
                            let act = this.ctrl.settings.playback.mouse_middle_click;
                            this.execute_mouse_action(act, win);
                            cx.notify();
                        }),
                    )
                    .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                        this.handle_stage_scroll(ev, cx);
                    })),
            );
        }

        let show_chrome = kind == MediaKind::Empty
            || self.ctrl.chrome_visible
            || self.ctrl.active_popover.is_some()
            || self.ctrl.context_menu_pos.is_some()
            || self.ctrl.specs_card_open
            || self.ctrl.settings.general.chrome_always_visible;

        // Short-circuit building the entire Titlebar + ControlBar + Timeline tree once chrome has
        // fully settled off-viewport during immersive video playback (cuts idle render work ~95%).
        let chrome_settled_offscreen = !show_chrome
            && self
                .ctrl
                .chrome_hidden_since
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(650));

        if !chrome_settled_offscreen {
            let chrome_target = if show_chrome { 1.0 } else { 0.0 };
            let chrome_spring = || {
                let s = soft_chrome_spring(chrome_target);
                if self.ctrl.snapshot.media_kind == MediaKind::Video && chrome_target > 0.5 {
                    s.from(0.0)
                } else {
                    s
                }
            };

            // Smooth spring-driven Titlebar (`-12px -> 0px` + `opacity`, moves off-viewport when settled at 0)
            root = root.child(
                div().absolute().left_0().right_0().child(render_titlebar(self, win_w, cx)).with_spring(
                    "chrome-top-spring",
                    chrome_spring(),
                    |el, v| el.top(px(if v <= 0.015 { -80.0 } else { -12.0 * (1.0 - v) })).opacity(v),
                ),
            );

            // Right-edge Playlist Ear Handle (centered SVG chevron in a balanced 20x50px translucent cinema tab)
            if self.ctrl.active_popover != Some(ActivePopover::Playlist) {
                let ear = div()
                    .id("playlist-edge-ear")
                    .group("playlist-edge-ear")
                    .absolute()
                    .top(px((win_h * 0.5 - 25.0).max(52.0)))
                    .w(px(20.0)).h(px(50.0)).rounded_l(px(10.0))
                    .border_1().border_r_0().border_color(tokens.border_subtle).bg(tokens.l1_chrome)
                    .flex().items_center().justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.l2_popover).border_color(tokens.border_control))
                    .active(|s| s.bg(tokens.icon_pressed))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.toggle_popover(ActivePopover::Playlist);
                        cx.notify();
                    }))
                    .child(crate::components::svg_icon::render_icon_hoverable(
                        crate::components::svg_icon::IconKind::ChevronLeft,
                        13.0,
                        tokens.fg_icon,
                        Some(tokens.fg_icon_hover),
                        "playlist-edge-ear",
                    ))
                    .with_spring("chrome-ear-spring", chrome_spring(), |el, v| {
                        el.right(px(if v <= 0.015 { -40.0 } else { -8.0 * (1.0 - v) })).opacity(v * 0.85)
                    });
                root = root.child(ear);
            }

            // Smooth spring-driven Bottom Control Capsule (`-16px -> 0px` + `opacity`, moves off-viewport when settled at 0)
            root = root.child(
                div().absolute().left_0().right_0().child(render_control_bar(self, win_w, cx)).with_spring(
                    "chrome-bottom-spring",
                    chrome_spring(),
                    |el, v| el.bottom(px(if v <= 0.015 { -130.0 } else { -16.0 * (1.0 - v) })).opacity(v),
                ),
            );
        }

        self.ensure_playlist_thumbnails(cx);
        if self.ctrl.specs_card_open && self.ctrl.specs_mediainfo_tab {
            self.ctrl.ensure_mediainfo_loaded();
        }

        for overlay in [
            render_format_osd(self),
            render_hold_speed_pill(self),
            render_status_hud(self),
            render_power_countdown_banner(self, cx),
            render_specs_card(self, cx),
            render_canvas_loader(self),
            render_undo_toast(self, cx),
            render_speed_popover(self, win_w, cx),
            render_video_popover(self, win_w, win_h, cx),
            render_audio_popover(self, win_w, win_h, cx),
            render_sub_popover(self, win_w, win_h, cx),
            render_tools_popover(self, win_w, win_h, cx),
            render_playlist_drawer(self, cx),
            render_drop_zones(self),
            render_quick_search_modal(self, win_w, win_h, cx),
            render_error_recovery_card(self, win_w, cx),
            render_playlist_row_menu(self, win_w, win_h, cx),
            render_timeline_context_menu(self, win_w, win_h, cx),
            render_context_menu(self, win_w, win_h, cx),
        ]
        .into_iter()
        .flatten()
        {
            root = root.child(overlay);
        }

        // Smooth spring-driven modal scrim over the main player stage whenever a standalone child dialog is open.
        // Uses a single persistent spring (no enter/exit anim_id swap or wall-clock timer race -> zero close flicker).
        let child_scrim_open = !self.ctrl.open_child_windows.is_empty();
        let scrim_target = if child_scrim_open { 1.0 } else { 0.0 };
        let mut scrim = div()
            .id("child-modal-scrim")
            .absolute()
            .bg(tokens.l4_scrim);
        if child_scrim_open {
            scrim = scrim
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(&kind) = this.ctrl.open_child_windows.iter().next() {
                            this.ctrl.pending_focus_child = Some(kind);
                            this.sync_child_windows(cx);
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(&kind) = this.ctrl.open_child_windows.iter().next() {
                            this.ctrl.pending_focus_child = Some(kind);
                            this.sync_child_windows(cx);
                        }
                    }),
                )
                .on_scroll(cx.listener(|_, _: &ScrollEvent, _, cx| {
                    cx.stop_propagation();
                }));
        }
        root = root.child(scrim.with_spring(
            "child-modal-scrim-spring",
            snappy_spring(scrim_target),
            move |el, v| {
                if !child_scrim_open && v <= 0.008 {
                    el.w(px(0.0)).h(px(0.0)).opacity(0.0)
                } else {
                    el.inset_0().opacity(v.clamp(0.0, 1.0))
                }
            },
        ));

        // Floating positioned & animated tooltip anchored directly to the hovered button's painted bounds
        let allow_tip = self.ctrl.chrome_visible
            && self.ctrl.context_menu_pos.is_none()
            && self.ctrl.playlist_row_menu.is_none()
            && self.ctrl.timeline_menu.is_none()
            && (self.ctrl.active_popover.is_none()
                || self.ctrl.active_popover == Some(ActivePopover::Playlist));
        let now_tip = Instant::now();
        let tip_ready = self.ctrl.tooltip_ready_at.is_none_or(|u| now_tip >= u);
        if allow_tip
            && tip_ready
            && let Some(tip) = self.ctrl.hovered_tooltip.as_ref()
        {
            use crate::components::tooltip::{
                TooltipHorizontalAnchor, estimate_tooltip_width, resolve_tooltip_horizontal_anchor,
            };
            let pill = crate::components::tooltip::tooltip_pill(
                tip.label.clone(),
                tip.shortcut.clone().map(SharedString::from),
                tokens,
            );
            let char_count = tip.label.chars().count() as f32;
            let is_long_tip = tip.shortcut.is_none() && char_count > 24.0;
            let max_est = if is_long_tip { 340.0 } else { 260.0 };
            let est_w = estimate_tooltip_width(&tip.label, tip.shortcut.as_deref(), max_est);
            let est_h = if is_long_tip {
                let lines = ((char_count * 9.5) / 316.0).ceil().clamp(2.0, 4.0);
                lines * 17.0 + 14.0
            } else {
                28.0
            };
            let cx_pos = tip.anchor_x.unwrap_or(win_w * 0.5);
            let h_anchor = resolve_tooltip_horizontal_anchor(cx_pos, est_w, win_w, 12.0);
            let top_px = match (tip.anchor_y, tip.below) {
                (Some(y), true) => y.clamp(8.0, (win_h - est_h - 8.0).max(8.0)),
                (Some(y), false) => (y - est_h - 4.0).clamp(8.0, (win_h - est_h - 8.0).max(8.0)),
                (None, true) => 52.0,
                (None, false) => (win_h - 132.0).max(8.0),
            };
            let below = tip.below;
            let reduced = crate::components::motion::is_reduced_motion();
            let anim_id = SharedString::from(format!("tip-fade-{}", tip.seq));
            let mut tip_box = div()
                .id(anim_id.clone())
                .absolute()
                .max_w(px(max_est))
                .shadow(crate::components::motion::elevated_popover_shadow())
                .rounded(px(8.0));
            tip_box = match h_anchor {
                TooltipHorizontalAnchor::Left(l) => tip_box.left(px(l)),
                TooltipHorizontalAnchor::Right(r) => tip_box.right(px(r)),
            };
            let animated = tip_box.child(pill).with_animation(
                anim_id,
                Animation::new(crate::components::motion::motion_duration(140))
                    .with_easing(ease_out_quint()),
                move |el, t| {
                    let dy = if reduced {
                        0.0
                    } else if below {
                        -4.0 * (1.0 - t)
                    } else {
                        4.0 * (1.0 - t)
                    };
                    el.opacity(t).top(px(top_px + dy))
                },
            );
            root = root.child(animated);
        }

        // Keep root solid on cold start (Win11 DWM handles native window open atomically without desktop flash);
        // apply subtle 160ms settle fade only on fullscreen transitions.
        let fs_seq = self.ctrl.fullscreen_transition_seq;
        if fs_seq > 0 {
            return root
                .with_animation(
                    SharedString::from(format!("fullscreen-settle-{fs_seq}")),
                    Animation::new(crate::components::motion::motion_duration(160))
                        .with_easing(ease_out_quint()),
                    move |el, t| el.opacity((0.88 + 0.12 * t) * close_opacity),
                )
                .into_any_element();
        }
        root.into_any_element()
    }
}

#[cfg(test)]
mod open_url_tests {
    use super::decode_file_url_to_path;

    #[test]
    fn decodes_percent_encoded_file_urls_and_skips_http() {
        let p = decode_file_url_to_path("file:///Users/alice/My%20Movie%20%E4%B8%AD%E6%96%87.mkv")
            .expect("should decode file URL");
        assert!(p.to_string_lossy().ends_with("My Movie 中文.mkv"));
        assert!(decode_file_url_to_path("https://example.com/live.m3u8").is_none());
        assert!(decode_file_url_to_path("smb://nas/movies/demo.mkv").is_none());
    }
}
