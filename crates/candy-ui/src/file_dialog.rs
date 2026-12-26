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
use std::path::PathBuf;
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

fn run_sta_dialog<T: Send + 'static>(job: impl FnOnce() -> Option<T> + Send + 'static) -> async_channel::Receiver<Option<T>> {
    let (tx, rx) = async_channel::bounded(1);
    if DIALOG_OPEN_LOCK.swap(true, Ordering::AcqRel) {
        let _ = tx.try_send(None);
        return rx;
    }
    let _ = std::thread::Builder::new()
        .name("candy-file-dialog".into())
        .spawn(move || {
            struct Guard;
            impl Drop for Guard {
                fn drop(&mut self) {
                    DIALOG_OPEN_LOCK.store(false, Ordering::Release);
                }
            }
            let _guard = Guard;
            let out = job();
            let _ = tx.send_blocking(out);
        });
    rx
}

impl PlayerShell {
    pub fn open_files_async(&mut self, cx: &mut Context<Self>) {
        self.ctrl.active_popover = None;
        self.ctrl.context_menu_pos = None;
        let title = self.ctrl.i18n.tr("open_local_file").to_string();
        let rx = run_sta_dialog(move || {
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
        let rx = run_sta_dialog(move || rfd::FileDialog::new().set_title(title).pick_folder());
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
        let rx = run_sta_dialog(|| {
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
        let rx = run_sta_dialog(|| {
            rfd::FileDialog::new()
                .set_title("导出播放列表 (.m3u8)")
                .set_file_name("CandyPlayer.m3u8")
                .add_filter("M3U8 播放列表", &["m3u8"])
                .save_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(dest)) = rx.recv().await {
                let text = export_m3u8(&entries);
                let _ = candy_core::config::atomic_write_bytes(&dest, text.as_bytes());
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.show_hud("已导出播放列表 (.m3u8)", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_audio_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(|| {
            let exts = audio_extensions();
            rfd::FileDialog::new()
                .set_title("添加外挂音轨")
                .add_filter("外挂音轨", &exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    let _ = this.ctrl.engine.add_external_audio(&p);
                    this.ctrl.show_hud("已挂载外挂音轨", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_subtitle_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(|| {
            rfd::FileDialog::new()
                .set_title("添加外挂字幕")
                .add_filter("字幕文件", SUBTITLE_EXTENSIONS)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let _ = weak.update(cx, |this, cx| {
                    let _ = this.ctrl.engine.add_external_subtitle(&p);
                    this.ctrl.show_hud("已挂载外挂字幕", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_external_lyrics_async(&mut self, cx: &mut Context<Self>) {
        let rx = run_sta_dialog(|| {
            let mut exts = LYRICS_EXTENSIONS.to_vec();
            exts.extend_from_slice(&["srt", "vtt", "ass", "txt"]);
            rfd::FileDialog::new()
                .set_title("加载同步歌词")
                .add_filter("歌词文件", &exts)
                .pick_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(p)) = rx.recv().await {
                let doc = load_lyrics_from_file(&p);
                let _ = weak.update(cx, |this, cx| {
                    this.ctrl.current_lyrics = doc;
                    this.ctrl.show_hud("已加载外挂歌词", None, false);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn save_contact_sheet_async(&mut self, cx: &mut Context<Self>) {
        let grid = u32::from(self.ctrl.contact_sheet_grid);
        let with_header = self.ctrl.contact_sheet_header;
        let rx = run_sta_dialog(|| {
            rfd::FileDialog::new()
                .set_title("保存故事板缩略图")
                .set_file_name("CandyPlayer_ContactSheet.png")
                .add_filter("PNG 图像", &["png"])
                .save_file()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some(dest)) = rx.recv().await {
                let ok = save_grid_image(&dest, grid, with_header);
                let _ = weak.update(cx, |this, cx| {
                    if ok {
                        this.ctrl.active_popover = None;
                        this.ctrl.show_hud("已导出缩略图大图", None, false);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}

fn save_grid_image(dest: &PathBuf, grid: u32, with_header: bool) -> bool {
    let tiles = vec![RgbImage::from_pixel(320, 180, Rgb([22, 28, 38])); (grid * grid) as usize];
    compose_contact_sheet(&tiles, grid, with_header)
        .ok()
        .and_then(|sheet| sheet.save(dest).ok())
        .is_some()
}
