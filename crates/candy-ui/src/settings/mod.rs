//! Shared Settings group, card, and declarative toggle/pill row primitives obeying `user_global` UI layout iron laws:
//! - Group heading sits closer to its card below (`mb: 6px`) than the card above (`mt: 14px`)
//! - Rows span 100% card width (`px: 16px`), outer card clips corners cleanly without nested row border fights.

pub mod modal;
pub mod tab_advanced;
pub mod tab_assoc;
pub mod tab_av;
pub mod tab_general;
pub mod tab_hotkeys;
pub mod tab_playback;

use crate::app_shell::PlayerShell;
use crate::components::pill_group::pill_group;
use crate::components::switch::toggle_switch;
use crate::theme::tokens::ThemeTokens;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

pub fn settings_group(
    title: impl Into<String>,
    rows: Vec<AnyElement>,
    tokens: ThemeTokens,
) -> AnyElement {
    let mut card = div()
        .w_full()
        .rounded(px(12.0))
        .border_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .overflow_hidden()
        .flex()
        .flex_col();

    let total = rows.len();
    for (idx, row) in rows.into_iter().enumerate() {
        card = card.child(row);
        if idx + 1 < total {
            card = card.child(div().w_full().h(px(1.0)).bg(tokens.border_subtle));
        }
    }

    div()
        .w_full()
        .mt(px(12.0))
        .flex()
        .flex_col()
        .child(
            div()
                .mb(px(6.0))
                .px(px(2.0))
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_muted)
                .child(title.into()),
        )
        .child(card)
        .into_any_element()
}

/// Full-width card option row (`px: 16px, min-h: 42px`). Anti-double-dimming: `dim_label_only` dims left label without fading right control twice.
pub fn settings_row(
    label: impl Into<String>,
    dim_label_only: bool,
    control: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    let label_color = if dim_label_only {
        tokens.fg_muted
    } else {
        tokens.fg_primary
    };
    div()
        .w_full()
        .min_w(px(0.0))
        .min_h(px(42.0))
        .px(px(16.0))
        .py(px(7.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(13.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(label_color)
                .child(label.into()),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// Full-width card option row with a secondary description caption below the label (prevents wide label overflow).
pub fn settings_row_with_hint(
    label: impl Into<String>,
    hint: impl Into<String>,
    control: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    settings_row_with_hint_dim(label, hint, false, control, tokens)
}

pub fn settings_row_with_hint_dim(
    label: impl Into<String>,
    hint: impl Into<String>,
    dim_label_only: bool,
    control: AnyElement,
    tokens: ThemeTokens,
) -> AnyElement {
    let label_color = if dim_label_only {
        tokens.fg_muted
    } else {
        tokens.fg_primary
    };
    div()
        .w_full()
        .min_w(px(0.0))
        .min_h(px(54.0))
        .px(px(16.0))
        .py(px(8.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.5))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(label_color)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(tokens.fg_muted)
                        .child(hint.into()),
                ),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

/// Declarative toggle row: wraps `toggle_switch`, runs `on_toggle`, atomically saves `config.toml`, and notifies.
#[allow(clippy::too_many_arguments)]
pub fn settings_toggle_row(
    id: &'static str,
    label: impl Into<String>,
    hint: Option<&str>,
    checked: bool,
    disabled: bool,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
    on_toggle: impl Fn(&mut PlayerShell) + 'static,
) -> AnyElement {
    let sw = toggle_switch(
        id,
        checked,
        disabled,
        tokens,
        cx.listener(move |this, _, _, cx| {
            on_toggle(this);
            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
            cx.notify();
        }),
    );
    match hint {
        Some(h) => settings_row_with_hint_dim(label, h, disabled, sw, tokens),
        None => settings_row(label, disabled, sw, tokens),
    }
}

/// Declarative segmented pill row: wraps `pill_group`, runs `on_select`, atomically saves `config.toml`, and notifies.
#[allow(clippy::too_many_arguments)]
pub fn settings_pill_row<T: Copy + PartialEq + 'static>(
    id: &'static str,
    label: impl Into<String>,
    hint: Option<&str>,
    options: &[(T, &str)],
    active: T,
    tokens: ThemeTokens,
    cx: &mut Context<PlayerShell>,
    on_select: impl Fn(&mut PlayerShell, T) + 'static,
) -> AnyElement {
    let seg = pill_group(
        id,
        options,
        active,
        tokens,
        cx.listener(move |this, val: &T, _, cx| {
            on_select(this, *val);
            let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
            cx.notify();
        }),
    );
    match hint {
        Some(h) => settings_row_with_hint(label, h, seg, tokens),
        None => settings_row(label, false, seg, tokens),
    }
}
