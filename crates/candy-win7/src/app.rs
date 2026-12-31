//! `CandyWin7App`: Single-window Win7-compatible Obsidian Glass media player powered by
//! `eframe`/`glow` (OpenGL 2.1+), `candy-core`, and `candy-engine` (`vo=libmpv` OpenGL Render API).

use crate::backdrop::{
    AudioBackdropPalette, BACKDROP_CROSSFADE_SECS, build_backdrop_color_image,
    decode_cover_from_bytes, decode_cover_from_path, ease_in_out_sine,
};
use crate::demo_tracks::{DEMO_TRACKS, parse_demo_lyrics, synthesize_demo_cover};
use crate::theme::{PALETTE, apply_candy_visuals, display_stem, format_timecode, setup_candy_fonts};
use crate::video_layer::{GlDiagnostics, make_mpv_video_paint_callback};
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::cover::{extract_embedded_cover_bytes, find_sibling_cover};
use candy_core::audio_meta::tags::{AudioMetadata, read_audio_metadata};
use candy_core::playlist::scan_folder_media;
use candy_core::subtitle::lyrics::{
    LyricDocument, find_companion_lyric_file, load_lyrics_from_file, parse_lyrics_str,
};
use candy_engine::backend::{EngineTelemetry, MockPlaybackEngine, PlaybackEngine};
use candy_engine::mpv::client::MpvPlaybackEngine;
use egui::{
    Align, Align2, Area, Color32, ColorImage, CornerRadius, FontId, Frame, Id, Key, Layout, Margin,
    Order, Pos2, Rect, ResizeDirection, RichText, ScrollArea, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2, ViewportCommand,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

const SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const HUD_IDLE_HIDE_SECS: f32 = 2.8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistSource {
    LocalFile(PathBuf),
    Demo(usize),
}

#[derive(Debug, Clone)]
pub struct PlaylistEntry {
    pub source: PlaylistSource,
    pub title: String,
    pub subtitle: String,
    pub is_audio: bool,
    pub badge: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StageMode {
    Empty,
    Video,
    Audio,
}

pub struct CandyWin7App {
    // Engine & OpenGL state
    engine: Arc<dyn PlaybackEngine>,
    mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
    mpv_init_error: Option<String>,
    gl_diag: GlDiagnostics,
    loaded_cjk_font: Option<String>,

    // Playlist & playback state
    playlist: Vec<PlaylistEntry>,
    current_index: Option<usize>,
    stage_mode: StageMode,
    telemetry: EngineTelemetry,
    demo_position_sec: f64,
    demo_duration_sec: f64,
    demo_paused: bool,
    volume: u16,
    muted: bool,
    speed: f64,
    last_frame_instant: Instant,

    // Audio stage metadata, cover & linear-light Gaussian backdrop crossfade
    track_title: String,
    track_artist: String,
    track_album: String,
    track_spec_badge: String,
    lyrics: Option<LyricDocument>,
    cover_tex: Option<TextureHandle>,
    cover_hash: Option<u64>,
    current_palette: AudioBackdropPalette,
    backdrop_tex: Option<TextureHandle>,
    prev_backdrop_tex: Option<TextureHandle>,
    backdrop_fade_started: Option<Instant>,

    // UI chrome state
    show_playlist: bool,
    show_diagnostics: bool,
    playlist_filter: String,
    mini_mode: bool,
    saved_normal_size: Vec2,
    is_maximized: bool,
    is_fullscreen: bool,
    hud_last_activity: Instant,
    toast_message: Option<(String, Instant)>,
    pending_initial_files: Vec<PathBuf>,
}

impl CandyWin7App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_files: Vec<PathBuf>) -> Self {
        let loaded_cjk_font = setup_candy_fonts(&cc.egui_ctx);
        apply_candy_visuals(&cc.egui_ctx);

        let gl_diag = cc
            .gl
            .as_deref()
            .map(GlDiagnostics::probe)
            .unwrap_or_default();

        let mut mpv_opengl: Option<Arc<MpvPlaybackEngine>> = None;
        let mut mpv_init_error: Option<String> = None;

        let engine: Arc<dyn PlaybackEngine> = match MpvPlaybackEngine::try_new_libmpv_opengl(None) {
            Ok(mpv) => {
                let mpv = Arc::new(mpv);
                if let Some(loader) = cc.get_proc_address.clone() {
                    let repaint_ctx = cc.egui_ctx.clone();
                    let wake_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                        repaint_ctx.request_repaint();
                    });
                    // SAFETY: `eframe` guarantees the OpenGL context is current during `CreationContext`.
                    match unsafe { mpv.attach_opengl_render_context(loader, wake_cb) } {
                        Ok(()) => {
                            mpv_opengl = Some(Arc::clone(&mpv));
                        }
                        Err(err) => {
                            mpv_init_error = Some(format!("libmpv OpenGL 渲染上下文挂载失败: {err:#}"));
                        }
                    }
                } else {
                    mpv_init_error = Some("eframe 未提供 OpenGL get_proc_address 回调".into());
                }
                mpv
            }
            Err(err) => {
                mpv_init_error = Some(format!("{err:#}"));
                Arc::new(MockPlaybackEngine::new())
            }
        };

        let _ = engine.set_volume(85);

        let default_palette = AudioBackdropPalette::mineral_cobalt();
        let default_backdrop = upload_texture(
            &cc.egui_ctx,
            "candy_backdrop_init",
            build_backdrop_color_image(default_palette),
        );

        let mut app = Self {
            engine,
            mpv_opengl,
            mpv_init_error,
            gl_diag,
            loaded_cjk_font,
            playlist: Vec::new(),
            current_index: None,
            stage_mode: StageMode::Empty,
            telemetry: EngineTelemetry::default(),
            demo_position_sec: 0.0,
            demo_duration_sec: 0.0,
            demo_paused: true,
            volume: 85,
            muted: false,
            speed: 1.0,
            last_frame_instant: Instant::now(),
            track_title: String::new(),
            track_artist: String::new(),
            track_album: String::new(),
            track_spec_badge: String::new(),
            lyrics: None,
            cover_tex: None,
            cover_hash: None,
            current_palette: default_palette,
            backdrop_tex: Some(default_backdrop),
            prev_backdrop_tex: None,
            backdrop_fade_started: None,
            show_playlist: false,
            show_diagnostics: false,
            playlist_filter: String::new(),
            mini_mode: false,
            saved_normal_size: Vec2::new(1120.0, 680.0),
            is_maximized: false,
            is_fullscreen: false,
            hud_last_activity: Instant::now(),
            toast_message: None,
            pending_initial_files: initial_files,
        };

        if !app.pending_initial_files.is_empty() {
            let paths = std::mem::take(&mut app.pending_initial_files);
            app.ingest_paths(&cc.egui_ctx, &paths, true);
        }

        app
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), Instant::now()));
    }

    fn is_demo_active(&self) -> bool {
        self.current_index
            .and_then(|i| self.playlist.get(i))
            .is_some_and(|e| matches!(e.source, PlaylistSource::Demo(_)))
    }

    fn active_position_sec(&self) -> f64 {
        if self.is_demo_active() {
            self.demo_position_sec
        } else {
            self.telemetry.position_sec
        }
    }

    fn active_duration_sec(&self) -> f64 {
        if self.is_demo_active() {
            self.demo_duration_sec
        } else {
            self.telemetry.duration_sec
        }
    }

    fn active_paused(&self) -> bool {
        if self.is_demo_active() {
            self.demo_paused
        } else {
            self.telemetry.paused
        }
    }

    fn load_demo_showcase(&mut self, ctx: &egui::Context) {
        self.playlist.clear();
        for (idx, track) in DEMO_TRACKS.iter().enumerate() {
            self.playlist.push(PlaylistEntry {
                source: PlaylistSource::Demo(idx),
                title: track.title.to_string(),
                subtitle: format!("{} · {}", track.artist, track.album),
                is_audio: true,
                badge: track.spec_badge.to_string(),
            });
        }
        self.show_playlist = true;
        self.play_index(ctx, 0);
        self.show_toast("已载入 Win7 纯音频舞台 & 歌词演示曲目");
    }

    fn ingest_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf], auto_play: bool) {
        let mut added_entries = Vec::new();
        for path in paths {
            if path.is_dir() {
                let scan = scan_folder_media(path);
                for (file, group) in scan.direct_files.into_iter().chain(scan.subdir_files) {
                    if let Some(entry) = entry_from_local_path(&file, Some(&group)) {
                        added_entries.push(entry);
                    }
                }
            } else if let Some(entry) = entry_from_local_path(path, None) {
                added_entries.push(entry);
            }
        }

        if added_entries.is_empty() {
            self.show_toast("未发现受支持的视频或音频文件");
            return;
        }

        let first_new_index = self.playlist.len();
        let count = added_entries.len();
        self.playlist.extend(added_entries);
        self.show_toast(format!("已加入 {count} 个媒体文件"));

        if auto_play || self.current_index.is_none() {
            self.play_index(ctx, first_new_index);
        }
    }

    fn play_index(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(entry) = self.playlist.get(idx).cloned() else {
            return;
        };
        self.current_index = Some(idx);
        self.hud_last_activity = Instant::now();

        match entry.source {
            PlaylistSource::Demo(demo_idx) => {
                let _ = self.engine.stop();
                let track = &DEMO_TRACKS[demo_idx % DEMO_TRACKS.len()];
                self.stage_mode = StageMode::Audio;
                self.demo_position_sec = 0.0;
                self.demo_duration_sec = track.duration_sec;
                self.demo_paused = false;
                self.track_title = track.title.to_string();
                self.track_artist = track.artist.to_string();
                self.track_album = track.album.to_string();
                self.track_spec_badge = track.spec_badge.to_string();
                self.lyrics = Some(parse_demo_lyrics(track));
                self.cover_hash = None;
                let cover_img = synthesize_demo_cover(track.cover_accent, track.cover_secondary);
                self.cover_tex = Some(upload_texture(
                    ctx,
                    format!("candy_demo_cover_{demo_idx}"),
                    cover_img,
                ));
                self.transition_backdrop(ctx, track.palette);
            }
            PlaylistSource::LocalFile(path) => {
                self.demo_paused = true;
                let is_audio = entry.is_audio;
                if let Err(err) = self.engine.load_media(&path, 0.0) {
                    self.show_toast(format!("加载失败: {err}"));
                }
                let _ = self.engine.set_speed(self.speed);
                let _ = self.engine.set_volume(self.volume);
                let _ = self.engine.set_muted(self.muted);

                if is_audio {
                    self.stage_mode = StageMode::Audio;
                    self.load_local_audio_presentation(ctx, &path);
                } else {
                    self.stage_mode = StageMode::Video;
                    self.track_title = display_stem(&path);
                    self.track_artist.clear();
                    self.track_album.clear();
                    self.track_spec_badge = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|s| s.to_ascii_uppercase())
                        .unwrap_or_else(|| "VIDEO".into());
                    self.lyrics = None;
                }
            }
        }
    }

    fn load_local_audio_presentation(&mut self, ctx: &egui::Context, path: &Path) {
        let meta: AudioMetadata = read_audio_metadata(path).unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("AUDIO");
        self.track_title = meta
            .title
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| display_stem(path));
        self.track_artist = meta
            .artist
            .clone()
            .or_else(|| meta.album_artist.clone())
            .unwrap_or_else(|| "未知艺术家".into());
        self.track_album = meta.album.clone().unwrap_or_default();
        self.track_spec_badge = meta.short_spec_badge(ext);

        let fallback_palette = if meta.is_hires() {
            AudioBackdropPalette::hi_res_amber()
        } else {
            AudioBackdropPalette::acoustic_indigo()
        };

        // Resolve cover art: embedded cover bytes -> sibling folder image -> procedural vinyl fallback.
        let decoded = extract_embedded_cover_bytes(path)
            .and_then(|bytes| decode_cover_from_bytes(&bytes, fallback_palette))
            .or_else(|| {
                find_sibling_cover(path)
                    .and_then(|p| decode_cover_from_path(&p, fallback_palette))
            });

        if let Some(cover) = decoded {
            // FNV-1a content-hash deduplication: zero cover texture flicker on same-album track switch!
            if self.cover_hash != Some(cover.content_hash) {
                self.cover_hash = Some(cover.content_hash);
                self.cover_tex = Some(upload_texture(
                    ctx,
                    format!("candy_cover_{:016x}", cover.content_hash),
                    cover.image,
                ));
            }
            self.transition_backdrop(ctx, cover.palette);
        } else {
            self.cover_hash = None;
            let accent = if meta.is_hires() {
                (218, 148, 68)
            } else {
                (140, 118, 224)
            };
            self.cover_tex = Some(upload_texture(
                ctx,
                "candy_vinyl_fallback",
                synthesize_demo_cover(accent, (32, 36, 52)),
            ));
            self.transition_backdrop(ctx, fallback_palette);
        }

        // Load companion LRC/ELRC/TTML/SRT file or embedded lyrics tag.
        self.lyrics = find_companion_lyric_file(path)
            .and_then(|p| load_lyrics_from_file(&p))
            .or_else(|| {
                meta.embedded_lyrics
                    .as_deref()
                    .map(|raw| parse_lyrics_str(raw, "lrc"))
            })
            .filter(|doc| !doc.lines.is_empty());
    }

    fn transition_backdrop(&mut self, ctx: &egui::Context, next_palette: AudioBackdropPalette) {
        if next_palette == self.current_palette && self.backdrop_tex.is_some() {
            return;
        }
        self.prev_backdrop_tex = self.backdrop_tex.clone();
        self.current_palette = next_palette;
        let next_img = build_backdrop_color_image(next_palette);
        self.backdrop_tex = Some(upload_texture(
            ctx,
            format!(
                "candy_backdrop_{:?}_{:?}",
                next_palette.primary_glow, next_palette.secondary_glow
            ),
            next_img,
        ));
        self.backdrop_fade_started = Some(Instant::now());
    }

    fn toggle_play_pause(&mut self) {
        if self.current_index.is_none() {
            return;
        }
        if self.is_demo_active() {
            self.demo_paused = !self.demo_paused;
            if !self.demo_paused && self.demo_position_sec >= self.demo_duration_sec - 0.1 {
                self.demo_position_sec = 0.0;
            }
        } else {
            let next = !self.telemetry.paused;
            let _ = self.engine.set_paused(next);
            self.telemetry.paused = next;
        }
        self.hud_last_activity = Instant::now();
    }

    fn seek_to(&mut self, target_sec: f64) {
        let dur = self.active_duration_sec().max(0.0);
        let clamped = target_sec.clamp(0.0, dur);
        if self.is_demo_active() {
            self.demo_position_sec = clamped;
        } else {
            let _ = self.engine.seek_absolute(clamped);
            self.telemetry.position_sec = clamped;
        }
        self.hud_last_activity = Instant::now();
    }

    fn seek_relative(&mut self, delta: f64) {
        let next = self.active_position_sec() + delta;
        self.seek_to(next);
    }

    fn play_relative(&mut self, ctx: &egui::Context, delta: isize) {
        if self.playlist.is_empty() {
            return;
        }
        let len = self.playlist.len() as isize;
        let cur = self.current_index.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        self.play_index(ctx, next);
    }

    fn stop_playback(&mut self) {
        let _ = self.engine.stop();
        self.current_index = None;
        self.stage_mode = StageMode::Empty;
        self.demo_paused = true;
        self.demo_position_sec = 0.0;
        self.lyrics = None;
        self.track_title.clear();
        self.track_artist.clear();
        self.track_album.clear();
    }

    fn set_volume(&mut self, vol: u16) {
        self.volume = vol.min(200);
        if self.volume > 0 && self.muted {
            self.muted = false;
            let _ = self.engine.set_muted(false);
        }
        let _ = self.engine.set_volume(self.volume);
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        let _ = self.engine.set_muted(self.muted);
    }

    fn cycle_speed(&mut self) {
        let next_idx = SPEED_PRESETS
            .iter()
            .position(|&s| (s - self.speed).abs() < 0.02)
            .map(|i| (i + 1) % SPEED_PRESETS.len())
            .unwrap_or(2);
        self.speed = SPEED_PRESETS[next_idx];
        let _ = self.engine.set_speed(self.speed);
        self.show_toast(format!("播放倍速 {:.2}x", self.speed));
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.mini_mode {
            return;
        }
        self.is_fullscreen = !self.is_fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
    }

    fn toggle_mini_mode(&mut self, ctx: &egui::Context) {
        if self.is_fullscreen {
            self.is_fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.mini_mode = !self.mini_mode;
        if self.mini_mode {
            if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
                self.saved_normal_size = rect.size();
            }
            self.is_maximized = false;
            self.show_diagnostics = false;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            let h = if self.show_playlist { 340.0 } else { 96.0 };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(460.0, h)));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.saved_normal_size));
        }
    }

    fn open_files_dialog(&mut self, ctx: &egui::Context) {
        let files = rfd::FileDialog::new()
            .set_title("选择视频或音频文件 — CandyPlayer Win7")
            .add_filter(
                "媒体文件",
                &[
                    "mp4", "mkv", "mov", "avi", "webm", "flv", "ts", "m2ts", "wmv", "flac", "mp3",
                    "wav", "m4a", "aac", "ogg", "opus", "ape", "alac", "wv", "dsf",
                ],
            )
            .pick_files();
        if let Some(paths) = files {
            self.ingest_paths(ctx, &paths, true);
        }
    }

    fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("选择媒体文件夹 — CandyPlayer Win7")
            .pick_folder()
        {
            self.ingest_paths(ctx, &[folder], true);
        }
    }

    fn handle_shortcuts_and_drops(&mut self, ctx: &egui::Context) {
        // Drag-and-drop files/folders anywhere on the window
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.ingest_paths(ctx, &dropped, true);
        }

        // Track pointer movement for smooth auto-hide HUD over playing video
        let pointer_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.5 || i.pointer.any_down());
        if pointer_moved {
            self.hud_last_activity = Instant::now();
        }

        // Avoid firing hotkeys when typing in playlist search input
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let ctrl = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            self.toggle_play_pause();
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            self.seek_relative(-5.0);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            self.seek_relative(5.0);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            self.set_volume(self.volume.saturating_add(5));
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            self.set_volume(self.volume.saturating_sub(5));
        }
        if ctx.input(|i| i.key_pressed(Key::M)) {
            if ctrl {
                self.toggle_mini_mode(ctx);
            } else {
                self.toggle_mute();
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F) || i.key_pressed(Key::F11)) {
            self.toggle_fullscreen(ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.show_playlist = !self.show_playlist;
            if self.mini_mode {
                let h = if self.show_playlist { 340.0 } else { 96.0 };
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(460.0, h)));
            }
        }
        if ctx.input(|i| i.key_pressed(Key::I)) {
            self.show_diagnostics = !self.show_diagnostics;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.is_fullscreen {
                self.toggle_fullscreen(ctx);
            } else if self.show_diagnostics {
                self.show_diagnostics = false;
            } else if self.show_playlist {
                self.show_playlist = false;
            }
        }
    }

    fn tick_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = (now - self.last_frame_instant).as_secs_f64().min(0.25);
        self.last_frame_instant = now;

        if self.is_demo_active() {
            if !self.demo_paused {
                self.demo_position_sec += dt * self.speed;
                if self.demo_position_sec >= self.demo_duration_sec {
                    self.play_relative(ctx, 1);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        } else if self.current_index.is_some() {
            let prev_eof = self.telemetry.eof_reached;
            self.telemetry = self.engine.poll_telemetry();
            if self.telemetry.eof_reached && !prev_eof && self.playlist.len() > 1 {
                self.play_relative(ctx, 1);
            }
            if !self.telemetry.paused || self.mpv_opengl.as_ref().is_some_and(|m| m.has_pending_opengl_frame()) {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }

        // Keep animating during 720ms backdrop crossfade
        if let Some(started) = self.backdrop_fade_started {
            if started.elapsed().as_secs_f32() < BACKDROP_CROSSFADE_SECS + 0.05 {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            } else {
                self.prev_backdrop_tex = None;
                self.backdrop_fade_started = None;
            }
        }

        // Expire transient HUD toast after 3.2s
        if let Some((_, ts)) = &self.toast_message
            && ts.elapsed().as_secs_f32() > 3.2
        {
            self.toast_message = None;
        }
    }

    fn draw_window_resize_borders(&self, ctx: &egui::Context, rect: Rect) {
        if self.is_maximized || self.is_fullscreen {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let m = 6.0;
        let left = (pos.x - rect.left()).abs() <= m;
        let right = (rect.right() - pos.x).abs() <= m;
        let top = (pos.y - rect.top()).abs() <= m;
        let bottom = (rect.bottom() - pos.y).abs() <= m;

        let dir = match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeDirection::NorthWest),
            (_, true, true, _) => Some(ResizeDirection::NorthEast),
            (true, _, _, true) => Some(ResizeDirection::SouthWest),
            (_, true, _, true) => Some(ResizeDirection::SouthEast),
            (true, _, _, _) => Some(ResizeDirection::West),
            (_, true, _, _) => Some(ResizeDirection::East),
            (_, _, true, _) => Some(ResizeDirection::North),
            (_, _, _, true) => Some(ResizeDirection::South),
            _ => None,
        };

        if let Some(direction) = dir {
            let icon = match direction {
                ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
                ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
                ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
                ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
            };
            ctx.set_cursor_icon(icon);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        }
    }

    fn paint_backdrop(&self, painter: &egui::Painter, rect: Rect) {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let alpha = self
            .backdrop_fade_started
            .map(|t| ease_in_out_sine(t.elapsed().as_secs_f32() / BACKDROP_CROSSFADE_SECS))
            .unwrap_or(1.0);

        if alpha < 1.0
            && let Some(prev) = &self.prev_backdrop_tex
        {
            painter.image(prev.id(), rect, uv, Color32::WHITE);
        }
        if let Some(curr) = &self.backdrop_tex {
            let a = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            painter.image(curr.id(), rect, uv, Color32::from_white_alpha(a));
        } else {
            painter.rect_filled(rect, 0.0, PALETTE.stage_bg);
        }
    }

    fn ui_empty_stage(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        self.paint_backdrop(ui.painter(), rect);

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.centered_and_justified(|ui| {
                Frame::new()
                    .fill(PALETTE.chrome_glass)
                    .stroke(Stroke::new(1.0, PALETTE.border_glass))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(36, 30))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("CandyPlayer · Windows 7 技术演示版")
                                    .size(22.0)
                                    .strong()
                                    .color(PALETTE.fg_primary),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "单窗口 OpenGL 2.1+ 合成 · OldWin (YY-Thunks + VC-LTL5) · 零 DirectComposition",
                                )
                                .size(12.5)
                                .color(PALETTE.fg_secondary),
                            );
                            ui.add_space(16.0);

                            // Engine status pill
                            let (pill_bg, pill_fg, status_text) = if self.mpv_opengl.is_some() {
                                (
                                    PALETTE.ok_soft,
                                    PALETTE.ok,
                                    format!("● libmpv OpenGL 渲染管线已就绪 · {}", self.gl_diag.renderer),
                                )
                            } else {
                                (
                                    PALETTE.warn_soft,
                                    PALETTE.warn,
                                    "● 演示模式（未检测到可用的 libmpv-2.dll，可先体验纯音频/歌词/UI）".into(),
                                )
                            };
                            Frame::new()
                                .fill(pill_bg)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(status_text).size(11.5).color(pill_fg));
                                });

                            ui.add_space(22.0);

                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                                if accent_button(ui, "▶ 体验音频舞台 / 歌词演示").clicked() {
                                    self.load_demo_showcase(ctx);
                                }
                                if glass_button(ui, "打开文件").clicked() {
                                    self.open_files_dialog(ctx);
                                }
                                if glass_button(ui, "添加文件夹").clicked() {
                                    self.open_folder_dialog(ctx);
                                }
                                if glass_button(ui, "Win7 诊断").clicked() {
                                    self.show_diagnostics = true;
                                }
                            });

                            ui.add_space(16.0);
                            ui.label(
                                RichText::new("直接拖入 MP4 / MKV / FLAC / MP3 或文件夹到窗口即可开始播放")
                                    .size(12.0)
                                    .color(PALETTE.fg_muted),
                            );
                        });
                    });
            });
        });
    }

    fn ui_video_stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);

        if let Some(mpv) = &self.mpv_opengl {
            ui.painter()
                .add(make_mpv_video_paint_callback(rect, Arc::clone(mpv)));
        } else {
            // Headless mock visual fallback when libmpv-2.dll is not loaded
            self.paint_backdrop(ui.painter(), rect);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.centered_and_justified(|ui| {
                    Frame::new()
                        .fill(PALETTE.chrome_glass)
                        .stroke(Stroke::new(1.0, PALETTE.border_glass))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::symmetric(28, 22))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(format!("视频模拟舞台 · {}", self.track_title))
                                        .size(17.0)
                                        .strong()
                                        .color(PALETTE.fg_primary),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(
                                        "当前未加载 Win7 兼容的 libmpv-2.dll，已自动降级为模拟播放模式。\n将兼容的 libmpv-2.dll 放到程序同目录后重启即可硬解播放真实视频。",
                                    )
                                    .size(12.5)
                                    .color(PALETTE.fg_secondary),
                                );
                            });
                        });
                });
            });
        }

        // Click video canvas to toggle play/pause; double-click to toggle fullscreen
        let stage_sense = ui.interact(rect, Id::unique("candy_video_stage"), Sense::click());
        if stage_sense.double_clicked() {
            self.toggle_fullscreen(ui.ctx());
        } else if stage_sense.clicked() {
            self.toggle_play_pause();
        }
    }

    fn ui_audio_stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.paint_backdrop(ui.painter(), rect);

        let safe_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 36.0, rect.top() + 56.0),
            Pos2::new(
                rect.right() - if self.show_playlist { 324.0 } else { 36.0 },
                rect.bottom() - 104.0,
            ),
        );
        if safe_rect.width() < 240.0 || safe_rect.height() < 160.0 {
            return;
        }

        let compact_horizontal = safe_rect.height() < 420.0 || safe_rect.width() > 740.0;
        let has_lyrics = self.lyrics.as_ref().is_some_and(|l| !l.lines.is_empty());

        ui.scope_builder(egui::UiBuilder::new().max_rect(safe_rect), |ui| {
            if compact_horizontal && has_lyrics {
                // Split Hero: Left cover + metadata, Right synced lyrics scroller
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        let cover_edge = (safe_rect.height() * 0.56).clamp(150.0, 290.0);
                        ui.add_space(((safe_rect.height() - cover_edge - 96.0) * 0.5).max(8.0));
                        self.draw_cover_art(ui, cover_edge);
                        ui.add_space(18.0);
                        self.draw_track_meta(ui);
                    });

                    let lyric_rect = cols[1].available_rect_before_wrap();
                    self.draw_lyrics_panel(&mut cols[1], lyric_rect);
                });
            } else {
                // Centered vertical Hero stage
                ui.vertical_centered(|ui| {
                    let cover_edge = (safe_rect.height() * 0.48).clamp(140.0, 280.0);
                    ui.add_space(((safe_rect.height() - cover_edge - 120.0) * 0.42).max(12.0));
                    self.draw_cover_art(ui, cover_edge);
                    ui.add_space(18.0);
                    self.draw_track_meta(ui);
                    if has_lyrics {
                        ui.add_space(12.0);
                        let rem = ui.available_rect_before_wrap();
                        if rem.height() > 72.0 {
                            self.draw_lyrics_panel(ui, rem);
                        }
                    }
                });
            }
        });
    }

    fn draw_cover_art(&self, ui: &mut egui::Ui, edge: f32) {
        let (resp_rect, _) = ui.allocate_exact_size(Vec2::splat(edge), Sense::hover());
        // Soft ambient drop shadow behind cover
        let shadow_rect = resp_rect.expand(6.0).translate(Vec2::new(0.0, 8.0));
        ui.painter().rect_filled(
            shadow_rect,
            CornerRadius::same(18),
            Color32::from_black_alpha(110),
        );
        if let Some(tex) = &self.cover_tex {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter()
                .rect_filled(resp_rect, CornerRadius::same(14), PALETTE.stage_bg);
            ui.painter().image(tex.id(), resp_rect, uv, Color32::WHITE);
        } else {
            ui.painter()
                .rect_filled(resp_rect, CornerRadius::same(14), PALETTE.chrome_elevated);
        }
        ui.painter().rect_stroke(
            resp_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, Color32::from_white_alpha(38)),
            egui::StrokeKind::Inside,
        );
    }

    fn draw_track_meta(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(&self.track_title)
                .size(20.0)
                .strong()
                .color(PALETTE.fg_primary),
        );
        ui.add_space(4.0);
        let sub = if self.track_album.is_empty() {
            self.track_artist.clone()
        } else {
            format!("{} · {}", self.track_artist, self.track_album)
        };
        if !sub.is_empty() {
            ui.label(RichText::new(sub).size(13.0).color(PALETTE.fg_secondary));
        }
        if !self.track_spec_badge.is_empty() {
            ui.add_space(8.0);
            Frame::new()
                .fill(PALETTE.accent_soft)
                .stroke(Stroke::new(1.0, PALETTE.border_glass))
                .corner_radius(CornerRadius::same(99))
                .inner_margin(Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&self.track_spec_badge)
                            .size(11.0)
                            .color(PALETTE.accent_hover),
                    );
                });
        }
    }

    fn draw_lyrics_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(doc) = self.lyrics.clone() else {
            return;
        };
        let pos_ms = (self.active_position_sec() * 1000.0).max(0.0) as u64;
        let active_idx = if doc.is_timed {
            doc.lines
                .iter()
                .rposition(|l| l.start_ms <= pos_ms)
                .unwrap_or(0)
        } else {
            0
        };

        let mut seek_target: Option<f64> = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ScrollArea::vertical()
                .id_salt("candy_lyrics_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(20.0);
                    for (idx, line) in doc.lines.iter().enumerate() {
                        let is_active = doc.is_timed && idx == active_idx;
                        let text_color = if is_active {
                            Color32::WHITE
                        } else {
                            Color32::from_rgba_unmultiplied(0xEE, 0xF1, 0xF6, 0x7A)
                        };
                        let bg = if is_active {
                            Color32::from_rgba_unmultiplied(0x6F, 0xA0, 0xFF, 0x26)
                        } else {
                            Color32::TRANSPARENT
                        };

                        let resp = Frame::new()
                            .fill(bg)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| {
                                ui.set_min_width((rect.width() - 36.0).max(120.0));
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&line.text)
                                            .size(if is_active { 17.0 } else { 14.0 })
                                            .strong()
                                            .color(text_color),
                                    );
                                    if let Some(trans) = &line.translation {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(trans)
                                                .size(if is_active { 12.5 } else { 11.5 })
                                                .color(if is_active {
                                                    PALETTE.accent_hover
                                                } else {
                                                    PALETTE.fg_muted
                                                }),
                                        );
                                    }
                                });
                            })
                            .response
                            .interact(Sense::click());

                        if is_active {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                        if resp.clicked() && doc.is_timed {
                            seek_target = Some(line.start_ms as f64 / 1000.0);
                        }
                        ui.add_space(4.0);
                    }
                    ui.add_space(36.0);
                });
        });

        if let Some(sec) = seek_target {
            self.seek_to(sec);
        }
    }

    fn ui_top_titlebar(&mut self, ctx: &egui::Context, rect: Rect) {
        let bar_rect = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top()),
            Pos2::new(rect.right(), rect.top() + 42.0),
        );

        Area::new(Id::unique("candy_top_bar"))
            .order(Order::Foreground)
            .fixed_pos(bar_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(bar_rect.size());
                ui.set_max_size(bar_rect.size());
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(0x0D, 0x10, 0x16, 0xC4))
                    .stroke(Stroke::new(1.0, PALETTE.border_subtle))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Left: Brand + current title (draggable region)
                            ui.label(
                                RichText::new("◆ CandyPlayer")
                                    .size(13.0)
                                    .strong()
                                    .color(PALETTE.accent_hover),
                            );
                            Frame::new()
                                .fill(PALETTE.ok_soft)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Win7 Demo")
                                            .size(10.5)
                                            .strong()
                                            .color(PALETTE.ok),
                                    );
                                });

                            if !self.track_title.is_empty() {
                                ui.label(RichText::new("·").color(PALETTE.fg_muted));
                                ui.label(
                                    RichText::new(&self.track_title)
                                        .size(12.5)
                                        .color(PALETTE.fg_secondary),
                                );
                            }

                            // Center drag strip
                            let right_controls_w = 340.0;
                            let drag_w = (ui.available_width() - right_controls_w).max(24.0);
                            let (_, drag_resp) =
                                ui.allocate_exact_size(Vec2::new(drag_w, 26.0), Sense::click_and_drag());
                            if drag_resp.double_clicked() {
                                self.is_maximized = !self.is_maximized;
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                            } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                if close_button(ui).clicked() {
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                                if chrome_icon_btn(ui, if self.is_maximized { "❐" } else { "□" }, "最大化 / 还原")
                                    .clicked()
                                {
                                    self.is_maximized = !self.is_maximized;
                                    ctx.send_viewport_cmd(ViewportCommand::Maximized(self.is_maximized));
                                }
                                if chrome_icon_btn(ui, "—", "最小化").clicked() {
                                    ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                                }
                                if chrome_pill_btn(ui, "迷你模式", self.mini_mode)
                                    .on_hover_text("切换迷你音乐模式 (Ctrl+M)")
                                    .clicked()
                                {
                                    self.toggle_mini_mode(ctx);
                                }
                                if chrome_pill_btn(ui, "Win7 诊断", self.show_diagnostics)
                                    .on_hover_text("查看 OpenGL 与 libmpv 实时诊断 (I)")
                                    .clicked()
                                {
                                    self.show_diagnostics = !self.show_diagnostics;
                                }
                                if chrome_pill_btn(ui, "列表", self.show_playlist)
                                    .on_hover_text("显示 / 隐藏播放列表 (P)")
                                    .clicked()
                                {
                                    self.show_playlist = !self.show_playlist;
                                }
                            });
                        });
                    });
            });
    }

    fn ui_bottom_capsule(&mut self, ctx: &egui::Context, rect: Rect) {
        let capsule_w = (rect.width() - 48.0).clamp(420.0, 880.0);
        let capsule_h = 74.0;
        let pos = Pos2::new(
            rect.center().x - capsule_w * 0.5,
            rect.bottom() - capsule_h - 16.0,
        );

        Area::new(Id::unique("candy_bottom_capsule"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                ui.set_min_size(Vec2::new(capsule_w, capsule_h));
                ui.set_max_size(Vec2::new(capsule_w, capsule_h));
                Frame::new()
                    .fill(PALETTE.chrome_glass)
                    .stroke(Stroke::new(1.0, PALETTE.border_glass))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        // Row 1: Hover-expanding interactive scrub bar
                        let pos_sec = self.active_position_sec();
                        let dur_sec = self.active_duration_sec();
                        if let Some(new_sec) = draw_scrub_bar(ui, pos_sec, dur_sec, capsule_w - 32.0) {
                            self.seek_to(new_sec);
                        }

                        ui.add_space(6.0);

                        // Row 2: Transport controls + Timecode + Volume + Speed + Open + Fullscreen
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            if chrome_icon_btn(ui, "⏮", "上一曲").clicked() {
                                self.play_relative(ctx, -1);
                            }
                            let play_glyph = if self.active_paused() || self.current_index.is_none() {
                                "▶"
                            } else {
                                "⏸"
                            };
                            if accent_icon_btn(ui, play_glyph, "播放 / 暂停 (Space)").clicked() {
                                if self.current_index.is_none() {
                                    self.load_demo_showcase(ctx);
                                } else {
                                    self.toggle_play_pause();
                                }
                            }
                            if chrome_icon_btn(ui, "⏭", "下一曲").clicked() {
                                self.play_relative(ctx, 1);
                            }
                            if chrome_icon_btn(ui, "⏹", "停止").clicked() {
                                self.stop_playback();
                            }

                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    format_timecode(pos_sec),
                                    format_timecode(dur_sec)
                                ))
                                .font(FontId::monospace(12.0))
                                .color(PALETTE.fg_secondary),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                if chrome_icon_btn(ui, if self.is_fullscreen { "⤢" } else { "⛶" }, "全屏 (F11)")
                                    .clicked()
                                {
                                    self.toggle_fullscreen(ctx);
                                }
                                if chrome_pill_btn(ui, &format!("{:.2}x", self.speed), (self.speed - 1.0).abs() > 0.02)
                                    .on_hover_text("切换播放倍速")
                                    .clicked()
                                {
                                    self.cycle_speed();
                                }
                                if chrome_pill_btn(ui, "打开", false)
                                    .on_hover_text("打开本地媒体文件")
                                    .clicked()
                                {
                                    self.open_files_dialog(ctx);
                                }

                                // Volume slider (0..=200%)
                                let mut vol_f = self.volume as f32;
                                ui.spacing_mut().slider_width = 76.0;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut vol_f, 0.0..=200.0)
                                            .show_value(false),
                                    )
                                    .changed()
                                {
                                    self.set_volume(vol_f.round() as u16);
                                }
                                let vol_label = if self.muted || self.volume == 0 {
                                    "🔇".to_string()
                                } else {
                                    format!("🔊 {}%", self.volume)
                                };
                                if chrome_pill_btn(ui, &vol_label, self.muted)
                                    .on_hover_text("静音 / 恢复 (M)")
                                    .clicked()
                                {
                                    self.toggle_mute();
                                }
                            });
                        });
                    });
            });
    }

    fn ui_playlist_drawer(&mut self, ctx: &egui::Context, rect: Rect) {
        let drawer_w = 292.0;
        let drawer_rect = Rect::from_min_max(
            Pos2::new(rect.right() - drawer_w - 12.0, rect.top() + 52.0),
            Pos2::new(rect.right() - 12.0, rect.bottom() - 102.0),
        );
        if drawer_rect.height() < 120.0 {
            return;
        }

        Area::new(Id::unique("candy_playlist_drawer"))
            .order(Order::Foreground)
            .fixed_pos(drawer_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(drawer_rect.size());
                ui.set_max_size(drawer_rect.size());
                Frame::new()
                    .fill(PALETTE.chrome_elevated)
                    .stroke(Stroke::new(1.0, PALETTE.border_glass))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("播放列表 ({})", self.playlist.len()))
                                    .size(13.5)
                                    .strong()
                                    .color(PALETTE.fg_primary),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if chrome_pill_btn(ui, "文件夹", false).clicked() {
                                    self.open_folder_dialog(ctx);
                                }
                                if chrome_pill_btn(ui, "+ 文件", false).clicked() {
                                    self.open_files_dialog(ctx);
                                }
                            });
                        });

                        ui.add_space(6.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.playlist_filter)
                                .hint_text("搜索曲目或文件名…")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(8.0);

                        if self.playlist.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(28.0);
                                ui.label(
                                    RichText::new("播放列表为空")
                                        .size(13.0)
                                        .color(PALETTE.fg_muted),
                                );
                                ui.add_space(10.0);
                                if accent_button(ui, "载入演示曲目").clicked() {
                                    self.load_demo_showcase(ctx);
                                }
                            });
                            return;
                        }

                        let needle = self.playlist_filter.trim().to_ascii_lowercase();
                        let mut clicked_idx: Option<usize> = None;

                        ScrollArea::vertical()
                            .id_salt("candy_playlist_items")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (idx, item) in self.playlist.iter().enumerate() {
                                    if !needle.is_empty()
                                        && !item.title.to_ascii_lowercase().contains(&needle)
                                        && !item.subtitle.to_ascii_lowercase().contains(&needle)
                                    {
                                        continue;
                                    }
                                    let selected = self.current_index == Some(idx);
                                    let fill = if selected {
                                        PALETTE.accent_soft
                                    } else {
                                        Color32::from_white_alpha(8)
                                    };
                                    let stroke = if selected {
                                        Stroke::new(1.0, PALETTE.accent)
                                    } else {
                                        Stroke::new(1.0, PALETTE.border_subtle)
                                    };

                                    let resp = Frame::new()
                                        .fill(fill)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_min_width(drawer_w - 46.0);
                                            ui.horizontal(|ui| {
                                                let tag = if item.is_audio { "♫" } else { "▶" };
                                                ui.label(
                                                    RichText::new(tag).color(if selected {
                                                        PALETTE.accent_hover
                                                    } else {
                                                        PALETTE.fg_muted
                                                    }),
                                                );
                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(&item.title)
                                                            .size(12.5)
                                                            .strong()
                                                            .color(if selected {
                                                                Color32::WHITE
                                                            } else {
                                                                PALETTE.fg_primary
                                                            }),
                                                    );
                                                    if !item.subtitle.is_empty() || !item.badge.is_empty() {
                                                        let sub_line = if item.subtitle.is_empty() {
                                                            item.badge.clone()
                                                        } else if item.badge.is_empty() {
                                                            item.subtitle.clone()
                                                        } else {
                                                            format!("{} · {}", item.badge, item.subtitle)
                                                        };
                                                        ui.label(
                                                            RichText::new(sub_line)
                                                                .size(10.5)
                                                                .color(PALETTE.fg_muted),
                                                        );
                                                    }
                                                });
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());
                                    if resp.clicked() {
                                        clicked_idx = Some(idx);
                                    }
                                    ui.add_space(4.0);
                                }
                            });

                        if let Some(i) = clicked_idx {
                            self.play_index(ctx, i);
                        }
                    });
            });
    }

    fn ui_mini_mode(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rect: Rect) {
        self.paint_backdrop(ui.painter(), rect);
        ui.painter().rect_filled(
            rect,
            0.0,
            Color32::from_rgba_unmultiplied(0x0E, 0x11, 0x18, 0xCC),
        );

        ui.scope_builder(
            egui::UiBuilder::new().max_rect(rect.shrink(10.0)),
            |ui| {
                ui.horizontal(|ui| {
                    // Mini album thumbnail (draggable)
                    let (thumb_rect, thumb_resp) =
                        ui.allocate_exact_size(Vec2::splat(52.0), Sense::click_and_drag());
                    if thumb_resp.drag_started_by(egui::PointerButton::Primary) {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if let Some(tex) = &self.cover_tex {
                        ui.painter().image(
                            tex.id(),
                            thumb_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter()
                            .rect_filled(thumb_rect, CornerRadius::same(8), PALETTE.accent_soft);
                        ui.painter().text(
                            thumb_rect.center(),
                            Align2::CENTER_CENTER,
                            "♫",
                            FontId::proportional(20.0),
                            PALETTE.accent_hover,
                        );
                    }

                    ui.add_space(6.0);

                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let title = if self.track_title.is_empty() {
                                "CandyPlayer Win7 迷你模式"
                            } else {
                                &self.track_title
                            };
                            let lbl_resp = ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .size(13.0)
                                            .strong()
                                            .color(PALETTE.fg_primary),
                                    )
                                    .truncate()
                                    .sense(Sense::drag()),
                                );
                            if lbl_resp.drag_started_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if close_button(ui).clicked() {
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                                if chrome_icon_btn(ui, "↗", "还原完整窗口 (Ctrl+M)").clicked() {
                                    self.toggle_mini_mode(ctx);
                                }
                                if chrome_icon_btn(ui, "☰", "展开 / 收起曲目列表 (P)").clicked() {
                                    self.show_playlist = !self.show_playlist;
                                    let h = if self.show_playlist { 340.0 } else { 96.0 };
                                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                                        460.0, h,
                                    )));
                                }
                            });
                        });

                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if chrome_icon_btn(ui, "⏮", "上一曲").clicked() {
                                self.play_relative(ctx, -1);
                            }
                            let glyph = if self.active_paused() || self.current_index.is_none() {
                                "▶"
                            } else {
                                "⏸"
                            };
                            if accent_icon_btn(ui, glyph, "播放 / 暂停").clicked() {
                                if self.current_index.is_none() {
                                    self.load_demo_showcase(ctx);
                                } else {
                                    self.toggle_play_pause();
                                }
                            }
                            if chrome_icon_btn(ui, "⏭", "下一曲").clicked() {
                                self.play_relative(ctx, 1);
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    format_timecode(self.active_position_sec()),
                                    format_timecode(self.active_duration_sec())
                                ))
                                .font(FontId::monospace(11.0))
                                .color(PALETTE.fg_secondary),
                            );
                        });
                    });
                });

                ui.add_space(6.0);
                if let Some(new_sec) = draw_scrub_bar(
                    ui,
                    self.active_position_sec(),
                    self.active_duration_sec(),
                    rect.width() - 24.0,
                ) {
                    self.seek_to(new_sec);
                }

                if self.show_playlist && rect.height() > 160.0 {
                    ui.add_space(8.0);
                    let mut pick = None;
                    ScrollArea::vertical()
                        .id_salt("candy_mini_playlist")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (idx, item) in self.playlist.iter().enumerate() {
                                let active = self.current_index == Some(idx);
                                let resp = Frame::new()
                                    .fill(if active {
                                        PALETTE.accent_soft
                                    } else {
                                        Color32::from_white_alpha(8)
                                    })
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_min_width(rect.width() - 42.0);
                                        ui.label(
                                            RichText::new(&item.title)
                                                .size(12.0)
                                                .color(if active {
                                                    Color32::WHITE
                                                } else {
                                                    PALETTE.fg_primary
                                                }),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if resp.clicked() {
                                    pick = Some(idx);
                                }
                                ui.add_space(3.0);
                            }
                        });
                    if let Some(i) = pick {
                        self.play_index(ctx, i);
                    }
                }
            },
        );
    }

    fn ui_diagnostics_modal(&mut self, ctx: &egui::Context) {
        if !self.show_diagnostics {
            return;
        }
        let mut open = self.show_diagnostics;
        egui::Window::new("Windows 7 兼容性与渲染管线诊断")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(500.0, 320.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                diag_row(ui, "运行平台", &format!("{} / {}", std::env::consts::OS, std::env::consts::ARCH));
                diag_row(ui, "UI 渲染框架", "eframe 0.38 (egui + glow OpenGL 2.1+，零 DirectComposition)");
                diag_row(
                    ui,
                    "Win7 二进制垫片",
                    if cfg!(target_os = "windows") {
                        "OldWin (YY-Thunks 1.2.4 + VC-LTL5 5.3.1 + Subsystem 6.0)"
                    } else {
                        "非 Windows 构建（Windows CI 自动启用 OldWin + x86_64-win7-windows-msvc）"
                    },
                );
                diag_row(ui, "OpenGL 厂商", &self.gl_diag.vendor);
                diag_row(ui, "OpenGL 显卡", &self.gl_diag.renderer);
                diag_row(ui, "OpenGL 版本", &self.gl_diag.version);
                diag_row(
                    ui,
                    "CJK 系统字体",
                    self.loaded_cjk_font
                        .as_deref()
                        .unwrap_or("未检测到系统 CJK 字体（使用内置英文字体）"),
                );
                diag_row(ui, "媒体解码引擎", self.engine.backend_name());
                if let Some(err) = &self.mpv_init_error {
                    ui.add_space(4.0);
                    Frame::new()
                        .fill(PALETTE.warn_soft)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "libmpv-2.dll 状态说明:\n{err}\n\n提示: 在 Windows 7 SP1 上如需真实硬解播放，请将支持 Win7 的 libmpv-2.dll 放在 CandyPlayer-Win7.exe 同目录后重启。"
                                ))
                                .size(11.5)
                                .color(PALETTE.warn),
                            );
                        });
                } else if self.stage_mode == StageMode::Video {
                    diag_row(
                        ui,
                        "当前解码信息",
                        &format!(
                            "{} {}x{} @ {:.1}fps · hwdec={}",
                            self.telemetry.video_codec,
                            self.telemetry.video_width,
                            self.telemetry.video_height,
                            self.telemetry.fps,
                            if self.telemetry.hwdec_current.is_empty() {
                                "sw"
                            } else {
                                &self.telemetry.hwdec_current
                            }
                        ),
                    );
                }
            });
        self.show_diagnostics = open;
    }

    fn ui_toast(&self, ctx: &egui::Context, rect: Rect) {
        let Some((msg, _)) = &self.toast_message else {
            return;
        };
        Area::new(Id::unique("candy_toast"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
            .show(ctx, |ui| {
                ui.set_max_width((rect.width() - 40.0).max(200.0));
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(0x10, 0x14, 0x1D, 0xEA))
                    .stroke(Stroke::new(1.0, PALETTE.border_glass))
                    .corner_radius(CornerRadius::same(99))
                    .inner_margin(Margin::symmetric(16, 7))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(12.5).color(PALETTE.fg_primary));
                    });
            });
    }
}

