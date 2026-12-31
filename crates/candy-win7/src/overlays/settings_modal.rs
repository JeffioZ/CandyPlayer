//! 1:1 GPUI Settings Modal (`780 × 540`, `r: 16`, `l3_modal` + `l4_scrim`):
//! - Left `196px` `pill_track` sidebar (`"偏好设置"`, 6 `36px` nav items, bottom `"v0.2.0 · 便携版"` footer)
//! - Right `48px` header + scrollable `settings_group` / `settings_row` cards across all 6 tabs:
//!   1. 常规 (4 groups: 外观 `dropdown_select`, 窗口, 隐私, 更新)
//!   2. 播放 (3 groups: 播放习惯, 操控, 截图)
//!   3. 音视频 (3 groups: HDR, 音频, 字幕与智能)
//!   4. 快捷键 (3 groups: 鼠标操控, 方案预设 `[PotPlayer|IINA|VLC]`, 完整交互快捷键列表 + 录制器)
//!   5. 文件关联 (汇总操作卡 + 5 组可折叠 `94×30px` chip 勾选网格覆盖全部 94 种格式)
//!   6. 高级 (2 groups: 硬件与双后端诊断, 维护 + 2步 3s 恢复出厂设置).

use crate::components::icons::{IconKind, paint_icon_in_rect, toggle_switch};
use crate::components::widgets::{
    ButtonTone, dropdown_select, modal_header_bar, paint_candy_checkbox_in, pill_group,
    primary_button, secondary_button, settings_group, settings_row, show_modal_dialog,
};
use crate::state::{PlayerState, SettingsTab};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{FONT_LG, FONT_MD, FONT_SM, FONT_XS, ThemeTokens};
use candy_core::associations::{AssocCategory, ExtensionMediaRole, FORMAT_CATALOG};
use candy_core::config::keymaps::KeymapPreset;
use candy_core::config::settings::{
    DecodeStrategy, FolderDropBehavior, GpuPreference, MouseClickAction, MouseWheelAction,
    OpenWindowBehavior, ScreenshotFormat, Settings, UiLanguage,
};
use candy_core::state::{OsdStyle, PinMode};
use egui::{
    Align, Align2, CornerRadius, FontId, Frame, Key, Layout, Margin, Pos2, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, Vec2,
};
use std::time::{Duration, Instant};

