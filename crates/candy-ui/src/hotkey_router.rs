//! Keyboard shortcut routing, 4-tier `Esc` priority dismissal, unified text-input editing, and hotkey recorder for `PlayerShell`.

use crate::app_shell::PlayerShell;
use crate::controller::ActivePopover;
use candy_core::config::keymaps::SHORTCUT_ACTIONS;
use candy_core::config::settings::{MouseClickAction, compute_manual_scaled_client_px};
use candy_core::state::{MediaKind, PinMode};
use gpui::{Context, KeyDownEvent, KeyUpEvent, Window};
use std::path::PathBuf;
use std::time::{Duration, Instant};

enum TextInputAction {
    Changed,
    Submitted,
    Ignored,
}

struct TextInputPolicy {
    replace_on_paste: bool,
    allow_copy: bool,
    char_filter: fn(char) -> bool,
}

/// Shared keyboard text-editing handler (Ctrl/Cmd+V paste, Ctrl/Cmd+C copy, Ctrl/Cmd+Backspace clear,
/// Backspace, Enter, and filtered character insertion) used by OpenUrl, GoToTime, QuickSearch, and PlaylistSearch.
fn apply_text_input_key(
    buf: &mut String,
    ks: &gpui::Keystroke,
    key: &str,
    ctrl_or_cmd: bool,
    policy: TextInputPolicy,
    cx: &mut Context<PlayerShell>,
) -> TextInputAction {
    if ctrl_or_cmd {
        match key {
            "v" => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let trimmed = text.trim();
                    if policy.replace_on_paste {
                        *buf = trimmed.to_string();
                    } else {
                        buf.push_str(trimmed);
                    }
                    return TextInputAction::Changed;
                }
            }
            "c" if policy.allow_copy && !buf.is_empty() => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(buf.clone()));
            }
            "backspace" | "delete" => {
                buf.clear();
                return TextInputAction::Changed;
            }
            _ => {}
        }
        return TextInputAction::Ignored;
    }

    match key {
        "backspace" => {
            buf.pop();
            TextInputAction::Changed
        }
        "enter" => TextInputAction::Submitted,
        _ => {
            if let Some(ch) = &ks.key_char
                && !ch.is_empty()
                && !ch.chars().all(char::is_control)
                && ch.chars().all(policy.char_filter)
            {
                buf.push_str(ch);
                TextInputAction::Changed
            } else {
                TextInputAction::Ignored
            }
        }
    }
}

fn any_non_control(c: char) -> bool {
    !c.is_control()
}

fn timecode_char(c: char) -> bool {
    c.is_ascii_digit() || c == ':' || c == '：' || c == '.'
}