impl eframe::App for CandyWin7App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts_and_drops(&ctx);
        self.tick_playback(&ctx);

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(PALETTE.stage_bg))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                self.draw_window_resize_borders(&ctx, rect);

                if self.mini_mode {
                    self.ui_mini_mode(ui, &ctx, rect);
                    return;
                }

                match self.stage_mode {
                    StageMode::Empty => self.ui_empty_stage(ui, &ctx, rect),
                    StageMode::Video => self.ui_video_stage(ui, rect),
                    StageMode::Audio => self.ui_audio_stage(ui, rect),
                }

                let show_hud = self.stage_mode != StageMode::Video
                    || self.active_paused()
                    || self.show_playlist
                    || self.show_diagnostics
                    || self.hud_last_activity.elapsed().as_secs_f32() < HUD_IDLE_HIDE_SECS;

                if show_hud {
                    self.ui_top_titlebar(&ctx, rect);
                    if self.stage_mode != StageMode::Empty {
                        self.ui_bottom_capsule(&ctx, rect);
                    }
                }

                if self.show_playlist {
                    self.ui_playlist_drawer(&ctx, rect);
                }

                self.ui_diagnostics_modal(&ctx);
                self.ui_toast(&ctx, rect);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Per mpv/render.h: destroy `mpv_render_context` while the OpenGL context is still current.
        if let Some(mpv) = &self.mpv_opengl {
            mpv.destroy_opengl_render_context();
        }
    }
}

