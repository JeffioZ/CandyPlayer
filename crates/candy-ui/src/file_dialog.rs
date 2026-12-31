//! Non-reentrant async file & folder picker helpers + FFmpeg GIF / contact sheet export.
//!
//! Platform dispatch:
//! - On Windows, GPUI listeners run while `AppCell` is mutably borrowed inside `WndProc`; running a
//!   synchronous Win32 modal `IFileOpenDialog::Show()` on the UI thread re-enters `WndProc` and
//!   aborts with `BorrowMutError`. We therefore run `rfd::FileDialog` on a dedicated STA thread.
//! - On macOS (AppKit requires panels on the main thread) and Linux (XDG Portal), `rfd::AsyncFileDialog`
//!   dispatches cleanly without blocking GPUI or crashing AppKit off-main-thread.

use crate::app_shell::PlayerShell;
use candy_core::associations::{
    ExtensionMediaRole, FORMAT_CATALOG, LYRICS_EXTENSIONS, SUBTITLE_EXTENSIONS,
};
use candy_core::playlist::io::{ImportedEntry, export_m3u8};
use candy_core::subtitle::lyrics::load_lyrics_from_file;
use candy_engine::thumbnail::compose_contact_sheet;
use gpui::Context;
use image::{Rgb, RgbImage};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static DIALOG_OPEN_LOCK: AtomicBool = AtomicBool::new(false);

struct DialogGuard(Option<isize>);
impl Drop for DialogGuard {
    fn drop(&mut self) {
        if let Some(hwnd) = self.0 {
            candy_platform::video_host::set_topmost_raw(hwnd, true);
        }
        DIALOG_OPEN_LOCK.store(false, Ordering::Release);
    }
}

fn acquire_dialog_guard(pinned_hwnd: Option<isize>) -> Option<DialogGuard> {
    if DIALOG_OPEN_LOCK.swap(true, Ordering::AcqRel) {
        return None;
    }
    if let Some(hwnd) = pinned_hwnd {
        candy_platform::video_host::set_topmost_raw(hwnd, false);
    }
    Some(DialogGuard(pinned_hwnd))
}

enum DialogMode {
    PickFile,
    PickFiles,
    PickFolder,
    SaveFile(&'static str),
}

struct DialogSpec {
    title: String,
    mode: DialogMode,
    filters: Vec<(&'static str, Vec<&'static str>)>,
    directory: Option<PathBuf>,
}

enum DialogResult {
    Single(PathBuf),
    Multiple(Vec<PathBuf>),
}

async fn run_dialog_async(pinned_hwnd: Option<isize>, spec: DialogSpec) -> Option<DialogResult> {
    let guard = acquire_dialog_guard(pinned_hwnd)?;

    #[cfg(target_os = "windows")]
    {
        let (tx, rx) = async_channel::bounded(1);
        let _ = std::thread::Builder::new()
            .name("candy-file-dialog".into())
            .spawn(move || {
                let _guard = guard;
                let mut dlg = rfd::FileDialog::new().set_title(spec.title);
                if let Some(dir) = spec.directory.filter(|d| d.is_dir()) {
                    dlg = dlg.set_directory(dir);
                }
                for (name, exts) in &spec.filters {
                    dlg = dlg.add_filter(*name, exts);
                }
                let out = match spec.mode {
                    DialogMode::PickFile => dlg.pick_file().map(DialogResult::Single),
                    DialogMode::PickFiles => dlg.pick_files().map(DialogResult::Multiple),
                    DialogMode::PickFolder => dlg.pick_folder().map(DialogResult::Single),
                    DialogMode::SaveFile(fname) => {
                        dlg.set_file_name(fname).save_file().map(DialogResult::Single)
                    }
                };
                let _ = tx.send_blocking(out);
            });
        rx.recv().await.ok().flatten()
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _guard = guard;
        let mut dlg = rfd::AsyncFileDialog::new().set_title(spec.title);
        if let Some(dir) = spec.directory.filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(dir);
        }
        for (name, exts) in &spec.filters {
            dlg = dlg.add_filter(*name, exts);
        }
        match spec.mode {
            DialogMode::PickFile => dlg
                .pick_file()
                .await
                .map(|h| DialogResult::Single(h.path().to_path_buf())),
            DialogMode::PickFiles => dlg.pick_files().await.map(|list| {
                DialogResult::Multiple(list.into_iter().map(|h| h.path().to_path_buf()).collect())
            }),
            DialogMode::PickFolder => dlg
                .pick_folder()
                .await
                .map(|h| DialogResult::Single(h.path().to_path_buf())),
            DialogMode::SaveFile(fname) => dlg
                .set_file_name(fname)
                .save_file()
                .await
                .map(|h| DialogResult::Single(h.path().to_path_buf())),
        }
    }
}

