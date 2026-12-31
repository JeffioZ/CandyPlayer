//! Core Win7 application state & operations backed by `candy-core` (settings, SQLite FTS5 history,
//! playlist natural sorting, audio tags, cover art, synced lyrics) and `candy-engine` (`vo=libmpv` OpenGL).

use crate::backdrop::{
    AudioBackdropPalette, BACKDROP_CROSSFADE_SECS, build_backdrop_color_image,
    decode_cover_from_bytes, decode_cover_from_path,
};
use crate::chrome::cadence_aura::CadenceAuraState;
use crate::components::icons::IconAtlas;
use crate::demo_tracks::{DEMO_TRACKS, parse_demo_lyrics, synthesize_demo_cover};
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{ThemeTokens, display_stem, format_timecode};
use crate::video_layer::GlDiagnostics;
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::cover::{extract_embedded_cover_bytes, find_sibling_cover};
use candy_core::audio_meta::tags::{AudioMetadata, read_audio_metadata};
use candy_core::config::keymaps::KeymapPreset;
use candy_core::config::settings::{Settings, UiLanguage};
use candy_core::playlist::{FolderMediaScan, scan_folder_media};
use candy_core::state::{LoopMode, MediaKind, MediaOrigin, PinMode};
use candy_core::storage::history_repo::{HistoryEntry, HistoryRepo};
use candy_core::subtitle::lyrics::{
    LyricDocument, find_companion_lyric_file, load_lyrics_from_file, parse_lyrics_str,
};
use candy_engine::backend::{EngineTelemetry, PlaybackEngine, RemoteStreamOptions};
use candy_engine::mpv::client::MpvPlaybackEngine;
use egui::{ColorImage, TextureHandle, TextureOptions, Vec2, ViewportCommand};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

