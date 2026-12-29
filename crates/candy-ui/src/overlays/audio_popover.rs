//! Independent `376px` Audio popover (`[ 音轨 | 声音调节 ]`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{
    animate_pane_reveal, compute_control_popover_left, present_anchored_bottom_popover,
};
use crate::components::pill_group::{pill_group, pill_tabs_full};
use crate::components::popover_row::{
    popover_dashed_add_btn, popover_divider_row_last, popover_footer_bar,
};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::switch::toggle_switch;
use crate::controller::ActivePopover;
use candy_core::state::{AudioScene, ChannelMode, MediaKind};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgba,
};

pub fn render_audio_popover(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Audio);
    if shell.ctrl.active_popover != Some(ActivePopover::Audio) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let tune_tab = ctrl.audio_popover_tune_tab;
    let left_px = compute_control_popover_left(win_w, 376.0, 191.0);
    let body_h = (win_h - 230.0).clamp(210.0, 268.0);
    let max_list_h = (body_h - 44.0).max(120.0);
    let anim_id = SharedString::from(if is_closing {
        format!("audio-pop-exit-{}", ctrl.popover_seq)
    } else {
        format!("audio-pop-{}", ctrl.popover_seq)
    });

    let body = if !tune_tab {
        let mut list = div()
            .id("audio-track-scroll")
            .max_h(px(max_list_h))
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0));

        if ctrl.snapshot.audio_tracks.is_empty() {
            list = list.child(
                div()
                    .py(px(18.0))
                    .text_center()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_muted)
                    .child(ctrl.i18n.tr("audio_default_track_active").to_string()),
            );
        } else {
            for (idx, trk) in ctrl.snapshot.audio_tracks.iter().enumerate() {
                let tid = trk.id;
                let selected = ctrl.snapshot.active_audio_id.unwrap_or(1) == tid;
                let is_ext = trk.is_external;
                let row_id = SharedString::from(format!("aud-trk-row-{idx}"));
                list = list.child(
                    div()
                        .id(row_id)
                        .w_full()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(9.0))
                        .border_1()
                        .border_color(if selected {
                            tokens.selected_row_border
                        } else {
                            rgba(0x00000000)
                        })
                        .bg(if selected {
                            tokens.selected_row_bg
                        } else {
                            rgba(0x00000000)
                        })
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .hover(move |s| if selected { s } else { s.bg(tokens.control_fill) })
                        .active(|s| s.bg(tokens.row_pressed))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.ctrl.snapshot.active_audio_id = Some(tid);
                                let _ = this.ctrl.engine.select_audio_track(tid);
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(13.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(tokens.fg_primary)
                                        .child(trk.title.clone()),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(11.0))
                                        .text_color(tokens.fg_secondary)
                                        .child(trk.meta_summary.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(if is_ext {
                                    tokens.accent_hdr_border
                                } else {
                                    tokens.border_subtle
                                })
                                .bg(if is_ext {
                                    tokens.accent_hdr_bg
                                } else {
                                    tokens.control_fill
                                })
                                .text_size(px(11.0))
                                .text_color(if is_ext {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_secondary
                                })
                                .child(if is_ext {
                                    ctrl.i18n.tr("badge_external")
                                } else {
                                    ctrl.i18n.tr("badge_embedded")
                                }
                                .to_string()),
                        ),
                );
            }
        }

        let scroll_list =
            with_vertical_scrollbar("audio-trk-scrollbar", list, &ctrl.scrolls.audio_tracks, ctrl, cx);

        let pane = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(8.0))
            .child(scroll_list)
            .child(popover_dashed_add_btn(
                "audio-add-ext-btn",
                ctrl.i18n.tr("audio_add_ext"),
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.load_external_audio_async(cx);
                }),
            ));
        if ctrl.popover_tab_switch_seq > 0 {
            animate_pane_reveal(
                SharedString::from(format!("audio-pane-tracks-{}", ctrl.popover_tab_switch_seq)),
                pane,
            )
        } else {
            pane.into_any_element()
        }
    } else {
        let delay = ctrl.snapshot.audio_delay_ms;
        let is_pure_audio = ctrl.snapshot.media_kind == MediaKind::Audio;
        let dev_idx: u8 = match ctrl.settings.av.audio_device.as_str() {
            "avr-earc" => 1,
            "usb-dac" => 2,
            "headphone" => 3,
            _ => 0,
        };
        let tune_list = div()
            .id("audio-tune-scroll")
            .max_h(px(body_h))
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(adj_row(
                ctrl.i18n.tr("audio_output_device"),
                    pill_group(
                        "aud-dev-seg",
                        &[
                            (0u8, ctrl.i18n.tr("opt_default")),
                            (1, "HDMI"),
                            (2, "DAC"),
                            (3, ctrl.i18n.tr("opt_headphones")),
                        ],
                        dev_idx,
                        tokens,
                        cx.listener(|this, &idx, _, cx| {
                            this.ctrl.settings.av.audio_device = match idx {
                                1 => "avr-earc",
                                2 => "usb-dac",
                                3 => "headphone",
                                _ => "auto",
                            }
                            .into();
                            this.ctrl.apply_engine_smart_policy();
                            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                            cx.notify();
                        }),
                    ),
                    tokens,
                ))
                .child(adj_row(
                    ctrl.i18n.tr("audio_scene"),
                    pill_group(
                        "aud-scene-seg",
                        &[
                            (AudioScene::Original, ctrl.i18n.tr("audio_scene_original")),
                            (AudioScene::ClearVoice, ctrl.i18n.tr("audio_scene_clear_voice")),
                            (AudioScene::LateNight, ctrl.i18n.tr("audio_scene_late_night")),
                        ],
                        ctrl.snapshot.audio_scene,
                        tokens,
                        cx.listener(|this, &sc, _, cx| {
                            this.ctrl.snapshot.audio_scene = sc;
                            this.ctrl.apply_engine_smart_policy();
                            cx.notify();
                        }),
                    ),
                    tokens,
                ))
                .child(adj_row(
                    ctrl.i18n.tr("audio_delay"),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(secondary_button(
                            "aud-delay-dec",
                            "−100ms",
                            tokens,
                            false,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.snapshot.audio_delay_ms -= 100;
                                let sec = this.ctrl.snapshot.audio_delay_ms as f64 / 1000.0;
                                let _ = this
                                    .ctrl
                                    .engine
                                    .set_property_str("audio-delay", &format!("{sec:.3}"));
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .id("aud-delay-reset")
                                .w(px(58.0))
                                .h(px(22.0))
                                .rounded(px(5.0))
                                .bg(if delay != 0 {
                                    tokens.accent_hdr_bg
                                } else {
                                    rgba(0x00000000)
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(if delay != 0 {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_primary
                                })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        if this.ctrl.snapshot.audio_delay_ms != 0 {
                                            this.ctrl.snapshot.audio_delay_ms = 0;
                                            let _ = this
                                                .ctrl
                                                .engine
                                                .set_property_str("audio-delay", "0.000");
                                            let msg = this.ctrl.i18n.tr("hud_audio_delay_reset").to_string();
                                            this.ctrl.show_hud(msg, None, false);
                                            cx.notify();
                                        }
                                    }),
                                )
                                .child(format!("{delay}ms")),
                        )
                        .child(secondary_button(
                            "aud-delay-inc",
                            "+100ms",
                            tokens,
                            false,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.snapshot.audio_delay_ms += 100;
                                let sec = this.ctrl.snapshot.audio_delay_ms as f64 / 1000.0;
                                let _ = this
                                    .ctrl
                                    .engine
                                    .set_property_str("audio-delay", &format!("{sec:.3}"));
                                cx.notify();
                            }),
                        ))
                        .into_any_element(),
                    tokens,
                ))
                .child(adj_row(
                    ctrl.i18n.tr("audio_channels"),
                    pill_group(
                        "aud-chan-seg",
                        &[
                            (ChannelMode::Auto, ctrl.i18n.tr("opt_auto")),
                            (ChannelMode::StereoDownmix, ctrl.i18n.tr("audio_ch_stereo")),
                            (ChannelMode::Surround51, "5.1"),
                            (ChannelMode::Mono, ctrl.i18n.tr("audio_ch_mono")),
                        ],
                        ctrl.snapshot.channel_mode,
                        tokens,
                        cx.listener(|this, &cm, _, cx| {
                            this.ctrl.snapshot.channel_mode = cm;
                            this.ctrl.apply_engine_smart_policy();
                            cx.notify();
                        }),
                    ),
                    tokens,
                ))
                .child(popover_divider_row_last(
                    ctrl.i18n.tr("audio_only_mode"),
                    is_pure_audio,
                    toggle_switch(
                        "aud-only-switch",
                        ctrl.snapshot.audio_only_mode,
                        is_pure_audio,
                        tokens,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.snapshot.audio_only_mode = !this.ctrl.snapshot.audio_only_mode;
                            this.ctrl.apply_engine_smart_policy();
                            cx.notify();
                        }),
                    ),
                    tokens,
                ));
        let scroll_tune =
            with_vertical_scrollbar("audio-tune-scrollbar", tune_list, &ctrl.scrolls.audio_tracks, ctrl, cx);
        if ctrl.popover_tab_switch_seq > 0 {
            animate_pane_reveal(
                SharedString::from(format!("audio-pane-tune-{}", ctrl.popover_tab_switch_seq)),
                div().child(scroll_tune),
            )
        } else {
            div().child(scroll_tune).into_any_element()
        }
    };

    let audio_dirty = ctrl.snapshot.audio_scene != AudioScene::Original
        || ctrl.snapshot.channel_mode != ChannelMode::Auto
        || ctrl.snapshot.audio_delay_ms != 0
        || ctrl.snapshot.audio_only_mode;
    let scene_name = match ctrl.snapshot.audio_scene {
        AudioScene::Original => ctrl.i18n.tr("audio_scene_original"),
        AudioScene::ClearVoice => ctrl.i18n.tr("audio_scene_clear_voice"),
        AudioScene::LateNight => ctrl.i18n.tr("audio_scene_late_night"),
    };
    let delay_str = ctrl.snapshot.audio_delay_ms.to_string();
    let footer_summary = ctrl
        .i18n
        .tr_fmt("audio_summary_fmt", &[("scene", scene_name), ("ms", &delay_str)]);

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("audio-popover")
            .w(px(376.0))
            .px(px(14.0))
            .pt(px(12.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(pill_tabs_full(
                "audio-pop-tabs",
                &[
                    (false, ctrl.i18n.tr("audio_tracks")),
                    (true, ctrl.i18n.tr("audio_tune")),
                ],
                tune_tab,
                tokens,
                cx.listener(|this, &tab, _, cx| {
                    if this.ctrl.audio_popover_tune_tab != tab {
                        this.ctrl.audio_popover_tune_tab = tab;
                        this.ctrl.popover_tab_switch_seq =
                            this.ctrl.popover_tab_switch_seq.wrapping_add(1);
                        this.ctrl
                            .scrolls
                            .audio_tracks
                            .set_offset(gpui::point(px(0.0), px(0.0)));
                    }
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .w_full()
                    .h(px(body_h))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(body),
            )
            .child(popover_footer_bar(
                footer_summary,
                Some(secondary_button(
                    "aud-reset-btn",
                    ctrl.i18n.tr("action_reset_default"),
                    tokens,
                    false,
                    !audio_dirty,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.audio_scene = AudioScene::Original;
                        this.ctrl.snapshot.channel_mode = ChannelMode::Auto;
                        this.ctrl.snapshot.audio_delay_ms = 0;
                        this.ctrl.snapshot.audio_only_mode = false;
                        let _ = this.ctrl.engine.set_property_str("audio-delay", "0.000");
                        this.ctrl.apply_engine_smart_policy();
                        let msg = this.ctrl.i18n.tr("hud_audio_reset").to_string();
                        this.ctrl.show_hud(msg, None, false);
                        cx.notify();
                    }),
                )),
                tokens,
            )),
    ))
}

fn adj_row(
    label: impl Into<String>,
    control: AnyElement,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    crate::components::popover_row::popover_divider_row(label, false, control, tokens)
}
