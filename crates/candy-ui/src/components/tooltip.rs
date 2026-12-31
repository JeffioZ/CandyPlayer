//! Mac-style unified cinema tooltip (`Label` + `<kbd>` shortcut pill) & subtle `?` help badge.

use crate::theme::tokens::{FONT_SM, FONT_XS, RADIUS_SM, ThemeTokens};
use gpui::{AnyElement, IntoElement, ParentElement, SharedString, Styled, div, px};

/// Horizontal positioning mode for floating tooltips.
/// Using `Right(margin)` whenever a tooltip would approach the right edge lets GPUI align
/// the actual rendered pill edge flush inside the viewport, regardless of font metrics or DPI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TooltipHorizontalAnchor {
    Left(f32),
    Right(f32),
}

pub fn estimate_tooltip_width(label: &str, shortcut: Option<&str>, max_w: f32) -> f32 {
    let label_w: f32 = label
        .chars()
        .map(|c| if c.is_ascii() { 7.4 } else { 13.0 })
        .sum();
    let kbd_w = shortcut.map_or(0.0, |s| s.chars().count() as f32 * 7.4 + 22.0);
    (label_w + kbd_w + 24.0).clamp(48.0, max_w)
}

pub fn resolve_tooltip_horizontal_anchor(
    anchor_center_x: f32,
    est_w: f32,
    win_w: f32,
    margin: f32,
) -> TooltipHorizontalAnchor {
    if anchor_center_x + est_w * 0.5 > win_w - margin {
        TooltipHorizontalAnchor::Right(margin)
    } else if anchor_center_x - est_w * 0.5 < margin {
        TooltipHorizontalAnchor::Left(margin)
    } else {
        TooltipHorizontalAnchor::Left(anchor_center_x - est_w * 0.5)
    }
}

pub fn tooltip_pill(
    label: impl Into<SharedString>,
    shortcut: Option<SharedString>,
    tokens: ThemeTokens,
) -> AnyElement {
    let label_str: SharedString = label.into();
    let is_long_text = shortcut.is_none() && label_str.chars().count() > 24;

    if is_long_text {
        // Non-flex block container with explicit width cap so CJK + Latin long filenames wrap cleanly
        // inside the rounded border instead of overflowing out the right side!
        return div()
            .max_w(px(340.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(tokens.border_modal)
            .bg(tokens.l3_modal)
            .overflow_hidden()
            .text_size(px(FONT_SM))
            .line_height(px(17.0))
            .text_color(tokens.fg_primary)
            .child(label_str)
            .into_any_element();
    }

    let mut row = div()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(tokens.border_modal)
        .bg(tokens.l3_modal)
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(FONT_SM))
                .line_height(px(16.0))
                .text_color(tokens.fg_primary)
                .child(label_str),
        );

    if let Some(kbd) = shortcut {
        row = row.child(kbd_badge(kbd, tokens));
    }
    row.into_any_element()
}

pub fn kbd_badge(text: impl Into<SharedString>, tokens: ThemeTokens) -> AnyElement {
    div()
        .h(px(19.0))
        .min_w(px(19.0))
        .px(px(5.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .text_size(px(FONT_XS))
                .line_height(px(13.0))
                .text_color(tokens.fg_muted)
                .child(text.into()),
        )
        .into_any_element()
}
