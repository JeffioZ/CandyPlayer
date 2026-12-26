//! Floating bottom control capsule (`max-width: 800px`, `36x36` circular primary anchor, 3-tier responsive layout).
//! All buttons remain interactive across Empty, Video, and Audio stages aligned with `proto/app.js`.

use crate::app_shell::PlayerShell;
use crate::chrome::timeline::render_timeline_row;
use crate::chrome::volume::render_volume_slot;
use crate::components::button::icon_button;
use crate::components::motion::elevated_popover_shadow;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::ActivePopover;
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgba,
};

pub fn render_control_bar(
    shell: &PlayerShell,
    win_width: f32,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_empty = ctrl.snapshot.media_kind == MediaKind::Empty;
    let is_audio = !is_empty
        && (ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode);
    let is_wide = win_width >= 860.0;
    let is_mini = win_width < 640.0;

    let play_icon = if ctrl.snapshot.is_playing {
        IconKind::Pause
    } else {
        IconKind::Play
    };

    let mut primary_play = div()
        .id("ctrl-play-anchor")
        .w(px(36.0))
        .h(px(36.0))
        .mx(px(2.0))
        .rounded(px(999.0))
        .bg(tokens.accent_primary)
        .flex()
        .items_center()
        .justify_center()
        .child(render_icon(play_icon, 16.0, tokens.fg_inverse));

    if is_empty {
        primary_play = primary_play.opacity(0.34);
    } else {
        primary_play = primary_play
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xffffffff)))
            .active(|s| s.bg(tokens.accent_primary_active))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_play_pause();
                    cx.notify();
                }),
            );
    }

    let left_cluster = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(icon_button(
            "ctrl-prev-btn",
            IconKind::Prev,
            30.0,
            14.0,
            tokens,
            false,
            is_empty,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                if !this.ctrl.playlist_items.is_empty() {
                    this.ctrl.step_playlist(-1);
                } else {
                    this.ctrl.show_hud("播放列表中暂无上一项", None, false);
                }
                cx.notify();
            }),
        ))
        .child(primary_play)
        .child(icon_button(
            "ctrl-next-btn",
            IconKind::Next,
            30.0,
            14.0,
            tokens,
            false,
            is_empty,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                if !this.ctrl.playlist_items.is_empty() {
                    this.ctrl.step_playlist(1);
                } else {
                    this.ctrl.show_hud("播放列表中暂无下一项", None, false);
                }
                cx.notify();
            }),
        ))
        .child(v_divider(tokens))
        .child(render_volume_slot(shell, cx));

    let active_pop = ctrl.active_popover;
    let speed_disabled = is_empty || is_audio;
    let speed_label = format!(
        "{:.1}x",
        ctrl.snapshot.hold_speed.unwrap_or(ctrl.snapshot.speed)
    );
    let mut speed_btn = div()
        .id("ctrl-speed-btn")
        .h(px(30.0))
        .px(px(9.0))
        .rounded(px(8.0))
        .bg(if active_pop == Some(ActivePopover::Speed) {
            tokens.pin_active_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(if !speed_disabled && (ctrl.snapshot.speed - 1.0).abs() > 0.01 {
            tokens.accent_primary_hover
        } else {
            tokens.fg_secondary
        })
        .child(speed_label);

    if speed_disabled {
        speed_btn = speed_btn.opacity(0.32);
    } else {
        speed_btn = speed_btn
            .cursor_pointer()
            .hover(|s| s.bg(tokens.icon_hover).text_color(tokens.fg_primary))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_popover(ActivePopover::Speed);
                    cx.notify();
                }),
            );
    }

    let mut right_cluster = div().flex().items_center().gap(px(4.0)).child(speed_btn);

    if !is_mini {
        right_cluster = right_cluster.child(icon_button(
            "ctrl-video-btn",
            IconKind::Sliders,
            32.0,
            16.0,
            tokens,
            active_pop == Some(ActivePopover::Video),
            is_empty || is_audio,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.toggle_popover(ActivePopover::Video);
                cx.notify();
            }),
        ));

        // 1:1 with `proto/app.js` `syncTrackShortBadges`: show short badge only when `!isEmpty && tracks.len() >= 2`
        let audio_tag = (!is_empty && is_wide && ctrl.snapshot.audio_tracks.len() >= 2)
            .then(|| {
                ctrl.snapshot
                    .audio_tracks
                    .iter()
                    .find(|t| Some(t.id) == ctrl.snapshot.active_audio_id)
                    .or_else(|| ctrl.snapshot.audio_tracks.first())
                    .map(|t| t.short_tag.clone())
            })
            .flatten();
        right_cluster = right_cluster.child(tagged_icon_btn(
            "ctrl-audio-btn",
            IconKind::Waveform,
            audio_tag,
            active_pop == Some(ActivePopover::Audio),
            is_empty,
            tokens,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.toggle_popover(ActivePopover::Audio);
                cx.notify();
            }),
        ));

        let sub_icon = if is_audio {
            IconKind::LyricsNote
        } else {
            IconKind::Captions
        };
        let sub_tag = if !is_empty && is_wide && !is_audio && ctrl.snapshot.sub_tracks.len() >= 2 {
            match ctrl.snapshot.active_sub_id {
                Some(sid) => ctrl
                    .snapshot
                    .sub_tracks
                    .iter()
                    .find(|t| t.id == sid)
                    .map(|t| t.short_tag.clone()),
                None => Some("关".into()),
            }
        } else {
            None
        };
        right_cluster = right_cluster.child(tagged_icon_btn(
            "ctrl-sub-btn",
            sub_icon,
            sub_tag,
            active_pop == Some(ActivePopover::Subtitle),
            is_empty,
            tokens,
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.toggle_popover(ActivePopover::Subtitle);
                cx.notify();
            }),
        ));

        right_cluster = right_cluster.child(v_divider(tokens));
    }

    right_cluster = right_cluster.child(icon_button(
        "ctrl-tools-btn",
        IconKind::MoreDots,
        32.0,
        16.0,
        tokens,
        active_pop == Some(ActivePopover::Tools),
        is_empty,
        cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            this.ctrl.toggle_popover(ActivePopover::Tools);
            cx.notify();
        }),
    ));

    if !is_mini {
        right_cluster = right_cluster
            .child(icon_button(
                "ctrl-playlist-btn",
                IconKind::Playlist,
                32.0,
                16.0,
                tokens,
                active_pop == Some(ActivePopover::Playlist),
                false,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_popover(ActivePopover::Playlist);
                    cx.notify();
                }),
            ))
            .child(icon_button(
                "ctrl-settings-btn",
                IconKind::Settings,
                32.0,
                16.0,
                tokens,
                active_pop == Some(ActivePopover::Settings),
                false,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_popover(ActivePopover::Settings);
                    cx.notify();
                }),
            ));
    }

    right_cluster = right_cluster.child(icon_button(
        "ctrl-fullscreen-btn",
        IconKind::Fullscreen,
        32.0,
        16.0,
        tokens,
        ctrl.is_fullscreen,
        false,
        cx.listener(|this, _, win, cx| {
            cx.stop_propagation();
            this.toggle_host_fullscreen(win);
            cx.notify();
        }),
    ));

    div()
        .w_full()
        .px(px(18.0))
        .pb(px(16.0))
        .flex()
        .justify_center()
        .child(
            div()
                .id("bottom-control-capsule")
                .w_full()
                .max_w(px(800.0))
                .px(px(14.0))
                .py(px(8.0))
                .rounded(px(16.0))
                .border_1()
                .border_color(tokens.border_glass)
                .bg(tokens.l1_chrome)
                .shadow(elevated_popover_shadow())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(render_timeline_row(shell, win_width, cx))
                .child(
                    div()
                        .w_full()
                        .h(px(38.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(left_cluster)
                        .child(right_cluster),
                ),
        )
        .into_any_element()
}

fn v_divider(tokens: crate::theme::tokens::ThemeTokens) -> AnyElement {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .mx(px(3.0))
        .bg(tokens.border_glass)
        .into_any_element()
}

fn tagged_icon_btn(
    id: &'static str,
    icon: IconKind,
    short_tag: Option<String>,
    is_active: bool,
    disabled: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let fg = if is_active {
        tokens.accent_primary_hover
    } else {
        tokens.fg_primary
    };
    let mut el = div()
        .id(id)
        .h(px(32.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .bg(if is_active {
            tokens.pin_active_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(render_icon(icon, 16.0, fg));

    if let Some(tag) = short_tag {
        el = el.child(
            div()
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.fg_secondary)
                .child(tag),
        );
    }

    if disabled {
        el = el.opacity(0.32);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.icon_hover))
            .on_mouse_down(MouseButton::Left, on_click);
    }
    el.into_any_element()
}
