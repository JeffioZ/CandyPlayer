//! Non-reentrant async Win32 STA / macOS file & folder picker helpers.
//!
//! Why dedicated OS threads instead of synchronous `rfd` inside GPUI listeners:
//! GPUI event listeners execute while `AppCell` (`RefCell<App>`) is mutably borrowed inside `WndProc`.
//! Spinning a synchronous Win32 modal `IFileOpenDialog::Show()` on the UI thread immediately dispatches
//! `WM_ACTIVATE` / `WM_KILLFOCUS` back into `WndProc`, causing a re-entrant `BorrowMutError` abort.
//! Running `rfd::FileDialog` on a dedicated STA worker thread and awaiting an `async_channel` completely
//! decouples the OS modal message loop from GPUI's render/event borrow.

use crate::app_shell::PlayerShell;
use candy_core::associations::{
    ExtensionMediaRole, FORMAT_CATALOG, LYRICS_EXTENSIONS, SUBTITLE_EXTENSIONS,
};
use candy_core::playlist::io::{ImportedEntry, export_m3u8};
use candy_core::subtitle::lyrics::load_lyrics_from_file;
use candy_engine::thumbnail::compose_contact_sheet;
use gpui::Context;
use image::{Rgb, RgbImage};
use std::sync::atomic::{AtomicBool, Ordering};

static DIALOG_OPEN_LOCK: AtomicBool = AtomicBool::new(false);

fn all_media_extensions() -> Vec<&'static str> {
    FORMAT_CATALOG.iter().map(|entry| entry.ext).collect()
}

fn audio_extensions() -> Vec<&'static str> {
    FORMAT_CATALOG
        .iter()
        .filter(|entry| entry.role == ExtensionMediaRole::Audio)
        .map(|entry| entry.ext)
        .collect()
}

fn playlist_extensions() -> Vec<&'static str> {
    FORMAT_CATALOG
        .iter()
        .filter(|entry| entry.role == ExtensionMediaRole::Playlist)
        .map(|entry| entry.ext)
        .collect()
}

fn run_sta_dialog<T: Send + 'static>(
    pinned_hwnd: Option<isize>,
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> async_channel::Receiver<Option<T>> {
    let (tx, rx) = async_channel::bounded(1);
    if DIALOG_OPEN_LOCK.swap(true, Ordering::AcqRel) {
        let _ = tx.try_send(None);
        return rx;
    }
    #[cfg(target_os = "windows")]
    if let Some(hwnd) = pinned_hwnd {
        candy_platform::windows::video_host::DualLayerHdrHost::set_topmost_raw(hwnd, false);
    }
    let _ = std::thread::Builder::new()
        .name("candy-file-dialog".into())
        .spawn(move || {
            struct Guard(Option<isize>);
            impl Drop for Guard {
                fn drop(&mut self) {
                    #[cfg(target_os = "windows")]
                    if let Some(hwnd) = self.0 {
                        candy_platform::windows::video_host::DualLayerHdrHost::set_topmost_raw(
                            hwnd, true,
                        );
                    }
                    DIALOG_OPEN_LOCK.store(false, Ordering::Release);
                }
            }
            let _guard = Guard(pinned_hwnd);
            let out = job();
            let _ = tx.send_blocking(out);
        });
    rx
}

impl PlayerShell {
    fn pinned_hwnd_for_dialog(&self) -> Option<isize> {
        #[cfg(target_os = "windows")]
        if self.ctrl.is_pinned() {
            return self.hdr_host.map(|h| h.ui_hwnd);
        }
        None
    }

