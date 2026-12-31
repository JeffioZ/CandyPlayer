//! Independent `376px` Video Tuning popover (`[ 画面 | 色彩 ]`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{
    animate_pane_reveal, compute_control_popover_left, present_anchored_bottom_popover,
};
use crate::components::pill_group::{pill_group, pill_group_optional, pill_tabs_full};
use crate::components::popover_row::{
    popover_divider_row, popover_divider_row_last, popover_footer_bar,
};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::slider::tune_slider_row_with_reset;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::ActivePopover;
use candy_core::config::settings::OpenWindowBehavior;
use candy_core::state::{AspectRatio, EphemeralVideoTuning, FitMode, MediaKind, VideoMode};
use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, div, px, rgba,
};

pub fn render_video_popover(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Video);
    if shell.ctrl.active_popover != Some(ActivePopover::Video) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let tune = ctrl.snapshot.video_tuning;
    let color_tab = ctrl.video_popover_color_tab;
    let left_px = compute_control_popover_left(win_w, 376.0, 229.0);
    let body_h = (win_h - 230.0).clamp(210.0, 268.0);
    let anim_id = SharedString::from(if is_closing {
        format!("video-pop-exit-{}", ctrl.popover_seq)
    } else {
        format!("video-pop-{}", ctrl.popover_seq)
    });

    let rot_hint = if tune.rotation_deg == 0 && !tune.flip_h && !tune.flip_v {
        ctrl.i18n.tr("video_rot_default").to_string()
    } else {
        format!(
            "{}°{}{}",
            tune.rotation_deg,
            if tune.flip_h { ctrl.i18n.tr("video_flip_h_tag") } else { "" },
            if tune.flip_v { ctrl.i18n.tr("video_flip_v_tag") } else { "" }
        )
    };

    let transform_group = div()
        .w(px(216.0))
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(transform_btn(
            "vid-rot-ccw",
            IconKind::RotateCcw,
            tune.rotation_deg == 270,
            tokens,
            cx.listener(|this, _, _, cx| {
                let next = (this.ctrl.snapshot.video_tuning.rotation_deg + 270) % 360;
                this.ctrl.snapshot.video_tuning.rotation_deg = next;
                let deg_s = next.to_string();
                let _ = this.ctrl.engine.set_property_str("video-rotate", &deg_s);
                let msg = this.ctrl.i18n.tr_fmt("hud_rotate_ccw_fmt", &[("deg", &deg_s)]);
                this.ctrl.show_hud(msg, None, false);
                cx.notify();
            }),
        ))
        .child(transform_btn(
            "vid-rot-cw",
            IconKind::RotateCw,
            tune.rotation_deg == 90 || tune.rotation_deg == 180,
            tokens,
            cx.listener(|this, _, _, cx| {
                let next = (this.ctrl.snapshot.video_tuning.rotation_deg + 90) % 360;
                this.ctrl.snapshot.video_tuning.rotation_deg = next;
                let deg_s = next.to_string();
                let _ = this.ctrl.engine.set_property_str("video-rotate", &deg_s);
                let msg = this.ctrl.i18n.tr_fmt("hud_rotate_cw_fmt", &[("deg", &deg_s)]);
                this.ctrl.show_hud(msg, None, false);
                cx.notify();
            }),
        ))
        .child(div().w(px(1.0)).h(px(14.0)).bg(tokens.border_subtle))
        .child(transform_btn(
            "vid-flip-h",
            IconKind::FlipH,
            tune.flip_h,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.flip_h = !this.ctrl.snapshot.video_tuning.flip_h;
                sync_flip_vf(this);
                cx.notify();
            }),
        ))
        .child(transform_btn(
            "vid-flip-v",
            IconKind::FlipV,
            tune.flip_v,
            tokens,
            cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.flip_v = !this.ctrl.snapshot.video_tuning.flip_v;
                sync_flip_vf(this);
                cx.notify();
            }),
        ))
        .into_any_element();

    let picture_pane = div()
        .id("video-picture-scroll")
        .max_h(px(body_h))
        .pr(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(popover_divider_row(
            ctrl.i18n.tr("video_scene"),
            false,
            pill_group(
                "vid-scene-seg",
                &[
                    (VideoMode::Original, ctrl.i18n.tr("video_scene_original")),
                    (VideoMode::Cinema, ctrl.i18n.tr("video_scene_cinema")),
                    (VideoMode::Anime4K, ctrl.i18n.tr("video_scene_anime4k")),
                ],
                ctrl.snapshot.video_mode,
                tokens,
                cx.listener(|this, &mode, _, cx| {
                    this.ctrl.snapshot.video_mode = mode;
                    this.ctrl.apply_engine_smart_policy();
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("video_aspect"),
            false,
            pill_group(
                "vid-aspect-seg",
                &[
                    (AspectRatio::Original, ctrl.i18n.tr("opt_original")),
                    (AspectRatio::W16H9, "16:9"),
                    (AspectRatio::W21H9, "21:9"),
                    (AspectRatio::W4H3, "4:3"),
                ],
                ctrl.snapshot.aspect_ratio,
                tokens,
                cx.listener(|this, &ar, _, cx| {
                    this.ctrl.snapshot.aspect_ratio = ar;
                    let val = match ar {
                        AspectRatio::Original => "-1",
                        AspectRatio::W16H9 => "16:9",
                        AspectRatio::W21H9 => "21:9",
                        AspectRatio::W4H3 => "4:3",
                    };
                    let _ = this.ctrl.engine.set_property_str("video-aspect-override", val);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("video_fill"),
            false,
            pill_group(
                "vid-fit-seg",
                &[
                    (FitMode::Contain, ctrl.i18n.tr("video_fill_contain")),
                    (FitMode::Cover, ctrl.i18n.tr("video_fill_cover")),
                    (FitMode::Fill, ctrl.i18n.tr("video_fill_stretch")),
                ],
                ctrl.snapshot.fit_mode,
                tokens,
                cx.listener(|this, &fit, _, cx| {
                    this.ctrl.snapshot.fit_mode = fit;
                    let panscan = if fit == FitMode::Cover { "1.0" } else { "0.0" };
                    let keep = if fit == FitMode::Fill { "no" } else { "yes" };
                    let _ = this.ctrl.engine.set_property_str("panscan", panscan);
                    let _ = this.ctrl.engine.set_property_str("keepaspect", keep);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("video_win_fit"),
            false,
            pill_group(
                "vid-open-win-mode",
                &[
                    (OpenWindowBehavior::KeepWindow, ctrl.i18n.tr("video_win_keep")),
                    (OpenWindowBehavior::FitVideo, ctrl.i18n.tr("video_win_video")),
                    (OpenWindowBehavior::FitAspect, ctrl.i18n.tr("video_win_aspect")),
                ],
                ctrl.settings.general.open_window_behavior,
                tokens,
                cx.listener(|this, &b, _, cx| {
                    this.ctrl.settings.general.open_window_behavior = b;
                    if b != OpenWindowBehavior::KeepWindow
                        && this.ctrl.snapshot.media_kind == MediaKind::Video
                    {
                        this.ctrl.fit_video_pending = true;
                    }
                    let msg = match b {
                        OpenWindowBehavior::KeepWindow => this.ctrl.i18n.tr("hud_win_keep"),
                        OpenWindowBehavior::FitVideo => this.ctrl.i18n.tr("hud_win_video"),
                        OpenWindowBehavior::FitAspect => this.ctrl.i18n.tr("hud_win_aspect"),
                    }
                    .to_string();
                    this.ctrl.show_hud(msg, None, false);
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row(
            ctrl.i18n.tr("window_size"),
            false,
            pill_group_optional(
                "vid-win-scale",
                &[(0u8, "0.5x"), (1u8, "1.0x"), (2u8, "1.5x"), (3u8, "2.0x")],
                ctrl.window_scale_preset,
                tokens,
                cx.listener(|this, &idx, win, cx| {
                    let scale = [0.5, 1.0, 1.5, 2.0][idx as usize];
                    this.apply_window_scale(scale, idx, win);
                    cx.notify();
                }),
            ),
            tokens,
        ))
        .child(popover_divider_row_last(ctrl.i18n.tr("video_transform"), false, transform_group, tokens));

    struct ColorSliderSpec {
        id: &'static str,
        i18n_key: &'static str,
        mpv_prop: &'static str,
        val: i8,
        half_span: f32,
        is_deg: bool,
        field_mut: fn(&mut EphemeralVideoTuning) -> &mut i8,
    }
    let color_specs = [
        ColorSliderSpec { id: "vid-bright", i18n_key: "color_brightness", mpv_prop: "brightness", val: tune.brightness, half_span: 30.0, is_deg: false, field_mut: |t| &mut t.brightness },
        ColorSliderSpec { id: "vid-contrast", i18n_key: "color_contrast", mpv_prop: "contrast", val: tune.contrast, half_span: 30.0, is_deg: false, field_mut: |t| &mut t.contrast },
        ColorSliderSpec { id: "vid-sat", i18n_key: "color_saturation", mpv_prop: "saturation", val: tune.saturation, half_span: 40.0, is_deg: false, field_mut: |t| &mut t.saturation },
        ColorSliderSpec { id: "vid-hue", i18n_key: "color_hue", mpv_prop: "hue", val: tune.hue, half_span: 60.0, is_deg: true, field_mut: |t| &mut t.hue },
        ColorSliderSpec { id: "vid-gamma", i18n_key: "color_gamma", mpv_prop: "gamma", val: tune.gamma, half_span: 20.0, is_deg: false, field_mut: |t| &mut t.gamma },
    ];
    let mut color_pane = div()
        .id("video-color-scroll")
        .max_h(px(body_h))
        .pr(px(8.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .gap(px(8.0));
    for spec in color_specs {
        let full_span = spec.half_span * 2.0;
        let lim = spec.half_span as i8;
        let readout = if spec.is_deg {
            format!("{:+}°", spec.val)
        } else {
            format!("{:+}", spec.val)
        };
        let field_mut = spec.field_mut;
        let mpv_prop = spec.mpv_prop;
        let half_span = spec.half_span;
        color_pane = color_pane.child(tune_slider_row_with_reset(
            spec.id,
            ctrl.i18n.tr(spec.i18n_key),
            (f32::from(spec.val) + half_span) / full_span,
            readout,
            spec.val != 0,
            tokens,
            cx.listener(move |this, &r: &f32, _, cx| {
                let v = ((r * full_span - half_span).round() as i8).clamp(-lim, lim);
                *field_mut(&mut this.ctrl.snapshot.video_tuning) = v;
                let _ = this.ctrl.engine.set_property_str(mpv_prop, &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(move |this, _, _, cx| {
                *field_mut(&mut this.ctrl.snapshot.video_tuning) = 0;
                let _ = this.ctrl.engine.set_property_str(mpv_prop, "0");
                cx.notify();
            })),
        ));
    }

    let active_pane = if color_tab { color_pane } else { picture_pane };
    let scroll_area = with_vertical_scrollbar(
        "video-tune-scrollbar",
        active_pane,
        &ctrl.scrolls.video_tune,
        ctrl,
        cx,
    );
    let animated_body = if ctrl.popover_tab_switch_seq > 0 {
        animate_pane_reveal(
            SharedString::from(format!(
                "video-tab-pane-{}-{}",
                if color_tab { "color" } else { "pic" },
                ctrl.popover_tab_switch_seq
            )),
            div().child(scroll_area),
        )
    } else {
        div().child(scroll_area).into_any_element()
    };

    let color_modified = tune.brightness != 0
        || tune.contrast != 0
        || tune.saturation != 0
        || tune.hue != 0
        || tune.gamma != 0;
    let video_dirty = color_modified
        || ctrl.snapshot.video_mode != VideoMode::Original
        || ctrl.snapshot.aspect_ratio != AspectRatio::Original
        || ctrl.snapshot.fit_mode != FitMode::Contain
        || tune.rotation_deg != 0
        || tune.flip_h
        || tune.flip_v;
    let footer_hint = if color_tab {
        if color_modified {
            ctrl.i18n.tr("video_color_modified").to_string()
        } else {
            ctrl.i18n.tr("video_color_default").to_string()
        }
    } else {
        rot_hint
    };

    let footer = popover_footer_bar(
        footer_hint,
        Some(secondary_button(
            "video-reset-btn",
            ctrl.i18n.tr("action_reset_default"),
            tokens,
            false,
            !video_dirty,
            cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_mode = VideoMode::Original;
                this.ctrl.snapshot.aspect_ratio = AspectRatio::Original;
                this.ctrl.snapshot.fit_mode = FitMode::Contain;
                this.ctrl.snapshot.video_tuning = EphemeralVideoTuning::default();
                for (k, v) in [
                    ("video-rotate", "0"),
                    ("video-aspect-override", "-1"),
                    ("panscan", "0.0"),
                    ("keepaspect", "yes"),
                    ("brightness", "0"),
                    ("contrast", "0"),
                    ("saturation", "0"),
                    ("hue", "0"),
                    ("gamma", "0"),
                    ("vf", ""),
                ] {
                    let _ = this.ctrl.engine.set_property_str(k, v);
                }
                this.ctrl.apply_engine_smart_policy();
                let msg = this.ctrl.i18n.tr("hud_video_reset").to_string();
                this.ctrl.show_hud(msg, None, false);
                cx.notify();
            }),
        )),
        tokens,
    );

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        crate::components::popover_row::popover_card("video-popover", 376.0, tokens)
            .child(pill_tabs_full(
                "video-pop-tabs",
                &[
                    (false, ctrl.i18n.tr("video_tab_picture")),
                    (true, ctrl.i18n.tr("video_tab_color")),
                ],
                color_tab,
                tokens,
                cx.listener(|this, &tab, _, cx| {
                    if this.ctrl.video_popover_color_tab != tab {
                        this.ctrl.video_popover_color_tab = tab;
                        this.ctrl.popover_tab_switch_seq =
                            this.ctrl.popover_tab_switch_seq.wrapping_add(1);
                        this.ctrl
                            .scrolls
                            .video_tune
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
                    .child(animated_body),
            )
            .child(footer),
    ))
}

fn sync_flip_vf(shell: &mut PlayerShell) {
    let t = shell.ctrl.snapshot.video_tuning;
    let vf = match (t.flip_h, t.flip_v) {
        (true, true) => "hflip,vflip",
        (true, false) => "hflip",
        (false, true) => "vflip",
        (false, false) => "",
    };
    let _ = shell.ctrl.engine.set_property_str("vf", vf);
}

fn transform_btn(
    id: &'static str,
    icon: IconKind,
    active: bool,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_1()
        .h(px(24.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(if active {
            tokens.accent_hdr_border
        } else {
            rgba(0x00000000)
        })
        .bg(if active {
            tokens.accent_hdr_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(tokens.control_hover))
        .active(|s| {
            s.bg(tokens.control_pressed)
                .border_color(tokens.border_control_pressed)
                .shadow(crate::components::motion::pressed_inset_shadow())
                .pt(px(2.5))
        })
        .on_mouse_down(MouseButton::Left, on_click)
        .child(render_icon(
            icon,
            14.0,
            if active {
                tokens.accent_hdr
            } else {
                tokens.fg_secondary
            },
        ))
        .into_any_element()
}