impl PlayerShell {
    pub fn apply_window_scale(&mut self, scale: f32, preset_idx: u8, window: &mut Window) {
        self.ctrl.snapshot.mini_audio_mode = false;
        if self.ctrl.is_fullscreen {
            self.ctrl.is_fullscreen = false;
            if let Some(host) = &self.video_host {
                host.set_fullscreen_chrome(false);
            }
            window.toggle_fullscreen();
        }
        self.ctrl.window_scale_preset = Some(preset_idx);
        let (vw, vh) = self.ctrl.video_source_size;
        let mut hit_ceiling = false;
        if let Some(host) = &self.video_host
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

    pub fn capture_window_geometry_for_exit(&mut self) {
        if !self.ctrl.settings.general.remember_window_geometry
            || self.ctrl.is_fullscreen
            || self.ctrl.snapshot.mini_audio_mode
        {
            return;
        }
        let Some(host) = &self.video_host else {
            return;
        };
        if host.is_iconic() {
            return;
        }
        self.ctrl.settings.general.saved_window_maximized = host.is_maximized();
        if let Some((x, y, w, h)) = host.query_window_geometry() {
            self.ctrl.settings.general.saved_window_pos = Some((x, y));
            self.ctrl.settings.general.saved_window_size = (w, h);
        }
    }

    pub fn begin_graceful_window_close(&mut self, cx: &mut Context<Self>) {
        if self.ctrl.close_fade_pump_started {
            return;
        }
        self.ctrl.close_fade_pump_started = true;
        self.capture_window_geometry_for_exit();
        let _ = self.ctrl.engine.set_volume(0);
        let _ = self.ctrl.engine.set_paused(true);
        if let Some(host) = &self.video_host {
            #[cfg(target_os = "windows")]
            {
                // Hide both layers immediately via top-level message pump; `on_app_shutdown` disk/SQLite I/O
                // runs right after in `on_window_should_close` once the window is already gone from screen.
                host.request_graceful_close();
                return;
            }
            #[cfg(not(target_os = "windows"))]
            {
                self.ctrl.on_app_shutdown();
                host.request_graceful_close();
            }
        } else {
            self.ctrl.on_app_shutdown();
        }
        cx.quit();
    }

    pub fn begin_native_drag(&self) {
        if let Some(host) = &self.video_host {
            host.begin_synchronized_drag();
        }
    }

    pub fn sync_host_pin_state(&self) {
        if let Some(host) = &self.video_host {
            host.set_always_on_top(self.ctrl.is_pinned());
        }
    }

    pub fn minimize_host(&mut self, window: &mut Window) {
        self.clear_hover_transients();
        window.minimize_window();
    }

    pub fn maximize_host(&mut self, window: &mut Window) {
        self.clear_hover_transients();
        if self.ctrl.is_fullscreen {
            self.toggle_host_fullscreen(window);
            return;
        }
        if let Some(host) = &self.video_host {
            host.toggle_maximize();
            return;
        }
        window.zoom_window();
    }

    pub fn toggle_host_fullscreen(&mut self, window: &mut Window) {
        self.clear_hover_transients();
        self.ctrl.pending_window_drag = None;
        self.ctrl.is_fullscreen = !self.ctrl.is_fullscreen;
        self.ctrl.fullscreen_transition_seq = self.ctrl.fullscreen_transition_seq.wrapping_add(1);
        if let Some(host) = &self.video_host {
            host.set_fullscreen_chrome(self.ctrl.is_fullscreen);
        }
        self.last_synced_pinned = None;
        window.toggle_fullscreen();
    }

    pub fn execute_mouse_action(&mut self, action: MouseClickAction, window: &mut Window) {
        match action {
            MouseClickAction::ToggleFullscreen => self.toggle_host_fullscreen(window),
            MouseClickAction::TogglePlayPause => self.ctrl.toggle_play_pause(),
            MouseClickAction::ToggleMute => self.ctrl.toggle_mute(),
            MouseClickAction::DragWindow | MouseClickAction::None => {}
        }
    }

    pub(crate) fn release_hold_speed(&mut self) -> bool {
        self.ctrl.hold_speed_key = None;
        if let Some(rate) = self.ctrl.snapshot.hold_speed.take() {
            self.ctrl.last_hold_speed = rate;
            self.ctrl.closing_hold_speed_until = Some(Instant::now() + Duration::from_millis(140));
            let _ = self.ctrl.engine.set_speed(self.ctrl.snapshot.speed);
            true
        } else {
            false
        }
    }

    pub(crate) fn handle_child_window_key_down(
        &mut self,
        kind: crate::child_window::ChildWindowKind,
        ev: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::child_window::ChildWindowKind;
        let ks = &ev.keystroke;
        let key = ks.key.to_ascii_lowercase();
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;

        match kind {
            ChildWindowKind::Settings => {
                if let Some(target_action) = self.ctrl.recording_hotkey_action {
                    if key == "escape" {
                        self.ctrl.recording_hotkey_action = None;
                        self.ctrl.hotkey_conflict_notice = None;
                        cx.notify();
                        return;
                    }
                    if !ks.modifiers.control
                        && !ks.modifiers.alt
                        && !ks.modifiers.platform
                        && !ks.modifiers.shift
                        && (key == "backspace" || key == "delete")
                    {
                        if let Some(spec) =
                            SHORTCUT_ACTIONS.iter().find(|s| s.action == target_action)
                        {
                            self.ctrl.keymaps.unbind_custom(spec.id);
                            let _ = self.ctrl.keymaps.save_atomic(&self.ctrl.paths.keymaps_toml);
                            self.ctrl.show_hud(
                                format!("已清除「{}」快捷键", spec.label_zh),
                                None,
                                false,
                            );
                        }
                        self.ctrl.recording_hotkey_action = None;
                        self.ctrl.hotkey_conflict_notice = None;
                        cx.notify();
                        return;
                    }
                    let Some(chord) = format_recorded_chord(ks) else {
                        return;
                    };
                    if let Some(conflict_label) = self.ctrl.keymaps.find_conflict(
                        self.ctrl.settings.keymap_preset,
                        target_action,
                        &chord,
                    ) {
                        self.ctrl.hotkey_conflict_notice =
                            Some(format!("键位「{chord}」已被「{conflict_label}」占用"));
                    } else if let Some(spec) =
                        SHORTCUT_ACTIONS.iter().find(|s| s.action == target_action)
                    {
                        self.ctrl.keymaps.bind_custom(spec.id, chord);
                        let _ = self.ctrl.keymaps.save_atomic(&self.ctrl.paths.keymaps_toml);
                        self.ctrl.recording_hotkey_action = None;
                        self.ctrl.hotkey_conflict_notice = None;
                    }
                    cx.notify();
                    return;
                }
                if key == "escape" {
                    if self.ctrl.lang_dropdown_open {
                        self.ctrl.lang_dropdown_open = false;
                    } else {
                        self.ctrl.close_child_window(ChildWindowKind::Settings);
                    }
                    cx.notify();
                } else if ctrl_or_cmd && !ks.modifiers.alt && !ks.modifiers.shift && key == "," {
                    self.ctrl.close_child_window(ChildWindowKind::Settings);
                    cx.notify();
                } else if key == "tab" && !ks.modifiers.alt {
                    use crate::controller::SettingsTab;
                    let tabs = [
                        SettingsTab::General,
                        SettingsTab::Playback,
                        SettingsTab::AudioVideo,
                        SettingsTab::Hotkeys,
                        SettingsTab::Associations,
                        SettingsTab::Advanced,
                    ];
                    let idx = tabs
                        .iter()
                        .position(|&t| t == self.ctrl.settings_tab)
                        .unwrap_or(0);
                    let next_idx = if ks.modifiers.shift {
                        (idx + tabs.len() - 1) % tabs.len()
                    } else {
                        (idx + 1) % tabs.len()
                    };
                    self.ctrl.settings_tab = tabs[next_idx];
                    self.ctrl.settings_tab_seq = self.ctrl.settings_tab_seq.wrapping_add(1);
                    self.ctrl.lang_dropdown_open = false;
                    self.ctrl
                        .scrolls
                        .settings
                        .set_offset(gpui::point(gpui::px(0.0), gpui::px(0.0)));
                    if self.ctrl.settings_tab == SettingsTab::Advanced {
                        self.ctrl.refresh_advanced_caches();
                    }
                    cx.notify();
                }
            }
            ChildWindowKind::OpenUrl => {
                if key == "escape" {
                    self.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                    cx.notify();
                    return;
                }
                match apply_text_input_key(
                    &mut self.ctrl.open_url_input,
                    ks,
                    &key,
                    ctrl_or_cmd,
                    TextInputPolicy {
                        replace_on_paste: true,
                        allow_copy: true,
                        char_filter: any_non_control,
                    },
                    cx,
                ) {
                    TextInputAction::Changed => cx.notify(),
                    TextInputAction::Submitted => {
                        let url = self.ctrl.open_url_input.trim().to_string();
                        let valid_url = (url.contains("://") && url.len() > 7)
                            || (url.starts_with(r"\\") && url.len() > 4);
                        if valid_url {
                            self.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                            self.ctrl.open_url(&url);
                        } else {
                            let msg = self.ctrl.i18n.tr("open_url_invalid").to_string();
                            self.ctrl.show_hud(msg, None, true);
                        }
                        cx.notify();
                    }
                    TextInputAction::Ignored => {}
                }
            }
            ChildWindowKind::GoToTime => {
                if key == "escape" {
                    self.ctrl.close_child_window(ChildWindowKind::GoToTime);
                    cx.notify();
                    return;
                }
                match apply_text_input_key(
                    &mut self.ctrl.goto_time_input,
                    ks,
                    &key,
                    ctrl_or_cmd,
                    TextInputPolicy {
                        replace_on_paste: true,
                        allow_copy: true,
                        char_filter: timecode_char,
                    },
                    cx,
                ) {
                    TextInputAction::Changed => cx.notify(),
                    TextInputAction::Submitted => {
                        let dur = self.ctrl.snapshot.duration_sec.max(0.0);
                        match crate::controller_ops::parse_timecode_input(&self.ctrl.goto_time_input)
                        {
                            Some(target) if dur <= 0.1 || target <= dur + 0.5 => {
                                let clamped = if dur > 0.1 {
                                    target.clamp(0.0, dur)
                                } else {
                                    target.max(0.0)
                                };
                                let _ = self.ctrl.engine.seek_absolute(clamped);
                                self.ctrl.snapshot.position_sec = clamped;
                                self.ctrl.close_child_window(ChildWindowKind::GoToTime);
                                let tc = crate::controller::format_timecode(clamped, false);
                                let msg = self.ctrl.i18n.tr_fmt("hud_jumped_fmt", &[("tc", &tc)]);
                                self.ctrl.show_hud_typed(
                                    crate::controller::HudKind::Seek,
                                    msg,
                                    None,
                                    false,
                                );
                            }
                            Some(_) => {
                                let d = crate::controller::format_timecode(dur, false);
                                let msg =
                                    self.ctrl.i18n.tr_fmt("goto_exceeds_fmt", &[("dur", &d)]);
                                self.ctrl.show_hud(msg, None, true);
                            }
                            None => {
                                let msg = self.ctrl.i18n.tr("goto_invalid_hint").to_string();
                                self.ctrl.show_hud(msg, None, true);
                            }
                        }
                        cx.notify();
                    }
                    TextInputAction::Ignored => {}
                }
            }
            ChildWindowKind::FolderImport => {
                if key == "escape" {
                    self.ctrl.close_child_window(ChildWindowKind::FolderImport);
                    cx.notify();
                } else if key == "enter" && !ctrl_or_cmd {
                    self.ctrl.confirm_folder_import(true);
                    cx.notify();
                }
            }
            ChildWindowKind::ContactSheet => {
                if !self.ctrl.contact_sheet_exporting {
                    match key.as_str() {
                        "escape" => {
                            self.ctrl.close_child_window(ChildWindowKind::ContactSheet);
                            cx.notify();
                        }
                        "tab" => {
                            self.ctrl.contact_sheet_grid = match self.ctrl.contact_sheet_grid {
                                3 => 4,
                                4 => 5,
                                _ => 3,
                            };
                            cx.notify();
                        }
                        "enter" => {
                            self.save_contact_sheet_async(cx);
                            cx.notify();
                        }
                        _ => {}
                    }
                }
            }
            ChildWindowKind::GifSnap => {
                if !self.ctrl.gif_exporting {
                    if key == "escape" {
                        self.ctrl.close_child_window(ChildWindowKind::GifSnap);
                        cx.notify();
                    } else if key == "enter"
                        && !ctrl_or_cmd
                        && self
                            .ctrl
                            .snapshot
                            .media_path
                            .as_ref()
                            .is_some_and(|p| p.is_file())
                    {
                        self.export_gif_clip_async(cx);
                        cx.notify();
                    }
                }
            }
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

        // 2. Quick Search modal live text typing, Ctrl+V paste & Arrow Up/Down navigation (`Ctrl+K`)
        let ctrl_or_cmd = ks.modifiers.control || ks.modifiers.platform;
        if self.ctrl.active_popover == Some(ActivePopover::QuickSearch) {
            if !ctrl_or_cmd && (key == "down" || key == "up") {
                let len = self.ctrl.quick_search_hits.len();
                if len > 0 {
                    self.ctrl.quick_search_selected_idx = if key == "down" {
                        (self.ctrl.quick_search_selected_idx + 1).min(len - 1)
                    } else {
                        self.ctrl.quick_search_selected_idx.saturating_sub(1)
                    };
                    let y = (self.ctrl.quick_search_selected_idx as f32 * 52.0 - 156.0).max(0.0);
                    self.ctrl
                        .scrolls
                        .quick_search
                        .set_offset(gpui::point(gpui::px(0.0), gpui::px(-y)));
                    cx.notify();
                }
                return;
            }
            match apply_text_input_key(
                &mut self.ctrl.quick_search_query,
                ks,
                &key,
                ctrl_or_cmd,
                TextInputPolicy {
                    replace_on_paste: false,
                    allow_copy: false,
                    char_filter: any_non_control,
                },
                cx,
            ) {
                TextInputAction::Changed => {
                    self.ctrl.quick_search_selected_idx = 0;
                    self.ctrl.refresh_quick_search();
                    cx.notify();
                }
                TextInputAction::Submitted => {
                    let idx = self
                        .ctrl
                        .quick_search_selected_idx
                        .min(self.ctrl.quick_search_hits.len().saturating_sub(1));
                    if let Some(hit) = self.ctrl.quick_search_hits.get(idx).cloned() {
                        self.ctrl.close_active_popover();
                        self.ctrl.open_path(PathBuf::from(hit.path), true);
                        cx.notify();
                    }
                }
                TextInputAction::Ignored => {}
            }
            return;
        }

        // 3. Playlist drawer inline search typing & selection shortcuts
        if self.ctrl.active_popover == Some(ActivePopover::Playlist)
            && self.ctrl.playlist_tab == crate::controller::PlaylistTab::Queue
        {
            if ctrl_or_cmd && !ks.modifiers.alt && !ks.modifiers.shift && key == "f" {
                let next = !self.ctrl.playlist_search_open;
                self.ctrl.set_playlist_search_open(next);
                cx.notify();
                return;
            }
            if self.ctrl.playlist_search_open {
                if matches!(
                    apply_text_input_key(
                        &mut self.ctrl.playlist_filter.query,
                        ks,
                        &key,
                        ctrl_or_cmd,
                        TextInputPolicy {
                            replace_on_paste: false,
                            allow_copy: false,
                            char_filter: any_non_control,
                        },
                        cx,
                    ),
                    TextInputAction::Changed
                ) {
                    cx.notify();
                }
                return;
            }
            if ctrl_or_cmd && !ks.modifiers.alt && !ks.modifiers.shift && key == "a" {
                self.ctrl.playlist_select_mode = true;
                self.ctrl.select_all_visible_playlist();
                cx.notify();
                return;
            }
            if !ctrl_or_cmd
                && !self.ctrl.playlist_selected.is_empty()
                && (key == "delete" || key == "backspace")
            {
                self.ctrl.remove_selected_playlist_items();
                cx.notify();
                return;
            }
        }

        // 4. Modal isolation
        if self.ctrl.has_modal_open() {
            return;
        }

        // 5. Universal non-remappable file/undo/url chords
        if ctrl_or_cmd && !ks.modifiers.alt && !ks.modifiers.shift {
            match key.as_str() {
                "o" => {
                    self.open_files_async(cx);
                    cx.notify();
                    return;
                }
                "u" => {
                    self.ctrl.toggle_popover(ActivePopover::OpenUrl);
                    cx.notify();
                    return;
                }
                "g" => {
                    if self.ctrl.snapshot.media_kind != MediaKind::Empty {
                        self.ctrl.toggle_popover(ActivePopover::GoToTime);
                        cx.notify();
                    }
                    return;
                }
                "z" => {
                    self.ctrl.undo_last_playlist_removal();
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        // 6. Resolve user's active KeymapPreset + custom_overrides (`keymaps.toml`)
        if let Some(chord) = format_recorded_chord(ks)
            && let Some(action) = self
                .ctrl
                .keymaps
                .lookup_action(self.ctrl.settings.keymap_preset, &chord)
        {
            self.dispatch_shortcut_action(action, &key, ev.is_held, ks.modifiers.shift, window, cx);
            cx.notify();
            return;
        }

        // 7. Shift+Left / Shift+Right 30s coarse seek (works across all presets)
        if ks.modifiers.shift && !ctrl_or_cmd && !ks.modifiers.alt {
            match key.as_str() {
                "right" => {
                    let _ = self.ctrl.engine.seek_relative(30.0);
                    self.ctrl
                        .show_hud_typed(crate::controller::HudKind::Seek, "快进 +30s", None, false);
                    cx.notify();
                }
                "left" => {
                    let _ = self.ctrl.engine.seek_relative(-30.0);
                    self.ctrl
                        .show_hud_typed(crate::controller::HudKind::Seek, "快退 -30s", None, false);
                    cx.notify();
                }
                _ => {}
            }
        }
    }

    fn dispatch_shortcut_action(
        &mut self,
        action: candy_core::config::keymaps::ShortcutAction,
        raw_key: &str,
        is_held: bool,
        shift_held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::controller::HudKind;
        use candy_core::config::keymaps::ShortcutAction as A;

        match action {
            A::PlayPause => {
                if self.ctrl.snapshot.media_path.is_none() {
                    if !self.ctrl.resume_last_played_media() {
                        self.open_files_async(cx);
                    }
                } else {
                    self.ctrl.toggle_play_pause();
                }
            }
            A::PrevItem => self.ctrl.step_playlist(-1),
            A::NextItem => self.ctrl.step_playlist(1),
            A::SeekBack5s => {
                if !self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.pause_arrow_frame_step
                {
                    let _ = self.ctrl.engine.frame_step(false);
                    self.ctrl.show_hud_typed(HudKind::Seek, "上一帧", None, false);
                } else {
                    let base = f64::from(self.ctrl.settings.playback.seek_backward_secs);
                    let step = if shift_held { -30.0 } else { -base };
                    let _ = self.ctrl.engine.seek_relative(step);
                    self.ctrl
                        .show_hud_typed(HudKind::Seek, format!("快退 {step:.0}s"), None, false);
                }
            }
            A::SeekForward5s => {
                if is_held
                    && self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.hold_right_speed > 1.0
                {
                    let rate = self.ctrl.settings.playback.hold_right_speed;
                    self.ctrl.hold_speed_key = Some(raw_key.to_string());
                    self.ctrl.snapshot.hold_speed = Some(rate);
                    let _ = self.ctrl.engine.set_speed(rate);
                } else if !self.ctrl.snapshot.is_playing
                    && self.ctrl.settings.playback.pause_arrow_frame_step
                {
                    let _ = self.ctrl.engine.frame_step(true);
                    self.ctrl.show_hud_typed(HudKind::Seek, "下一帧", None, false);
                } else {
                    let base = f64::from(self.ctrl.settings.playback.seek_forward_secs);
                    let step = if shift_held { 30.0 } else { base };
                    let _ = self.ctrl.engine.seek_relative(step);
                    self.ctrl
                        .show_hud_typed(HudKind::Seek, format!("快进 +{step:.0}s"), None, false);
                }
            }
            A::VolumeUp => self.ctrl.adjust_volume(5, true),
            A::VolumeDown => self.ctrl.adjust_volume(-5, false),
            A::ToggleMute => self.ctrl.toggle_mute(),
            A::Fullscreen | A::FullscreenNextMonitor => self.toggle_host_fullscreen(window),
            A::WindowScale05x => self.apply_window_scale(0.5, 0, window),
            A::WindowScale10x => self.apply_window_scale(1.0, 1, window),
            A::WindowScale15x => self.apply_window_scale(1.5, 2, window),
            A::WindowScale20x => self.apply_window_scale(2.0, 3, window),
            A::FrameStepForward => {
                let _ = self.ctrl.engine.frame_step(true);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl.show_hud_typed(HudKind::Seek, "步进下一帧", None, false);
            }
            A::FrameStepBackward => {
                let _ = self.ctrl.engine.frame_step(false);
                self.ctrl.snapshot.is_playing = false;
                self.ctrl.show_hud_typed(HudKind::Seek, "步进上一帧", None, false);
            }
            A::SpeedUp | A::SpeedDown => {
                let delta = if action == A::SpeedUp { 0.1 } else { -0.1 };
                let next = (self.ctrl.snapshot.speed + delta).clamp(0.25, 4.0);
                self.ctrl.snapshot.speed = next;
                let _ = self.ctrl.engine.set_speed(next);
                self.ctrl
                    .show_hud_typed(HudKind::Speed, format!("倍速 {next:.2}x"), None, false);
            }
            A::SpeedReset => {
                self.ctrl.snapshot.speed = 1.0;
                let _ = self.ctrl.engine.set_speed(1.0);
                self.ctrl.show_hud_typed(HudKind::Speed, "倍速 1.00x", None, false);
            }
            A::AudioPanel => self.ctrl.toggle_popover(ActivePopover::Audio),
            A::SubtitlePanel => self.ctrl.toggle_popover(ActivePopover::Subtitle),
            A::VideoPanel => self.ctrl.toggle_popover(ActivePopover::Video),
            A::PlaylistToggle => self.ctrl.toggle_popover(ActivePopover::Playlist),
            A::QuickSearch => self.ctrl.toggle_popover(ActivePopover::QuickSearch),
            A::TogglePin => {
                let next_pin = if self.ctrl.is_pinned() {
                    PinMode::Off
                } else {
                    PinMode::Always
                };
                self.ctrl.mutate_settings(|s| s.general.pin_mode = next_pin);
                self.sync_host_pin_state();
                let msg = if self.ctrl.is_pinned() {
                    "窗口已置顶"
                } else {
                    "已取消窗口置顶"
                };
                self.ctrl.show_hud(msg, None, false);
            }
            A::ScreenshotWithSub => self.ctrl.capture_screenshot(Some(true)),
            A::ScreenshotNoSub => self.ctrl.capture_screenshot(Some(false)),
            A::SaveContactSheet => self.ctrl.toggle_popover(ActivePopover::ContactSheet),
            A::MiniAudioMode => {
                if self.ctrl.snapshot.media_kind == MediaKind::Audio
                    || self.ctrl.snapshot.audio_only_mode
                {
                    self.ctrl.snapshot.mini_audio_mode = !self.ctrl.snapshot.mini_audio_mode;
                }
            }
            A::SpecsPanel => {
                if self.ctrl.specs_card_open {
                    self.ctrl.close_specs_card();
                } else {
                    self.ctrl.specs_card_open = true;
                }
            }
            A::ToggleHwdec => {
                self.ctrl.snapshot.hwdec_active = !self.ctrl.snapshot.hwdec_active;
                self.ctrl.apply_engine_smart_policy();
                self.ctrl.show_hud(
                    if self.ctrl.snapshot.hwdec_active {
                        "已切换为硬件解码"
                    } else {
                        "已切换为软件解码"
                    },
                    None,
                    !self.ctrl.snapshot.hwdec_active,
                );
            }
            A::Preferences => self.ctrl.toggle_popover(ActivePopover::Settings),
            A::BossKey if self.ctrl.settings.general.boss_key_enabled => {
                self.ctrl.boss_hidden = !self.ctrl.boss_hidden;
                if self.ctrl.boss_hidden {
                    let _ = self.ctrl.engine.set_paused(true);
                    let _ = self.ctrl.engine.set_muted(true);
                    self.ctrl.snapshot.is_playing = false;
                    self.ctrl.snapshot.muted = true;
                }
            }
            A::BossKey => {}
        }
    }

    pub(crate) fn handle_key_up(
        &mut self,
        ev: &KeyUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let matches_held = self
            .ctrl
            .hold_speed_key
            .as_deref()
            .is_some_and(|k| ev.keystroke.key.eq_ignore_ascii_case(k))
            || ev.keystroke.key.eq_ignore_ascii_case("right");
        if matches_held && self.release_hold_speed() {
            cx.notify();
        }
    }
}

fn is_bare_modifier_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "" | "shift"
            | "control"
            | "ctrl"
            | "alt"
            | "option"
            | "super"
            | "meta"
            | "platform"
            | "command"
            | "cmd"
    )
}

pub(crate) fn format_recorded_chord(ks: &gpui::Keystroke) -> Option<String> {
    if is_bare_modifier_key(&ks.key) {
        return None;
    }
    let mut parts = Vec::with_capacity(5);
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
    Some(parts.join("+"))
}
