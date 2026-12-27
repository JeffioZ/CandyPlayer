pub mod chapters_tab;
pub mod compact_row;
pub mod drawer;
pub mod folder_groups;
pub mod menus;
pub mod recent_groups;
pub mod thumb_row;

use crate::theme::tokens::ThemeTokens;
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};

/// Native GPUI drag-and-drop payload for single or multi-selected playlist reordering.
#[derive(Clone, Debug)]
pub struct DragPlaylistPayload {
    pub paths: Vec<String>,
    pub label: String,
}

/// Floating Mineral Cobalt capsule rendered under the cursor while dragging playlist items.
pub struct DragPlaylistGhost {
    pub label: String,
    pub tokens: ThemeTokens,
}

impl Render for DragPlaylistGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(260.0))
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(self.tokens.focus_ring)
            .bg(self.tokens.l3_modal)
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(px(12.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(self.tokens.fg_primary)
            .child(self.label.clone())
    }
}

/// Shared crisp `15x15` checkbox rendered in playlist multi-select mode.
pub fn playlist_checkbox(selected: bool, tokens: crate::theme::tokens::ThemeTokens) -> gpui::AnyElement {
    div()
        .w(px(15.0))
        .h(px(15.0))
        .flex_shrink_0()
        .rounded(px(4.0))
        .border_1()
        .border_color(if selected {
            tokens.accent_primary
        } else {
            tokens.border_control
        })
        .bg(if selected {
            tokens.accent_primary
        } else {
            tokens.pill_track
        })
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(tokens.fg_inverse)
        .child(if selected { "✓" } else { "" })
        .into_any_element()
}