pub const SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistSource {
    LocalFile(PathBuf),
    RemoteUri(String),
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
pub enum StageMode {
    Empty,
    Video,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePopover {
    OpenSplitMenu,
    Speed,
    Video,
    Audio,
    Subtitle,
    Tools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistTab {
    Current,
    Chapters,
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Playback,
    Av,
    Hotkeys,
    Associations,
    Advanced,
}

#[derive(Debug, Clone)]
pub struct VideoTuneState {
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub gamma: i32,
    pub rotate_deg: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub aspect: String,
}

impl Default for VideoTuneState {
    fn default() -> Self {
        Self {
            brightness: 0,
            contrast: 0,
            saturation: 0,
            gamma: 0,
            rotate_deg: 0,
            flip_h: false,
            flip_v: false,
            aspect: "auto".into(),
        }
    }
}

pub struct PlayerState {
    // Engine & OpenGL diagnostics
    pub engine: Arc<dyn PlaybackEngine>,
    pub mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
    pub mpv_init_error: Option<String>,
    pub gl_diag: GlDiagnostics,
    pub loaded_cjk_font: Option<String>,

    // Core settings, i18n, history, icons & animated logo
    pub data_dir: PathBuf,
    pub settings: Settings,
    pub i18n: I18nDict,
    pub history: Option<HistoryRepo>,
    pub recent_history: Vec<HistoryEntry>,
    pub icons: IconAtlas,
    pub cadence: CadenceAuraState,
    pub hdr_dimmed: bool,

    // Playback & playlist
    pub playlist: Vec<PlaylistEntry>,
    pub current_index: Option<usize>,
    pub stage_mode: StageMode,
    pub audio_only_mode: bool,
    pub telemetry: EngineTelemetry,
    pub demo_position_sec: f64,
    pub demo_duration_sec: f64,
    pub demo_paused: bool,
    pub volume: u16,
    pub muted: bool,
    pub speed: f64,
    pub loop_mode: LoopMode,
    pub ab_loop_a: Option<f64>,
    pub ab_loop_b: Option<f64>,
    pub video_tune: VideoTuneState,
    pub sub_delay_sec: f64,
    pub sub_scale: f64,
    pub show_remaining_time: bool,
    pub last_frame_instant: Instant,

    // Audio stage & backdrop crossfade
    pub track_title: String,
    pub track_artist: String,
    pub track_album: String,
    pub track_spec_badge: String,
    pub filename: String,
    pub lyrics: Option<LyricDocument>,
    pub show_lyrics_panel: bool,
    pub cover_tex: Option<TextureHandle>,
    pub cover_hash: Option<u64>,
    pub current_palette: AudioBackdropPalette,
    pub backdrop_tex: Option<TextureHandle>,
    pub prev_backdrop_tex: Option<TextureHandle>,
    pub backdrop_fade_started: Option<Instant>,

    // Chrome, overlays & modals
    pub active_popover: Option<ActivePopover>,
    pub show_playlist: bool,
    pub playlist_tab: PlaylistTab,
    pub playlist_filter: String,
    pub show_specs_card: bool,
    pub show_settings: bool,
    pub settings_tab: SettingsTab,
    pub show_open_url: bool,
    pub open_url_input: String,
    pub show_goto_time: bool,
    pub goto_time_input: String,
    pub pending_folder_import: Option<FolderMediaScan>,
    pub mini_mode: bool,
    pub mini_show_playlist: bool,
    pub mini_show_clock: bool,
    pub pin_mode: PinMode,
    pub saved_normal_size: Vec2,
    pub is_maximized: bool,
    pub is_fullscreen: bool,
    pub hud_last_activity: Instant,
    pub toast_message: Option<(String, Instant)>,
    pub last_saved_pos_at: Instant,
}

impl PlayerState {
    pub fn tokens(&self) -> ThemeTokens {
        if self.hdr_dimmed {
            ThemeTokens::hdr_dimmed_120nit()
        } else {
            ThemeTokens::sdr_mineral_cobalt()
        }
    }

    pub fn save_settings(&self) {
        let path = self.data_dir.join("settings.toml");
        let _ = self.settings.save_atomic(&path);
    }

    pub fn refresh_recent_history(&mut self) {
        if let Some(repo) = &self.history {
            self.recent_history = repo.list_all().unwrap_or_default();
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), Instant::now()));
    }

    pub fn is_demo_active(&self) -> bool {
        self.current_index
            .and_then(|i| self.playlist.get(i))
            .is_some_and(|e| matches!(e.source, PlaylistSource::Demo(_)))
    }

    pub fn is_audio_stage(&self) -> bool {
        self.stage_mode == StageMode::Audio
            || (self.stage_mode == StageMode::Video && self.audio_only_mode)
    }

    pub fn active_position_sec(&self) -> f64 {
        if self.is_demo_active() {
            self.demo_position_sec
        } else {
            self.telemetry.position_sec
        }
    }

    pub fn active_duration_sec(&self) -> f64 {
        if self.is_demo_active() {
            self.demo_duration_sec
        } else {
            self.telemetry.duration_sec
        }
    }

    pub fn active_paused(&self) -> bool {
        if self.is_demo_active() {
            self.demo_paused
        } else {
            self.telemetry.paused
        }
    }

    pub fn is_playing(&self) -> bool {
        self.current_index.is_some() && !self.active_paused()
    }

    pub fn specs_anchor_label(&self) -> String {
        if self.is_demo_active() {
            return self.track_spec_badge.clone();
        }
        if self.is_audio_stage() {
            if !self.track_spec_badge.is_empty() {
                return self.track_spec_badge.clone();
            }
            if !self.telemetry.audio_codec.is_empty() {
                return self.telemetry.audio_codec.to_ascii_uppercase();
            }
            return "AUDIO".into();
        }
        let mut parts = Vec::new();
        if self.telemetry.video_height > 0 {
            parts.push(format!("{}p", self.telemetry.video_height));
        }
        if !self.telemetry.video_codec.is_empty() {
            parts.push(self.telemetry.video_codec.to_ascii_uppercase());
        }
        if !self.telemetry.hwdec_current.is_empty() && self.telemetry.hwdec_current != "no" {
            parts.push("HW".into());
        }
        if parts.is_empty() {
            self.track_spec_badge.clone()
        } else {
            parts.join(" · ")
        }
    }

    pub fn toggle_popover(&mut self, pop: ActivePopover) {
        if self.active_popover == Some(pop) {
            self.active_popover = None;
        } else {
            self.active_popover = Some(pop);
        }
    }

    pub fn set_language(&mut self, lang: UiLanguage) {
        self.settings.general.language = lang;
        self.i18n = I18nDict::load(lang);
        self.save_settings();
    }

    pub fn set_keymap_preset(&mut self, preset: KeymapPreset) {
        self.settings.keymap_preset = preset;
        self.save_settings();
        self.show_toast(format!("快捷键方案已切换为 {preset:?}"));
    }

    pub fn load_demo_showcase(&mut self, ctx: &egui::Context) {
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
        self.active_popover = None;
        self.show_playlist = true;
        self.play_index(ctx, 0);
        self.show_toast("已载入纯音频舞台 & 双语歌词演示曲目");
    }

    pub fn ingest_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf], auto_play: bool) {
        let mut added_entries = Vec::new();
        for path in paths {
            if path.is_dir() {
                let scan = scan_folder_media(path);
                if !scan.subdir_files.is_empty() {
                    // Match GPUI: ask user whether to include nested subfolders!
                    self.pending_folder_import = Some(scan);
                    return;
                }
                for (file, group) in scan.direct_files {
                    if let Some(entry) = entry_from_local_path(&file, Some(&group)) {
                        added_entries.push(entry);
                    }
                }
            } else if let Some(entry) = entry_from_local_path(path, None) {
                added_entries.push(entry);
            }
        }
        self.append_entries(ctx, added_entries, auto_play);
    }

    pub fn confirm_folder_import(&mut self, ctx: &egui::Context, include_subdirs: bool) {
        let Some(scan) = self.pending_folder_import.take() else {
            return;
        };
        let mut entries = Vec::new();
        for (file, group) in scan.direct_files {
            if let Some(entry) = entry_from_local_path(&file, Some(&group)) {
                entries.push(entry);
            }
        }
        if include_subdirs {
            for (file, group) in scan.subdir_files {
                if let Some(entry) = entry_from_local_path(&file, Some(&group)) {
                    entries.push(entry);
                }
            }
        }
        self.append_entries(ctx, entries, true);
    }

    fn append_entries(
        &mut self,
        ctx: &egui::Context,
        added_entries: Vec<PlaylistEntry>,
        auto_play: bool,
    ) {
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

    pub fn open_remote_uri(&mut self, ctx: &egui::Context, uri: String) {
        let trimmed = uri.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let title = trimmed
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&trimmed)
            .to_string();
        let entry = PlaylistEntry {
            source: PlaylistSource::RemoteUri(trimmed),
            title,
            subtitle: "网络流 / NAS".into(),
            is_audio: false,
            badge: "STREAM".into(),
        };
        let idx = self.playlist.len();
        self.playlist.push(entry);
        self.play_index(ctx, idx);
    }

    pub fn play_index(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(entry) = self.playlist.get(idx).cloned() else {
            return;
        };
        self.persist_current_position();
        self.current_index = Some(idx);
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.audio_only_mode = false;
        self.hud_last_activity = Instant::now();
        self.active_popover = None;

        // Ephemeral volume boost above 100% resets on media switch (1:1 with CandyPlayer core rule).
        if self.volume > 100 {
            self.volume = 100;
            let _ = self.engine.set_volume(100);
        }

        match entry.source {
            PlaylistSource::Demo(demo_idx) => {
                let _ = self.engine.stop();
                let track = &DEMO_TRACKS[demo_idx % DEMO_TRACKS.len()];
                self.stage_mode = StageMode::Audio;
                self.demo_position_sec = 0.0;
                self.demo_duration_sec = track.duration_sec;
                self.demo_paused = false;
                self.filename = track.title.to_string();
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
            PlaylistSource::RemoteUri(uri) => {
                self.demo_paused = true;
                self.stage_mode = StageMode::Video;
                self.filename = entry.title.clone();
                self.track_title = entry.title;
                self.track_artist.clear();
                self.track_album.clear();
                self.track_spec_badge = "STREAM".into();
                self.lyrics = None;
                if let Err(err) = self
                    .engine
                    .load_remote_uri(&uri, 0.0, &RemoteStreamOptions::default())
                {
                    self.show_toast(format!("网络流打开失败: {err}"));
                }
                let _ = self.engine.set_speed(self.speed);
                let _ = self.engine.set_volume(self.volume);
                let _ = self.engine.set_muted(self.muted);
            }
            PlaylistSource::LocalFile(path) => {
                self.demo_paused = true;
                let start_sec = self.resume_position_for(&path);
                if let Err(err) = self.engine.load_media(&path, start_sec) {
                    self.show_toast(format!("加载失败: {err}"));
                }
                let _ = self.engine.set_speed(self.speed);
                let _ = self.engine.set_volume(self.volume);
                let _ = self.engine.set_muted(self.muted);
                self.apply_video_tune();

                self.filename = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| display_stem(&path));

                if entry.is_audio {
                    self.stage_mode = StageMode::Audio;
                    self.load_local_audio_presentation(ctx, &path);
                } else {
                    self.stage_mode = StageMode::Video;
                    self.track_title = display_stem(&path);
                    self.track_artist.clear();
                    self.track_album.clear();
                    self.track_spec_badge = entry.badge;
                    self.lyrics = None;
                }

                if let Some(repo) = &self.history {
                    let now_unix = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let _ = repo.upsert_history(&HistoryEntry {
                        path: path.to_string_lossy().into_owned(),
                        title: self.track_title.clone(),
                        media_kind: if entry.is_audio {
                            MediaKind::Audio
                        } else {
                            MediaKind::Video
                        },
                        origin: MediaOrigin::Local,
                        duration_sec: 0.0,
                        progress_ratio: 0.0,
                        format_tags: self.track_spec_badge.clone(),
                        artist: self.track_artist.clone(),
                        album: self.track_album.clone(),
                        last_played_at: now_unix,
                    });
                }
                self.refresh_recent_history();
            }
        }
    }

    fn resume_position_for(&self, path: &Path) -> f64 {
        if !self.settings.playback.resume_playback {
            return 0.0;
        }
        let Some(repo) = &self.history else {
            return 0.0;
        };
        let key = path.to_string_lossy();
        if let Ok(Some(ms)) = repo.load_media_state(&key)
            && ms.resume_position_sec > 3.0
        {
            return ms.resume_position_sec;
        }
        0.0
    }

    pub fn persist_current_position(&mut self) {
        let Some(idx) = self.current_index else {
            return;
        };
        let Some(PlaylistEntry {
            source: PlaylistSource::LocalFile(path),
            is_audio,
            ..
        }) = self.playlist.get(idx).cloned()
        else {
            return;
        };
        let pos = self.active_position_sec();
        let dur = self.active_duration_sec();
        let ratio = if dur > 1.0 {
            (pos / dur).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if let Some(repo) = &self.history {
            let now_unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let path_str = path.to_string_lossy().into_owned();
            let _ = repo.upsert_history(&HistoryEntry {
                path: path_str.clone(),
                title: self.track_title.clone(),
                media_kind: if is_audio {
                    MediaKind::Audio
                } else {
                    MediaKind::Video
                },
                origin: MediaOrigin::Local,
                duration_sec: dur,
                progress_ratio: ratio,
                format_tags: self.track_spec_badge.clone(),
                artist: self.track_artist.clone(),
                album: self.track_album.clone(),
                last_played_at: now_unix,
            });
            let (save_pos, completed) =
                candy_core::state::media_state::MediaState::normalize_resume(pos, dur);
            let (file_size, head_hash) =
                candy_core::state::media_state::compute_head_fingerprint(&path);
            let _ = repo.save_media_state(candy_core::state::media_state::MediaState {
                path: path_str,
                file_size,
                head_hash,
                resume_position_sec: save_pos,
                duration_sec: dur,
                completed,
                audio_track_id: self.telemetry.active_audio_id,
                primary_sub_id: self.telemetry.active_sub_id,
                secondary_sub_id: self.telemetry.secondary_sub_id,
                intro_skip_sec: None,
                outro_skip_sec: None,
                play_count: 1,
                last_played_unix: now_unix,
            });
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

        let decoded = extract_embedded_cover_bytes(path)
            .and_then(|bytes| decode_cover_from_bytes(&bytes, fallback_palette))
            .or_else(|| {
                find_sibling_cover(path).and_then(|p| decode_cover_from_path(&p, fallback_palette))
            });

        if let Some(cover) = decoded {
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

        self.lyrics = find_companion_lyric_file(path)
            .and_then(|p| load_lyrics_from_file(&p))
            .or_else(|| {
                meta.embedded_lyrics
                    .as_deref()
                    .map(|raw| parse_lyrics_str(raw, "lrc"))
            })
            .filter(|doc| !doc.lines.is_empty());
    }

    pub fn load_external_lyrics_dialog(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .set_title("加载歌词文件")
            .add_filter(
                "歌词文件",
                &["lrc", "elrc", "ttml", "yrc", "qrc", "krc", "srt", "vtt", "ass", "txt"],
            )
            .pick_file()
        {
            if let Some(doc) = load_lyrics_from_file(&file)
                && !doc.lines.is_empty()
            {
                self.lyrics = Some(doc);
                self.show_lyrics_panel = true;
                self.show_toast("已加载外部歌词");
            } else {
                self.show_toast("歌词文件为空或格式不支持");
            }
        }
    }

    pub fn transition_backdrop(&mut self, ctx: &egui::Context, next_palette: AudioBackdropPalette) {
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

    pub fn toggle_play_pause(&mut self) {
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

    pub fn seek_to(&mut self, target_sec: f64) {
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

    pub fn seek_relative(&mut self, delta: f64) {
        let next = self.active_position_sec() + delta;
        self.seek_to(next);
        self.show_toast(format!(
            "{} {}",
            if delta >= 0.0 { "快进" } else { "快退" },
            format_timecode(next, false)
        ));
    }

    pub fn step_playlist(&mut self, ctx: &egui::Context, delta: isize) {
        if self.playlist.is_empty() {
            self.show_toast("播放列表为空");
            return;
        }
        let len = self.playlist.len();
        let cur = self.current_index.unwrap_or(0);
        let next = match self.loop_mode {
            LoopMode::LoopSingle if delta == 0 => cur,
            LoopMode::Shuffle if len > 1 => {
                let seed = self.last_frame_instant.elapsed().subsec_nanos() as usize;
                (cur + 1 + (seed % (len - 1))) % len
            }
            _ => (cur as isize + delta).rem_euclid(len as isize) as usize,
        };
        self.play_index(ctx, next);
    }

    pub fn cycle_loop_mode(&mut self) {
        self.loop_mode = match self.loop_mode {
            LoopMode::LoopPlaylist => LoopMode::LoopSingle,
            LoopMode::LoopSingle => LoopMode::Shuffle,
            LoopMode::Shuffle => LoopMode::Sequential,
            LoopMode::Sequential => LoopMode::PauseAfterCurrent,
            LoopMode::PauseAfterCurrent => LoopMode::LoopPlaylist,
        };
        let label = match self.loop_mode {
            LoopMode::LoopPlaylist => "列表循环",
            LoopMode::LoopSingle => "单曲循环",
            LoopMode::Shuffle => "随机播放",
            LoopMode::Sequential => "顺序播放",
            LoopMode::PauseAfterCurrent => "播完当前停止",
        };
        self.show_toast(format!("循环模式：{label}"));
    }

    pub fn stop_playback(&mut self) {
        self.persist_current_position();
        let _ = self.engine.stop();
        self.current_index = None;
        self.stage_mode = StageMode::Empty;
        self.audio_only_mode = false;
        self.demo_paused = true;
        self.demo_position_sec = 0.0;
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.lyrics = None;
        self.filename.clear();
        self.track_title.clear();
        self.track_artist.clear();
        self.track_album.clear();
    }

    pub fn set_volume(&mut self, vol: u16) {
        self.volume = vol.min(500);
        if self.volume > 0 && self.muted {
            self.muted = false;
            let _ = self.engine.set_muted(false);
        }
        let _ = self.engine.set_volume(self.volume);
        if self.volume <= 100 {
            self.settings.playback.volume_percent = self.volume as u8;
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        let _ = self.engine.set_muted(self.muted);
        self.show_toast(if self.muted { "已静音" } else { "已恢复音量" });
    }

    pub fn set_speed(&mut self, next: f64) {
        self.speed = next.clamp(0.25, 4.0);
        let _ = self.engine.set_speed(self.speed);
        self.show_toast(format!("播放倍速 {:.2}x", self.speed));
    }

    pub fn apply_video_tune(&self) {
        let vt = &self.video_tune;
        let _ = self.engine.set_property_str("brightness", &vt.brightness.to_string());
        let _ = self.engine.set_property_str("contrast", &vt.contrast.to_string());
        let _ = self.engine.set_property_str("saturation", &vt.saturation.to_string());
        let _ = self.engine.set_property_str("gamma", &vt.gamma.to_string());
        let _ = self.engine.set_property_str("video-rotate", &vt.rotate_deg.to_string());
        let _ = self.engine.set_property_str("video-aspect-override", &vt.aspect);
        let mut vf = Vec::new();
        if vt.flip_h {
            vf.push("hflip");
        }
        if vt.flip_v {
            vf.push("vflip");
        }
        let _ = self.engine.set_property_str("vf", &vf.join(","));
    }

    pub fn reset_video_tune(&mut self) {
        self.video_tune = VideoTuneState::default();
        self.apply_video_tune();
        self.show_toast("已重置画面调校");
    }

    pub fn set_ab_loop_point(&mut self) {
        let now = self.active_position_sec();
        match (self.ab_loop_a, self.ab_loop_b) {
            (None, _) => {
                self.ab_loop_a = Some(now);
                self.show_toast(format!("已设 A 点 {}", format_timecode(now, false)));
            }
            (Some(a), None) if now > a + 0.5 => {
                self.ab_loop_b = Some(now);
                self.show_toast(format!(
                    "A-B 循环 {} → {}",
                    format_timecode(a, false),
                    format_timecode(now, false)
                ));
            }
            _ => {
                self.ab_loop_a = None;
                self.ab_loop_b = None;
                self.show_toast("已清除 A-B 循环");
            }
        }
    }

    pub fn take_screenshot(&mut self) {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = self.data_dir.join("screenshots");
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join(format!("candy_shot_{ts}.png"));
        match self.engine.take_screenshot(&out, true) {
            Ok(()) => self.show_toast(format!("截图已保存: {}", out.display())),
            Err(e) => self.show_toast(format!("截图失败: {e}")),
        }
    }

    pub fn toggle_pin(&mut self, ctx: &egui::Context) {
        self.pin_mode = match self.pin_mode {
            PinMode::Off => PinMode::Always,
            PinMode::Always | PinMode::WhilePlaying => PinMode::Off,
        };
        let on_top = self.pin_mode != PinMode::Off;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
        self.show_toast(if on_top { "窗口已置顶" } else { "已取消置顶" });
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.mini_mode {
            return;
        }
        self.is_fullscreen = !self.is_fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
    }

    pub fn toggle_mini_mode(&mut self, ctx: &egui::Context) {
        if self.is_fullscreen {
            self.is_fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.mini_mode = !self.mini_mode;
        self.active_popover = None;
        if self.mini_mode {
            if let Some(rect) = ctx.input(|i| i.viewport().inner_rect) {
                self.saved_normal_size = rect.size();
            }
            self.is_maximized = false;
            self.show_specs_card = false;
            self.show_settings = false;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            let h = if self.mini_show_playlist { 318.0 } else { 88.0 };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(364.0, h)));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        } else {
            let level = if self.pin_mode != PinMode::Off {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.saved_normal_size));
        }
    }

    pub fn open_files_dialog(&mut self, ctx: &egui::Context) {
        let files = rfd::FileDialog::new()
            .set_title("选择视频或音频文件 — CandyPlayer")
            .add_filter(
                "媒体文件",
                &[
                    "mp4", "mkv", "mov", "avi", "webm", "flv", "ts", "m2ts", "wmv", "rmvb", "flac",
                    "mp3", "wav", "m4a", "aac", "ogg", "opus", "ape", "alac", "wv", "dsf",
                ],
            )
            .pick_files();
        if let Some(paths) = files {
            self.ingest_paths(ctx, &paths, true);
        }
    }

    pub fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("选择媒体文件夹 — CandyPlayer")
            .pick_folder()
        {
            self.ingest_paths(ctx, &[folder], true);
        }
    }

    pub fn resume_last_or_open(&mut self, ctx: &egui::Context) {
        if let Some(entry) = self.recent_history.first().cloned() {
            let p = PathBuf::from(&entry.path);
            if p.exists() {
                self.ingest_paths(ctx, &[p], true);
                return;
            }
        }
        self.open_files_dialog(ctx);
    }

    pub fn tick_playback(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = (now - self.last_frame_instant).as_secs_f64().min(0.25);
        self.last_frame_instant = now;

        if self.is_demo_active() {
            if !self.demo_paused {
                self.demo_position_sec += dt * self.speed;
                if let (Some(a), Some(b)) = (self.ab_loop_a, self.ab_loop_b)
                    && self.demo_position_sec >= b
                {
                    self.demo_position_sec = a;
                }
                if self.demo_position_sec >= self.demo_duration_sec {
                    self.handle_eof(ctx);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        } else if self.current_index.is_some() {
            let prev_eof = self.telemetry.eof_reached;
            self.telemetry = self.engine.poll_telemetry();
            if let (Some(a), Some(b)) = (self.ab_loop_a, self.ab_loop_b)
                && self.telemetry.position_sec >= b
            {
                self.seek_to(a);
            }
            if self.telemetry.eof_reached && !prev_eof {
                self.handle_eof(ctx);
            }
            if self.last_saved_pos_at.elapsed().as_secs() >= 5 {
                self.persist_current_position();
                self.last_saved_pos_at = Instant::now();
            }
            if !self.telemetry.paused
                || self
                    .mpv_opengl
                    .as_ref()
                    .is_some_and(|m| m.has_pending_opengl_frame())
            {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }

        if let Some(started) = self.backdrop_fade_started {
            if started.elapsed().as_secs_f32() < BACKDROP_CROSSFADE_SECS + 0.05 {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            } else {
                self.prev_backdrop_tex = None;
                self.backdrop_fade_started = None;
            }
        }

        if let Some((_, ts)) = &self.toast_message
            && ts.elapsed().as_secs_f32() > 2.6
        {
            self.toast_message = None;
        }
    }

    fn handle_eof(&mut self, ctx: &egui::Context) {
        match self.loop_mode {
            LoopMode::LoopSingle => {
                self.seek_to(0.0);
                if self.is_demo_active() {
                    self.demo_paused = false;
                } else {
                    let _ = self.engine.set_paused(false);
                }
            }
            LoopMode::PauseAfterCurrent => {
                if self.is_demo_active() {
                    self.demo_paused = true;
                } else {
                    let _ = self.engine.set_paused(true);
                }
            }
            LoopMode::Sequential => {
                let cur = self.current_index.unwrap_or(0);
                if cur + 1 < self.playlist.len() {
                    self.play_index(ctx, cur + 1);
                }
            }
            LoopMode::LoopPlaylist | LoopMode::Shuffle => {
                if !self.playlist.is_empty() {
                    self.step_playlist(ctx, 1);
                }
            }
        }
    }
}

pub fn parse_time_input(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        1 => parts[0].parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0),
        2 => {
            let m = parts[0].parse::<f64>().ok()?;
            let sec = parts[1].parse::<f64>().ok()?;
            Some((m * 60.0 + sec).max(0.0))
        }
        3 => {
            let h = parts[0].parse::<f64>().ok()?;
            let m = parts[1].parse::<f64>().ok()?;
            let sec = parts[2].parse::<f64>().ok()?;
            Some((h * 3600.0 + m * 60.0 + sec).max(0.0))
        }
        _ => None,
    }
}

pub fn upload_texture(
    ctx: &egui::Context,
    name: impl Into<String>,
    image: ColorImage,
) -> TextureHandle {
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

pub fn entry_from_local_path(path: &Path, group: Option<&str>) -> Option<PlaylistEntry> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goto_time_parser_supports_sec_mmss_and_hhmmss() {
        assert_eq!(parse_time_input("95"), Some(95.0));
        assert_eq!(parse_time_input("02:15"), Some(135.0));
        assert_eq!(parse_time_input("1:02:03"), Some(3723.0));
        assert_eq!(parse_time_input("bad"), None);
    }
}