    pub fn open_files_async(&mut self, cx: &mut Context<Self>) {
        self.ctrl.active_popover = None;
        self.ctrl.context_menu_pos = None;
        let title = self.ctrl.i18n.tr("open_local_file").to_string();
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), move || {
            let exts = all_media_extensions();
            rfd::FileDialog::new()
                .set_title(title)
                .add_filter("音视频与播放列表", &exts)
                .add_filter("所有文件 (*.*)", &["*"])
                .pick_files()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(paths)) = rx.recv().await
                && !paths.is_empty()
            {
                let _ = weak.update(cx, |this, cx| {
                    if let Some(first) = paths.first() {
                        this.ctrl.open_path(first.clone(), true);
                    }
                    if paths.len() > 1 {
                        this.ctrl.enqueue_paths(&paths[1..], "");
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_folder_async(&mut self, cx: &mut Context<Self>) {
        self.ctrl.active_popover = None;
        self.ctrl.context_menu_pos = None;
        let title = self.ctrl.i18n.tr("open_folder").to_string();
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), move || {
            rfd::FileDialog::new().set_title(title).pick_folder()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(folder)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.enqueue_directory(&folder, true);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn import_playlist_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            let exts = playlist_extensions();
            rfd::FileDialog::new()
                .set_title("导入播放列表")
                .add_filter("播放列表", &exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.open_path(p, false);
                    this.ctrl.show_hud("已导入播放列表", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_playlist_async(&mut self, cx: &mut Context<Self>) {
        let entries: Vec<ImportedEntry> = self
            .ctrl
            .playlist_items
            .iter()
            .map(|i| ImportedEntry {
                path_or_url: i.path.clone(),
                title: Some(i.title.clone()),
                duration_sec: (i.duration_sec > 0.0).then_some(i.duration_sec),
            })
            .collect();
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            rfd::FileDialog::new()
                .set_title("导出播放列表 (.m3u8)")
                .set_file_name("CandyPlayer.m3u8")
                .add_filter("M3U8 播放列表", &["m3u8"])
                .save_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(dest)) = rx.recv().await {
                let text = export_m3u8(&entries);
                let ok = candy_core::config::atomic_write_bytes(&dest, text.as_bytes()).is_ok();
                let _ = weak.update(cx, |this, cx| {
                    if ok {
                        this.ctrl.show_hud("已导出播放列表 (.m3u8)", None, false);
                    } else {
                        this.ctrl
                            .show_hud("导出播放列表失败，请检查目标目录写入权限", None, true);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_audio_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            let exts = audio_extensions();
            rfd::FileDialog::new()
                .set_title("添加外挂音轨")
                .add_filter("外挂音轨", &exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    if this.ctrl.engine.add_external_audio(&p).is_ok() {
                        this.ctrl.show_hud("已挂载外挂音轨", None, false);
                    } else {
                        this.ctrl
                            .show_hud("挂载外挂音轨失败，请确认文件格式受支持", None, true);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_subtitle_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            let exts = SUBTITLE_EXTENSIONS;
            rfd::FileDialog::new()
                .set_title("添加外挂字幕")
                .add_filter("字幕文件", exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    if this.ctrl.engine.add_external_subtitle(&p).is_ok() {
                        this.ctrl.show_hud("已挂载外挂字幕", None, false);
                    } else {
                        this.ctrl
                            .show_hud("挂载外挂字幕失败，请确认文件编码与格式", None, true);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_lyrics_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            let mut exts = LYRICS_EXTENSIONS.to_vec();
            exts.extend_from_slice(&["srt", "vtt", "ass", "txt"]);
            rfd::FileDialog::new()
                .set_title("加载歌词")
                .add_filter("歌词文件", &exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let doc = load_lyrics_from_file(&p);
                let _ = weak.update(cx, |this, cx| {
                    if doc.is_some() {
                        this.ctrl.current_lyrics = doc;
                        this.ctrl.show_hud("已加载外挂歌词", None, false);
                    } else {
                        this.ctrl
                            .show_hud("无法读取该歌词文件，请检查内容或编码", None, true);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn pick_screenshot_dir_async(&mut self, cx: &mut Context<Self>) {
        let current = self.ctrl.resolved_screenshot_dir();
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), move || {
            let mut dlg = rfd::FileDialog::new().set_title("选择截图与 GIF 保存目录");
            if current.is_dir() {
                dlg = dlg.set_directory(&current);
            }
            dlg.pick_folder()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(folder)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.settings.playback.screenshot_dir = Some(folder);
                    let _ = this.ctrl.settings.save_atomic(&this.ctrl.paths.config_toml);
                    this.ctrl.show_hud("已更新截图保存目录", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_gif_clip_async(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.ctrl.snapshot.media_path.clone().filter(|p| p.is_file()) else {
            self.ctrl.show_hud("当前媒体不支持导出 GIF", None, true);
            return;
        };
        if self.ctrl.gif_exporting {
            return;
        }
        self.ctrl.gif_exporting = true;
        let start = self.ctrl.gif_start_sec.max(0.0);
        let dur = self.ctrl.gif_duration_sec.clamp(1.0, 15.0);
        let width = self.ctrl.gif_width;
        let fps = self.ctrl.gif_fps;
        let out_dir = self.ctrl.resolved_screenshot_dir();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let dest = out_dir.join(format!("CandyPlayer_GIF_{ts}.gif"));
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        let dest_for_bg = dest.clone();
        let _ = std::thread::Builder::new()
            .name("candy-gif-export".into())
            .spawn(move || {
                let ok = run_ffmpeg_gif_export(&src, &dest_for_bg, start, dur, width, fps);
                let _ = tx.send_blocking(ok);
            });

        cx.spawn(async move |weak, cx| {
            let ok = rx.recv().await.unwrap_or(false);
            let _ = weak.update(cx, |this, cx| {
                this.ctrl.gif_exporting = false;
                if ok {
                    this.ctrl
                        .close_child_window(crate::child_window::ChildWindowKind::GifSnap);
                    this.ctrl.show_hud(
                        format!("GIF 已保存：{}", crate::controller::file_name_str(&dest)),
                        None,
                        false,
                    );
                } else {
                    this.ctrl.show_hud("GIF 导出失败（请确认系统已安装 ffmpeg）", None, true);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_contact_sheet_async(&mut self, cx: &mut Context<Self>) {
        if self.ctrl.contact_sheet_exporting {
            return;
        }
        let grid = u32::from(self.ctrl.contact_sheet_grid);
        let with_header = self.ctrl.contact_sheet_header;
        let media_path = self.ctrl.snapshot.media_path.clone();
        let duration_sec = self.ctrl.snapshot.duration_sec;
        let rx = run_sta_dialog(self.pinned_hwnd_for_dialog(), || {
            rfd::FileDialog::new()
                .set_title("保存缩略图预览墙")
                .set_file_name("CandyPlayer_ContactSheet.png")
                .add_filter("PNG 图像", &["png"])
                .save_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(dest)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.contact_sheet_exporting = true;
                    cx.notify();
                });
                let (done_tx, done_rx) = async_channel::bounded(1);
                let spawn_ok = std::thread::Builder::new()
                    .name("candy-contact-sheet".into())
                    .spawn(move || {
                        let ok = save_grid_image(
                            &dest,
                            media_path.as_deref(),
                            duration_sec,
                            grid,
                            with_header,
                        );
                        let _ = done_tx.send_blocking(ok);
                    })
                    .is_ok();
                let ok = if spawn_ok {
                    done_rx.recv().await.unwrap_or(false)
                } else {
                    false
                };
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.contact_sheet_exporting = false;
                    if ok {
                        this.ctrl
                            .close_child_window(crate::child_window::ChildWindowKind::ContactSheet);
                        this.ctrl.show_hud("已导出缩略图预览墙", None, false);
                    } else {
                        this.ctrl.show_hud(
                            "导出缩略图预览墙失败，请确认目录可写且已安装 ffmpeg",
                            None,
                            true,
                        );
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn run_ffmpeg_gif_export(
    src: &std::path::Path,
    dest: &std::path::Path,
    start_sec: f64,
    dur_sec: f64,
    width: u16,
    fps: u8,
) -> bool {
    let filter = format!(
        "fps={fps},scale={width}:-1:flags=lanczos,split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3"
    );
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-ss",
        &format!("{start_sec:.2}"),
        "-t",
        &format!("{dur_sec:.2}"),
        "-i",
    ])
    .arg(src)
    .args(["-vf", &filter, "-loop", "0"])
    .arg(dest);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.status().is_ok_and(|s| s.success()) && dest.is_file()
}

fn save_grid_image(
    dest: &std::path::Path,
    media_path: Option<&std::path::Path>,
    duration_sec: f64,
    grid: u32,
    with_header: bool,
) -> bool {
    let total = (grid * grid) as usize;
    let mut tiles: Vec<RgbImage> = Vec::with_capacity(total);

    if let Some(src) = media_path
        && src.is_file()
    {
        let stamps = candy_engine::thumbnail::plan_contact_sheet_timestamps(
            duration_sec.max(30.0),
            grid as usize,
        );
        for (idx, ts) in stamps.into_iter().enumerate() {
            if let Some(frame) = extract_ffmpeg_frame_non_black(src, ts, idx) {
                tiles.push(frame);
            } else {
                break;
            }
        }
    }

    // Never silently output a blank solid-gray PNG when ffmpeg is missing or decoding yielded 0 frames.
    if tiles.is_empty() {
        return false;
    }

    if tiles.len() < total {
        tiles.resize_with(total, || RgbImage::from_pixel(320, 180, Rgb([22, 28, 38])));
    }

    compose_contact_sheet(&tiles, grid, with_header)
        .ok()
        .and_then(|sheet| sheet.save(dest).ok())
        .is_some()
}

fn extract_ffmpeg_frame_non_black(
    src: &std::path::Path,
    ts_sec: f64,
    idx: usize,
) -> Option<RgbImage> {
    let tmp = std::env::temp_dir().join(format!(
        "candy_cs_{}_{idx}.png",
        std::process::id()
    ));
    for offset in [0.0f64, 2.5] {
        let seek = format!("{:.2}", (ts_sec + offset).max(0.0));
        let mut cmd = std::process::Command::new("ffmpeg");
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-ss",
            &seek,
            "-i",
        ])
        .arg(src)
        .args(["-frames:v", "1", "-vf", "scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2:color=#0B0E14"])
        .arg(&tmp);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let ok = cmd.status().is_ok_and(|s| s.success());
        if !ok {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
        if let Ok(dyn_img) = image::open(&tmp) {
            let rgb = dyn_img.to_rgb8();
            let _ = std::fs::remove_file(&tmp);
            if candy_engine::thumbnail::is_non_black_frame(&rgb) || offset > 0.0 {
                return Some(rgb);
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    None
}
