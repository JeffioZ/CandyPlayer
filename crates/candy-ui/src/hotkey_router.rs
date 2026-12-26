//! Keyboard shortcut routing, 4-tier `Esc` priority dismissal, `Ctrl+K` live input, and hotkey recorder for `PlayerShell`.

use crate::app_shell::PlayerShell;
use crate::controller::ActivePopover;
use candy_core::config::keymaps::SHORTCUT_ACTIONS;
use candy_core::config::settings::{MouseClickAction, compute_manual_scaled_client_px};
use candy_core::state::{MediaKind, PinMode};
use gpui::{Context, KeyDownEvent, KeyUpEvent, Window};
use std::path::PathBuf;
use std::time::{Duration, Instant};

impl PlayerShell {
    pub fn apply_window_scale(&mut self, scale: f32, preset_idx: u8, window: &mut Window) {
        self.ctrl.snapshot.mini_audio_mode = false;
        if self.ctrl.is_fullscreen {
            self.ctrl.is_fullscreen = false;
            #[cfg(target_os = "windows")]
            if let Some(host) = self.hdr_host {
                host.set_fullscreen_chrome(false);
            }
            window.toggle_fullscreen();
        }
        self.ctrl.window_scale_preset = Some(preset_idx);
        let (vw, vh) = self.ctrl.video_source_size;
        let mut hit_ceiling = false;
        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host
            && let Some((_, _, max_cw, max_ch, dpi_scale)) = host.query_client_and_work_metrics()
        {
            let (cw, ch, clamped) =
                compute_manual_scaled_client_px(scale, vw, vh, max_cw, max_ch, dpi_scale);
            hit_ceiling = clamped;
            host.resize_client_centered(cw, ch, true);
        }
        let msg = if hit_ceiling {
            format!("窗口尺寸 {scale:.1}x（已适配屏幕可用上限）")
        } else {
            format!("窗口尺寸 {scale:.1}x")
        };
        self.ctrl.show_hud(msg, None, false);
    }

    pub fn begin_graceful_window_close(&mut self, cx: &mut Context<Self>) {
        if self.ctrl.close_fade_pump_started {
            return;
        }
        self.ctrl.close_fade_pump_started = true;
        let _ = self.ctrl.engine.set_volume(0);
        let _ = self.ctrl.engine.set_paused(true);
        self.ctrl.on_app_shutdown();
        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host {
            host.request_graceful_close();
            return;
        }
        cx.quit();
    }

    pub fn begin_native_drag(&self) {
        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host { host.begin_synchronized_drag(); }
    }

    pub fn sync_host_pin_state(&self) {
        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host { host.set_always_on_top(self.ctrl.is_pinned()); }
    }

    pub fn minimize_host(&self, window: &mut Window) { window.minimize_window(); }
    pub fn maximize_host(&self, window: &mut Window) { window.zoom_window(); }
    pub fn toggle_host_fullscreen(&mut self, window: &mut Window) {
        self.ctrl.pending_window_drag = None;
        self.ctrl.is_fullscreen = !self.ctrl.is_fullscreen;
        self.ctrl.fullscreen_transition_seq = self.ctrl.fullscreen_transition_seq.wrapping_add(1);
        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host {
            host.set_fullscreen_chrome(self.ctrl.is_fullscreen);
        }
        window.toggle_fullscreen();
    }

    pub fn execute_mouse_action(&mut self, action: MouseClickAction, window: &mut Window) {
        match action {
            MouseClickAction::ToggleFullscreen => self.toggle_host_fullscreen(window),
            MouseClickAction::TogglePlayPause => self.ctrl.toggle_play_pause(),
            MouseClickAction::ToggleMute => {
                self.ctrl.snapshot.muted = !self.ctrl.snapshot.muted;
                let _ = self.ctrl.engine.set_muted(self.ctrl.snapshot.muted);
                self.ctrl.show_hud(
                    if self.ctrl.snapshot.muted { "静音" } else { "取消静音" },
                    None,
                    false,
                );
            }
            MouseClickAction::DragWindow | MouseClickAction::None => {}
        }
    }

    pub(crate) fn handle_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        let key = ks.key.to_ascii_lowercase();

        // 1. Escape 4-tier priority dismissal (`DESIGN.md` Section 四.2)
        if key == "escape" {
            if !self.ctrl.handle_escape_hierarchy() && self.ctrl.is_fullscreen {
                self.toggle_host_fullscreen(window);
            }
            cx.notify();
            return;
        }

