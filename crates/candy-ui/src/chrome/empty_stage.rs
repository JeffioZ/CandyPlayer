//! Empty-stage welcome screen with CandyTick `CadenceAuraController` (100% static frame 1, `840ms` squircle waves, `0fps` standby)
//! and pill-shaped split `打开文件 ▾` combo menu aligned 1:1 with `proto/styles.css`.

use crate::app_shell::PlayerShell;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::components::tooltip::kbd_badge;
use crate::controller::ActivePopover;
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, ImageSource, InteractiveElement,
    IntoElement, MouseButton, ParentElement, ScrollEvent, StatefulInteractiveElement, Styled,
    Window, deferred, div, ease_out_quint, hsla, img, point, px, rgba,
};

pub fn render_empty_stage(
    shell: &mut PlayerShell,
    window: &mut Window,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let tokens = shell.ctrl.tokens();
    let reduced = crate::components::motion::is_reduced_motion();
    let (cadence_image, anim_active) = shell.ctrl.cadence.render_frame();

    // Wake VSync & mark view dirty ONLY while CadenceAura pulse/ripples/press are active -> strict 0fps standby at rest!
    // During the initial 180ms settle delay, schedule a single timer wakeup instead of spinning at 120Hz.
    if let Some((wait, should_spawn)) = shell.ctrl.cadence.pending_intro_delay() {
        if should_spawn {
            cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(wait + std::time::Duration::from_millis(4))
                    .await;
                let _ = weak.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    } else if anim_active {
        cx.on_next_frame(window, |_, _, cx| cx.notify());
    }

    let sub_copy = shell.ctrl.i18n.tr("empty_sub").to_string();
    let open_label = shell.ctrl.i18n.tr("open_file").to_string();
    let split_open = shell.ctrl.active_popover == Some(ActivePopover::OpenSplitMenu);

    // Continuous height-driven adaptation (zero timers, 0fps standby) so resizing between
    // standard windows and the 480x270 mini corner window (docs/DESIGN.md §7) glides smoothly
    // without hard layout jumps or CTA collision with the bottom control bar.
    let win_h = f32::from(window.viewport_size().height);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let t_all = ((win_h - 270.0) / 160.0).clamp(0.0, 1.0);
    let t_scale = ((win_h - 270.0) / 80.0).clamp(0.0, 1.0);
    let t_pad = ((win_h - 340.0) / 90.0).clamp(0.0, 1.0);
    let t_sub = ((win_h - 355.0) / 35.0).clamp(0.0, 1.0);

    let icon_scale = lerp(0.70, 1.0, t_scale);
    let logo_img = 168.0 * icon_scale;
    let logo_pad = lerp(0.0, 6.0, t_scale) + lerp(0.0, 14.0, t_pad);
    let logo_box = 80.0 * icon_scale + logo_pad * 2.0;
    let logo_offset = (logo_box - logo_img) * 0.5;

    let title_size = lerp(15.0, 18.0, t_all);
    let cta_h = lerp(34.0, 38.0, t_all);
    let cta_mt = lerp(8.0, 10.0, t_all);
    let cta_pl = lerp(16.0, 20.0, t_all);
    let cta_pr = lerp(13.0, 16.0, t_all);

    // Estimate vertical hero height inside the [40px top, 92px bottom] chrome safe area
    // to decide whether the split dropdown should flip upward to avoid bottom-edge clipping.
    let est_title_h = title_size * 1.33;
    let est_sub_h = if t_sub > 0.01 { 22.0 * t_sub } else { 0.0 };
    let est_content_h = logo_box + 4.0 + est_title_h + est_sub_h + cta_mt + cta_h;
    let safe_h = (win_h - 132.0).max(0.0);
    let space_below_cta = 92.0 + (safe_h - est_content_h).max(0.0) * 0.5;
    let flip_dropdown_up = space_below_cta < 129.0;

    // 80x80 static hit area + symmetric optical margin; unclipped vector canvas centered inside `logo_box`!
    let mut logo_stage = div()
        .id("empty-v3b-cadence-logo")
        .w(px(logo_box))
        .h(px(logo_box))
        .flex_shrink_0()
        .relative();
    if !reduced {
        logo_stage = logo_stage
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.cadence.set_pressed(true);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.ctrl.cadence.is_pressed() {
                        this.ctrl.cadence.set_pressed(false);
                        this.ctrl.cadence.trigger_tap();
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.ctrl.cadence.is_pressed() {
                        this.ctrl.cadence.set_pressed(false);
                        cx.notify();
                    }
                }),
            );
    }
    let logo_stage = logo_stage.child(
        img(ImageSource::Render(cadence_image))
            .absolute()
            .left(px(logo_offset))
            .top(px(logo_offset))
            .w(px(logo_img))
            .h(px(logo_img)),
    );

    let split_shadow = vec![BoxShadow {
        color: hsla(0.0, 0.0, 0.0, 0.44),
        offset: point(px(0.0), px(8.0)),
        blur_radius: px(22.0),
        spread_radius: px(0.0),
        inset: false,
    }];

    let mut split_wrap = div()
        .mt(px(cta_mt))
        .relative()
        .flex()
        .items_center()
        .rounded(px(999.0))
        .bg(tokens.accent_primary)
        .shadow(split_shadow)
        .child(
            div()
                .id("empty-open-main-btn")
                .h(px(cta_h))
                .pl(px(cta_pl))
                .pr(px(cta_pr))
                .rounded_l(px(999.0))
                .text_color(tokens.fg_inverse)
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(tokens.accent_primary_hover))
                .active(|s| {
                    s.bg(tokens.accent_primary_active)
                        .shadow(crate::components::motion::pressed_inset_shadow())
                        .pt(px(1.0))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.open_files_async(cx);
                    cx.notify();
                }))
                .child(render_icon(IconKind::Plus, 14.0, tokens.fg_inverse))
                .child(open_label),
        )
        .child(div().w(px(1.0)).h(px(cta_h)).bg(rgba(0x0a0c1026)))
        .child(
            div()
                .id("empty-open-caret-btn")
                .h(px(cta_h))
                .pl(px(10.0))
                .pr(px(13.0))
                .rounded_r(px(999.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(tokens.accent_primary_hover))
                .active(|s| {
                    s.bg(tokens.accent_primary_active)
                        .shadow(crate::components::motion::pressed_inset_shadow())
                        .pt(px(1.0))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.ctrl.toggle_popover(ActivePopover::OpenSplitMenu);
                    cx.notify();
                }))
                .child(
                    gpui::svg()
                        .data(crate::components::svg_icon::icon_svg_bytes(
                            IconKind::ChevronDown,
                        ))
                        .size(px(13.0))
                        .text_color(tokens.fg_inverse)
                        .with_spring(
                            "empty-open-caret-rot",
                            crate::components::motion::snappy_spring(if split_open {
                                std::f32::consts::PI
                            } else {
                                0.0
                            }),
                            |el, rad| {
                                el.with_transformation(gpui::Transformation::rotate(
                                    gpui::radians(rad),
                                ))
                            },
                        ),
                ),
        );

    if split_open {
        let lbl_folder = shell.ctrl.i18n.tr("open_folder").to_string();
        let lbl_url = shell.ctrl.i18n.tr("open_url_nas").to_string();
        let lbl_disc = shell.ctrl.i18n.tr("open_disc").to_string();

        let dropdown = div()
            .id("open-split-dropdown")
            .w(px(184.0))
            .flex_shrink_0()
            .p(px(5.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(tokens.border_glass)
            .bg(tokens.l3_modal)
            .shadow(vec![BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.65),
                offset: point(px(0.0), px(18.0)),
                blur_radius: px(44.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .flex()
            .flex_col()
            .gap(px(2.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_: &ScrollEvent, _, cx| cx.stop_propagation())
            .child(menu_item_row(
                "split-open-folder",
                lbl_folder,
                None,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_active_popover();
                    this.open_folder_async(cx);
                    cx.notify();
                }),
            ))
            .child(menu_item_row(
                "split-open-url",
                lbl_url,
                Some(if cfg!(target_os = "macos") { "Cmd+U" } else { "Ctrl+U" }),
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.toggle_popover(ActivePopover::OpenUrl);
                    cx.notify();
                }),
            ))
            .child(menu_item_row(
                "split-open-disc",
                lbl_disc,
                None,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.close_active_popover();
                    this.open_files_async(cx);
                    cx.notify();
                }),
            ));

        let dropdown_wrap = div()
            .absolute()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(dropdown)
            .with_animation(
                if flip_dropdown_up {
                    "open-split-pop-up"
                } else {
                    "open-split-pop-down"
                },
                Animation::new(crate::components::motion::motion_duration(160))
                    .with_easing(ease_out_quint()),
                move |el, t| {
                    let offset = if reduced {
                        cta_h + 8.0
                    } else {
                        cta_h + 4.0 + 4.0 * t
                    };
                    let el = el.opacity(t);
                    if flip_dropdown_up {
                        el.bottom(px(offset))
                    } else {
                        el.top(px(offset))
                    }
                },
            );

        split_wrap = split_wrap.child(deferred(dropdown_wrap).with_priority(5));
    }

    div()
        .id("empty-stage-backdrop")
        .size_full()
        .bg(tokens.l0_stage)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .pt(px(40.0))
        .pb(px(92.0))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &gpui::MouseDownEvent, win, cx| {
                if this.ctrl.context_menu_pos.take().is_some()
                    || this.ctrl.close_active_popover()
                {
                    cx.notify();
                    return;
                }
                if ev.click_count == 2 {
                    this.ctrl.pending_window_drag = None;
                    this.toggle_host_fullscreen(win);
                    cx.notify();
                } else if !this.ctrl.is_fullscreen {
                    this.ctrl.pending_window_drag =
                        Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                }
            }),
        )
        .child(logo_stage)
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(title_size))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_primary)
                .child("CandyPlayer"),
        )
        .children((t_sub > 0.01).then(|| {
            div()
                .mt(px(4.0 * t_sub))
                .h(px(18.0 * t_sub))
                .overflow_hidden()
                .opacity(t_sub)
                .flex()
                .items_center()
                .text_size(px(13.0))
                .text_color(tokens.fg_secondary)
                .child(sub_copy)
        }))
        .child(split_wrap)
        .into_any_element()
}

fn menu_item_row(
    id: &'static str,
    label: String,
    shortcut: Option<&'static str>,
    tokens: crate::theme::tokens::ThemeTokens,
    on_click: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let mut row = div()
        .id(id)
        .w_full()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(12.0))
        .text_color(tokens.fg_primary)
        .cursor_pointer()
        .hover(|s| s.bg(tokens.control_hover))
        .active(|s| s.bg(tokens.row_pressed).pt(px(1.0)))
        .on_mouse_down(MouseButton::Left, on_click)
        .child(label);

    if let Some(kbd) = shortcut {
        row = row.child(kbd_badge(kbd, tokens));
    }
    row.into_any_element()
}