pub fn render_settings_modal(
    state: &mut PlayerState,
    ctx: &egui::Context,
    stage_rect: Rect,
    tokens: &ThemeTokens,
) {
    let mut close = false;
    let total_w = 780.0f32.min((stage_rect.width() - 32.0).max(560.0));
    let total_h = 540.0f32.min((stage_rect.height() - 32.0).max(380.0));

    let (scrim_clicked, _) = show_modal_dialog(
        ctx,
        "candy_settings_modal",
        stage_rect,
        total_w,
        total_h,
        tokens,
        |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(total_w, total_h),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // 1. Left `196px` `pill_track` Sidebar
                    let sidebar_w = 196.0;
                    Frame::new()
                        .fill(tokens.pill_track)
                        .inner_margin(Margin {
                            left: 10,
                            right: 10,
                            top: 14,
                            bottom: 12,
                        })
                        .show(ui, |ui| {
                            ui.set_width(sidebar_w - 20.0);
                            ui.set_min_height(total_h - 26.0);
                            ui.set_max_height(total_h - 26.0);
                            ui.spacing_mut().item_spacing.y = 3.0;

                            ui.label(
                                egui::RichText::new("  偏好设置")
                                    .size(FONT_LG)
                                    .strong()
                                    .color(tokens.fg_primary),
                            );
                            ui.add_space(8.0);

                            let nav = [
                                (SettingsTab::General, IconKind::TabWindow, "常规"),
                                (SettingsTab::Playback, IconKind::TabPlayCircle, "播放"),
                                (SettingsTab::Av, IconKind::TabMonitorAv, "音视频"),
                                (SettingsTab::Hotkeys, IconKind::TabKeyboard, "快捷键"),
                                (SettingsTab::Associations, IconKind::TabLink, "文件关联"),
                                (SettingsTab::Advanced, IconKind::TabCode, "高级"),
                            ];
                            for (tab, icon, label) in nav {
                                let active = state.settings_tab == tab;
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(sidebar_w - 20.0, 36.0),
                                    Sense::click(),
                                );
                                if active {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(9),
                                        tokens.selected_row_bg,
                                    );
                                    ui.painter().rect_stroke(
                                        r,
                                        CornerRadius::same(9),
                                        Stroke::new(1.0, tokens.selected_row_border),
                                        StrokeKind::Inside,
                                    );
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(9),
                                        tokens.control_fill,
                                    );
                                }
                                let ir = Rect::from_center_size(
                                    Pos2::new(r.left() + 19.0, r.center().y),
                                    Vec2::splat(16.0),
                                );
                                paint_icon_in_rect(
                                    ui,
                                    &mut state.icons,
                                    icon,
                                    ir,
                                    15.0,
                                    if active {
                                        tokens.accent_primary_hover
                                    } else {
                                        tokens.fg_icon
                                    },
                                );
                                ui.painter().text(
                                    Pos2::new(r.left() + 36.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    FontId::proportional(FONT_MD),
                                    if active {
                                        tokens.accent_primary_hover
                                    } else {
                                        tokens.fg_secondary
                                    },
                                );
                                if resp.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    state.settings_tab = tab;
                                    state.ui.recording_hotkey_id = None;
                                }
                            }

                            // Push version footer to bottom of sidebar
                            let rem_h = (ui.available_height() - 34.0).max(8.0);
                            ui.add_space(rem_h);
                            let fy = ui.cursor().top();
                            ui.painter().line_segment(
                                [
                                    Pos2::new(ui.cursor().left(), fy),
                                    Pos2::new(ui.cursor().left() + (sidebar_w - 20.0), fy),
                                ],
                                Stroke::new(1.0, tokens.border_subtle),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("  v0.2.0 · 便携全系统版")
                                    .size(FONT_XS)
                                    .color(tokens.fg_muted),
                            );
                        });

                    // 1px vertical sidebar divider
                    let sx = ui.cursor().left();
                    ui.painter().line_segment(
                        [
                            Pos2::new(sx, ui.cursor().top()),
                            Pos2::new(sx, ui.cursor().top() + total_h),
                        ],
                        Stroke::new(1.0, tokens.border_subtle),
                    );

                    // 2. Right Pane (`48px` header + scrollable grouped cards)
                    let right_w = (total_w - sidebar_w).max(320.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, total_h),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(right_w);
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            let title = match state.settings_tab {
                                SettingsTab::General => "常规",
                                SettingsTab::Playback => "播放",
                                SettingsTab::Av => "音视频",
                                SettingsTab::Hotkeys => "快捷键与操控",
                                SettingsTab::Associations => "文件关联",
                                SettingsTab::Advanced => "高级与硬件诊断",
                            };
                            if modal_header_bar(ui, &mut state.icons, title, tokens) {
                                close = true;
                            }

                            ScrollArea::vertical()
                                .id_salt(format!("candy_settings_scroll_{:?}", state.settings_tab))
                                .max_height(total_h - 48.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    Frame::new()
                                        .inner_margin(Margin {
                                            left: 20,
                                            right: 20,
                                            top: 4,
                                            bottom: 22,
                                        })
                                        .show(ui, |ui| {
                                            ui.set_width((right_w - 40.0).max(260.0));
                                            match state.settings_tab {
                                                SettingsTab::General => {
                                                    render_tab_general(state, ui, tokens)
                                                }
                                                SettingsTab::Playback => {
                                                    render_tab_playback(state, ui, tokens)
                                                }
                                                SettingsTab::Av => render_tab_av(state, ui, tokens),
                                                SettingsTab::Hotkeys => {
                                                    render_tab_hotkeys(state, ui, ctx, tokens)
                                                }
                                                SettingsTab::Associations => {
                                                    render_tab_associations(state, ui, tokens)
                                                }
                                                SettingsTab::Advanced => {
                                                    render_tab_advanced(state, ui, tokens)
                                                }
                                            }
                                        });
                                });
                        },
                    );
                },
            );
        },
    );

    if scrim_clicked || close {
        state.show_settings = false;
        state.ui.recording_hotkey_id = None;
    }
}