        // 2. Interactive hotkey recorder inside Settings -> Hotkeys
        if let Some(target_action) = self.ctrl.recording_hotkey_action {
            let chord = format_recorded_chord(ks);
            if let Some(conflict_label) = self.ctrl.keymaps.find_conflict(
                self.ctrl.settings.keymap_preset,
                target_action,
                &chord,
            ) {
                self.ctrl.hotkey_conflict_notice =
                    Some(format!("键位「{chord}」已被「{conflict_label}」占用"));
            } else if let Some(spec) = SHORTCUT_ACTIONS.iter().find(|s| s.action == target_action) {
                self.ctrl.keymaps.bind_custom(spec.id, chord);
                let _ = self.ctrl.keymaps.save_atomic(&self.ctrl.paths.keymaps_toml);
                self.ctrl.recording_hotkey_action = None;
                self.ctrl.hotkey_conflict_notice = None;
            }
            cx.notify();
            return;
        }

        // 3. Open URL modal live typing & Ctrl+V paste (`Ctrl+U`)
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;
        if self.ctrl.active_popover == Some(ActivePopover::OpenUrl) {
            if key == "v" && ctrl_or_cmd {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(text) = item.text()
                {
                    self.ctrl.open_url_input.push_str(text.trim());
                    cx.notify();
                }
                return;
            }
            if !ctrl_or_cmd {
                if key == "backspace" {
                    self.ctrl.open_url_input.pop();
                    cx.notify();
                    return;
                }
                if key == "enter" {
                    let url = self.ctrl.open_url_input.trim().to_string();
                    if !url.is_empty() {
                        self.ctrl.close_active_popover();
                        self.ctrl.open_url(&url);
                        cx.notify();
                    }
                    return;
                }
                if let Some(ch) = &ks.key_char
                    && !ch.chars().all(char::is_control)
                {
                    self.ctrl.open_url_input.push_str(ch);
                    cx.notify();
                    return;
                }
            }
            return;
        }

        // 4. Quick Search modal live text typing (`Ctrl+K`)
        if self.ctrl.active_popover == Some(ActivePopover::QuickSearch) && !ks.modifiers.control {
            if key == "backspace" {
                self.ctrl.quick_search_query.pop();
                self.ctrl.refresh_quick_search();
                cx.notify();
                return;
            }
            if key == "enter" {
                if let Some(first) = self.ctrl.quick_search_hits.first().cloned() {
                    self.ctrl.active_popover = None;
                    self.ctrl.open_path(PathBuf::from(first.path), true);
                    cx.notify();
                }
                return;
            }
            if let Some(ch) = &ks.key_char
                && !ch.chars().all(char::is_control)
            {
                self.ctrl.quick_search_query.push_str(ch);
                self.ctrl.refresh_quick_search();
                cx.notify();
                return;
            }
        }

