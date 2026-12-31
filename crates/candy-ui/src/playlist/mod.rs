pub mod chapters_tab;
pub mod compact_row;
pub mod drawer;
pub mod menus;
pub mod recent_groups;
pub mod thumb_row;

use crate::app_shell::PlayerShell;
use crate::theme::tokens::ThemeTokens;
use gpui::{
    AppContext as _, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Render, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    px, rgba,
};
use std::path::PathBuf;
use std::sync::Arc;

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
pub fn playlist_checkbox(selected: bool, tokens: ThemeTokens) -> gpui::AnyElement {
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

/// Shared interactive playlist row shell: selection/active border, hover/active states, overflow tooltip,
/// drag-and-drop reordering, click/multi-select handling, and right-click context menu.
#[allow(clippy::too_many_arguments)]
pub fn playlist_row_frame(
    row_id: SharedString,
    tip_anchor: SharedString,
    height_px: f32,
    radius_px: f32,
    item_path: &str,
    overflow_tip: Option<String>,
    is_active: bool,
    is_selected: bool,
    show_checkbox: bool,
    visible_paths: Arc<Vec<String>>,
    drag_payload: DragPlaylistPayload,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
) -> Stateful<Div> {
    let target = PathBuf::from(item_path);
    let click_path = item_path.to_string();
    let rclick_path = item_path.to_string();
    let drop_path = item_path.to_string();
    let highlighted = is_active || is_selected;

    let mut row = div()
        .id(row_id)
        .w_full()
        .h(px(height_px))
        .flex_shrink_0()
        .rounded(px(radius_px))
        .border_1()
        .border_color(if is_selected {
            tokens.accent_primary
        } else if is_active {
            tokens.selected_row_border
        } else {
            rgba(0x00000000)
        })
        .bg(if highlighted {
            tokens.selected_row_bg
        } else {
            rgba(0x00000000)
        })
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(move |s| {
            if highlighted {
                s
            } else {
                s.bg(tokens.control_fill)
            }
        })
        .active(|s| s.bg(tokens.row_pressed));

    if let Some(full_tip) = overflow_tip {
        row = row.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                let (px_x, px_y) = this.ctrl.last_pointer_pos;
                let is_same = this
                    .ctrl
                    .hovered_tooltip
                    .as_ref()
                    .is_some_and(|t| t.anchor_id == tip_anchor);
                if !is_same {
                    this.ctrl.tooltip_seq = this.ctrl.tooltip_seq.wrapping_add(1);
                }
                this.ctrl.hovered_tooltip = Some(crate::controller::ActiveTooltip {
                    label: full_tip.clone(),
                    shortcut: None,
                    anchor_id: tip_anchor.clone(),
                    anchor_x: Some(px_x),
                    anchor_y: Some(px_y - 14.0),
                    below: false,
                    seq: this.ctrl.tooltip_seq,
                });
                cx.notify();
            } else if this
                .ctrl
                .hovered_tooltip
                .as_ref()
                .is_some_and(|t| t.anchor_id == tip_anchor)
            {
                this.ctrl.hovered_tooltip = None;
                cx.notify();
            }
        }));
    }

    row.on_drag(drag_payload, move |payload, _, _, cx| {
        cx.new(|_| DragPlaylistGhost {
            label: payload.label.clone(),
            tokens,
        })
    })
    .drag_over::<DragPlaylistPayload>(move |s, _, _, _| {
        s.border_t_2().border_color(tokens.accent_primary)
    })
    .on_drop::<DragPlaylistPayload>(cx.listener(
        move |this, dragged: &DragPlaylistPayload, _, cx| {
            this.ctrl
                .reorder_playlist_items(&dragged.paths, &drop_path);
            cx.notify();
        },
    ))
    .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
        this.ctrl.hovered_tooltip = None;
        this.ctrl.playlist_row_menu = None;
        let mods = ev.modifiers();
        let mod_select = mods.control || mods.platform || mods.shift;
        if show_checkbox || mod_select {
            this.ctrl.playlist_select_mode = true;
            this.ctrl
                .toggle_playlist_selection(&click_path, mods.shift, &visible_paths);
        } else {
            this.ctrl.open_path(target.clone(), true);
        }
        cx.notify();
    }))
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            this.ctrl.context_menu_pos = None;
            this.ctrl.playlist_loop_menu_open = false;
            this.ctrl.context_menu_seq = this.ctrl.context_menu_seq.wrapping_add(1);
            this.ctrl.playlist_row_menu = Some((
                rclick_path.clone(),
                f32::from(ev.position.x),
                f32::from(ev.position.y),
            ));
            cx.notify();
        }),
    )
    .children(show_checkbox.then(|| playlist_checkbox(is_selected, tokens)))
}