fn render_tab_general(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    settings_group(ui, "外观", tokens, |ui| {
        let langs = [
            UiLanguage::System,
            UiLanguage::ZhCn,
            UiLanguage::ZhTw,
            UiLanguage::En,
            UiLanguage::Ja,
        ];
        let labels = ["跟随系统", "简体中文", "繁體中文", "English", "日本語"];
        let cur = langs
            .iter()
            .position(|l| *l == state.settings.general.language)
            .unwrap_or(0);
        settings_row(ui, "界面语言", Some("切换立即生效，覆盖所有菜单与提示"), true, tokens, |ui| {
            if let Some(idx) = dropdown_select(ui, &mut state.icons, "set_lang", &labels, cur, 156.0, tokens) {
                state.set_language(langs[idx]);
            }
        });
    });

    settings_group(ui, "窗口", tokens, |ui| {
        let beh_idx = match state.settings.general.open_window_behavior {
            OpenWindowBehavior::KeepWindow => 0,
            OpenWindowBehavior::FitVideo => 1,
            OpenWindowBehavior::FitAspect => 2,
        };
        settings_row(ui, "打开视频时窗口尺寸", Some("超屏 4K/8K 自动等比收敛到屏幕工作区"), false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["保持窗口", "适应画面", "定宽去黑边"], Some(beh_idx), tokens) {
                state.settings.general.open_window_behavior = match i {
                    0 => OpenWindowBehavior::KeepWindow,
                    1 => OpenWindowBehavior::FitVideo,
                    _ => OpenWindowBehavior::FitAspect,
                };
                state.save_settings();
            }
        });
        settings_row(ui, "记住窗口位置与尺寸", Some("拔掉外接屏后启动自动钳制回主屏可见区域"), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.remember_window_geometry, tokens).clicked() {
                state.save_settings();
            }
        });
        let pin_idx = match state.settings.general.pin_mode {
            PinMode::Off => 0,
            PinMode::WhilePlaying => 1,
            PinMode::Always => 2,
        };
        settings_row(ui, "窗口置顶", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["关闭", "播放时", "始终"], Some(pin_idx), tokens) {
                state.settings.general.pin_mode = match i {
                    0 => PinMode::Off,
                    1 => PinMode::WhilePlaying,
                    _ => PinMode::Always,
                };
                state.pin_mode = state.settings.general.pin_mode;
                let on_top = matches!(state.pin_mode, PinMode::Always)
                    || (matches!(state.pin_mode, PinMode::WhilePlaying) && state.is_playing());
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(if on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
                state.save_settings();
            }
        });
        settings_row(ui, "屏幕边缘磁吸", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.edge_snap, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "始终显示控制栏", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.chrome_always_visible, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "允许同时运行多个窗口实例", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.allow_multi_instance, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "隐私与更新", tokens, |ui| {
        settings_row(ui, "隐身模式", Some("不记录播放历史与续播进度"), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.stealth_mode, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "退出时清除播放历史", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.clear_history_on_exit, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "退出时自动安装更新", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.general.auto_install_updates_on_exit, tokens).clicked() {
                state.save_settings();
            }
        });
    });
}

