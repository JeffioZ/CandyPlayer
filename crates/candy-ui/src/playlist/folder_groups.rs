//! Folder grouping header for multi-folder queues (`打开文件夹` automatic categorization).

use crate::components::svg_icon::{IconKind, render_icon};
use crate::theme::tokens::ThemeTokens;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

pub fn render_folder_group_header(
    folder_name: &str,
    item_count: usize,
    tokens: ThemeTokens,
) -> AnyElement {
    let title = if folder_name.is_empty() {
        "未分组"
    } else {
        folder_name
    };

    div()
        .w_full()
        .mt(px(8.0))
        .mb(px(4.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(render_icon(IconKind::Folder, 13.0, tokens.fg_muted))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_secondary)
                        .child(title.to_string()),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(tokens.fg_muted)
                .child(format!("{item_count}")),
        )
        .into_any_element()
}
