//! Centered Canvas Media Loader (`>= 420ms` minimum display duration preventing 1-frame flicker).

use crate::app_shell::PlayerShell;
use crate::components::spinner::{SpinnerSize, spinner_arc};
use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, px};

pub fn render_canvas_loader(shell: &mut PlayerShell, window: &mut Window) -> Option<AnyElement> {
    if !shell.ctrl.loading_latch.is_visible() {
        return None;
    }
    window.request_animation_frame();
    let tokens = shell.ctrl.tokens();
    let sub = if shell.ctrl.snapshot.loading_subtitle.is_empty() {
        "初始化零拷贝硬解管线".to_string()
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
                    .h(px(52.0))
                    .px(px(16.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(tokens.border_glass)
                    .bg(tokens.l2_popover)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(spinner_arc(SpinnerSize::Large26, tokens))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(tokens.fg_primary)
                                    .child("正在载入媒体…"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(tokens.fg_muted)
                                    .child(sub),
                            ),
                    ),
            )
            .into_any_element(),
    )
}