fn render_tab_playback(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    settings_group(ui, "播放习惯", tokens, |ui| {
        settings_row(ui, "记住上次播放进度（续播）", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.resume_playback, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "自动连播同目录下一集", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.auto_queue_siblings, tokens).clicked() {
                state.save_settings();
            }
        });
        let f_idx = match state.settings.playback.folder_drop_behavior {
            FolderDropBehavior::Ask => 0,
            FolderDropBehavior::IncludeSubfolders => 1,
            FolderDropBehavior::CurrentOnly => 2,
        };
        settings_row(ui, "导入文件夹子目录策略", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["每次询问", "自动包含", "仅当前目录"], Some(f_idx), tokens) {
                state.settings.playback.folder_drop_behavior = match i {
                    0 => FolderDropBehavior::Ask,
                    1 => FolderDropBehavior::IncludeSubfolders,
                    _ => FolderDropBehavior::CurrentOnly,
                };
                state.save_settings();
            }
        });
        settings_row(ui, "切换剧集时保持播放倍速", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.keep_speed_across_episodes, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "操控与反馈", tokens, |ui| {
        let steps = [3u16, 5, 10, 15, 30];
        let fwd_idx = steps
            .iter()
            .position(|&s| s == state.settings.playback.seek_forward_secs)
            .unwrap_or(1);
        settings_row(ui, "快进步长", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["3s", "5s", "10s", "15s", "30s"], Some(fwd_idx), tokens) {
                state.settings.playback.seek_forward_secs = steps[i];
                state.save_settings();
            }
        });
        let bwd_idx = steps
            .iter()
            .position(|&s| s == state.settings.playback.seek_backward_secs)
            .unwrap_or(1);
        settings_row(ui, "快退步长", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["3s", "5s", "10s", "15s", "30s"], Some(bwd_idx), tokens) {
                state.settings.playback.seek_backward_secs = steps[i];
                state.save_settings();
            }
        });
        let osd_idx = match state.settings.playback.osd_style {
            OsdStyle::CompactGraphic => 0,
            OsdStyle::MinimalText => 1,
            OsdStyle::Off => 2,
        };
        settings_row(ui, "状态 HUD 提示样式", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["图文", "纯文字", "关闭"], Some(osd_idx), tokens) {
                state.settings.playback.osd_style = match i {
                    0 => OsdStyle::CompactGraphic,
                    1 => OsdStyle::MinimalText,
                    _ => OsdStyle::Off,
                };
                state.save_settings();
            }
        });
        settings_row(ui, "进度条悬停画面预览", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.scrub_thumbnails, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "拔出耳机自动暂停", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.pause_on_headphone_unplug, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "最小化或系统锁屏时自动暂停", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.pause_on_minimize_or_lock, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "截图", tokens, |ui| {
        settings_row(ui, "截图包含字幕", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.playback.screenshot_include_subtitles, tokens).clicked() {
                state.save_settings();
            }
        });
        let fmt_idx = usize::from(state.settings.playback.screenshot_format == ScreenshotFormat::Jpeg);
        settings_row(ui, "截图格式", None, true, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["PNG 无损", "JPEG"], Some(fmt_idx), tokens) {
                state.settings.playback.screenshot_format = if i == 0 {
                    ScreenshotFormat::PngLossless
                } else {
                    ScreenshotFormat::Jpeg
                };
                state.save_settings();
            }
        });
    });
}

fn render_tab_av(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    settings_group(ui, "HDR 与显示", tokens, |ui| {
        let dim_idx = usize::from(!state.hdr_dimmed);
        settings_row(ui, "HDR 界面亮度", Some("播放 HDR 片源时压暗 UI 至 120 nit 防刺眼"), false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["柔和压暗", "标准亮度"], Some(dim_idx), tokens) {
                state.hdr_dimmed = i == 0;
                state.settings.av.hdr_ui_dim_120nit = state.hdr_dimmed;
                state.save_settings();
            }
        });
        settings_row(ui, "HDR 桌面下修正 SDR 伽马", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.sdr_gamma_fix_on_hdr, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "音频", tokens, |ui| {
        let dev_idx = match state.settings.av.audio_device.as_str() {
            "hdmi" => 1,
            "dac" => 2,
            "headphones" => 3,
            _ => 0,
        };
        settings_row(ui, "默认输出设备", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["系统默认", "HDMI", "USB DAC", "耳机"], Some(dev_idx), tokens) {
                state.settings.av.audio_device = ["auto", "hdmi", "dac", "headphones"][i].to_string();
                state.save_settings();
            }
        });
        settings_row(ui, "HDMI 源码直通 (TrueHD / DTS-HD)", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.hdmi_passthrough, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "独占模式 Bit-Perfect", Some("绕过系统混音器直达 DAC"), false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.exclusive_bit_perfect, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "ReplayGain 响度均衡", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.replay_gain, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "字幕与智能适配", tokens, |ui| {
        settings_row(ui, "自动加载同目录外挂字体", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.auto_load_sibling_fonts, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "智能音画自适应", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.smart_auto_adapt, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "陀螺仪视频防抖", None, true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.av.gyro_stabilization, tokens).clicked() {
                state.save_settings();
            }
        });
    });
}