fn exts_by_role(role: Option<ExtensionMediaRole>) -> Vec<&'static str> {
    FORMAT_CATALOG
        .iter()
        .filter(|e| role.is_none_or(|r| e.role == r))
        .map(|e| e.ext)
        .collect()
}

impl PlayerShell {
    fn pinned_hwnd_for_dialog(&self) -> Option<isize> {
        self.ctrl
            .is_pinned()
            .then(|| self.video_host.as_ref().and_then(|h| h.ui_window_raw()))
            .flatten()
    }

    fn spawn_single_dialog(
        &mut self,
        spec: DialogSpec,
        cx: &mut Context<Self>,
        on_pick: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let pinned = self.pinned_hwnd_for_dialog();
        cx.spawn(async move |weak, cx| {
            if let Some(DialogResult::Single(path)) = run_dialog_async(pinned, spec).await {
                let _ = weak.update(cx, |this, cx| {
                    on_pick(this, path, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_files_async(&mut self, cx: &mut Context<Self>) {
        self.ctrl.active_popover = None;
        self.ctrl.context_menu_pos = None;
        let pinned = self.pinned_hwnd_for_dialog();
        let spec = DialogSpec {
            title: self.ctrl.i18n.tr("open_local_file").to_string(),
            mode: DialogMode::PickFiles,
            filters: vec![
                ("音视频与播放列表", exts_by_role(None)),
                ("所有文件 (*.*)", vec!["*"]),
            ],
            directory: None,
        };
        cx.spawn(async move |weak, cx| {
            if let Some(DialogResult::Multiple(paths)) = run_dialog_async(pinned, spec).await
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
        self.spawn_single_dialog(
            DialogSpec {
                title,
                mode: DialogMode::PickFolder,
                filters: Vec::new(),
                directory: None,
            },
            cx,
            |this, folder, cx| this.enqueue_directory_async(folder, true, cx),
        );
    }

    pub fn import_playlist_async(&mut self, cx: &mut Context<Self>) {
        self.spawn_single_dialog(
            DialogSpec {
                title: "导入播放列表".into(),
                mode: DialogMode::PickFile,
                filters: vec![("播放列表", exts_by_role(Some(ExtensionMediaRole::Playlist)))],
                directory: None,
            },
            cx,
            |this, p, _| {
                this.ctrl.open_path(p, false);
                this.ctrl.show_hud("已导入播放列表", None, false);
            },
        );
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
        let pinned = self.pinned_hwnd_for_dialog();
        let spec = DialogSpec {
            title: "导出播放列表 (.m3u8)".into(),
            mode: DialogMode::SaveFile("CandyPlayer.m3u8"),
            filters: vec![("M3U8 播放列表", vec!["m3u8"])],
            directory: None,
        };
        cx.spawn(async move |weak, cx| {
            if let Some(DialogResult::Single(dest)) = run_dialog_async(pinned, spec).await {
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
        self.spawn_single_dialog(
            DialogSpec {
                title: "添加外挂音轨".into(),
                mode: DialogMode::PickFile,
                filters: vec![("外挂音轨", exts_by_role(Some(ExtensionMediaRole::Audio)))],
                directory: None,
            },
            cx,
            |this, p, _| {
                if this.ctrl.engine.add_external_audio(&p).is_ok() {
                    this.ctrl.show_hud("已挂载外挂音轨", None, false);
                } else {
                    this.ctrl
                        .show_hud("挂载外挂音轨失败，请确认文件格式受支持", None, true);
                }
            },
        );
    }

    pub fn load_external_subtitle_async(&mut self, cx: &mut Context<Self>) {
        self.spawn_single_dialog(
            DialogSpec {
                title: "添加外挂字幕".into(),
                mode: DialogMode::PickFile,
                filters: vec![("字幕文件", SUBTITLE_EXTENSIONS.to_vec())],
                directory: None,
            },
            cx,
            |this, p, _| {
                if this.ctrl.engine.add_external_subtitle(&p).is_ok() {
                    this.ctrl.show_hud("已挂载外挂字幕", None, false);
                } else {
                    this.ctrl
                        .show_hud("挂载外挂字幕失败，请确认文件编码与格式", None, true);
                }
            },
        );
    }

    pub fn load_external_lyrics_async(&mut self, cx: &mut Context<Self>) {
        let mut exts = LYRICS_EXTENSIONS.to_vec();
        exts.extend_from_slice(&["srt", "vtt", "ass", "txt"]);
        let pinned = self.pinned_hwnd_for_dialog();
        let spec = DialogSpec {
            title: "加载歌词".into(),
            mode: DialogMode::PickFile,
            filters: vec![("歌词文件", exts)],
            directory: None,
        };
        cx.spawn(async move |weak, cx| {
            if let Some(DialogResult::Single(p)) = run_dialog_async(pinned, spec).await {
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
        self.spawn_single_dialog(
            DialogSpec {
                title: "选择截图与 GIF 保存目录".into(),
                mode: DialogMode::PickFolder,
                filters: Vec::new(),
                directory: Some(current),
            },
            cx,
            |this, folder, _| {
                this.ctrl.mutate_settings(|s| s.playback.screenshot_dir = Some(folder));
                this.ctrl.show_hud("已更新截图保存目录", None, false);
            },
        );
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
                    this.ctrl
                        .show_hud("GIF 导出失败（请确认系统已安装 ffmpeg）", None, true);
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
        let pinned = self.pinned_hwnd_for_dialog();
        let spec = DialogSpec {
            title: "保存缩略图预览墙".into(),
            mode: DialogMode::SaveFile("CandyPlayer_ContactSheet.png"),
            filters: vec![("PNG 图像", vec!["png"])],
            directory: None,
        };
        cx.spawn(async move |weak, cx| {
            if let Some(DialogResult::Single(dest)) = run_dialog_async(pinned, spec).await {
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

fn ffmpeg_cmd() -> std::process::Command {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

fn run_ffmpeg_gif_export(
    src: &Path,
    dest: &Path,
    start_sec: f64,
    dur_sec: f64,
    width: u16,
    fps: u8,
) -> bool {
    let filter = format!(
        "fps={fps},scale={width}:-1:flags=lanczos,split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3"
    );
    ffmpeg_cmd()
        .args(["-ss", &format!("{start_sec:.2}"), "-t", &format!("{dur_sec:.2}"), "-i"])
        .arg(src)
        .args(["-vf", &filter, "-loop", "0"])
        .arg(dest)
        .status()
        .is_ok_and(|s| s.success())
        && dest.is_file()
}

fn save_grid_image(
    dest: &Path,
    media_path: Option<&Path>,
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

fn extract_ffmpeg_frame_non_black(src: &Path, ts_sec: f64, idx: usize) -> Option<RgbImage> {
    let tmp = std::env::temp_dir().join(format!("candy_cs_{}_{idx}.png", std::process::id()));
    for offset in [0.0f64, 2.5] {
        let seek = format!("{:.2}", (ts_sec + offset).max(0.0));
        let ok = ffmpeg_cmd()
            .args(["-ss", &seek, "-i"])
            .arg(src)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=320:180:force_original_aspect_ratio=decrease,pad=320:180:(ow-iw)/2:(oh-ih)/2:color=#0B0E14",
            ])
            .arg(&tmp)
            .status()
            .is_ok_and(|s| s.success());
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