fn upload_texture(ctx: &egui::Context, name: impl Into<String>, image: ColorImage) -> TextureHandle {
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

fn entry_from_local_path(path: &Path, group: Option<&str>) -> Option<PlaylistEntry> {
    let role = classify_path(path)?;
    let is_audio = match role {
        ExtensionMediaRole::Audio => true,
        ExtensionMediaRole::Video => false,
        _ => return None,
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_default();
    Some(PlaylistEntry {
        source: PlaylistSource::LocalFile(path.to_path_buf()),
        title: display_stem(path),
        subtitle: group
            .map(str::to_string)
            .or_else(|| {
                path.parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
            })
            .unwrap_or_default(),
        is_audio,
        badge: ext,
    })
}

fn draw_scrub_bar(ui: &mut egui::Ui, pos_sec: f64, dur_sec: f64, width: f32) -> Option<f64> {
    let desired = Vec2::new(width.max(120.0), 16.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let hovered = resp.hovered() || resp.dragged();
    let track_h = if hovered { 7.0 } else { 4.0 };
    let track_rect = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));

    let ratio = if dur_sec > 0.01 {
        (pos_sec / dur_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let painter = ui.painter();
    painter.rect_filled(track_rect, CornerRadius::same(99), PALETTE.track_bg);

    let fill_w = track_rect.width() * ratio;
    if fill_w > 0.5 {
        let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h));
        painter.rect_filled(fill_rect, CornerRadius::same(99), PALETTE.accent);
    }

    let thumb_x = track_rect.left() + fill_w;
    if hovered {
        painter.circle_filled(Pos2::new(thumb_x, track_rect.center().y), 6.0, Color32::WHITE);
    }

    if let Some(pointer) = resp.hover_pos()
        && hovered
        && dur_sec > 0.01
    {
        let hover_ratio = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
        let preview = format_timecode(f64::from(hover_ratio) * dur_sec);
        let tip_pos = Pos2::new(
            pointer.x.clamp(track_rect.left() + 24.0, track_rect.right() - 24.0),
            track_rect.top() - 14.0,
        );
        painter.text(
            tip_pos,
            Align2::CENTER_CENTER,
            preview,
            FontId::monospace(10.5),
            PALETTE.fg_primary,
        );
    }

    if (resp.clicked() || resp.dragged())
        && dur_sec > 0.01
        && let Some(pointer) = resp.interact_pointer_pos()
    {
        let r = ((pointer.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
        return Some(f64::from(r) * dur_sec);
    }
    None
}

fn diag_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(112.0, 18.0),
            egui::Label::new(RichText::new(label).size(12.0).color(PALETTE.fg_muted)),
        );
        ui.label(
            RichText::new(value)
                .font(FontId::monospace(11.5))
                .color(PALETTE.fg_primary),
        );
    });
}