fn render_tab_hotkeys(
    state: &mut PlayerState,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tokens: &ThemeTokens,
) {
    // Capture keypress when actively recording a custom hotkey!
    if let Some(rec_id) = state.ui.recording_hotkey_id.clone() {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            state.ui.recording_hotkey_id = None;
        } else if let Some(chord) = capture_pressed_chord(ctx) {
            state.keymaps.custom_overrides.insert(rec_id, chord.clone());
            state.save_settings();
            state.ui.recording_hotkey_id = None;
            state.show_toast(format!("已绑定快捷键: {chord}"));
        }
    }

    settings_group(ui, "鼠标操控", tokens, |ui| {
        let click_idx = match state.settings.playback.mouse_left_click {
            MouseClickAction::DragWindow => 0,
            MouseClickAction::TogglePlayPause => 1,
            _ => 2,
        };
        settings_row(ui, "左键单击画面", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["拖动窗口", "暂停播放", "无动作"], Some(click_idx), tokens) {
                state.settings.playback.mouse_left_click = match i {
                    0 => MouseClickAction::DragWindow,
                    1 => MouseClickAction::TogglePlayPause,
                    _ => MouseClickAction::None,
                };
                state.save_settings();
            }
        });
        let dbl_idx = match state.settings.playback.mouse_left_double_click {
            MouseClickAction::ToggleFullscreen => 0,
            MouseClickAction::TogglePlayPause => 1,
            _ => 2,
        };
        settings_row(ui, "左键双击画面", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["全屏", "暂停播放", "无动作"], Some(dbl_idx), tokens) {
                state.settings.playback.mouse_left_double_click = match i {
                    0 => MouseClickAction::ToggleFullscreen,
                    1 => MouseClickAction::TogglePlayPause,
                    _ => MouseClickAction::None,
                };
                state.save_settings();
            }
        });
        let wheel_idx = match state.settings.playback.mouse_wheel {
            MouseWheelAction::Volume => 0,
            MouseWheelAction::Seek => 1,
            MouseWheelAction::None => 2,
        };
        settings_row(ui, "鼠标滚轮", None, true, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["调节音量", "快进快退", "无动作"], Some(wheel_idx), tokens) {
                state.settings.playback.mouse_wheel = match i {
                    0 => MouseWheelAction::Volume,
                    1 => MouseWheelAction::Seek,
                    _ => MouseWheelAction::None,
                };
                state.save_settings();
            }
        });
    });

    settings_group(ui, "方案预设", tokens, |ui| {
        let cur = match state.settings.keymap_preset {
            KeymapPreset::PotPlayer => 0,
            KeymapPreset::Iina => 1,
            KeymapPreset::Vlc => 2,
        };
        settings_row(ui, "快捷键预设方案", Some("切换方案立即生效，支持下方单项自定义录制"), true, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if secondary_button(ui, "恢复默认", ButtonTone::Normal, state.keymaps.custom_overrides.is_empty(), tokens).clicked() {
                state.keymaps.custom_overrides.clear();
                state.save_settings();
                state.show_toast("已恢复默认快捷键");
            }
            if let Some(i) = pill_group(ui, &["PotPlayer", "IINA", "VLC"], Some(cur), tokens) {
                let preset = match i {
                    0 => KeymapPreset::PotPlayer,
                    1 => KeymapPreset::Iina,
                    _ => KeymapPreset::Vlc,
                };
                state.set_keymap_preset(preset);
            }
        });
    });

    let bindings = state.keymaps.resolve_all(state.settings.keymap_preset);
    let total = bindings.len();
    settings_group(ui, "快捷键列表（点击右侧按键录制新组合键，Esc 取消）", tokens, |ui| {
        for (idx, (spec, bound)) in bindings.iter().enumerate() {
            let recording = state.ui.recording_hotkey_id.as_deref() == Some(spec.id);
            settings_row(ui, spec.label_zh, None, idx + 1 == total, tokens, |ui| {
                let text = if recording {
                    "请按下新组合键…".to_string()
                } else if bound.is_empty() {
                    "未绑定".to_string()
                } else {
                    bound.clone()
                };
                let g = ui
                    .painter()
                    .layout_no_wrap(text.clone(), FontId::proportional(FONT_SM), tokens.fg_primary);
                let bw = (g.size().x + 22.0).max(74.0).ceil();
                let (r, resp) = ui.allocate_exact_size(Vec2::new(bw, 30.0), Sense::click());
                ui.painter().rect_filled(
                    r,
                    CornerRadius::same(8),
                    if recording {
                        tokens.accent_hdr_bg
                    } else if resp.hovered() {
                        tokens.control_hover
                    } else {
                        tokens.control_fill
                    },
                );
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::same(8),
                    Stroke::new(
                        1.0,
                        if recording {
                            tokens.accent_hdr
                        } else {
                            tokens.border_control
                        },
                    ),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    &text,
                    FontId::proportional(FONT_SM),
                    if recording {
                        tokens.accent_hdr
                    } else {
                        tokens.fg_primary
                    },
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.ui.recording_hotkey_id = if recording {
                        None
                    } else {
                        Some(spec.id.to_string())
                    };
                }
            });
        }
    });
}

