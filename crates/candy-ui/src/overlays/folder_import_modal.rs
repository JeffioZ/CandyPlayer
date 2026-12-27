//! Universal Folder & Subdirectory Import modal triggered when a dropped or opened folder
//! contains playable media inside nested subdirectories (when `FolderDropBehavior::Ask`).

use crate::app_shell::PlayerShell;
use crate::child_window::ChildWindowKind;
use crate::components::button::{icon_button, primary_button, secondary_button};
use crate::components::svg_icon::{IconKind, render_icon};
use crate::components::switch::toggle_switch;
use crate::controller::file_name_str;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    WindowControlArea, div, px,
};

pub fn render_folder_import_window_content(
    shell: &PlayerShell,
    cx: &mut Context<PlayerShell>,
) -> AnyElement {
    let tokens = shell.ctrl.tokens();
    let Some(pending) = shell.ctrl.pending_folder_import.as_ref() else {
        return div().size_full().into_any_element();
    };
    let folder_name = file_name_str(&pending.scan.root_dir);
    let direct_n = pending.scan.direct_files.len();
    let sub_n = pending.scan.subdir_files.len();
    let sub_dirs = pending.scan.subdir_count;
    let total_n = direct_n + sub_n;

    let summary = if direct_n == 0 {
        format!("当前目录暂无媒体文件，在 {sub_dirs} 个子目录中找到 {sub_n} 个可播放文件。")
    } else {
        format!("当前目录有 {direct_n} 个文件，另外在 {sub_dirs} 个子目录中找到 {sub_n} 个文件。")
    };

    div()
        .id("folder-import-modal")
        .size_full()
        .px(px(18.0))
        .pt(px(13.0))
        .pb(px(18.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .window_control_area(WindowControlArea::Drag)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(render_icon(
                            IconKind::Folder,
                            16.0,
                            tokens.accent_primary,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(14.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(tokens.fg_primary)
                                .child(format!("导入文件夹 · {folder_name}")),
                        ),
                )
                .child(icon_button(
                    "folder-imp-close",
                    IconKind::Close,
                    26.0,
                    12.5,
                    tokens,
                    false,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.ctrl.close_child_window(ChildWindowKind::FolderImport);
                        cx.notify();
                    }),
                )),
        )
                    .child(
                        div()
                            .p(px(12.0))
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(tokens.border_subtle)
                            .bg(tokens.pill_track)
                            .text_size(px(12.0))
                            .text_color(tokens.fg_secondary)
                            .child(summary),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(tokens.fg_secondary)
                                    .child("记住选择，以后自动应用（可在设置 → 播放更改）"),
                            )
                            .child(toggle_switch(
                                "folder-imp-remember",
                                pending.remember_choice,
                                false,
                                tokens,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(p) = this.ctrl.pending_folder_import.as_mut() {
                                        p.remember_choice = !p.remember_choice;
                                    }
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .pt(px(4.0))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(8.0))
                            .children((direct_n > 0).then(|| {
                                secondary_button(
                                    "folder-imp-cur-btn",
                                    format!("仅当前目录 ({direct_n})"),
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
                                format!("包含子目录导入 ({total_n})"),
                                tokens,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.ctrl.confirm_folder_import(true);
                                    cx.notify();
                                }),
                            )),
                    )
                    .into_any_element()
}