        // 5. Core playback & window shortcuts
        match key.as_str() {
            "space" => {
                if self.ctrl.snapshot.media_path.is_none() {
                    self.open_files_async(cx);
                } else {
                    self.ctrl.toggle_play_pause();
                }
            }
            "enter" if !ctrl_or_cmd => {
                self.toggle_host_fullscreen(window);
            }
            "up" => self.ctrl.adjust_volume(5, true),
            "down" => self.ctrl.adjust_volume(-5, false),
            "m" if !ctrl_or_cmd => {
                self.ctrl.snapshot.muted = !self.ctrl.snapshot.muted;
                let _ = self.ctrl.engine.set_muted(self.ctrl.snapshot.muted);
                self.ctrl.show_hud(
                    if self.ctrl.snapshot.muted {
                        "静音"
                    } else {
                        "取消静音"
                    },
                    None,
                    false,
                );
            }
            "m" if ctrl_or_cmd => {
                if self.ctrl.snapshot.media_kind == MediaKind::Audio
                    || self.ctrl.snapshot.audio_only_mode
                {
                    self.ctrl.snapshot.mini_audio_mode = !self.ctrl.snapshot.mini_audio_mode;
                }
            }
            "right" => {
                if ev.is_held
                    && self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.hold_right_speed > 1.0
                {
                    let rate = self.ctrl.settings.playback.hold_right_speed;
                    self.ctrl.snapshot.hold_speed = Some(rate);
                    let _ = self.ctrl.engine.set_speed(rate);
                } else if !self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.pause_arrow_frame_step
                {
                    let _ = self.ctrl.engine.frame_step(true);
                    self.ctrl.show_hud("下一帧", None, false);
                } else {
                    let step = if ks.modifiers.shift { 30.0 } else { 5.0 };
                    let _ = self.ctrl.engine.seek_relative(step);
                    self.ctrl.show_hud(format!("快进 +{step:.0}s"), None, false);
                }
            }
            "left" => {
                if !self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.pause_arrow_frame_step
                {
                    let _ = self.ctrl.engine.frame_step(false);
                    self.ctrl.show_hud("上一帧", None, false);
                } else {
                    let step = if ks.modifiers.shift { -30.0 } else { -5.0 };
                    let _ = self.ctrl.engine.seek_relative(step);
                    self.ctrl.show_hud(format!("快退 {step:.0}s"), None, false);
                }
            }
            "f" | "." if !ctrl_or_cmd => {
                let _ = self.ctrl.engine.frame_step(true);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl.show_hud("步进下一帧", None, false);
            }
            "d" | "," if !ctrl_or_cmd => {
                let _ = self.ctrl.engine.frame_step(false);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl.show_hud("步进上一帧", None, false);
            }
            "," | "p" if ctrl_or_cmd => self.ctrl.toggle_popover(ActivePopover::Settings),
            "k" if ctrl_or_cmd => self.ctrl.toggle_popover(ActivePopover::QuickSearch),
            "u" if ctrl_or_cmd => self.ctrl.toggle_popover(ActivePopover::OpenUrl),
            "o" if ctrl_or_cmd => self.open_files_async(cx),
            "z" if ctrl_or_cmd => self.ctrl.undo_last_playlist_removal(),
            "t" if ctrl_or_cmd => {
                self.ctrl.settings.general.pin_mode = if self.ctrl.is_pinned() {
                    PinMode::Off
                } else {
                    PinMode::Always
                };
                self.sync_host_pin_state();
            }
            "h" if ctrl_or_cmd => {
                self.ctrl.snapshot.hwdec_active = !self.ctrl.snapshot.hwdec_active;
                self.ctrl.apply_engine_smart_policy();
                self.ctrl.show_hud(
                    if self.ctrl.snapshot.hwdec_active {
                        "硬解已启用"
                    } else {
                        "已切换软解排障"
                    },
                    None,
                    !self.ctrl.snapshot.hwdec_active,
                );
            }
            "c" | "]" => {
                let next = (self.ctrl.snapshot.speed + 0.1).clamp(0.25, 4.0);
                self.ctrl.snapshot.speed = next;
                let _ = self.ctrl.engine.set_speed(next);
                self.ctrl.show_hud(format!("倍速 {next:.2}x"), None, false);
            }
            "x" | "[" => {
                let next = (self.ctrl.snapshot.speed - 0.1).clamp(0.25, 4.0);
                self.ctrl.snapshot.speed = next;
                let _ = self.ctrl.engine.set_speed(next);
                self.ctrl.show_hud(format!("倍速 {next:.2}x"), None, false);
            }
            "z" | "\\" => {
                self.ctrl.snapshot.speed = 1.0;
                let _ = self.ctrl.engine.set_speed(1.0);
                self.ctrl.show_hud("倍速 1.00x", None, false);
            }
            "l" | "p" if !ctrl_or_cmd => self.ctrl.toggle_popover(ActivePopover::Playlist),
            "q" if !ctrl_or_cmd => self.ctrl.toggle_popover(ActivePopover::Video),
            "tab" => {
                if self.ctrl.specs_card_open {
                    self.ctrl.close_specs_card();
                } else {
                    self.ctrl.specs_card_open = true;
                }
            }
            "1" if !ctrl_or_cmd && !ks.modifiers.alt => self.apply_window_scale(0.5, 0, window),
            "2" if !ctrl_or_cmd && !ks.modifiers.alt => self.apply_window_scale(1.0, 1, window),
            "3" if !ctrl_or_cmd && !ks.modifiers.alt => self.apply_window_scale(1.5, 2, window),
            "4" if !ctrl_or_cmd && !ks.modifiers.alt => self.apply_window_scale(2.0, 3, window),
            "pageup" => self.ctrl.step_playlist(-1),
            "pagedown" => self.ctrl.step_playlist(1),
            "s" if ks.modifiers.alt => self.ctrl.toggle_popover(ActivePopover::ContactSheet),
            "b" if ks.modifiers.alt && self.ctrl.settings.general.boss_key_enabled => {
                self.ctrl.boss_hidden = !self.ctrl.boss_hidden;
                if self.ctrl.boss_hidden {
                    let _ = self.ctrl.engine.set_paused(true);
                    let _ = self.ctrl.engine.set_muted(true);
                    self.ctrl.snapshot.is_playing = false;
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(crate) fn handle_key_up(
        &mut self,
        ev: &KeyUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ev.keystroke.key.eq_ignore_ascii_case("right")
            && let Some(rate) = self.ctrl.snapshot.hold_speed.take()
        {
            self.ctrl.last_hold_speed = rate;
            self.ctrl.closing_hold_speed_until = Some(Instant::now() + Duration::from_millis(140));
            let _ = self.ctrl.engine.set_speed(self.ctrl.snapshot.speed);
            cx.notify();
        }
    }
}

fn format_recorded_chord(ks: &gpui::Keystroke) -> String {
    let mut parts = Vec::new();
    if ks.modifiers.control {
        parts.push("Ctrl".to_string());
    }
    if ks.modifiers.platform {
        parts.push("Cmd".to_string());
    }
    if ks.modifiers.alt {
        parts.push("Alt".to_string());
    }
    if ks.modifiers.shift {
        parts.push("Shift".to_string());
    }
    parts.push(ks.key.to_ascii_uppercase());
    parts.join("+")
}