fn render_tab_associations(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let total_formats = FORMAT_CATALOG.len();
    let sel_count = state.settings.associations.selected_extensions.len();

    settings_group(ui, &format!("文件关联（已勾选 {sel_count} / {total_formats} 种格式）"), tokens, |ui| {
        settings_row(ui, "快捷勾选", None, false, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if secondary_button(ui, "清空", ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions.clear();
                state.save_settings();
            }
            if secondary_button(ui, "仅音频", ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Audio)
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
            if secondary_button(ui, "仅视频", ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .filter(|f| f.role == ExtensionMediaRole::Video)
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
            if secondary_button(ui, &format!("全选({total_formats})"), ButtonTone::Normal, false, tokens).clicked() {
                state.settings.associations.selected_extensions = FORMAT_CATALOG
                    .iter()
                    .map(|f| f.ext.to_string())
                    .collect();
                state.save_settings();
            }
        });
        settings_row(ui, "启动时保持文件关联", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.associations.keep_on_startup, tokens).clicked() {
                state.save_settings();
            }
        });
        settings_row(ui, "添加到系统右键菜单", None, false, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.associations.explorer_context_menu, tokens).clicked() {
                let _ = state
                    .platform
                    .set_explorer_context_menu(state.settings.associations.explorer_context_menu);
                state.save_settings();
            }
        });
        settings_row(ui, "应用至当前用户注册表 (HKCU · 无需管理员)", None, true, tokens, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if primary_button(ui, "应用关联", false, tokens).clicked() {
                match state
                    .platform
                    .apply_file_associations(&state.settings.associations.selected_extensions)
                {
                    Ok(n) => state.show_toast(format!("已注册 {n} 种媒体文件关联（含独立分类图标）")),
                    Err(err) => state.show_toast(format!("注册关联失败: {err}")),
                }
            }
            if secondary_button(ui, "系统默认应用", ButtonTone::Normal, false, tokens).clicked() {
                let _ = state.platform.open_os_default_apps_settings();
            }
        });
    });

    // 5 Collapsible Category Cards with exact GPUI `94×30px` extension chips + `15×15` checkboxes!
    let categories = [
        AssocCategory::MainVideo,
        AssocCategory::DiscBroadcastVideo,
        AssocCategory::HiResAudio,
        AssocCategory::StandardAudio,
        AssocCategory::LegacyVideoAndPlaylist,
    ];
    for (cat_idx, cat) in categories.into_iter().enumerate() {
        let entries: Vec<&'static str> = FORMAT_CATALOG
            .iter()
            .filter(|f| f.category == cat)
            .map(|f| f.ext)
            .collect();
        let checked_n = entries
            .iter()
            .filter(|e| state.settings.associations.selected_extensions.iter().any(|s| s == **e))
            .count();

        ui.add_space(10.0);
        Frame::new()
            .fill(tokens.pill_track)
            .stroke(Stroke::new(1.0, tokens.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (hdr, hdr_resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                ui.painter().text(
                    Pos2::new(hdr.left(), hdr.center().y),
                    Align2::LEFT_CENTER,
                    cat.label_zh(),
                    FontId::proportional(FONT_MD),
                    tokens.fg_primary,
                );
                ui.painter().text(
                    Pos2::new(hdr.right() - 22.0, hdr.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{checked_n} / {}", entries.len()),
                    FontId::monospace(FONT_XS),
                    tokens.fg_muted,
                );
                let chev = Rect::from_center_size(
                    Pos2::new(hdr.right() - 8.0, hdr.center().y),
                    Vec2::splat(14.0),
                );
                paint_icon_in_rect(
                    ui,
                    &mut state.icons,
                    if state.ui.assoc_expanded[cat_idx] {
                        IconKind::ChevronUp
                    } else {
                        IconKind::ChevronDown
                    },
                    chev,
                    12.0,
                    tokens.fg_muted,
                );
                if hdr_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if hdr_resp.clicked() {
                    state.ui.assoc_expanded[cat_idx] = !state.ui.assoc_expanded[cat_idx];
                }

                if state.ui.assoc_expanded[cat_idx] {
                    ui.add_space(8.0);
                    let cols = ((ui.available_width() / 100.0).floor() as usize).clamp(3, 5);
                    for chunk in entries.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.5, 6.5);
                            for &ext in chunk {
                                let is_sel = state
                                    .settings
                                    .associations
                                    .selected_extensions
                                    .iter()
                                    .any(|s| s == ext);
                                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(94.0, 30.0), Sense::click());
                                ui.painter().rect_filled(
                                    cr,
                                    CornerRadius::same(8),
                                    if is_sel {
                                        tokens.selected_row_bg
                                    } else if cresp.hovered() {
                                        tokens.control_hover
                                    } else {
                                        tokens.control_fill
                                    },
                                );
                                ui.painter().rect_stroke(
                                    cr,
                                    CornerRadius::same(8),
                                    Stroke::new(
                                        1.0,
                                        if is_sel {
                                            tokens.selected_row_border
                                        } else {
                                            tokens.border_subtle
                                        },
                                    ),
                                    StrokeKind::Inside,
                                );
                                let cb = Rect::from_center_size(
                                    Pos2::new(cr.left() + 16.0, cr.center().y),
                                    Vec2::splat(15.0),
                                );
                                paint_candy_checkbox_in(ui, &mut state.icons, cb, is_sel, tokens);
                                ui.painter().text(
                                    Pos2::new(cr.left() + 30.0, cr.center().y),
                                    Align2::LEFT_CENTER,
                                    format!(".{ext}"),
                                    FontId::monospace(FONT_XS),
                                    if is_sel {
                                        tokens.fg_primary
                                    } else {
                                        tokens.fg_secondary
                                    },
                                );
                                if cresp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if cresp.clicked() {
                                    if is_sel {
                                        state
                                            .settings
                                            .associations
                                            .selected_extensions
                                            .retain(|s| s != ext);
                                    } else {
                                        state
                                            .settings
                                            .associations
                                            .selected_extensions
                                            .push(ext.to_string());
                                    }
                                    state.save_settings();
                                }
                            }
                        });
                    }
                }
            });
    }
}

