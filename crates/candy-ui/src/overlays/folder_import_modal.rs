//! Universal Folder & Subdirectory Import modal triggered when a dropped or opened folder
//! contains playable media inside nested subdirectories (when `FolderDropBehavior::Ask`).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{ghost_button, icon_button, primary_button, secondary_button};
use crate::components::popover_row::{modal_footer_bar, modal_header_bar};
use crate::components::svg_icon::IconKind;
use crate::components::switch::toggle_switch;
use crate::controller::file_name_str;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px,
};

pub fn render_folder_import_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let Some(pending) = ctrl.pending_folder_import.as_ref() else {
        return div().size_full().into_any_element();
    };
    let folder_name = file_name_str(&pending.scan.root_dir);
    let direct_n = pending.scan.direct_files.len();
    let sub_n = pending.scan.subdir_files.len();
    let sub_dirs = pending.scan.subdir_count;
    let total_n = direct_n + sub_n;

    let summary = {
        let d_s = direct_n.to_string();
        let dirs_s = sub_dirs.to_string();
        let sub_s = sub_n.to_string();
        if direct_n == 0 {
            ctrl.i18n.tr_fmt("folder_import_sub_only_fmt", &[("dirs", &dirs_s), ("sub", &sub_s)])
        } else {
            ctrl.i18n.tr_fmt(
                "folder_import_both_fmt",
                &[("direct", &d_s), ("dirs", &dirs_s), ("sub", &sub_s)],
            )
        }
    };

    let header = modal_header_bar(
        ctrl.i18n.tr("modal_folder_import"),
        icon_button(
            "folder-imp-close",
            IconKind::Close,
            28.0,
            13.0,
            tokens,
            false,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.close_child_window(ChildWindowKind::FolderImport);
                cx.notify();
            }),
        ),
        tokens,
    );

    let body = div()
        .flex_1()
        .px(px(20.0))
        .py(px(16.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .p(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(tokens.border_subtle)
                .bg(tokens.pill_track)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(tokens.fg_primary)
                        .child(folder_name),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(tokens.fg_secondary)
                        .child(summary),
                ),
        )
        .child(
            div()
                .id("folder-imp-remember-row")
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(p) = this.ctrl.pending_folder_import.as_mut() {
                            p.remember_choice = !p.remember_choice;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(tokens.fg_primary)
                                .child(ctrl.i18n.tr("folder_import_remember").to_string()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(tokens.fg_muted)
                                .child(ctrl.i18n.tr("folder_import_remember_hint").to_string()),
                        ),
                )
                .child(toggle_switch(
                    "folder-imp-remember",
                    pending.remember_choice,
                    false,
                    tokens,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(p) = this.ctrl.pending_folder_import.as_mut() {
                            p.remember_choice = !p.remember_choice;
                        }
                        cx.notify();
                    }),
                )),
        );

    let footer = modal_footer_bar(
        ghost_button(
            "folder-imp-cancel-btn",
            ctrl.i18n.tr("action_cancel"),
            tokens,
            false,
            cx.listener(|this, _, _, cx| {
                this.ctrl.close_child_window(ChildWindowKind::FolderImport);
                cx.notify();
            }),
        ),
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .children((direct_n > 0).then(|| {
                let d_s = direct_n.to_string();
                secondary_button(
                    "folder-imp-cur-btn",
                    ctrl.i18n.tr_fmt("folder_import_direct_fmt", &[("n", &d_s)]),
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.confirm_folder_import(false);
                        cx.notify();
                    }),
                )
            }))
            .child(primary_button(
                "folder-imp-all-btn",
                {
                    let t_s = total_n.to_string();
                    ctrl.i18n.tr_fmt("folder_import_all_fmt", &[("n", &t_s)])
                },
                tokens,
                false,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.confirm_folder_import(true);
                    cx.notify();
                }),
            ))
            .into_any_element(),
        tokens,
    );

    div()
        .id("folder-import-modal")
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
        .child(footer)
        .into_any_element()
}
