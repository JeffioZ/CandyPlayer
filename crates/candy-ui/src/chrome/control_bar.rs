//! Floating bottom control capsule (`max-width: 800px`, `36x36` circular primary anchor, 3-tier responsive layout).
//! All buttons remain interactive across Empty, Video, and Audio stages aligned with `proto/app.js`.

use crate::app_shell::PlayerShell;
use crate::chrome::timeline::render_timeline_row;
use crate::chrome::volume::render_volume_slot;
use crate::components::button::icon_button;
use crate::components::motion::elevated_popover_shadow;
use crate::components::svg_icon::{IconKind, render_icon, render_icon_hoverable};
use crate::controller::{ActivePopover, ActiveTooltip};
use crate::theme::tokens::{FONT_XS, RADIUS_SM};
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, StatefulInteractiveElement, Styled, canvas, div, px, rgba,
};
use std::cell::Cell;
use std::rc::Rc;

pub fn with_tip(
    id: &'static str,
    label: String,
    shortcut: Option<&'static str>,
    below: bool,
    child: AnyElement,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let sc = shortcut.map(str::to_string);
    let bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
    let capture = Rc::clone(&bounds_cell);
    let read = Rc::clone(&bounds_cell);
    div()
        .id(gpui::SharedString::from(format!("tip-wrap-{id}")))
        .relative()
        .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
            this.ctrl.tooltip_ready_at = None;
            if this.ctrl.hovered_tooltip.is_some() {
                this.ctrl.hovered_tooltip = None;
                cx.notify();
            }
        }))
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            let now = std::time::Instant::now();
            if *hovered {
                let (ax, ay) = if let Some(b) = read.get() {
                    let cx_pos = f32::from(b.origin.x) + f32::from(b.size.width) * 0.5;
                    let cy_pos = if below {
                        f32::from(b.origin.y) + f32::from(b.size.height) + 6.0
                    } else {
                        f32::from(b.origin.y) - 6.0
                    };
                    (Some(cx_pos), Some(cy_pos))
                } else {
                    (Some(this.ctrl.last_pointer_pos.0), None)
                };
                let is_same = this
                    .ctrl
                    .hovered_tooltip
                    .as_ref()
                    .is_some_and(|t| t.anchor_id.as_ref() == id);
                let warm_handoff = this.ctrl.hovered_tooltip.is_some()
                    || this
                        .ctrl
                        .tooltip_last_visible_at
                        .is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(350));
                if !is_same {
                    this.ctrl.tooltip_seq = this.ctrl.tooltip_seq.wrapping_add(1);
                    if warm_handoff {
                        this.ctrl.tooltip_ready_at = None;
                        this.ctrl.tooltip_last_visible_at = Some(now);
                    } else {
                        // 160ms hover-intent delay prevents flashing tips while sweeping across toolbar.
                        this.ctrl.tooltip_ready_at =
                            Some(now + std::time::Duration::from_millis(160));
                    }
                }
                this.ctrl.hovered_tooltip = Some(ActiveTooltip {
                    label: label.clone(),
                    shortcut: sc.clone(),
                    anchor_id: gpui::SharedString::from(id),
                    anchor_x: ax,
                    anchor_y: ay,
                    below,
                    seq: this.ctrl.tooltip_seq,
                });
            } else if this
                .ctrl
                .hovered_tooltip
                .as_ref()
                .is_some_and(|t| t.anchor_id.as_ref() == id)
            {
                if this.ctrl.tooltip_ready_at.is_none() {
                    this.ctrl.tooltip_last_visible_at = Some(now);
                }
                this.ctrl.tooltip_ready_at = None;
                this.ctrl.hovered_tooltip = None;
            }
            cx.notify();
        }))
        .child(
            canvas(
                move |bounds, _, _| {
                    capture.set(Some(bounds));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(child)
        .into_any_element()
}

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

    let primary_play = div()
        .id("ctrl-play-anchor")
        .w(px(34.0))
        .h(px(34.0))
        .mx(px(2.0))
        .rounded(px(999.0))
        .bg(tokens.accent_primary)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.accent_primary_hover))
        .active(|s| {
            s.bg(tokens.accent_primary_active)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            cx.stop_propagation();
            if this.ctrl.snapshot.media_path.is_none() {
                if !this.ctrl.resume_last_played_media() {
                    this.open_files_async(cx);
                }
            } else {
                this.ctrl.toggle_play_pause();
            }
            cx.notify();
        }))
        .child(render_icon(play_icon, 15.0, tokens.fg_inverse));

    let tip_prev = ctrl.i18n.tr("tip_prev").to_string();
    let tip_next = ctrl.i18n.tr("tip_next").to_string();
    let tip_speed = ctrl.i18n.tr("tip_speed").to_string();
    let tip_video = ctrl.i18n.tr("video_tune").to_string();
    let tip_audio = ctrl.i18n.tr("audio_tracks").to_string();
    let tip_sub = if is_audio {
        ctrl.i18n.tr("lyrics_panel").to_string()
    } else {
        ctrl.i18n.tr("sub_tracks").to_string()
    };
    let tip_playlist = ctrl.i18n.tr("playlist").to_string();
    let tip_tools = ctrl.i18n.tr("tools_more").to_string();
    let tip_fs = if ctrl.is_fullscreen {
        ctrl.i18n.tr("exit_fullscreen").to_string()
    } else {
        ctrl.i18n.tr("fullscreen").to_string()
    };

    let left_cluster = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(with_tip(
            "ctrl-prev-btn",
            tip_prev,
            Some("PgUp"),
            false,
            icon_button(
                "ctrl-prev-btn",
                IconKind::Prev,
                32.0,
                14.5,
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
            ),
            cx,
        ))
        .child(with_tip(
            "ctrl-play-anchor",
            if is_empty {
                "续播上次内容 / 打开文件".to_string()
            } else if ctrl.snapshot.is_playing {
                ctrl.i18n.tr("tip_pause").to_string()
            } else {
                ctrl.i18n.tr("tip_play").to_string()
            },
            Some("Space"),
            false,
            primary_play.into_any_element(),
            cx,
        ))
        .child(with_tip(
            "ctrl-next-btn",
            tip_next,
            Some("PgDn"),
            false,
            icon_button(
                "ctrl-next-btn",
                IconKind::Next,
                32.0,
                14.5,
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
            ),
            cx,
        ))
        .children((!is_mini).then(|| {
            with_tip(
                "ctrl-stop-btn",
                "停止播放".to_string(),
                None,
                false,
                icon_button(
                    "ctrl-stop-btn",
                    IconKind::Stop,
                    30.0,
                    12.5,
                    tokens,
                    false,
                    is_empty,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.ctrl.stop_playback();
                        cx.notify();
                    }),
                ),
                cx,
            )
        }))
        .child(v_divider(tokens))
        .child(render_volume_slot(shell, cx));

    let active_pop = ctrl.active_popover;
    // Allow speed control in Audio mode as well (podcasts, audiobooks, language study).
    let speed_disabled = is_empty;
    let speed_label = format!(
        "{:.1}x",
        ctrl.snapshot.hold_speed.unwrap_or(ctrl.snapshot.speed)
    );
    let speed_active = active_pop == Some(ActivePopover::Speed);
    let speed_modified = !speed_disabled && (ctrl.snapshot.speed - 1.0).abs() > 0.01;
    let speed_highlighted = speed_active || speed_modified;
    let mut speed_btn = div()
        .id("ctrl-speed-btn")
        .h(px(32.0))
        .px(px(9.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(if speed_active {
            tokens.pin_active_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_center()
        .font_family(crate::theme::tokens::mono_font_family())
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(if speed_highlighted {
            tokens.accent_primary_hover
        } else {
            tokens.fg_icon
        })
        .child(speed_label);

    if speed_disabled {
        speed_btn = speed_btn.opacity(0.32);
    } else {
        speed_btn = speed_btn
            .cursor_pointer()
            .hover(move |s| {
                if speed_highlighted {
                    s.bg(tokens.icon_hover)
                } else {
                    s.bg(tokens.icon_hover).text_color(tokens.fg_icon_hover)
                }
            })
            .active(|s| {
                s.bg(tokens.icon_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(crate::components::motion::pressed_inset_shadow())
                    .pt(px(2.5))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.ctrl.toggle_popover(ActivePopover::Speed);
                cx.notify();
            }));
    }

    let mut right_cluster = div().flex().items_center().gap(px(4.0)).child(with_tip(
        "ctrl-speed-btn",
        tip_speed,
        Some("C / X"),
        false,
        speed_btn.into_any_element(),
        cx,
    ));

    if !is_mini {
        right_cluster = right_cluster.child(with_tip(
            "ctrl-video-btn",
            tip_video,
            Some("Q"),
            false,
            icon_button(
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
            ),
            cx,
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
        right_cluster = right_cluster.child(with_tip(
            "ctrl-audio-btn",
            tip_audio,
            Some("Alt+A"),
            false,
            tagged_icon_btn(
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
            ),
            cx,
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
        right_cluster = right_cluster.child(with_tip(
            "ctrl-sub-btn",
            tip_sub,
            Some("Alt+H"),
            false,
            tagged_icon_btn(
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
            ),
            cx,
        ));

        right_cluster = right_cluster.child(v_divider(tokens));
    }

    // Stage & Queue cluster (Settings moved to Titlebar to avoid Fullscreen misclicks & balance bar):
    // [Playlist] [More Tools] [Fullscreen]
    if !is_mini {
        right_cluster = right_cluster.child(with_tip(
            "ctrl-playlist-btn",
            tip_playlist,
            Some("L"),
            false,
            icon_button(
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
            ),
            cx,
        ));
    }

    right_cluster = right_cluster
        .child(with_tip(
            "ctrl-tools-btn",
            tip_tools,
            None,
            false,
            icon_button(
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
            ),
            cx,
        ))
        .child(with_tip(
            "ctrl-fullscreen-btn",
            tip_fs,
            Some("Enter"),
            false,
            icon_button(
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
            ),
            cx,
        ));

    div()
        .w_full()
        .px(px(18.0))
        .pb(px(12.0))
        .flex()
        .justify_center()
        .child(
            div()
                .id("bottom-control-capsule")
                .w_full()
                .max_w(px(800.0))
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.l1_chrome)
                .shadow(elevated_popover_shadow())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    this.ctrl.control_bar_hovered = *hovered;
                    if *hovered {
                        this.ctrl.last_pointer_activity = std::time::Instant::now();
                    }
                    cx.notify();
                }))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(render_timeline_row(shell, win_width, cx))
                .child(
                    div()
                        .w_full()
                        .h(px(34.0))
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
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let fg = if is_active {
        tokens.accent_primary_hover
    } else {
        tokens.fg_icon
    };
    let hover_fg = (!disabled && !is_active).then_some(tokens.fg_icon_hover);
    let mut el = div()
        .id(id)
        .group(id)
        .h(px(32.0))
        .px(px(8.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(if is_active {
            tokens.pin_active_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(render_icon_hoverable(icon, 16.0, fg, hover_fg, id));

    if let Some(tag) = short_tag {
        el = el.child(
            div()
                .text_size(px(FONT_XS))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(if is_active {
                    tokens.accent_primary_hover
                } else {
                    tokens.fg_secondary
                })
                .child(tag),
        );
    }

    if disabled {
        el = el.opacity(0.32);
    } else {
        el = el
            .cursor_pointer()
            .hover(|s| s.bg(tokens.icon_hover))
            .active(|s| {
                s.bg(tokens.icon_pressed)
                    .border_color(tokens.border_control_pressed)
                    .shadow(crate::components::motion::pressed_inset_shadow())
                    .pt(px(2.5))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(on_click);
    }
    el.into_any_element()
}
