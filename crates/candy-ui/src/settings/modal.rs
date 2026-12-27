//! Centered dual-column Preferences Center (`780 x 540`, `196px` sidebar + right scrollable pane).

use crate::app_shell::PlayerShell;
use crate::components::button::icon_button;
use crate::components::motion::{animate_pane_reveal, elevated_modal_shadow};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::{ActivePopover, SettingsTab};
use crate::settings::{
    tab_advanced::render_tab_advanced, tab_assoc::render_tab_assoc, tab_av::render_tab_av,
    tab_general::render_tab_general, tab_hotkeys::render_tab_hotkeys,
    tab_playback::render_tab_playback,
};
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, SharedString, Styled, div, ease_out_quint, px, rgba,
};
use std::time::Duration;

pub fn render_settings_modal(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Settings);
    if shell.ctrl.active_popover != Some(ActivePopover::Settings) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let cur_tab = ctrl.settings_tab;
    let modal_w = (win_w - 40.0).clamp(620.0, 780.0);
    let modal_h = (win_h - 40.0).clamp(420.0, 540.0);

    let nav_items: &[(SettingsTab, IconKind, &str)] = &[
        (SettingsTab::General, IconKind::TabWindow, ctrl.i18n.tr("tab_general")),
        (SettingsTab::Playback, IconKind::TabPlayCircle, ctrl.i18n.tr("tab_playback")),
        (SettingsTab::AudioVideo, IconKind::TabMonitorAv, ctrl.i18n.tr("tab_av")),
        (SettingsTab::Hotkeys, IconKind::TabKeyboard, ctrl.i18n.tr("tab_hotkeys")),
        (SettingsTab::Associations, IconKind::TabLink, ctrl.i18n.tr("tab_assoc")),
        (SettingsTab::Advanced, IconKind::TabCode, ctrl.i18n.tr("tab_advanced")),
    ];

    let mut sidebar = div()
        .w(px(196.0))
        .flex_shrink_0()
        .h_full()
        .px(px(10.0))
        .py(px(16.0))
        .rounded_tl(px(17.0))
        .rounded_bl(px(17.0))
        .border_r_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .flex_col()
        .justify_between();

    let mut nav_col = div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .mb(px(10.0))
                .px(px(10.0))
                .text_size(px(14.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_primary)
                .child(ctrl.i18n.tr("settings_title").to_string()),
        );

    for (idx, &(tab, icon, label)) in nav_items.iter().enumerate() {
        let active = tab == cur_tab;
        let id = SharedString::from(format!("settings-nav-{idx}"));
        let item_fg = if active {
            tokens.accent_primary_hover
        } else {
            tokens.fg_secondary
        };
        nav_col = nav_col.child(
            div()
                .id(id)
                .w_full()
                .h(px(36.0))
                .px(px(11.0))
                .rounded(px(9.0))
                .bg(if active {
                    tokens.selected_row_bg
                } else {
                    rgba(0x00000000)
                })
                .flex()
                .items_center()
                .gap(px(9.0))
                .text_size(px(13.0))
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(item_fg)
                .cursor_pointer()
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.control_fill).text_color(tokens.fg_primary)
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.ctrl.settings_tab = tab;
                        this.ctrl.lang_dropdown_open = false;
                        this.ctrl.recording_hotkey_action = None;
                        if tab == SettingsTab::Advanced {
                            this.ctrl.refresh_advanced_caches();
                        }
                        this.ctrl.scrolls.settings.set_offset(gpui::point(px(0.0), px(0.0)));
                        cx.notify();
                    }),
                )
                .child(render_icon(icon, 15.0, item_fg))
                .child(label.to_string()),
        );
    }

    let ver = env!("CARGO_PKG_VERSION");
    let mode_tag = if ctrl.paths.is_portable {
        format!("v{ver} · Portable")
    } else {
        format!("v{ver}")
    };
    sidebar = sidebar.child(nav_col).child(
        div()
            .pt(px(10.0))
            .px(px(8.0))
            .border_t_1()
            .border_color(tokens.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.0))
            .text_size(px(11.0))
            .child(div().text_color(tokens.fg_muted).child(mode_tag))
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(6.0))
                    .py(px(1.5))
                    .rounded(px(999.0))
                    .bg(rgba(0x4dd19d1a))
                    .text_size(px(10.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(tokens.accent_ok)
                    .child(ctrl.i18n.tr("latest_badge").to_string()),
            ),
    );

    let (pane_title, pane_body) = match cur_tab {
        SettingsTab::General => (
            ctrl.i18n.tr("tab_general").to_string(),
            render_tab_general(shell, cx),
        ),
        SettingsTab::Playback => (
            ctrl.i18n.tr("tab_playback").to_string(),
            render_tab_playback(shell, cx),
        ),
        SettingsTab::AudioVideo => (
            ctrl.i18n.tr("tab_av").to_string(),
            render_tab_av(shell, cx),
        ),
        SettingsTab::Hotkeys => (
            ctrl.i18n.tr("tab_hotkeys").to_string(),
            render_tab_hotkeys(shell, cx),
        ),
        SettingsTab::Associations => (
            ctrl.i18n.tr("tab_assoc").to_string(),
            render_tab_assoc(shell, cx),
        ),
        SettingsTab::Advanced => (
            ctrl.i18n.tr("tab_advanced").to_string(),
            render_tab_advanced(shell, cx),
        ),
    };

    let right_main = div()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .h(px(50.0))
                .px(px(20.0))
                .border_b_1()
                .border_color(tokens.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(pane_title),
                )
                .child(icon_button(
                    "settings-close-btn",
                    IconKind::Close,
                    28.0,
                    13.0,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.lang_dropdown_open = false;
                        this.ctrl.close_active_popover();
                        this.ctrl.recording_hotkey_action = None;
                        cx.notify();
                    }),
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(0.0))
                .overflow_hidden()
                .child(with_vertical_scrollbar(
                    "settings-main-scrollbar",
                    div()
                        .id("settings-content-scroll")
                        .size_full()
                        .min_w(px(0.0))
                        .px(px(20.0))
                        .pb(px(22.0))
                        .child(animate_pane_reveal(
                            SharedString::from(format!("settings-pane-{}", cur_tab as usize)),
                            div().w_full().min_w(px(0.0)).child(pane_body),
                        )),
                    &ctrl.scrolls.settings,
                    cx,
                )),
        );

    Some(
        div()
            .id("settings-modal-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .bg(tokens.l4_scrim)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    // Strict modal: clicking outside never accidentally dismisses Preferences;
                    // only closes an open dropdown or cancels active hotkey recording.
                    if this.ctrl.lang_dropdown_open || this.ctrl.recording_hotkey_action.is_some() {
                        this.ctrl.lang_dropdown_open = false;
                        this.ctrl.recording_hotkey_action = None;
                        cx.notify();
                    }
                }),
            )
            .child(
                div()
                    .id("settings-modal-window")
                    .w(px(modal_w))
                    .h(px(modal_h))
                    .rounded(px(18.0))
                    .border_1()
                    .border_color(tokens.border_modal)
                    .bg(tokens.l3_modal)
                    .shadow(elevated_modal_shadow())
                    .overflow_hidden()
                    .flex()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(sidebar)
                    .child(right_main)
                    .with_animation(
                        if is_closing { "settings-modal-exit" } else { "settings-modal-pop" },
                        Animation::new(Duration::from_millis(if is_closing { 140 } else { 220 })).with_easing(ease_out_quint()),
                        move |el, t| {
                            if is_closing {
                                el.opacity((1.0 - t).max(0.0)).mt(px(8.0 * t))
                            } else {
                                el.opacity(t).mt(px(-8.0 * (1.0 - t)))
                            }
                        },
                    ),
            )
            .with_animation(
                if is_closing { "settings-scrim-exit" } else { "settings-scrim-fade" },
                Animation::new(Duration::from_millis(if is_closing { 140 } else { 160 })).with_easing(ease_out_quint()),
                move |el, t| el.opacity(if is_closing { (1.0 - t).max(0.0) } else { t }),
            )
            .into_any_element(),
    )
}