fn render_tab_advanced(state: &mut PlayerState, ui: &mut egui::Ui, tokens: &ThemeTokens) {
    settings_group(ui, "硬件与图形引擎", tokens, |ui| {
        let dec_idx = usize::from(state.settings.advanced.decode_strategy == DecodeStrategy::ForceSoftware);
        settings_row(ui, "视频解码策略", Some("自动硬件零拷贝在 Win10/11 走 D3D11VA，Win7 自动兼容"), false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["自动硬解", "强制软解"], Some(dec_idx), tokens) {
                state.settings.advanced.decode_strategy = if i == 0 {
                    DecodeStrategy::AutoHardwareZeroCopy
                } else {
                    DecodeStrategy::ForceSoftware
                };
                state.save_settings();
            }
        });
        let gpu_idx = match state.settings.advanced.gpu_preference {
            GpuPreference::Auto => 0,
            GpuPreference::Integrated => 1,
            GpuPreference::Discrete => 2,
        };
        settings_row(ui, "多显卡偏好", None, false, tokens, |ui| {
            if let Some(i) = pill_group(ui, &["自动", "集显省电", "独显性能"], Some(gpu_idx), tokens) {
                state.settings.advanced.gpu_preference = match i {
                    0 => GpuPreference::Auto,
                    1 => GpuPreference::Integrated,
                    _ => GpuPreference::Discrete,
                };
                state.save_settings();
            }
        });
        settings_row(
            ui,
            "当前渲染后端",
            Some(&format!(
                "{} · {} ({})",
                state.renderer_diag.os_label,
                state.renderer_diag.kind.display_name(),
                state.renderer_diag.renderer
            )),
            false,
            tokens,
            |ui| {
                if secondary_button(ui, "查看完整规格", ButtonTone::Normal, false, tokens).clicked() {
                    state.show_settings = false;
                    state.show_specs_card = true;
                }
            },
        );
        settings_row(ui, "开启调试日志", Some("默认关闭，开启后写入 data/logs/"), true, tokens, |ui| {
            if toggle_switch(ui, &mut state.settings.advanced.debug_logging, tokens).clicked() {
                state.save_settings();
            }
        });
    });

    settings_group(ui, "维护与便携数据", tokens, |ui| {
        let data_dir_str = state.data_dir.display().to_string();
        settings_row(ui, "便携配置目录", Some(&data_dir_str), false, tokens, |ui| {
            if secondary_button(ui, "打开目录", ButtonTone::Normal, false, tokens).clicked() {
                let _ = state.platform.open_directory(&state.data_dir);
            }
        });
        let confirm = state
            .ui
            .factory_reset_confirm_until
            .is_some_and(|t| Instant::now() < t);
        if confirm {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        settings_row(
            ui,
            "恢复出厂设置",
            Some("将重置所有偏好与自定义快捷键（不删除本地媒体文件）"),
            true,
            tokens,
            |ui| {
                let lbl = if confirm {
                    "再次点击确认重置"
                } else {
                    "恢复出厂设置"
                };
                let tone = if confirm {
                    ButtonTone::Amber
                } else {
                    ButtonTone::Danger
                };
                if secondary_button(ui, lbl, tone, false, tokens).clicked() {
                    if confirm {
                        state.settings = Settings::default();
                        state.keymaps.custom_overrides.clear();
                        state.i18n = I18nDict::load(state.settings.general.language);
                        state.save_settings();
                        state.ui.factory_reset_confirm_until = None;
                        state.show_toast("已恢复出厂默认设置");
                    } else {
                        state.ui.factory_reset_confirm_until =
                            Some(Instant::now() + Duration::from_secs(3));
                    }
                }
            },
        );
    });
}

