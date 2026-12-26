//! Root window shell: Dual-Layer 10-bit HDR transparent composition, `3.6s` auto-hide (`>=4px` wake deadzone),
//! and `70%/30%` split drag-and-drop. Keyboard shortcuts live in `hotkey_router.rs`.

use crate::audio_view::{
    album_stage::render_audio_album_stage,
    mini_bar::{desired_mini_window_logical_size, render_mini_audio_bar},
};
use crate::chrome::{
    control_bar::render_control_bar, empty_stage::render_empty_stage, titlebar::render_titlebar,
};
use crate::components::motion::soft_chrome_spring;
use crate::controller::{ActivePopover, AppController};
use crate::overlays::{
    audio_popover::render_audio_popover, canvas_loader::render_canvas_loader,
    contact_sheet::render_contact_sheet_modal, context_menu::render_context_menu,
    drop_zones::render_drop_zones,
    error_card::{render_error_recovery_card, render_undo_toast},
    format_osd::render_format_osd, quick_search::render_quick_search_modal,
    speed_popover::render_speed_popover, sub_popover::render_sub_popover,
    tab_specs::render_specs_card,
    toast_hud::{render_hold_speed_pill, render_status_hud},
    tools_popover::render_tools_popover, video_popover::render_video_popover,
};
use crate::playlist::drawer::render_playlist_drawer;
use crate::settings::modal::render_settings_modal;
use candy_core::config::settings::compute_auto_video_client_px;
use candy_core::state::MediaKind;
use gpui::{
    AnimationExt as _, Context, ExternalPaths, FocusHandle, Focusable, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px, rgba,
};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use candy_platform::windows::{
    audio_endpoints::AudioEndpointWatchdog,
    media_keys::{SystemMediaKey, poll_pressed_media_key},
    taskbar::update_taskbar_progress,
    touch::exceeds_wake_deadzone,
    video_host::DualLayerHdrHost,
    window_anim,
};

pub struct PlayerShell {
    pub ctrl: AppController,
    pub focus_handle: FocusHandle,
    #[cfg(target_os = "windows")]
    pub hdr_host: Option<DualLayerHdrHost>,
    #[cfg(target_os = "windows")]
    pub audio_watchdog: AudioEndpointWatchdog,
    pub last_mini_geom: (bool, bool, bool),
}

impl PlayerShell {
    pub fn new(
        ctrl: AppController,
        #[cfg(target_os = "windows")] hdr_host: Option<DualLayerHdrHost>,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let shell = Self {
            ctrl,
            focus_handle,
            #[cfg(target_os = "windows")]
            hdr_host,
            #[cfg(target_os = "windows")]
            audio_watchdog: AudioEndpointWatchdog::new(),
            last_mini_geom: (false, true, false),
        };
        shell.spawn_telemetry_loop(cx);
        shell
    }

    pub fn handle_pointer_inside_change(&mut self, inside: bool) -> bool {
        if self.ctrl.pointer_inside_window == inside {
            return false;
        }
        self.ctrl.pointer_inside_window = inside;
        if inside {
            self.ctrl.last_pointer_activity = Instant::now();
            if !self.ctrl.chrome_visible {
                self.ctrl.chrome_visible = true;
                self.ctrl.platform.set_cursor_visible(true);
            }
            return true;
        }

        // Restore OS cursor & close hover-only popups; Empty Welcome Stage keeps chrome resident (no startup flash-and-vanish!)
        self.ctrl.platform.set_cursor_visible(true);
        self.ctrl.volume_hover_open = false;
        self.ctrl.timeline_hovered = false;
        self.ctrl.timeline_hover_ratio = None;
        if self.ctrl.snapshot.media_kind != MediaKind::Empty
            && !self.ctrl.settings.general.chrome_always_visible
            && self.ctrl.active_popover.is_none()
            && self.ctrl.context_menu_pos.is_none()
            && !self.ctrl.specs_card_open
            && self.ctrl.chrome_visible
        {
            self.ctrl.chrome_visible = false;
        }
        true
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
            }
        })
        .detach();
    }

    fn on_periodic_tick(&mut self, cx: &mut Context<Self>) {
        let mut dirty = false;

        if self.ctrl.snapshot.media_path.is_some() {
            self.ctrl.sync_from_engine();
            dirty = true;
        }

        if self.ctrl.snapshot.is_playing
            && self.ctrl.snapshot.media_kind == MediaKind::Video
            && !self.ctrl.snapshot.audio_only_mode
            && !self.ctrl.settings.general.chrome_always_visible
            && self.ctrl.active_popover.is_none()
            && self.ctrl.context_menu_pos.is_none()
            && !self.ctrl.specs_card_open
            && !self.ctrl.volume_hover_open
            && !self.ctrl.timeline_hovered
            && self.ctrl.chrome_visible
            && self.ctrl.last_pointer_activity.elapsed() >= Duration::from_millis(3600)
        {
            self.ctrl.chrome_visible = false;
            self.ctrl.platform.set_cursor_visible(false);
            dirty = true;
        }

        let now = Instant::now();
        if self.ctrl.status_hud.as_ref().is_some_and(|t| now >= t.expires_at) {
            self.ctrl.status_hud = None;
            dirty = true;
        }
        if self.ctrl.format_osd_until.is_some_and(|u| now >= u) {
            self.ctrl.format_osd_until = None;
            dirty = true;
        }
        if self.ctrl.undo_banner.as_ref().is_some_and(|u| now >= u.expires_at) {
            self.ctrl.undo_banner = None;
            dirty = true;
        }
        if self.ctrl.closing_popover.is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(150)) {
            self.ctrl.closing_popover = None;
            dirty = true;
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

            if let Some(host) = self.hdr_host {
                if window_anim::is_close_requested() && !self.ctrl.close_fade_pump_started {
                    self.begin_graceful_window_close(cx);
                    return;
                }
                if let Some((lw, lh)) = window_anim::take_user_manual_resized() {
                    self.ctrl.window_scale_preset = None;
                    self.ctrl.settings.general.saved_window_size = (lw, lh);
                    let _ = self.ctrl.settings.save_atomic(&self.ctrl.paths.config_toml);
                    dirty = true;
                }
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

                let tb_state = if self.ctrl.snapshot.media_kind == MediaKind::Empty {
                    candy_platform::TaskbarPlaybackState::NoProgress
                } else if self.ctrl.snapshot.is_playing {
                    candy_platform::TaskbarPlaybackState::NormalPlaying
                } else {
                    candy_platform::TaskbarPlaybackState::PausedAmber
                };
                update_taskbar_progress(
                    host.ui_hwnd,
                    tb_state,
                    self.ctrl.snapshot.position_sec,
                    self.ctrl.snapshot.duration_sec,
                );
            }
        }

        if dirty {
            cx.notify();
        }
    }
}

