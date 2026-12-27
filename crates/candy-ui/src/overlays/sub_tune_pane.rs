//! Subtitle style tuning tab & Synced Lyrics popover extracted to keep every `.rs` module `<= 500` lines.

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{
    animate_pane_reveal, compute_control_popover_left, present_anchored_bottom_popover,
};
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::slider::clickable_slider_bar;
use crate::components::switch::toggle_switch;
use candy_core::state::SubtitleTrackKind;
use candy_core::subtitle::font_stack::capabilities_for_track;
use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, div, prelude::FluentBuilder as _, px, rgba,
};

const SUB_COLORS: &[(&str, u32)] = &[
    ("#F8FAFC", 0xf8fafcff),
    ("#F6D578", 0xf6d578ff),
    ("#8BE9FD", 0x8be9fdff),
];

pub fn render_audio_lyrics_popover(
    shell: &PlayerShell,
    win_w: f32,
    anim_id: SharedString,
    is_closing: bool,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let left_px = compute_control_popover_left(win_w, 336.0, 151.0);
    let lrc_delay_s = ctrl.lyric_delay_ms as f64 / 1000.0;
    let lrc_sz = ctrl.settings.av.lyric_font_size_px;
    let sz_ratio = (f32::from(lrc_sz.saturating_sub(16)) / 14.0).clamp(0.0, 1.0);

    present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        div()
            .id("lyrics-popover")
            .w(px(336.0))
            .px(px(14.0))
            .pt(px(11.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .pb(px(9.0))
                    .border_b_1()
                    .border_color(tokens.border_subtle)
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(tokens.fg_primary)
                    .child("歌词"),
            )
            .child(sub_row(
                "显示双语译文",
                false,
                toggle_switch(
                    "lrc-trans-switch",
                    ctrl.settings.av.show_bilingual_lyric_translation,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.show_bilingual_lyric_translation =
                            !this.ctrl.settings.av.show_bilingual_lyric_translation;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ))
            .child(sub_row(
                "逐字流光扫掠",
                false,
                toggle_switch(
                    "lrc-sweep-switch",
                    ctrl.settings.av.lyric_karaoke_sweep,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.lyric_karaoke_sweep =
                            !this.ctrl.settings.av.lyric_karaoke_sweep;
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ),
                tokens,
            ))
            .child(sub_row(
                "歌词偏移",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(secondary_button(
                        "lrc-delay-dec",
                        "-0.5s",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.lyric_delay_ms -= 500;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .id("lrc-delay-reset")
                            .w(px(48.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .text_center()
                            .text_size(px(12.0))
                            .text_color(if ctrl.lyric_delay_ms != 0 {
                                tokens.accent_hdr
                            } else {
                                tokens.fg_primary
                            })
                            .when(ctrl.lyric_delay_ms != 0, |d| {
                                d.cursor_pointer()
                                    .hover(|s| s.bg(tokens.control_fill))
                                .active(|s| s.bg(tokens.row_pressed))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.ctrl.lyric_delay_ms = 0;
                                            this.ctrl.show_hud("歌词偏移已归零", None, false);
                                            cx.notify();
                                        }),
                                    )
                            })
                            .child(format!("{lrc_delay_s:+.1}s")),
                    )
                    .child(secondary_button(
                        "lrc-delay-inc",
                        "+0.5s",
                        tokens,
                        false,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.ctrl.lyric_delay_ms += 500;
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
                tokens,
            ))
            .child(sub_row(
                "歌词字号",
                false,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(clickable_slider_bar(
                        "lrc-size-range",
                        sz_ratio,
                        Some(110.0),
                        false,
                        tokens,
                        cx.listener(|this, &r: &f32, _, cx| {
                            let px_val = (16.0 + r * 14.0).round() as u8;
                            this.ctrl.settings.av.lyric_font_size_px = px_val.clamp(16, 30);
                            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .w(px(36.0))
                            .text_right()
                            .text_size(px(12.0))
                            .text_color(tokens.fg_secondary)
                            .child(format!("{lrc_sz}px")),
                    )
                    .into_any_element(),
                tokens,
            ))
            .child(dashed_add_btn(
                "lrc-load-ext-btn",
                "+ 加载歌词",
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.load_external_lyrics_async(cx);
                }),
            )),
    )
}

pub fn render_sub_style_tune_tab(
    shell: &PlayerShell,
    max_body_h: f32,
    active_kind: SubtitleTrackKind,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let caps = capabilities_for_track(active_kind);
    let delay_s = ctrl.snapshot.sub_delay_ms as f64 / 1000.0;
    let can_style = caps.can_edit_font_and_color;
    let cur_sz = ctrl.settings.av.subtitle_font_size_px;
    let sz_ratio = (f32::from(cur_sz.saturating_sub(15)) / 15.0).clamp(0.0, 1.0);

    let mut color_dots = div().flex().items_center().gap(px(7.0));
    for (i, &(hex, rgba_val)) in SUB_COLORS.iter().enumerate() {
        let active = ctrl.settings.av.subtitle_color_hex.eq_ignore_ascii_case(hex);
        let dot_id = SharedString::from(format!("sub-color-dot-{i}"));
        let mut dot = div()
            .id(dot_id)
            .w(px(18.0))
            .h(px(18.0))
            .rounded(px(999.0))
            .bg(rgba(rgba_val))
            .border_2()
            .border_color(if active {
                rgba(0xffffffff)
            } else {
                rgba(0x00000044)
            });
        if can_style {
            dot = dot.cursor_pointer().on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.settings.av.subtitle_color_hex = hex.to_string();
                    this.ctrl.apply_engine_smart_policy();
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            );
        } else {
            dot = dot.opacity(0.38);
        }
        color_dots = color_dots.child(dot);
    }

    let font_idx: u8 = match ctrl.settings.av.subtitle_font_preset.as_str() {
        "hei" => 1,
        "kai" => 2,
        "song" => 3,
        "mono" => 4,
        _ => 0,
    };

    let mut adj = div()
        .id("sub-tune-scroll")
        .max_h(px(max_body_h))
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(7.0));

    if let Some(notice) = caps.notice_zh {
        adj = adj.child(
            div()
                .p(px(7.0))
                .rounded(px(7.0))
                .border_1()
                .border_color(tokens.accent_hdr_border)
                .bg(tokens.accent_hdr_bg)
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(notice),
        );
    }

    adj = adj
        .child(sub_row(
            "字幕字体",
            !can_style,
            pill_group(
                "sub-font-seg",
                &[(0u8, "优选"), (1, "黑体"), (2, "楷体"), (3, "宋体"), (4, "等宽")],
                font_idx,
                tokens,
                cx.listener(move |this, &idx, _, cx| {
                    if !can_style {
                        return;
                    }
                    this.ctrl.settings.av.subtitle_font_preset = match idx {
                        1 => "hei",
                        2 => "kai",
                        3 => "song",
                        4 => "mono",
                        _ => "default",
                    }
                    .into();
                    this.ctrl.apply_engine_smart_policy();
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(sub_row(
            "字号大小",
            !can_style,
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(clickable_slider_bar(
                    "sub-size-slider",
                    sz_ratio,
                    Some(120.0),
                    false,
                    tokens,
                    cx.listener(move |this, &r: &f32, _, cx| {
                        if !can_style {
                            return;
                        }
                        let s = (15.0 + r * 15.0).round() as u8;
                        this.ctrl.settings.av.subtitle_font_size_px = s.clamp(15, 30);
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .w(px(36.0))
                        .text_right()
                        .text_size(px(12.0))
                        .text_color(tokens.fg_primary)
                        .child(format!("{cur_sz}px")),
                )
                .into_any_element(),
            tokens,
        ))
        .child(sub_row(
            "颜色与描边",
            !can_style,
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(color_dots)
                .child(toggle_switch(
                    "sub-stroke-sw",
                    ctrl.settings.av.subtitle_stroke,
                    !can_style,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.subtitle_stroke =
                            !this.ctrl.settings.av.subtitle_stroke;
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(sub_row(
            "覆盖 ASS 特效",
            !caps.can_toggle_ass_override,
            toggle_switch(
                "sub-ass-override",
                ctrl.snapshot.ass_override,
                !caps.can_toggle_ass_override,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.snapshot.ass_override = !this.ctrl.snapshot.ass_override;
                    let val = if this.ctrl.snapshot.ass_override {
                        "force"
                    } else {
                        "no"
                    };
                    let _ = this.ctrl.engine.set_property_str("sub-ass-override", val);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(sub_row(
            "位置",
            false,
            pill_group(
                "sub-pos-seg",
                &[(false, "底部"), (true, "顶部")],
                ctrl.sub_top_position,
                tokens,
                cx.listener(|this, &top, _, cx| {
                    this.ctrl.sub_top_position = top;
                    let pos = if top { "12" } else { "100" };
                    let _ = this.ctrl.engine.set_property_str("sub-pos", pos);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(sub_row(
            "字幕延迟",
            false,
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(secondary_button(
                    "sub-delay-dec",
                    "-0.5s",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.sub_delay_ms -= 500;
                        let s = this.ctrl.snapshot.sub_delay_ms as f64 / 1000.0;
                        let _ = this.ctrl.engine.set_property_str("sub-delay", &format!("{s:.2}"));
                        cx.notify();
                    }),
                ))
                .child(
                    div()
                        .id("sub-delay-reset")
                        .w(px(48.0))
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .text_center()
                        .text_size(px(12.0))
                        .text_color(if ctrl.snapshot.sub_delay_ms != 0 {
                            tokens.accent_hdr
                        } else {
                            tokens.fg_primary
                        })
                        .when(ctrl.snapshot.sub_delay_ms != 0, |d| {
                            d.cursor_pointer()
                                .hover(|s| s.bg(tokens.control_fill))
                                .active(|s| s.bg(tokens.row_pressed))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.ctrl.snapshot.sub_delay_ms = 0;
                                        let _ = this.ctrl.engine.set_property_str("sub-delay", "0.00");
                                        this.ctrl.show_hud("字幕延迟已归零", None, false);
                                        cx.notify();
                                    }),
                                )
                        })
                        .child(format!("{delay_s:+.1}s")),
                )
                .child(secondary_button(
                    "sub-delay-inc",
                    "+0.5s",
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.snapshot.sub_delay_ms += 500;
                        let s = this.ctrl.snapshot.sub_delay_ms as f64 / 1000.0;
                        let _ = this.ctrl.engine.set_property_str("sub-delay", &format!("{s:.2}"));
                        cx.notify();
                    }),
                ))
                .into_any_element(),
            tokens,
        ))
        .child(sub_row(
            "样式重置",
            false,
            secondary_button(
                "sub-reset-btn",
                "恢复默认",
                tokens,
                false,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.settings.av.subtitle_font_preset = "default".into();
                    this.ctrl.settings.av.subtitle_font_size_px = 20;
                    this.ctrl.settings.av.subtitle_color_hex = "#F8FAFC".into();
                    this.ctrl.settings.av.subtitle_stroke = true;
                    this.ctrl.snapshot.ass_override = false;
                    this.ctrl.snapshot.sub_delay_ms = 0;
                    this.ctrl.sub_top_position = false;
                    let _ = this.ctrl.engine.set_property_str("sub-ass-override", "no");
                    let _ = this.ctrl.engine.set_property_str("sub-delay", "0.00");
                    let _ = this.ctrl.engine.set_property_str("sub-pos", "100");
                    this.ctrl.apply_engine_smart_policy();
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    this.ctrl.show_hud("字幕样式已恢复默认", None, false);
                    cx.notify();
                }),
            ),
            tokens,
        ));

    let scroll_adj = with_vertical_scrollbar("sub-tune-scrollbar", adj, &ctrl.scrolls.sub_tune, ctrl, cx);
    if ctrl.popover_tab_switch_seq > 0 {
        animate_pane_reveal(
            SharedString::from(format!("sub-pane-tune-{}", ctrl.popover_tab_switch_seq)),
            div().child(scroll_adj),
        )
    } else {
        div().child(scroll_adj).into_any_element()
    }
}

pub fn sub_row(
    label: &'static str,
    dim_label: bool,
    control: AnyElement,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    let col = if dim_label { tokens.fg_muted } else { tokens.fg_secondary };
    div()
        .w_full().py(px(4.0)).border_b_1().border_color(tokens.row_divider)
        .flex().items_center().justify_between()
        .child(div().text_size(px(12.0)).text_color(col).child(label))
        .child(control)
        .into_any_element()
}

pub fn dashed_add_btn(
    id: &'static str,
    label: &'static str,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id).w_full().h(px(30.0)).rounded(px(8.0))
        .border_1().border_color(tokens.border_glass).bg(rgba(0xffffff08))
        .flex().items_center().justify_center()
        .text_size(px(12.0)).text_color(tokens.fg_secondary).cursor_pointer()
        .hover(|s| s.bg(tokens.control_hover).text_color(tokens.fg_primary))
        .active(|s| {
            s.bg(tokens.control_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, on_click)
        .child(label)
        .into_any_element()
}
