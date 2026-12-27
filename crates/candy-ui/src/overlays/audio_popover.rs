//! Independent `372px` Audio popover (`[ 音轨 | 声音调节 ]` two tabs aligned 1:1 with `proto/template.html`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{
    animate_pane_reveal, compute_control_popover_left, present_anchored_bottom_popover,
};
use crate::components::pill_group::{pill_group, pill_tabs_full};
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
    let left_px = compute_control_popover_left(win_w, 372.0, 191.0);
    let max_list_h = (win_h - 220.0).clamp(150.0, 280.0);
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
                    .child("默认主音轨已激活"),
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
                        .hover(|s| s.bg(tokens.control_fill))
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
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(tokens.fg_primary)
                                        .child(trk.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(tokens.fg_secondary)
                                        .child(trk.meta_summary.clone()),
                                ),
                        )
                        .child(
                            div()
                                .px(px(6.0))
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
                                .text_size(px(10.0))
                                .text_color(if is_ext {
                                    tokens.accent_hdr
                                } else {
                                    tokens.fg_secondary
                                })
                                .child(if is_ext { "外挂" } else { "内嵌" }),
                        ),
                );
            }
        }

        let scroll_list =
            with_vertical_scrollbar("audio-trk-scrollbar", list, &ctrl.scrolls.audio_tracks, ctrl, cx);

        let pane = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(scroll_list)
            .child(
                div()
                    .id("audio-add-ext-btn")
                    .w_full()
                    .h(px(30.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(rgba(0xffffff08))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(tokens.fg_secondary)
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.control_hover).text_color(tokens.fg_primary))
                    .active(|s| {
                        s.bg(tokens.control_pressed)
                            .border_color(tokens.border_control_pressed)
                            .shadow(crate::components::motion::pressed_inset_shadow())
                            .pt(px(1.0))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.load_external_audio_async(cx);
                        }),
                    )
                    .child("+ 添加音轨"),
            );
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
        let tune_pane = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(adj_row(
                "输出设备",
                    pill_group(
                        "aud-dev-seg",
                        &[
                            (0u8, "默认"),
                            (1, "HDMI"),
                            (2, "DAC"),
                            (3, "耳机"),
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
                    "声音场景",
                    pill_group(
                        "aud-scene-seg",
                        &[
                            (AudioScene::Original, "原声"),
                            (AudioScene::ClearVoice, "清晰人声"),
                            (AudioScene::LateNight, "深夜"),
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
                    "音轨延迟",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(secondary_button(
                            "aud-delay-dec",
                            "-100ms",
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
                                            this.ctrl.show_hud("音轨延迟已归零", None, false);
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
                    "声道选择",
                    pill_group(
                        "aud-chan-seg",
                        &[
                            (ChannelMode::Auto, "自动"),
                            (ChannelMode::StereoDownmix, "2.0"),
                            (ChannelMode::Surround51, "5.1"),
                            (ChannelMode::LeftOnly, "左"),
                            (ChannelMode::RightOnly, "右"),
                            (ChannelMode::Mono, "单"),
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
                .child(adj_row(
                    "仅播音频（省电听声）",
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
                ))
                .child(adj_row(
                    "声音重置",
                    secondary_button(
                        "aud-reset-btn",
                        "恢复默认",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.snapshot.audio_scene = AudioScene::Original;
                            this.ctrl.snapshot.channel_mode = ChannelMode::Auto;
                            this.ctrl.snapshot.audio_delay_ms = 0;
                            this.ctrl.snapshot.audio_only_mode = false;
                            let _ = this.ctrl.engine.set_property_str("audio-delay", "0.000");
                            this.ctrl.apply_engine_smart_policy();
                            this.ctrl.show_hud("声音调节已恢复默认", None, false);
                            cx.notify();
                        }),
                    ),
                    tokens,
                ));
        if ctrl.popover_tab_switch_seq > 0 {
            animate_pane_reveal(
                SharedString::from(format!("audio-pane-tune-{}", ctrl.popover_tab_switch_seq)),
                tune_pane,
            )
        } else {
            tune_pane.into_any_element()
        }
    };

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("audio-popover")
            .w(px(372.0))
            .px(px(14.0))
            .pt(px(12.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(pill_tabs_full(
                "audio-pop-tabs",
                &[(false, "音轨"), (true, "声音调节")],
                tune_tab,
                tokens,
                cx.listener(|this, &tab, _, cx| {
                    if this.ctrl.audio_popover_tune_tab != tab {
                        this.ctrl.audio_popover_tune_tab = tab;
                        this.ctrl.popover_tab_switch_seq =
                            this.ctrl.popover_tab_switch_seq.wrapping_add(1);
                    }
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .w_full()
                    .h(px((max_list_h + 44.0).clamp(190.0, 290.0)))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(body),
            ),
    ))
}

fn adj_row(
    label: &'static str,
    control: AnyElement,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .py(px(4.0))
        .border_b_1()
        .border_color(tokens.row_divider)
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_secondary)
                .child(label),
        )
        .child(control)
        .into_any_element()
}
