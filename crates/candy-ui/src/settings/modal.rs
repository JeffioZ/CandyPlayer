//! Centered dual-column Preferences Center (`780 x 540`, `196px` sidebar + right scrollable pane).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::icon_button;
use crate::components::motion::{animate_pane_reveal, snappy_spring};
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::components::svg_icon::{IconKind, render_icon};
use crate::controller::SettingsTab;
use crate::settings::{
    tab_advanced::render_tab_advanced, tab_assoc::render_tab_assoc, tab_av::render_tab_av,
    tab_general::render_tab_general, tab_hotkeys::render_tab_hotkeys,
    tab_playback::render_tab_playback,
};
use gpui::{
    AnimationExt as _, AnyElement, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, WindowControlArea, div, px,
    rgba,
};

pub fn render_settings_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let cur_tab = ctrl.settings_tab;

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
        .py(px(14.0))
        .rounded_tl(px(15.0))
        .rounded_bl(px(15.0))
        .border_r_1()
        .border_color(tokens.border_subtle)
        .bg(tokens.pill_track)
        .flex()
        .flex_col()
        .justify_between();

    let active_idx = nav_items
        .iter()
        .position(|&(tab, _, _)| tab == cur_tab)
        .unwrap_or(0);
    // Stride = 36px item height + 4px gap = 40px; full rounded pill (zero one-sided border per craft-floor).
    let mut nav_list = div()
        .relative()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(36.0))
                .rounded(px(9.0))
                .border_1()
                .border_color(tokens.selected_row_border)
                .bg(tokens.selected_row_bg)
                .with_spring(
                    "settings-nav-active-pill",
                    snappy_spring((active_idx as f32) * 40.0),
                    |el, y| el.top(px(y)),
                ),
        );

    for (idx, &(tab, icon, label)) in nav_items.iter().enumerate() {
        let active = tab == cur_tab;
        let id = SharedString::from(format!("settings-nav-{idx}"));
        let item_fg = if active {
            tokens.accent_primary_hover
        } else {
            tokens.fg_secondary
        };
        nav_list = nav_list.child(
            div()
                .id(id)
                .relative()
                .w_full()
                .h(px(36.0))
                .px(px(11.0))
                .rounded(px(9.0))
                .bg(rgba(0x00000000))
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
                .active(|s| {
                    if active {
                        s
                    } else {
                        s.bg(tokens.row_pressed)
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if this.ctrl.settings_tab != tab {
                            this.ctrl.settings_tab = tab;
                            this.ctrl.settings_tab_seq =
                                this.ctrl.settings_tab_seq.wrapping_add(1);
                        }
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

    let nav_col = div()
        .flex()
        .flex_col()
        .child(
            div()
                .window_control_area(WindowControlArea::Drag)
                .mb(px(10.0))
                .px(px(10.0))
                .py(px(2.0))
                .text_size(px(14.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(tokens.fg_primary)
                .child(ctrl.i18n.tr("settings_title").to_string()),
        )
        .child(nav_list);

    let ver = env!("CARGO_PKG_VERSION");
    let mode_tag = if ctrl.paths.is_portable {
        format!("v{ver} · {}", ctrl.i18n.tr("portable_badge"))
    } else {
        format!("v{ver}")
    };
    let update_pill = match &ctrl.update_stage {
        candy_network::updater::UpdateStage::UpToDate { .. } => Some((
            tokens.accent_ok_bg,
            tokens.accent_ok,
            ctrl.i18n.tr("latest_badge").to_string(),
        )),
        candy_network::updater::UpdateStage::Available { .. }
        | candy_network::updater::UpdateStage::ReadyToInstallOnExit { .. } => Some((
            tokens.accent_hdr_bg,
            tokens.accent_hdr,
            ctrl.i18n.tr("update_available_badge").to_string(),
        )),
        _ => None,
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
            .children(update_pill.map(|(bg, fg, label)| {
                div()
                    .flex_shrink_0()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(999.0))
                    .bg(bg)
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(label)
            })),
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
                .h(px(48.0))
                .px(px(20.0))
                .border_b_1()
                .border_color(tokens.border_subtle)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag)
                        .flex()
                        .items_center()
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
                        this.ctrl.close_child_window(ChildWindowKind::Settings);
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
                        .pt(px(14.0))
                        .pb(px(22.0))
                        .child(if ctrl.settings_tab_seq > 0 {
                            animate_pane_reveal(
                                SharedString::from(format!(
                                    "settings-pane-{}-{}",
                                    cur_tab as usize, ctrl.settings_tab_seq
                                )),
                                div().w_full().min_w(px(0.0)).child(pane_body),
                            )
                        } else {
                            div()
                                .w_full()
                                .min_w(px(0.0))
                                .child(pane_body)
                                .into_any_element()
                        }),
                    &ctrl.scrolls.settings,
                    ctrl,
                    cx,
                )),
        );

    div()
        .id("settings-modal-window")
        .size_full()
        .overflow_hidden()
        .flex()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                if this.ctrl.lang_dropdown_open || this.ctrl.recording_hotkey_action.is_some() {
                    this.ctrl.lang_dropdown_open = false;
                    this.ctrl.recording_hotkey_action = None;
                    cx.notify();
                }
            }),
        )
        .child(sidebar)
        .child(right_main)
        .into_any_element()
}
