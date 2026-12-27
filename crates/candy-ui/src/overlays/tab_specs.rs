//! Left-Top locked-height (`420px`) real-time Pipeline & `libmediainfo` card with `H/W 硬解` & `HDR 直通` switches.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, secondary_button};
use crate::components::motion::animate_card_drop_state;
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::IconKind;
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

    let body = if !is_mi {
        let hw_label = if ctrl.snapshot.hwdec_active {
            "H/W 硬解"
        } else {
            "S/W 软解"
        };
        let hdr_label = if ctrl.snapshot.hdr_passthrough_active {
            "HDR 直通"
        } else {
            "SDR 映射"
        };

        div()
            .id("specs-runtime-scroll")
            .w_full()
            .h(px(280.0))
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(spec_kv("渲染内核", ctrl.engine.backend_name(), tokens))
                    .child(spec_kv("媒体文件", &ctrl.snapshot.filename, tokens))
                    .children(ctrl.snapshot.media_path.as_ref().map(|p| {
                        let reveal_path = p.clone();
                        let display = crate::controller::middle_elide_path(
                            &p.to_string_lossy(),
                            34,
                        );
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_muted)
                                    .child("文件位置"),
                            )
                            .child(
                                div()
                                    .id("specs-reveal-path-btn")
                                    .max_w(px(270.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.0))
                                    .text_color(tokens.accent_primary_hover)
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(tokens.accent_primary))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let _ = this
                                                .ctrl
                                                .platform
                                                .reveal_in_file_manager(&reveal_path);
                                            this.ctrl.show_hud("已在文件夹中显示", None, false);
                                            cx.notify();
                                        }),
                                    )
                                    .child(display),
                            )
                    }))
                    .child(spec_kv(
                        "帧率 / 码率",
                        &format!(
                            "{:.3} fps · {} kbps",
                            ctrl.snapshot.fps, ctrl.snapshot.video_bitrate_kbps
                        ),
                        tokens,
                    ))
                    .child(spec_kv(
                        "丢帧 / A-V 同步",
                        &format!(
                            "{} dropped · {:+.1} ms",
                            ctrl.snapshot.dropped_frames, ctrl.snapshot.av_sync_ms
                        ),
                        tokens,
                    ))
                    .child(spec_kv(
                        "色彩与认证",
                        &ctrl.snapshot.specs_anchor_label,
                        tokens,
                    )),
            )
            .child(
                div()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(tokens.border_subtle)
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
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.snapshot.hwdec_active =
                                        !this.ctrl.snapshot.hwdec_active;
                                    this.ctrl.apply_engine_smart_policy();
                                    let msg = if this.ctrl.snapshot.hwdec_active {
                                        "已切换为硬件解码"
                                    } else {
                                        "已切换为软件解码"
                                    };
                                    this.ctrl.show_hud(msg, None, !this.ctrl.snapshot.hwdec_active);
                                    cx.notify();
                                }),
                            ))
                            .child(secondary_button(
                                "specs-hdr-toggle",
                                hdr_label,
                                tokens,
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.snapshot.hdr_passthrough_active =
                                        !this.ctrl.snapshot.hdr_passthrough_active;
                                    this.ctrl.apply_engine_smart_policy();
                                    let msg = if this.ctrl.snapshot.hdr_passthrough_active {
                                        "已切换为 HDR 直通"
                                    } else {
                                        "已切换为 SDR 色调映射"
                                    };
                                    this.ctrl.show_hud(msg, None, false);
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
                    ),
            )
            .into_any_element()
    } else {
        // Locked identical 280px height so switching tabs never causes outer frame height jump!
        let mi_text = if ctrl.cached_mediainfo_text.trim().is_empty() {
            "暂无媒体规格信息".to_string()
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
            cx,
        );
        div()
            .w_full()
            .h(px(280.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .rounded(px(8.0))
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
                            .child("libmediainfo 异步解析"),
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
                            this.ctrl.show_hud("已复制 MediaInfo 规格文本", None, false);
                            cx.notify();
                        }),
                    )),
            )
            .into_any_element()
    };

    Some(animate_card_drop_state(
        if is_closing { "specs-card-exit" } else { "specs-card-drop" },
        58.0,
        is_closing,
        div()
            .id("tab-specs-card")
            .absolute()
            .top(px(58.0))
            .left(px(20.0))
            .w(px(420.0))
            .p(px(14.0))
            .rounded(px(12.0))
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
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(tokens.fg_primary)
                            .child(ctrl.i18n.tr("specs_title").to_string()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(pill_group(
                                "specs-tab-seg",
                                &[(false, "实时管线"), (true, "MediaInfo")],
                                is_mi,
                                tokens,
                                cx.listener(|this, &tab, _, cx| {
                                    this.ctrl.specs_mediainfo_tab = tab;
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
            .child(body),
    ))
}

fn spec_kv(
    k: &'static str,
    v: &str,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(tokens.fg_muted)
                .child(k),
        )
        .child(
            div()
                .max_w(px(270.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .child(v.to_string()),
        )
        .into_any_element()
}
