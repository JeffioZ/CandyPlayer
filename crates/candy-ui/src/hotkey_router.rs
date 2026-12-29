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

    pub fn begin_graceful_window_close(&mut self, cx: &mut Context<Self>) {
        if self.ctrl.close_fade_pump_started {
            return;
        }
        self.ctrl.close_fade_pump_started = true;
        if let Some(host) = &self.video_host
            && !self.ctrl.is_fullscreen
            && let Some(pos) = host.query_window_origin()
        {
            self.ctrl.settings.general.saved_window_pos = Some(pos);
        }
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
                    let chord = format_recorded_chord(ks);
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
                    self.ctrl.scrolls.settings.set_offset(gpui::point(gpui::px(0.0), gpui::px(0.0)));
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
                if key == "v" && ctrl_or_cmd {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                    {
                        self.ctrl.open_url_input = text.trim().to_string();
                        cx.notify();
                    }
                    return;
                }
                if key == "c" && ctrl_or_cmd {
                    if !self.ctrl.open_url_input.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            self.ctrl.open_url_input.clone(),
                        ));
                    }
                    return;
                }
                if (key == "backspace" || key == "delete") && ctrl_or_cmd {
                    self.ctrl.open_url_input.clear();
                    cx.notify();
                    return;
                }
                if key == "a" && ctrl_or_cmd {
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
                        let valid_url = (url.contains("://") && url.len() > 7)
                            || (url.starts_with(r"\\") && url.len() > 4);
                        if valid_url {
                            self.ctrl.close_child_window(ChildWindowKind::OpenUrl);
                            self.ctrl.open_url(&url);
                            cx.notify();
                        } else {
                            self.ctrl.show_hud(
                                self.ctrl.i18n.tr("open_url_invalid").to_string(),
                                None,
                                true,
                            );
                            cx.notify();
                        }
                        return;
                    }
                    if let Some(ch) = &ks.key_char
                        && !ch.chars().all(char::is_control)
                    {
                        self.ctrl.open_url_input.push_str(ch);
                        cx.notify();
                    }
                }
            }
            ChildWindowKind::GoToTime => {
                if key == "escape" {
                    self.ctrl.close_child_window(ChildWindowKind::GoToTime);
                    cx.notify();
                    return;
                }
                if key == "v" && ctrl_or_cmd {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                    {
                        self.ctrl.goto_time_input = text.trim().to_string();
                        cx.notify();
                    }
                    return;
                }
                if key == "c" && ctrl_or_cmd {
                    if !self.ctrl.goto_time_input.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            self.ctrl.goto_time_input.clone(),
                        ));
                    }
                    return;
                }
                if (key == "backspace" || key == "delete") && ctrl_or_cmd {
                    self.ctrl.goto_time_input.clear();
                    cx.notify();
                    return;
                }
                if key == "a" && ctrl_or_cmd {
                    return;
                }
                if !ctrl_or_cmd {
                    if key == "backspace" {
                        self.ctrl.goto_time_input.pop();
                        cx.notify();
                        return;
                    }
                    if key == "enter" {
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
                                let msg = self.ctrl.i18n.tr_fmt("goto_exceeds_fmt", &[("dur", &d)]);
                                self.ctrl.show_hud(
                                    msg,
                                    None,
                                    true,
                                );
                            }
                            None => {
                                let msg = self.ctrl.i18n.tr("goto_invalid_hint").to_string();
                                self.ctrl.show_hud(msg, None, true);
                            }
                        }
                        cx.notify();
                        return;
                    }
                    if let Some(ch) = &ks.key_char
                        && ch
                            .chars()
                            .all(|c| c.is_ascii_digit() || c == ':' || c == '：' || c == '.')
                    {
                        self.ctrl.goto_time_input.push_str(ch);
                        cx.notify();
                    }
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
                if key == "escape" && !self.ctrl.contact_sheet_exporting {
                    self.ctrl.close_child_window(ChildWindowKind::ContactSheet);
                    cx.notify();
                } else if key == "tab" && !self.ctrl.contact_sheet_exporting {
                    self.ctrl.contact_sheet_grid = match self.ctrl.contact_sheet_grid {
                        3 => 4,
                        4 => 5,
                        _ => 3,
                    };
                    cx.notify();
                } else if key == "enter" && !self.ctrl.contact_sheet_exporting {
                    self.save_contact_sheet_async(cx);
                    cx.notify();
                }
            }
            ChildWindowKind::GifSnap => {
                if key == "escape" && !self.ctrl.gif_exporting {
                    self.ctrl.close_child_window(ChildWindowKind::GifSnap);
                    cx.notify();
                } else if key == "enter"
                    && !ctrl_or_cmd
                    && !self.ctrl.gif_exporting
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
            if key == "v" && ctrl_or_cmd {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(text) = item.text()
                {
                    self.ctrl.quick_search_query.push_str(text.trim());
                    self.ctrl.quick_search_selected_idx = 0;
                    self.ctrl.refresh_quick_search();
                    cx.notify();
                }
                return;
            }
            if (key == "backspace" || key == "delete") && ctrl_or_cmd {
                self.ctrl.quick_search_query.clear();
                self.ctrl.quick_search_selected_idx = 0;
                self.ctrl.refresh_quick_search();
                cx.notify();
                return;
            }
            if key == "a" && ctrl_or_cmd {
                return;
            }
            if !ctrl_or_cmd {
                if key == "down" {
                    let len = self.ctrl.quick_search_hits.len();
                    if len > 0 {
                        self.ctrl.quick_search_selected_idx =
                            (self.ctrl.quick_search_selected_idx + 1).min(len - 1);
                        let y = (self.ctrl.quick_search_selected_idx as f32 * 52.0 - 156.0).max(0.0);
                        self.ctrl
                            .scrolls
                            .quick_search
                            .set_offset(gpui::point(gpui::px(0.0), gpui::px(-y)));
                        cx.notify();
                    }
                    return;
                }
                if key == "up" {
                    self.ctrl.quick_search_selected_idx =
                        self.ctrl.quick_search_selected_idx.saturating_sub(1);
                    let y = (self.ctrl.quick_search_selected_idx as f32 * 52.0 - 156.0).max(0.0);
                    self.ctrl
                        .scrolls
                        .quick_search
                        .set_offset(gpui::point(gpui::px(0.0), gpui::px(-y)));
                    cx.notify();
                    return;
                }
                if key == "backspace" {
                    self.ctrl.quick_search_query.pop();
                    self.ctrl.quick_search_selected_idx = 0;
                    self.ctrl.refresh_quick_search();
                    cx.notify();
                    return;
                }
                if key == "enter" {
                    let idx = self
                        .ctrl
                        .quick_search_selected_idx
                        .min(self.ctrl.quick_search_hits.len().saturating_sub(1));
                    if let Some(hit) = self.ctrl.quick_search_hits.get(idx).cloned() {
                        self.ctrl.close_active_popover();
                        self.ctrl.open_path(PathBuf::from(hit.path), true);
                        cx.notify();
                    }
                    return;
                }
                if let Some(ch) = &ks.key_char
                    && !ch.chars().all(char::is_control)
                {
                    self.ctrl.quick_search_query.push_str(ch);
                    self.ctrl.quick_search_selected_idx = 0;
                    self.ctrl.refresh_quick_search();
                    cx.notify();
                    return;
                }
            }
            return;
        }

        // 5. Playlist drawer inline search typing & selection shortcuts (`Ctrl+F` search, `Ctrl+A` select all, `Delete`/`Backspace` remove selected)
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
                if key == "v" && ctrl_or_cmd {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                    {
                        self.ctrl.playlist_filter.query.push_str(text.trim());
                        cx.notify();
                    }
                    return;
                }
                if !ctrl_or_cmd {
                    if key == "backspace" {
                        self.ctrl.playlist_filter.query.pop();
                        cx.notify();
                        return;
                    }
                    if let Some(ch) = &ks.key_char
                        && !ch.chars().all(char::is_control)
                    {
                        self.ctrl.playlist_filter.query.push_str(ch);
                        cx.notify();
                        return;
                    }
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

        // 5.5 Modal isolation: when QuickSearch is active inside the main window, block underlying
        // playback & navigation shortcuts. Standalone tool/preference dialogs run in child windows.
        if self.ctrl.has_modal_open() {
            return;
        }

        // 6. Universal non-remappable file/undo/url chords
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
        let chord = build_chord_from_keystroke(ks);
        if let Some(action) = self
            .ctrl
            .keymaps
            .lookup_action(self.ctrl.settings.keymap_preset, &chord)
        {
            self.dispatch_shortcut_action(action, ev.is_held, ks.modifiers.shift, window, cx);
            cx.notify();
            return;
        }

        // 7. Shift+Left / Shift+Right 30s coarse seek (works across all presets)
        if ks.modifiers.shift && !ctrl_or_cmd && !ks.modifiers.alt {
            match key.as_str() {
                "right" => {
                    let _ = self.ctrl.engine.seek_relative(30.0);
                    self.ctrl.show_hud_typed(
                        crate::controller::HudKind::Seek,
                        "快进 +30s",
                        None,
                        false,
                    );
                    cx.notify();
                }
                "left" => {
                    let _ = self.ctrl.engine.seek_relative(-30.0);
                    self.ctrl.show_hud_typed(
                        crate::controller::HudKind::Seek,
                        "快退 -30s",
                        None,
                        false,
                    );
                    cx.notify();
                }
                _ => {}
            }
        }
    }

    fn dispatch_shortcut_action(
        &mut self,
        action: candy_core::config::keymaps::ShortcutAction,
        is_held: bool,
        shift_held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use candy_core::config::keymaps::ShortcutAction as A;
        use crate::controller::HudKind;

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
                    self.ctrl.show_hud_typed(
                        HudKind::Seek,
                        format!("快退 {step:.0}s"),
                        None,
                        false,
                    );
                }
            }
            A::SeekForward5s => {
                if is_held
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
                    self.ctrl.show_hud_typed(HudKind::Seek, "下一帧", None, false);
                } else {
                    let base = f64::from(self.ctrl.settings.playback.seek_forward_secs);
                    let step = if shift_held { 30.0 } else { base };
                    let _ = self.ctrl.engine.seek_relative(step);
                    self.ctrl.show_hud_typed(
                        HudKind::Seek,
                        format!("快进 +{step:.0}s"),
                        None,
                        false,
                    );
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
            A::SpeedUp => {
                let next = (self.ctrl.snapshot.speed + 0.1).clamp(0.25, 4.0);
                self.ctrl.snapshot.speed = next;
                let _ = self.ctrl.engine.set_speed(next);
                self.ctrl.show_hud_typed(HudKind::Speed, format!("倍速 {next:.2}x"), None, false);
            }
            A::SpeedDown => {
                let next = (self.ctrl.snapshot.speed - 0.1).clamp(0.25, 4.0);
                self.ctrl.snapshot.speed = next;
                let _ = self.ctrl.engine.set_speed(next);
                self.ctrl.show_hud_typed(HudKind::Speed, format!("倍速 {next:.2}x"), None, false);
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
                self.ctrl.settings.general.pin_mode = if self.ctrl.is_pinned() {
                    PinMode::Off
                } else {
                    PinMode::Always
                };
                self.sync_host_pin_state();
                let msg = if self.ctrl.is_pinned() {
                    "窗口已置顶"
                } else {
                    "已取消窗口置顶"
                };
                self.ctrl.show_hud(msg, None, false);
                let _ = self.ctrl.settings.save_atomic(&self.ctrl.paths.config_toml);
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

fn build_chord_from_keystroke(ks: &gpui::Keystroke) -> String {
    format_recorded_chord(ks)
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
