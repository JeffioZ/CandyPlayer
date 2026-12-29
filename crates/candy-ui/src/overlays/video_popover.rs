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

    let color_pane = div()
        .id("video-color-scroll")
        .max_h(px(body_h))
        .pr(px(8.0))
        .py(px(4.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(tune_slider_row_with_reset(
            "vid-bright",
            ctrl.i18n.tr("color_brightness"),
            (f32::from(tune.brightness) + 30.0) / 60.0,
            format!("{:+}", tune.brightness),
            tune.brightness != 0,
            tokens,
            cx.listener(|this, &r: &f32, _, cx| {
                let v = ((r * 60.0 - 30.0).round() as i8).clamp(-30, 30);
                this.ctrl.snapshot.video_tuning.brightness = v;
                let _ = this.ctrl.engine.set_property_str("brightness", &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.brightness = 0;
                let _ = this.ctrl.engine.set_property_str("brightness", "0");
                cx.notify();
            })),
        ))
        .child(tune_slider_row_with_reset(
            "vid-contrast",
            ctrl.i18n.tr("color_contrast"),
            (f32::from(tune.contrast) + 30.0) / 60.0,
            format!("{:+}", tune.contrast),
            tune.contrast != 0,
            tokens,
            cx.listener(|this, &r: &f32, _, cx| {
                let v = ((r * 60.0 - 30.0).round() as i8).clamp(-30, 30);
                this.ctrl.snapshot.video_tuning.contrast = v;
                let _ = this.ctrl.engine.set_property_str("contrast", &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.contrast = 0;
                let _ = this.ctrl.engine.set_property_str("contrast", "0");
                cx.notify();
            })),
        ))
        .child(tune_slider_row_with_reset(
            "vid-sat",
            ctrl.i18n.tr("color_saturation"),
            (f32::from(tune.saturation) + 40.0) / 80.0,
            format!("{:+}", tune.saturation),
            tune.saturation != 0,
            tokens,
            cx.listener(|this, &r: &f32, _, cx| {
                let v = ((r * 80.0 - 40.0).round() as i8).clamp(-40, 40);
                this.ctrl.snapshot.video_tuning.saturation = v;
                let _ = this.ctrl.engine.set_property_str("saturation", &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.saturation = 0;
                let _ = this.ctrl.engine.set_property_str("saturation", "0");
                cx.notify();
            })),
        ))
        .child(tune_slider_row_with_reset(
            "vid-hue",
            ctrl.i18n.tr("color_hue"),
            (f32::from(tune.hue) + 60.0) / 120.0,
            format!("{:+}°", tune.hue),
            tune.hue != 0,
            tokens,
            cx.listener(|this, &r: &f32, _, cx| {
                let v = ((r * 120.0 - 60.0).round() as i8).clamp(-60, 60);
                this.ctrl.snapshot.video_tuning.hue = v;
                let _ = this.ctrl.engine.set_property_str("hue", &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.hue = 0;
                let _ = this.ctrl.engine.set_property_str("hue", "0");
                cx.notify();
            })),
        ))
        .child(tune_slider_row_with_reset(
            "vid-gamma",
            ctrl.i18n.tr("color_gamma"),
            (f32::from(tune.gamma) + 20.0) / 40.0,
            format!("{:+}", tune.gamma),
            tune.gamma != 0,
            tokens,
            cx.listener(|this, &r: &f32, _, cx| {
                let v = ((r * 40.0 - 20.0).round() as i8).clamp(-20, 20);
                this.ctrl.snapshot.video_tuning.gamma = v;
                let _ = this.ctrl.engine.set_property_str("gamma", &v.to_string());
                cx.notify();
            }),
            Some(cx.listener(|this, _, _, cx| {
                this.ctrl.snapshot.video_tuning.gamma = 0;
                let _ = this.ctrl.engine.set_property_str("gamma", "0");
                cx.notify();
            })),
        ));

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
        div()
            .id("video-popover")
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