fn capture_pressed_chord(ctx: &egui::Context) -> Option<String> {
    ctx.input(|i| {
        for ev in &i.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = ev
            {
                let mut parts: Vec<&str> = Vec::new();
                if modifiers.ctrl || modifiers.command {
                    parts.push("Ctrl");
                }
                if modifiers.alt {
                    parts.push("Alt");
                }
                if modifiers.shift {
                    parts.push("Shift");
                }
                let name = match key {
                    Key::Space => "Space",
                    Key::Enter => "Enter",
                    Key::Tab => "Tab",
                    Key::Backspace => "Backspace",
                    Key::ArrowLeft => "Left",
                    Key::ArrowRight => "Right",
                    Key::ArrowUp => "Up",
                    Key::ArrowDown => "Down",
                    Key::PageUp => "PageUp",
                    Key::PageDown => "PageDown",
                    Key::OpenBracket => "[",
                    Key::CloseBracket => "]",
                    Key::A => "A",
                    Key::B => "B",
                    Key::C => "C",
                    Key::D => "D",
                    Key::E => "E",
                    Key::F => "F",
                    Key::G => "G",
                    Key::H => "H",
                    Key::I => "I",
                    Key::J => "J",
                    Key::K => "K",
                    Key::L => "L",
                    Key::M => "M",
                    Key::N => "N",
                    Key::O => "O",
                    Key::P => "P",
                    Key::Q => "Q",
                    Key::R => "R",
                    Key::S => "S",
                    Key::T => "T",
                    Key::U => "U",
                    Key::V => "V",
                    Key::W => "W",
                    Key::X => "X",
                    Key::Y => "Y",
                    Key::Z => "Z",
                    Key::F1 => "F1",
                    Key::F2 => "F2",
                    Key::F3 => "F3",
                    Key::F4 => "F4",
                    Key::F5 => "F5",
                    Key::F6 => "F6",
                    Key::F7 => "F7",
                    Key::F8 => "F8",
                    Key::F9 => "F9",
                    Key::F10 => "F10",
                    Key::F11 => "F11",
                    Key::F12 => "F12",
                    _ => continue,
                };
                parts.push(name);
                return Some(parts.join("+"));
            }
        }
        None
    })
}