impl Focusable for PlayerShell {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle { self.focus_handle.clone() }
}

impl Render for PlayerShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus_handle.is_focused(window) {
            self.focus_handle.focus(window, cx);
        }

        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(320.0);
        let win_h = f32::from(vp.height).max(200.0);
        let tokens = self.ctrl.tokens();
        let kind = self.ctrl.snapshot.media_kind;
        let is_audio_stage = kind == MediaKind::Audio || self.ctrl.snapshot.audio_only_mode;
        let mini_active = self.ctrl.snapshot.mini_audio_mode && is_audio_stage;
        let video_underlay_active = kind == MediaKind::Video
            && !is_audio_stage
            && self.ctrl.engine.is_live_mpv()
            && !self.ctrl.boss_hidden;

        let cur_mini_geom = (
            mini_active,
            self.ctrl.mini_lyrics_dock_open,
            self.ctrl.mini_playlist_dock_open,
        );
        if self.last_mini_geom != cur_mini_geom {
            self.last_mini_geom = cur_mini_geom;
            #[cfg(target_os = "windows")]
            if let Some(host) = self.hdr_host {
                let (mw, mh) = desired_mini_window_logical_size(
                    self.ctrl.mini_lyrics_dock_open,
                    self.ctrl.mini_playlist_dock_open,
                );
                host.sync_mini_audio_window(mini_active, mw, mh);
            }
        }

        #[cfg(target_os = "windows")]
        if let Some(host) = self.hdr_host {
            host.set_video_layer_active(video_underlay_active);
        }

        #[cfg(target_os = "windows")]
        let close_opacity = window_anim::close_fade_progress().map_or(1.0, |p| (1.0 - p).clamp(0.0, 1.0));
        #[cfg(not(target_os = "windows"))]
        let close_opacity = 1.0f32;

        if mini_active {
            return div()
                .id("player-mini-root")
                .track_focus(&self.focus_handle)
                .size_full()
                .bg(rgba(0x00000000))
                .opacity(close_opacity)
                .on_key_down(cx.listener(Self::handle_key_down))
                .child(render_mini_audio_bar(self, cx))
                .into_any_element();
        }

        let stage_bg = if video_underlay_active { rgba(0x00000000) } else { tokens.l0_stage };

        let mut root = div()
            .id("player-shell-root")
            .track_focus(&self.focus_handle)
            .size_full().bg(stage_bg).opacity(close_opacity).relative().overflow_hidden()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if this.handle_pointer_inside_change(*hovered) { cx.notify(); }
            }))
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_key_up(cx.listener(Self::handle_key_up))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                let nx = f32::from(ev.position.x);
                let ny = f32::from(ev.position.y);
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
                    this.ctrl.last_pointer_pos = (nx, ny);
                    this.ctrl.last_pointer_activity = Instant::now();
                    if !this.ctrl.chrome_visible {
                        this.ctrl.chrome_visible = true;
                        this.ctrl.platform.set_cursor_visible(true);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    this.ctrl.active_popover = None;
                    this.ctrl.context_menu_pos =
                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                    cx.notify();
                }),
            )
            .on_drop(cx.listener(move |this, dropped: &ExternalPaths, win, cx| {
                this.ctrl.drag_hover_active = false;
                let width = f32::from(win.viewport_size().width).max(320.0);
                let play_now = this.ctrl.last_pointer_pos.0 <= width * 0.70;
                let paths = dropped.paths();
                if play_now {
                    if let Some(first) = paths.first() {
                        this.ctrl.open_path(first.clone(), true);
                    }
                    if paths.len() > 1 {
                        this.ctrl.enqueue_paths(&paths[1..], "");
                    }
                } else {
                    this.ctrl.enqueue_paths(paths, "");
                    this.ctrl
                        .show_hud(format!("已加入队列 ({} 项)", paths.len()), None, false);
                }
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
                                || this.ctrl.close_active_popover()
                            {
                                cx.notify();
                                return;
                            }
                            if ev.click_count == 2 {
                                this.toggle_host_fullscreen(win);
                                cx.notify();
                            } else if this.ctrl.settings.playback.click_canvas_to_pause {
                                this.ctrl.toggle_play_pause();
                                cx.notify();
                            } else if !this.ctrl.is_fullscreen {
                                this.begin_native_drag();
                            }
                        }),
                    ),
            );
        }

        let show_chrome = kind == MediaKind::Empty
            || self.ctrl.chrome_visible
            || self.ctrl.active_popover.is_some()
            || self.ctrl.context_menu_pos.is_some()
            || self.ctrl.specs_card_open
            || self.ctrl.settings.general.chrome_always_visible;

        let chrome_target = if show_chrome { 1.0 } else { 0.0 };

        // Smooth spring-driven Titlebar (`-12px -> 0px` + `opacity`, moves off-viewport when settled at 0)
        root = root.child(
            div().absolute().left_0().right_0().child(render_titlebar(self, win_w, cx)).with_spring(
                "chrome-top-spring",
                soft_chrome_spring(chrome_target),
                |el, v| el.top(px(if v <= 0.015 { -80.0 } else { -12.0 * (1.0 - v) })).opacity(v),
            ),
        );

        // Right-edge Playlist Ear Handle (`‹` 22x56px glass tab from `proto/styles.css` `.pl-ear-btn`)
        if self.ctrl.active_popover != Some(ActivePopover::Playlist) {
            let ear = div()
                .id("playlist-edge-ear")
                .absolute()
                .top(px((win_h * 0.5 - 28.0).max(60.0)))
                .w(px(22.0)).h(px(56.0)).rounded_l(px(10.0))
                .border_1().border_r_0().border_color(tokens.border_glass).bg(tokens.l1_chrome)
                .flex().items_center().justify_center()
                .text_size(px(12.0)).text_color(tokens.fg_secondary).cursor_pointer()
                .hover(|s| s.bg(tokens.l2_popover).text_color(tokens.fg_primary))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_popover(ActivePopover::Playlist);
                    cx.notify();
                }))
                .child("‹")
                .with_spring("chrome-ear-spring", soft_chrome_spring(chrome_target), |el, v| {
                    el.right(px(if v <= 0.015 { -40.0 } else { -8.0 * (1.0 - v) })).opacity(v)
                });
            root = root.child(ear);
        }

        // Smooth spring-driven Bottom Control Capsule (`-16px -> 0px` + `opacity`, moves off-viewport when settled at 0)
        root = root.child(
            div().absolute().left_0().right_0().child(render_control_bar(self, win_w, cx)).with_spring(
                "chrome-bottom-spring",
                soft_chrome_spring(chrome_target),
                |el, v| el.bottom(px(if v <= 0.015 { -130.0 } else { -16.0 * (1.0 - v) })).opacity(v),
            ),
        );

        for overlay in [
            render_format_osd(self),
            render_hold_speed_pill(self),
            render_status_hud(self),
            render_specs_card(self, cx),
            render_canvas_loader(self, window),
            render_error_recovery_card(self, cx),
            render_undo_toast(self, cx),
            render_speed_popover(self, win_w, cx),
            render_video_popover(self, win_w, win_h, cx),
            render_audio_popover(self, win_w, win_h, cx),
            render_sub_popover(self, win_w, win_h, cx),
            render_tools_popover(self, win_w, win_h, cx),
            render_playlist_drawer(self, cx),
            render_drop_zones(self),
            render_quick_search_modal(self, cx),
            render_contact_sheet_modal(self, cx),
            render_settings_modal(self, cx),
            render_context_menu(self, win_w, win_h, cx),
        ]
        .into_iter()
        .flatten()
        {
            root = root.child(overlay);
        }

        root.into_any_element()
    }
}
