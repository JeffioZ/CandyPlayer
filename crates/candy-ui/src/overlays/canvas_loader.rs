//! Lightweight Centered Media Loader Pill (`>= 420ms` minimum display duration preventing 1-frame flicker).

use crate::app_shell::PlayerShell;
use crate::components::motion::{elevated_popover_shadow, is_reduced_motion, motion_duration};
use crate::components::spinner::{SpinnerSize, spinner_arc};
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, Styled, Window, div,
    ease_out_quint, px,
};

pub fn render_canvas_loader(shell: &mut PlayerShell, window: &mut Window) -> Option<AnyElement> {
    if shell.ctrl.snapshot.mini_audio_mode || !shell.ctrl.loading_latch.is_visible() {
        return None;
    }
    window.request_animation_frame();
    let tokens = shell.ctrl.tokens();
    let label = if shell.ctrl.snapshot.loading_subtitle.is_empty() {
        shell.ctrl.i18n.tr("loading_default").to_string()
    } else {
        shell.ctrl.snapshot.loading_subtitle.clone()
    };

    Some(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .h(px(34.0))
                    .max_w(px(320.0))
                    .pl(px(11.0))
                    .pr(px(14.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l2_popover)
                    .shadow(elevated_popover_shadow())
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(spinner_arc("canvas-loader-spinner", SpinnerSize::Small13, tokens))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(tokens.fg_primary)
                            .child(label),
                    )
                    .with_animation(
                        "canvas-loader-fade-in",
                        Animation::new(motion_duration(145)).with_easing(ease_out_quint()),
                        |el, t| {
                            if is_reduced_motion() {
                                el.opacity(t)
                            } else {
                                el.opacity(t).mt(px(-4.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .into_any_element(),
    )
}
