//! Compact Media Info & Pipeline card (`Tab` / titlebar badge): context-aware for Audio vs Video,
//! clean grouped sheet with clickable file location, zero wasted vertical space.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, secondary_button};
use crate::components::motion::{animate_card_drop_state, animate_pane_reveal};
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::IconKind;
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, ClipboardItem, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Styled, div, px,
};

pub fn render_specs_card(shell: &PlayerShell, cx: &mut Context<PlayerShell>) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_specs_closing();
    if !shell.ctrl.specs_card_open && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_mi = ctrl.specs_mediainfo_tab;
    let is_audio = ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode;

    let body = if !is_mi {
        let mut sheet = div()
            .w_full()
            .px(px(12.0))
            .py(px(4.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(tokens.border_subtle)
            .bg(tokens.pill_track)
            .flex()
            .flex_col()
            .child(spec_row("文件名称", &ctrl.snapshot.filename, true, tokens));

        if let Some(p) = ctrl.snapshot.media_path.as_ref() {
            let reveal_path = p.clone();
            let display = crate::controller::middle_elide_path(&p.to_string_lossy(), 32);
            sheet = sheet.child(
                div()
                    .w_full()
                    .h(px(30.0))
                    .border_b_1()
                    .border_color(tokens.row_divider)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(tokens.fg_muted)
                            .child("文件位置"),
                    )
                    .child(
                        div()
                            .id("specs-reveal-path-btn")
                            .max_w(px(250.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .text_color(tokens.accent_primary_hover)
                            .cursor_pointer()
                            .hover(|s| s.text_color(tokens.accent_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if this.ctrl.snapshot.origin == candy_core::state::MediaOrigin::Stream {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            reveal_path.to_string_lossy().into_owned(),
                                        ));
                                        this.ctrl.show_hud("已复制流地址", None, false);
                                    } else if this
                                        .ctrl
                                        .platform
                                        .reveal_in_file_manager(&reveal_path)
                                        .is_ok()
                                    {
                                        this.ctrl.show_hud("已在文件夹中显示", None, false);
                                    } else {
                                        this.ctrl
                                            .show_hud("无法打开文件所在目录", None, true);
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(display),
                    ),
            );
        }

        if is_audio {
            let ext = ctrl
                .snapshot
                .media_path
                .as_ref()
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
                .unwrap_or("AUDIO");
            let audio_spec = ctrl
                .current_audio_meta
                .as_ref()
                .map(|m| m.short_spec_badge(ext))
                .unwrap_or_else(|| ext.to_ascii_uppercase());
            let output_chain = if ctrl.settings.av.exclusive_bit_perfect {
                "Bit-Perfect 独占直出"
            } else if ctrl.settings.av.replay_gain {
                "SoX 64-bit · ReplayGain"
            } else {
                "SoX 64-bit 浮点混音"
            };
            sheet = sheet
                .child(spec_row("音频格式", &audio_spec, true, tokens))
                .child(spec_row("输出链路", output_chain, true, tokens))
                .child(spec_row("播放引擎", ctrl.engine.backend_name(), false, tokens));
        } else {
            let (vw, vh) = ctrl.video_source_size;
            let video_line = if vw > 0 && vh > 0 {
                format!(
                    "{vw}×{vh} · {:.3} fps · {} kbps",
                    ctrl.snapshot.fps, ctrl.snapshot.video_bitrate_kbps
                )
            } else {
                format!(
                    "{:.3} fps · {} kbps",
                    ctrl.snapshot.fps, ctrl.snapshot.video_bitrate_kbps
                )
            };
            let sync_line = format!(
                "{:+.1} ms · {} 丢帧",
                ctrl.snapshot.av_sync_ms, ctrl.snapshot.dropped_frames
            );
            sheet = sheet
                .child(spec_row("视频规格", &video_line, true, tokens))
                .child(spec_row("同步与丢帧", &sync_line, true, tokens))
                .child(spec_row(
                    "色彩与引擎",
                    &format!("{} · {}", ctrl.snapshot.specs_anchor_label, ctrl.engine.backend_name()),
                    false,
                    tokens,
                ));
        }

        let footer = if is_audio {
            let reveal_opt = ctrl.snapshot.media_path.clone();
            div()
                .pt(px(2.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded(px(999.0))
                                .bg(tokens.accent_ok),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(tokens.fg_secondary)
                                .child(ctrl.snapshot.specs_anchor_label.clone()),
                        ),
                )
                .children(reveal_opt.map(|p| {
                    secondary_button(
                        "specs-open-folder-btn",
                        "打开所在位置",
                        tokens,
                        false,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            let _ = this.ctrl.platform.reveal_in_file_manager(&p);
                            this.ctrl.show_hud("已在文件夹中显示", None, false);
                            cx.notify();
                        }),
                    )
                }))
                .into_any_element()
        } else {
            let hw_label = if ctrl.snapshot.hwdec_active {
                "H/W 硬解"
            } else {
                "S/W 软解"
            };
            let effective_hdr = ctrl.effective_hdr_passthrough();
            let hdr_label = if effective_hdr {
                "HDR 直通"
            } else {
                "SDR 映射"
            };
            div()
                .pt(px(2.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(secondary_button(
                            "specs-hw-toggle",
                            hw_label,
                            tokens,
                            !ctrl.snapshot.hwdec_active,
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.ctrl.snapshot.hwdec_active = !this.ctrl.snapshot.hwdec_active;
                                this.ctrl.apply_engine_smart_policy();
                                let msg = if this.ctrl.snapshot.hwdec_active {
                                    "已切换为硬件解码"
                                } else {
                                    "已切换为软件解码"
                                };
                                this.ctrl
                                    .show_hud(msg, None, !this.ctrl.snapshot.hwdec_active);
                                cx.notify();
                            }),
                        ))
                        .child(secondary_button(
                            "specs-hdr-toggle",
                            hdr_label,
                            tokens,
                            !effective_hdr && ctrl.snapshot.certification.is_hdr_active,
                            false,
                            cx.listener(|this, _, _, cx| {
                                let hdr_ready = this.ctrl.refresh_display_hdr_state();
                                let (msg, warn) = if !hdr_ready {
                                    this.ctrl.apply_engine_smart_policy();
                                    ("当前显示器未开启系统 HDR，已保持 SDR 色调映射", true)
                                } else {
                                    this.ctrl.snapshot.hdr_passthrough_active =
                                        !this.ctrl.snapshot.hdr_passthrough_active;
                                    this.ctrl.apply_engine_smart_policy();
                                    if this.ctrl.snapshot.hdr_passthrough_active {
                                        ("已切换为 HDR 直通", false)
                                    } else {
                                        ("已切换为 SDR 色调映射", false)
                                    }
                                };
                                this.ctrl.show_hud(msg, None, warn);
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(if ctrl.snapshot.dropped_frames == 0 {
                            tokens.accent_ok
                        } else {
                            tokens.accent_hdr
                        })
                        .child(if ctrl.snapshot.dropped_frames == 0 {
                            "0 丢帧".to_string()
                        } else {
                            format!("{} 丢帧", ctrl.snapshot.dropped_frames)
                        }),
                )
                .into_any_element()
        };

        div()
            .w_full()
            .h(px(216.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(10.0))
            .child(sheet)
            .child(footer)
            .into_any_element()
    } else {
        let mi_text = if ctrl.cached_mediainfo_text.trim().is_empty() {
            "暂无详细媒体信息".to_string()
        } else {
            ctrl.cached_mediainfo_text.clone()
        };
        let scroll_box = with_vertical_scrollbar(
            "specs-mi-scrollbar",
            div()
                .id("specs-mediainfo-scroll")
                .size_full()
                .p(px(10.0))
                .pr(px(14.0))
                .font_family(crate::theme::tokens::mono_font_family())
                .text_size(px(11.0))
                .text_color(tokens.fg_secondary)
                .child(mi_text),
            &ctrl.scrolls.specs_mi,
            ctrl,
            cx,
        );
        div()
            .w_full()
            .h(px(216.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(tokens.border_subtle)
                    .bg(tokens.pill_track)
                    .overflow_hidden()
                    .child(scroll_box),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(tokens.fg_muted)
                            .child("MediaInfo 完整参数"),
                    )
                    .child(secondary_button(
                        "specs-copy-mi-btn",
                        "复制文本",
                        tokens,
                        false,
                        ctrl.cached_mediainfo_text.is_empty(),
                        cx.listener(|this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                this.ctrl.cached_mediainfo_text.clone(),
                            ));
                            this.ctrl.show_hud("已复制媒体信息文本", None, false);
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    };

    Some(animate_card_drop_state(
        if is_closing {
            "specs-card-exit"
        } else {
            "specs-card-drop"
        },
        56.0,
        is_closing,
        div()
            .id("tab-specs-card")
            .absolute()
            .top(px(48.0))
            .left(px(18.0))
            .w(px(396.0))
            .px(px(14.0))
            .pt(px(10.0))
            .pb(px(14.0))
            .rounded(px(14.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l2_popover)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child("媒体信息"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(pill_group(
                                "specs-tab-seg",
                                &[(false, "概览"), (true, "MediaInfo")],
                                is_mi,
                                tokens,
                                cx.listener(|this, &tab, _, cx| {
                                    if this.ctrl.specs_mediainfo_tab != tab {
                                        this.ctrl.specs_mediainfo_tab = tab;
                                        this.ctrl.popover_tab_switch_seq =
                                            this.ctrl.popover_tab_switch_seq.wrapping_add(1);
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(icon_button(
                                "specs-close-btn",
                                IconKind::Close,
                                26.0,
                                13.0,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.close_specs_card();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .child(if shell.ctrl.popover_tab_switch_seq > 0 {
                animate_pane_reveal(
                    gpui::SharedString::from(format!(
                        "specs-pane-{}-{}",
                        if is_mi { "mi" } else { "overview" },
                        shell.ctrl.popover_tab_switch_seq
                    )),
                    div().w_full().child(body),
                )
            } else {
                div().w_full().child(body).into_any_element()
            }),
    ))
}

fn spec_row(
    k: &'static str,
    v: &str,
    has_divider: bool,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    let mut row = div()
        .w_full()
        .h(px(30.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(11.5))
                .text_color(tokens.fg_muted)
                .child(k),
        )
        .child(
            div()
                .max_w(px(250.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(11.5))
                .text_color(tokens.fg_primary)
                .child(v.to_string()),
        );
    if has_divider {
        row = row.border_b_1().border_color(tokens.row_divider);
    }
    row.into_any_element()
}
