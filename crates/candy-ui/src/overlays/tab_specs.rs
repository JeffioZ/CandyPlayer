//! Compact Media Info & Pipeline card (`Tab` / titlebar badge): context-aware for Audio vs Video,
//! clean grouped sheet with clickable file location, zero wasted vertical space.

use crate::app_shell::PlayerShell;
use crate::components::button::{icon_button, secondary_button};
use crate::components::motion::{animate_card_drop_state, animate_pane_reveal};
use crate::components::pill_group::pill_group;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::IconKind;
use crate::controller_ops::{
    format_audio_codec_badge, format_channel_layout_badge, format_video_codec_badge,
    is_hwdec_effectively_active,
};
use candy_core::state::MediaKind;
use gpui::{
    AnyElement, ClipboardItem, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, div, px,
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
            .child(spec_row(
                ctrl.i18n.tr("spec_filename"),
                &ctrl.snapshot.filename,
                true,
                tokens,
            ));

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
                            .text_size(px(12.0))
                            .text_color(tokens.fg_muted)
                            .child(ctrl.i18n.tr("spec_location").to_string()),
                    )
                    .child(
                        div()
                            .id("specs-reveal-path-btn")
                            .flex_1()
                            .min_w(px(0.0))
                            .text_right()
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
                                    if this.ctrl.snapshot.origin == candy_core::state::MediaOrigin::Stream {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                            reveal_path.to_string_lossy().into_owned(),
                                        ));
                                        let msg = this.ctrl.i18n.tr("hud_copied_url").to_string();
                                        this.ctrl.show_hud(msg, None, false);
                                    } else if this
                                        .ctrl
                                        .platform
                                        .reveal_in_file_manager(&reveal_path)
                                        .is_ok()
                                    {
                                        let msg = this.ctrl.i18n.tr("hud_revealed_folder").to_string();
                                        this.ctrl.show_hud(msg, None, false);
                                    } else {
                                        let msg = this.ctrl.i18n.tr("hud_reveal_failed").to_string();
                                        this.ctrl.show_hud(msg, None, true);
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
                ctrl.i18n.tr("specs_chain_bit_perfect")
            } else if ctrl.settings.av.replay_gain {
                "SoX 64-bit · ReplayGain"
            } else {
                ctrl.i18n.tr("specs_chain_sox_float")
            };
            sheet = sheet
                .child(spec_row(ctrl.i18n.tr("spec_audio_fmt"), &audio_spec, true, tokens))
                .child(spec_row(ctrl.i18n.tr("spec_output_chain"), output_chain, true, tokens))
                .child(spec_row(
                    ctrl.i18n.tr("spec_engine"),
                    ctrl.engine.backend_name(),
                    false,
                    tokens,
                ));
        } else {
            let hw_effective = is_hwdec_effectively_active(
                &ctrl.snapshot.hwdec_current,
                ctrl.snapshot.hwdec_active,
            );
            let mut badges: Vec<(String, BadgeTone)> = Vec::with_capacity(5);
            badges.push((
                if hw_effective { "H/W" } else { "S/W" }.into(),
                if hw_effective {
                    BadgeTone::Ok
                } else {
                    BadgeTone::Neutral
                },
            ));
            if let Some(v) = format_video_codec_badge(&ctrl.snapshot.video_codec) {
                badges.push((v, BadgeTone::Neutral));
            }
            if let Some(hdr) = ctrl.snapshot.certification.video_badge.as_deref() {
                let short_hdr = if hdr.eq_ignore_ascii_case("DOLBY VISION") {
                    "DV"
                } else {
                    hdr
                };
                badges.push((
                    short_hdr.into(),
                    if ctrl.effective_hdr_passthrough() {
                        BadgeTone::Hdr
                    } else {
                        BadgeTone::Neutral
                    },
                ));
            }
            if let Some(a) = format_audio_codec_badge(&ctrl.snapshot.audio_codec) {
                badges.push((a, BadgeTone::Neutral));
            }
            if let Some(ch) = format_channel_layout_badge(ctrl.snapshot.audio_channels) {
                badges.push((ch, BadgeTone::Neutral));
            }

            let badge_strip = div()
                .w_full()
                .min_h(px(30.0))
                .py(px(5.0))
                .border_b_1()
                .border_color(tokens.row_divider)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .text_color(tokens.fg_muted)
                        .child(ctrl.i18n.tr("spec_codec").to_string()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .justify_end()
                        .gap(px(4.0))
                        .children(
                            badges
                                .into_iter()
                                .map(|(label, tone)| tech_badge(&label, tone, tokens)),
                        ),
                );

            let (vw, vh) = ctrl.video_source_size;
            let mut video_parts: Vec<String> = Vec::with_capacity(3);
            if vw > 0 && vh > 0 {
                video_parts.push(format!("{vw}×{vh}"));
            }
            if ctrl.snapshot.fps > 0.1 {
                video_parts.push(format!("{:.3} fps", ctrl.snapshot.fps));
            }
            if ctrl.snapshot.video_bitrate_kbps > 0 {
                video_parts.push(format!("{} kbps", ctrl.snapshot.video_bitrate_kbps));
            }
            let video_line = if video_parts.is_empty() {
                "—".to_string()
            } else {
                video_parts.join(" · ")
            };
            let sync_line = format!("{:+.1} ms", ctrl.snapshot.av_sync_ms);
            sheet = sheet
                .child(badge_strip)
                .child(spec_row(ctrl.i18n.tr("spec_video_fmt"), &video_line, true, tokens))
                .child(spec_row(ctrl.i18n.tr("spec_av_sync"), &sync_line, true, tokens))
                .child(spec_row(
                    ctrl.i18n.tr("spec_engine"),
                    ctrl.engine.backend_name(),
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
                        ctrl.i18n.tr("action_reveal_folder"),
                        tokens,
                        false,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            let _ = this.ctrl.platform.reveal_in_file_manager(&p);
                            let msg = this.ctrl.i18n.tr("hud_revealed_folder").to_string();
                            this.ctrl.show_hud(msg, None, false);
                            cx.notify();
                        }),
                    )
                }))
                .into_any_element()
        } else {
            let hw_effective = is_hwdec_effectively_active(
                &ctrl.snapshot.hwdec_current,
                ctrl.snapshot.hwdec_active,
            );
            let hw_label = if hw_effective {
                ctrl.i18n.tr("specs_hw_decode")
            } else {
                ctrl.i18n.tr("specs_sw_decode")
            };
            let is_hdr_source = ctrl.snapshot.certification.is_hdr_active;
            let effective_hdr = is_hdr_source && ctrl.effective_hdr_passthrough();
            let can_toggle_sdr_fix =
                cfg!(target_os = "windows") && !is_hdr_source && ctrl.display_hdr_enabled;
            let sdr_gamma_fix_active =
                can_toggle_sdr_fix && ctrl.settings.av.sdr_gamma_fix_on_hdr;
            let hdr_label = if !is_hdr_source {
                if sdr_gamma_fix_active {
                    ctrl.i18n.tr("specs_sdr_gamma_fix")
                } else {
                    ctrl.i18n.tr("specs_sdr_output")
                }
            } else if effective_hdr {
                ctrl.i18n.tr("specs_hdr_passthrough")
            } else {
                ctrl.i18n.tr("specs_sdr_tonemap")
            };
            let hdr_btn = if sdr_gamma_fix_active {
                div()
                    .id("specs-hdr-toggle")
                    .h(px(30.0))
                    .px(px(12.0))
                    .rounded(px(crate::theme::tokens::RADIUS_SM))
                    .border_1()
                    .border_color(tokens.selected_row_border)
                    .bg(tokens.selected_row_bg)
                    .text_color(tokens.accent_primary_hover)
                    .text_size(px(crate::theme::tokens::FONT_SM))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(tokens.control_hover))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.ctrl.settings.av.sdr_gamma_fix_on_hdr = false;
                        this.ctrl.refresh_display_hdr_state();
                        this.ctrl.apply_engine_smart_policy();
                        let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                        let msg = this.ctrl.i18n.tr("hud_sdr_default").to_string();
                        this.ctrl.show_hud(msg, None, false);
                        cx.notify();
                    }))
                    .child(hdr_label.to_string())
                    .into_any_element()
            } else {
                secondary_button(
                    "specs-hdr-toggle",
                    hdr_label,
                    tokens,
                    is_hdr_source && !effective_hdr,
                    !is_hdr_source && !can_toggle_sdr_fix,
                    cx.listener(|this, _, _, cx| {
                        if !this.ctrl.snapshot.certification.is_hdr_active {
                            this.ctrl.settings.av.sdr_gamma_fix_on_hdr =
                                !this.ctrl.settings.av.sdr_gamma_fix_on_hdr;
                            this.ctrl.refresh_display_hdr_state();
                            this.ctrl.apply_engine_smart_policy();
                            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                            let msg = if this.ctrl.settings.av.sdr_gamma_fix_on_hdr {
                                this.ctrl.i18n.tr("hud_sdr_gamma_on")
                            } else {
                                this.ctrl.i18n.tr("hud_sdr_default")
                            }
                            .to_string();
                            this.ctrl.show_hud(msg, None, false);
                            cx.notify();
                            return;
                        }
                        let hdr_ready = this.ctrl.refresh_display_hdr_state();
                        let (msg, warn) = if !hdr_ready {
                            this.ctrl.apply_engine_smart_policy();
                            (this.ctrl.i18n.tr("hud_hdr_no_display").to_string(), true)
                        } else {
                            this.ctrl.snapshot.hdr_passthrough_active =
                                !this.ctrl.snapshot.hdr_passthrough_active;
                            this.ctrl.apply_engine_smart_policy();
                            if this.ctrl.snapshot.hdr_passthrough_active {
                                (this.ctrl.i18n.tr("hud_hdr_passthrough").to_string(), false)
                            } else {
                                (this.ctrl.i18n.tr("hud_sdr_tonemap").to_string(), false)
                            }
                        };
                        this.ctrl.show_hud(msg, None, warn);
                        cx.notify();
                    }),
                )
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
                            !hw_effective,
                            false,
                            cx.listener(|this, _, _, cx| {
                                let effective_now = is_hwdec_effectively_active(
                                    &this.ctrl.snapshot.hwdec_current,
                                    this.ctrl.snapshot.hwdec_active,
                                );
                                if this.ctrl.snapshot.hwdec_active && !effective_now {
                                    let msg = this.ctrl.i18n.tr("hud_hwdec_unsupported").to_string();
                                    this.ctrl.show_hud(msg, None, true);
                                } else {
                                    this.ctrl.snapshot.hwdec_active =
                                        !this.ctrl.snapshot.hwdec_active;
                                    this.ctrl.apply_engine_smart_policy();
                                    let msg = if this.ctrl.snapshot.hwdec_active {
                                        this.ctrl.i18n.tr("hud_hwdec_on")
                                    } else {
                                        this.ctrl.i18n.tr("hud_swdec_on")
                                    }
                                    .to_string();
                                    this.ctrl
                                        .show_hud(msg, None, !this.ctrl.snapshot.hwdec_active);
                                }
                                cx.notify();
                            }),
                        ))
                        .child(hdr_btn),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(if ctrl.snapshot.dropped_frames == 0 {
                            tokens.accent_ok
                        } else {
                            tokens.accent_hdr
                        })
                        .child({
                            let n = ctrl.snapshot.dropped_frames.to_string();
                            ctrl.i18n.tr_fmt("specs_dropped_fmt", &[("n", &n)])
                        }),
                )
                .into_any_element()
        };

        div()
            .w_full()
            .h(px(244.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(10.0))
            .child(sheet)
            .child(footer)
            .into_any_element()
    } else {
        let mi_text = if ctrl.cached_mediainfo_text.trim().is_empty() {
            ctrl.i18n.tr("specs_details_empty").to_string()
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
            .h(px(244.0))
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
                            .child(ctrl.i18n.tr("specs_full_params").to_string()),
                    )
                    .child(secondary_button(
                        "specs-copy-mi-btn",
                        ctrl.i18n.tr("action_copy_text"),
                        tokens,
                        false,
                        ctrl.cached_mediainfo_text.is_empty(),
                        cx.listener(|this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                this.ctrl.cached_mediainfo_text.clone(),
                            ));
                            let msg = this.ctrl.i18n.tr("hud_copied_specs").to_string();
                            this.ctrl.show_hud(msg, None, false);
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
            .top(px(56.0))
            .left(px(18.0))
            .w(px(400.0))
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
            .child(
                div()
                    .pb(px(8.0))
                    .border_b_1()
                    .border_color(tokens.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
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
                                &[
                                    (false, ctrl.i18n.tr("specs_tab_overview")),
                                    (true, ctrl.i18n.tr("specs_tab_details")),
                                ],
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
                                28.0,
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

#[derive(Clone, Copy)]
enum BadgeTone {
    Neutral,
    Ok,
    Hdr,
}

fn tech_badge(
    label: &str,
    tone: BadgeTone,
    tokens: crate::theme::tokens::ThemeTokens,
) -> AnyElement {
    let (border_color, text_color, weight) = match tone {
        BadgeTone::Ok => (
            tokens.border_control,
            tokens.accent_ok,
            gpui::FontWeight::SEMIBOLD,
        ),
        BadgeTone::Hdr => (
            tokens.accent_hdr,
            tokens.accent_hdr,
            gpui::FontWeight::SEMIBOLD,
        ),
        BadgeTone::Neutral => (
            tokens.border_subtle,
            tokens.fg_secondary,
            gpui::FontWeight::MEDIUM,
        ),
    };
    div()
        .h(px(20.0))
        .px(px(6.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(border_color)
        .bg(tokens.control_fill)
        .flex()
        .items_center()
        .justify_center()
        .font_family(crate::theme::tokens::mono_font_family())
        .text_size(px(11.0))
        .font_weight(weight)
        .text_color(text_color)
        .child(label.to_string())
        .into_any_element()
}

fn spec_row(
    k: &str,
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
                .text_size(px(12.0))
                .text_color(tokens.fg_muted)
                .child(k.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_right()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(12.0))
                .text_color(tokens.fg_primary)
                .child(v.to_string()),
        );
    if has_divider {
        row = row.border_b_1().border_color(tokens.row_divider);
    }
    row.into_any_element()
}