fn accent_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).strong().color(Color32::from_rgb(0x0B, 0x15, 0x2E)))
            .fill(PALETTE.accent)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn glass_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(13.0).color(PALETTE.fg_primary))
            .fill(PALETTE.control_fill)
            .stroke(Stroke::new(1.0, PALETTE.border_glass))
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(0.0, 34.0)),
    )
}

fn chrome_pill_btn(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(11.5)
                .color(if active { PALETTE.accent_hover } else { PALETTE.fg_primary }),
        )
        .fill(if active {
            PALETTE.accent_soft
        } else {
            PALETTE.control_fill
        })
        .stroke(Stroke::new(
            1.0,
            if active {
                PALETTE.accent
            } else {
                PALETTE.border_subtle
            },
        ))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(0.0, 26.0)),
    )
}

fn chrome_icon_btn(ui: &mut egui::Ui, glyph: &str, tip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(glyph).size(13.0).color(PALETTE.fg_primary))
            .fill(PALETTE.control_fill)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(28.0, 26.0)),
    )
    .on_hover_text(tip)
}

fn accent_icon_btn(ui: &mut egui::Ui, glyph: &str, tip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(glyph)
                .size(14.0)
                .strong()
                .color(Color32::from_rgb(0x0B, 0x15, 0x2E)),
        )
        .fill(PALETTE.accent)
        .corner_radius(CornerRadius::same(99))
        .min_size(Vec2::new(34.0, 30.0)),
    )
    .on_hover_text(tip)
}

fn close_button(ui: &mut egui::Ui) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new("✕").size(12.5).color(PALETTE.fg_primary))
            .fill(PALETTE.danger.gamma_multiply(0.75))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(28.0, 26.0)),
    )
    .on_hover_text("关闭")
}
