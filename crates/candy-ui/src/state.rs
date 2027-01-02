//! Core Win7 application state & operations backed by `candy-core` (settings, SQLite FTS5 history,
//! playlist natural sorting, audio tags, cover art, synced lyrics) and `candy-engine` (`vo=libmpv` OpenGL).

use crate::backdrop::{
    AudioBackdropPalette, BACKDROP_H, BACKDROP_W, CoverDecodeOutcome, blend_rgba,
    decode_cover_if_changed, ease_in_out_sine, rasterize_backdrop_rgba, rgba_to_color_image,
    synthesize_vinyl_fallback_cover,
};
use crate::chrome::cadence_aura::CadenceAuraState;
use crate::components::icons::IconAtlas;
use crate::components::motion;
use crate::renderer::RendererDiagnostics;
use crate::theme::loader::I18nDict;
use crate::theme::tokens::{ThemeTokens, display_stem, format_timecode};
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::cover::find_sibling_cover;
use candy_core::audio_meta::tags::AudioMetadata;
use candy_core::config::keymaps::KeymapPreset;
use candy_core::config::settings::{Settings, UiLanguage};
use candy_core::playlist::sibling_matcher::find_sibling_episodes;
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

pub const SPEED_PRESETS: &[f64] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistSource {
    LocalFile(PathBuf),
    RemoteUri(String),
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
    Lyrics,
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
    pub hue: i32,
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
            hue: 0,
            gamma: 0,
            rotate_deg: 0,
            flip_h: false,
            flip_v: false,
            aspect: "auto".into(),
        }
    }
}

pub enum AudioCoverPayload {
    Unchanged,
    Decoded {
        content_hash: u64,
        image: ColorImage,
        palette: AudioBackdropPalette,
    },
    FallbackVinyl {
        is_hires: bool,
        palette: AudioBackdropPalette,
    },
}

pub enum BgTaskResult {
    DialogCancelled,
    OpenFiles(Vec<PathBuf>),
    OpenFolder(PathBuf),
    FolderScanned {
        playlist_gen: u64,
        scan: FolderMediaScan,
        remaining: Vec<PathBuf>,
        auto_play: bool,
    },
    SiblingScanned {
        playlist_gen: u64,
        anchor_path: PathBuf,
        paths: Vec<PathBuf>,
        notify: bool,
    },
    AudioPresentationLoaded {
        track_gen: u64,
        path: PathBuf,
        title: String,
        artist: String,
        album: String,
        spec_badge: String,
        cover: AudioCoverPayload,
        backdrop_rgba: Option<Vec<u8>>,
        palette: Option<AudioBackdropPalette>,
        lyrics: Option<LyricDocument>,
    },
    ExternalLyrics {
        track_gen: u64,
        path: PathBuf,
    },
    ExternalAudio(PathBuf),
    ExternalSubtitle(PathBuf),
    ImportM3u8(PathBuf),
    ExportM3u8(PathBuf),
    PickScreenshotDir(PathBuf),
    PickLibmpv(PathBuf),
    HeadFingerprint {
        track_gen: u64,
        path: PathBuf,
        file_size: u64,
        head_hash: u64,
    },
    ContactSheetDone(Result<PathBuf, String>),
    GifExportDone(Result<PathBuf, String>),
    MediaInfoLoaded {
        track_gen: u64,
        path: PathBuf,
        report: String,
    },
    PlaylistThumbLoaded {
        path: PathBuf,
        rgba: Vec<u8>,
        w: u32,
        h: u32,
    },
    PlaylistThumbFailed(PathBuf),
    ScrubThumbLoaded {
        path: PathBuf,
        bucket_sec: u64,
        rgba: Vec<u8>,
        w: u32,
        h: u32,
    },
    ScrubThumbFailed(PathBuf, u64),
    GyroDetected {
        track_gen: u64,
        label: &'static str,
    },
}

pub enum DbWriteCmd {
    UpsertHistory(HistoryEntry),
    RemoveHistoryEntry(String),
    SaveMediaState(candy_core::state::media_state::MediaState),
    ReplacePlaylist(Vec<candy_core::storage::playlist_repo::PlaylistItem>),
    ClearPlaylist,
}

pub(crate) struct StartupLibrarySnapshot {
    pub recent_history: Vec<HistoryEntry>,
    pub playlist: Vec<PlaylistEntry>,
}

pub fn spawn_db_writer(
    db_path: PathBuf,
) -> (
    std::sync::mpsc::Sender<DbWriteCmd>,
    Option<std::thread::JoinHandle<()>>,
) {
    let db = candy_core::storage::db::LibraryDb::open(&db_path).ok();
    spawn_db_writer_with_db(db)
}

pub fn spawn_db_writer_with_db(
    db: Option<candy_core::storage::db::LibraryDb>,
) -> (
    std::sync::mpsc::Sender<DbWriteCmd>,
    Option<std::thread::JoinHandle<()>>,
) {
    let (tx, rx) = std::sync::mpsc::channel::<DbWriteCmd>();
    let handle = std::thread::Builder::new()
        .name("candy-db-writer".into())
        .spawn(move || run_db_writer_loop(db, rx))
        .ok();
    (tx, handle)
}

/// Spawn `candy-db-writer` with an initial non-blocking startup load of `history_items` +
/// `playlist_items` executed BEFORE any queued DB writes, guaranteeing zero Frame-1 blocking
/// and zero write-ordering races.
pub(crate) fn spawn_db_writer_with_startup_load(
    db: Option<candy_core::storage::db::LibraryDb>,
    ctx: egui::Context,
) -> (
    std::sync::mpsc::Sender<DbWriteCmd>,
    Option<std::thread::JoinHandle<()>>,
    Option<std::sync::mpsc::Receiver<StartupLibrarySnapshot>>,
    Arc<std::sync::atomic::AtomicBool>,
) {
    let (tx, rx) = std::sync::mpsc::channel::<DbWriteCmd>();
    let (snap_tx, snap_rx) = std::sync::mpsc::channel::<StartupLibrarySnapshot>();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let cancel_bg = Arc::clone(&cancel);
    let has_db = db.is_some();
    let handle = std::thread::Builder::new()
        .name("candy-db-writer".into())
        .spawn(move || {
            if let Some(ref db_ref) = db
                && !cancel_bg.load(std::sync::atomic::Ordering::Relaxed)
            {
                let recent_history = HistoryRepo::new(db_ref.clone())
                    .list_all()
                    .unwrap_or_default();
                if !cancel_bg.load(std::sync::atomic::Ordering::Relaxed) {
                    let playlist = load_persisted_playlist_from_db(db_ref);
                    let _ = snap_tx.send(StartupLibrarySnapshot {
                        recent_history,
                        playlist,
                    });
                    ctx.request_repaint();
                }
            }
            drop(snap_tx);
            run_db_writer_loop(db, rx);
        })
        .ok();
    let snap_rx_opt = (has_db && handle.is_some()).then_some(snap_rx);
    (tx, handle, snap_rx_opt, cancel)
}

fn run_db_writer_loop(
    db: Option<candy_core::storage::db::LibraryDb>,
    rx: std::sync::mpsc::Receiver<DbWriteCmd>,
) {
    let history_repo = db.as_ref().cloned().map(HistoryRepo::new);
    let playlist_repo = db
        .as_ref()
        .cloned()
        .map(candy_core::storage::playlist_repo::PlaylistRepo::new);
    while let Ok(cmd) = rx.recv() {
        match cmd {
            DbWriteCmd::UpsertHistory(entry) => {
                if let Some(repo) = &history_repo {
                    let _ = repo.upsert_history(&entry);
                }
            }
            DbWriteCmd::RemoveHistoryEntry(path) => {
                if let Some(repo) = &history_repo {
                    let _ = repo.remove_entry(&path);
                }
            }
            DbWriteCmd::SaveMediaState(ms) => {
                if let Some(repo) = &history_repo {
                    let _ = repo.save_media_state(ms);
                }
            }
            DbWriteCmd::ReplacePlaylist(items) => {
                if let Some(repo) = &playlist_repo {
                    let _ = repo.replace_all(&items);
                }
            }
            DbWriteCmd::ClearPlaylist => {
                if let Some(repo) = &playlist_repo {
                    let _ = repo.replace_all(&[]);
                }
            }
        }
    }
}

pub struct PlayerState {
    // Engine & dual-backend renderer diagnostics
    pub egui_ctx: egui::Context,
    pub engine: Arc<dyn PlaybackEngine>,
    pub mpv_opengl: Option<Arc<MpvPlaybackEngine>>,
    pub has_d3d11_video: bool,
    pub mpv_init_error: Option<String>,
    pub pending_mpv_reload: Option<Option<PathBuf>>,
    pub renderer_diag: RendererDiagnostics,
    pub loaded_cjk_font: Option<String>,
    pub close_requested: bool,

    // Core settings, paths, i18n, history, icons & animated logo
    pub data_dir: PathBuf,
    pub is_portable: bool,
    pub config_path: PathBuf,
    pub keymaps_path: PathBuf,
    pub cache_dir: PathBuf,
    pub settings: Settings,
    pub i18n: I18nDict,
    pub history: Option<HistoryRepo>,
    pub recent_history: Vec<HistoryEntry>,
    pub icons: IconAtlas,
    pub cadence: CadenceAuraState,
    pub hdr_dimmed: bool,
    pub display_hdr_enabled: bool,
    pub force_sdr_map_override: bool,
    pub cached_gpus: Option<Vec<candy_platform::GpuAdapterInfo>>,

    // Async background I/O & off-UI-thread SQLite writer
    pub bg_tx: std::sync::mpsc::Sender<BgTaskResult>,
    pub bg_rx: std::sync::mpsc::Receiver<BgTaskResult>,
    pub db_tx: Option<std::sync::mpsc::Sender<DbWriteCmd>>,
    pub db_worker: Option<std::thread::JoinHandle<()>>,
    pub track_gen: u64,
    pub playlist_gen: u64,
    pub media_loaded: bool,
    pub video_frame_ready: bool,
    pub video_reveal_deadline: Option<Instant>,
    pub pending_video_surface_reset: bool,
    pub last_persisted_pos_sec: f64,
    pub cached_fingerprint: Option<(PathBuf, u64, u64)>,

    // Playback & playlist
    pub playlist: Vec<PlaylistEntry>,
    pub current_index: Option<usize>,
    pub stage_mode: StageMode,
    pub audio_only_mode: bool,
    pub telemetry: EngineTelemetry,
    pub volume: u16,
    pub muted: bool,
    pub speed: f64,
    pub loop_mode: LoopMode,
    pub ab_loop_a: Option<f64>,
    pub ab_loop_b: Option<f64>,
    pub intro_skipped_for_track: bool,
    pub outro_triggered_for_track: bool,
    pub last_seek_instant: Option<Instant>,
    pub hardware_fallback_shown: bool,
    pub video_tune: VideoTuneState,
    pub sub_delay_sec: f64,
    pub sub_scale: f64,
    pub show_remaining_time: bool,
    pub last_frame_instant: Instant,

    // Audio stage & backdrop/cover crossfade
    pub track_title: String,
    pub track_artist: String,
    pub track_album: String,
    pub track_spec_badge: String,
    pub filename: String,
    pub lyrics: Option<LyricDocument>,
    pub show_lyrics_panel: bool,
    pub cover_tex: Option<TextureHandle>,
    pub prev_cover_tex: Option<TextureHandle>,
    pub cover_fade_started: Option<Instant>,
    pub cover_hash: Option<u64>,
    pub vinyl_cover_cache: [Option<TextureHandle>; 2],
    pub current_palette: Option<AudioBackdropPalette>,
    pub backdrop_tex: Option<TextureHandle>,
    pub prev_backdrop_tex: Option<TextureHandle>,
    pub backdrop_rgba: Option<Vec<u8>>,
    pub prev_backdrop_rgba: Option<Vec<u8>>,
    pub backdrop_fade_started: Option<Instant>,
    pub backdrop_dirty_while_mini: bool,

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
    pub pending_folder_remaining: Vec<PathBuf>,
    pub pending_folder_auto_play: bool,
    pub mini_mode: bool,
    pub mini_show_playlist: bool,
    pub mini_show_clock: bool,
    pub pin_mode: PinMode,
    pub last_applied_on_top: bool,
    pub stealth_armed: bool,
    pub stealth_hidden: bool,
    pub saved_normal_size: Vec2,
    pub saved_was_maximized: bool,
    pub is_maximized: bool,
    pub is_fullscreen: bool,
    pub hud_last_activity: Instant,
    pub toast_message: Option<(String, Instant)>,
    pub last_saved_pos_at: Instant,

    // Platform services, logging, multi-monitor HDR/EDR context & overlay states
    pub platform: Arc<dyn candy_platform::PlatformServices>,
    pub logger: Option<candy_core::logging::LogController>,
    pub native_window_raw: Option<isize>,
    pub window_center_px: Option<(i32, i32)>,
    pub edr_headroom: f32,
    pub keymaps: candy_core::config::keymaps::KeymapTable,
    pub ui: OverlayUiState,
}

/// Resolve the display containing `window_center_px`, falling back to primary or first monitor.
pub fn resolve_active_monitor(
    monitors: &[candy_platform::MonitorDescriptor],
    window_center_px: Option<(i32, i32)>,
) -> Option<&candy_platform::MonitorDescriptor> {
    if let Some((cx, cy)) = window_center_px
        && let Some(hit) = monitors.iter().find(|m| {
            cx >= m.bounds.left && cx < m.bounds.right && cy >= m.bounds.top && cy < m.bounds.bottom
        })
    {
        return Some(hit);
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

/// Convert a `file://` URL (with UTF-8 percent-encoding) into a local `PathBuf`, or return `None` for network URLs.
pub fn decode_file_url_to_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    let rest = if let Some(r) = trimmed.strip_prefix("file://localhost") {
        r
    } else if let Some(r) = trimmed.strip_prefix("file://") {
        r
    } else if !trimmed.contains("://") {
        return Some(PathBuf::from(trimmed));
    } else {
        return None;
    };
    let path_str = candy_core::util::percent_decode(rest);
    #[cfg(target_os = "windows")]
    let path_str = path_str
        .strip_prefix('/')
        .filter(|s| s.as_bytes().get(1) == Some(&b':'))
        .map(str::to_string)
        .unwrap_or(path_str);
    Some(PathBuf::from(path_str))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastKind {
    #[default]
    Info,
    Play,
    Pause,
    Seek,
    Speed,
    Success,
    Warning,
    Volume,
    VolumeMute,
}

#[derive(Debug, Clone)]
pub enum ContextMenuKind {
    Canvas { pos: egui::Pos2 },
    PlaylistRow { pos: egui::Pos2, index: usize },
    Timeline { pos: egui::Pos2, sec: f64 },
}

pub struct OverlayUiState {
    pub video_tab: usize,
    pub audio_tab: usize,
    pub sub_tab: usize,
    pub specs_tab: usize,
    pub video_scene_mode: usize,
    pub video_fit_mode: usize,
    pub audio_scene_mode: usize,
    pub audio_delay_ms: i32,
    pub audio_channel_mode: usize,
    pub sub_pos_top: bool,
    pub lyrics_offset_sec: f64,
    pub sleep_timer_mins: Option<u32>,
    pub sleep_timer_deadline: Option<Instant>,
    pub intro_skip_sec: Option<f64>,
    pub outro_skip_sec: Option<f64>,
    pub playlist_search_open: bool,
    pub playlist_media_filter: usize,
    pub playlist_sort_mode: usize,
    pub playlist_select_mode: bool,
    pub playlist_selected: std::collections::HashSet<usize>,
    pub playlist_last_selected_idx: Option<usize>,
    pub playlist_clear_confirm_until: Option<Instant>,
    pub playlist_loop_menu_open: bool,
    pub playlist_sort_menu_open: bool,
    pub playlist_more_menu_open: bool,
    pub undo_deleted_playlist: Option<(Vec<PlaylistEntry>, Option<usize>, StageMode, Instant)>,
    pub undo_deleted_count: usize,
    pub folder_import_remember: bool,
    pub show_quick_search: bool,
    pub quick_search_query: String,
    pub quick_search_selected: usize,
    pub show_contact_sheet: bool,
    pub contact_sheet_grid: usize,
    pub contact_sheet_header: bool,
    pub show_gif_snap: bool,
    pub gif_start_sec: f64,
    pub gif_duration_idx: usize,
    pub gif_width_idx: usize,
    pub gif_fps_idx: usize,
    pub context_menu: Option<ContextMenuKind>,
    pub toast_kind: ToastKind,
    pub toast_meter: Option<f32>,
    pub toast_entered_at: Option<Instant>,
    pub hold_speed_active: Option<f64>,
    pub hold_right_pressed_at: Option<Instant>,
    pub hold_right_pre_speed: Option<f64>,
    pub hold_right_triggered: bool,
    pub dialog_open: bool,
    pub export_busy: bool,
    pub error_card: Option<(String, String, Option<String>)>,
    pub error_card_is_danger: bool,
    pub recording_hotkey_id: Option<String>,
    pub hotkey_conflict_notice: Option<String>,
    pub factory_reset_confirm_until: Option<Instant>,
    pub assoc_expanded: [bool; 5],
    pub after_play_action: candy_core::state::AfterPlayAction,
    pub update_stage: candy_network::updater::UpdateStage,
    pub update_check_rx: Option<std::sync::mpsc::Receiver<candy_network::updater::UpdateStage>>,
    pub cached_gpu_count: Option<usize>,
    pub cached_cache_bytes: Option<u64>,
    pub window_scale_preset: Option<usize>,
    pub secondary_sub_id: Option<i64>,
    pub playlist_watch_filter: usize,
    pub mini_lyrics_open: bool,
    pub mini_loop_menu_open: bool,
    pub volume_popover_hover_until: Option<Instant>,
    pub power_countdown_until: Option<Instant>,
    pub power_countdown_action: Option<candy_core::state::AfterPlayAction>,
    pub loading_since: Option<Instant>,
    pub cached_battery: candy_platform::BatteryStatus,
    pub cached_clock_hhmm: String,
    pub last_clock_poll: Instant,
    pub last_lyric_active_idx: Option<usize>,
    pub chrome_visible: bool,
    pub suppress_next_stage_click: bool,
    pub lyrics_panel_rect: Option<egui::Rect>,
    pub window_focused: bool,
    pub cursor_inside_window: bool,
    pub cached_monitors: Option<(Instant, Vec<candy_platform::MonitorDescriptor>)>,
    pub last_monitor_key: Option<(String, bool)>,
    pub mpv_error_details_open: bool,
    pub drag_cursor_pos: Option<egui::Pos2>,
    pub drag_hovered: bool,
    pub fit_video_pending: bool,
    pub pending_smart_resize: Option<SmartResizeRequest>,
    pub boss_hidden: bool,
    pub hold_right_key: Option<egui::Key>,
    pub mediainfo_cache: Option<(PathBuf, String)>,
    pub mediainfo_loading_for: Option<PathBuf>,
    pub playlist_thumbs: std::collections::HashMap<PathBuf, egui::TextureHandle>,
    pub playlist_thumbs_inflight: std::collections::HashSet<PathBuf>,
    pub playlist_thumbs_failed: std::collections::HashSet<PathBuf>,
    pub scrub_thumb_cache: std::collections::HashMap<(PathBuf, u64), egui::TextureHandle>,
    pub scrub_thumb_inflight: std::collections::HashSet<(PathBuf, u64)>,
    pub scrub_thumb_failed: std::collections::HashSet<(PathBuf, u64)>,
    pub current_play_count: u32,
    pub(crate) playlist_cache_rev: std::sync::atomic::AtomicU64,
    pub(crate) history_cache_rev: u64,
    pub(crate) drawer_filter_cache: Option<DrawerFilterCache>,
    pub(crate) quick_search_cache: Option<QuickSearchCache>,
    pub(crate) lyrics_layout_cache: Option<LyricsLayoutCache>,
    pub(crate) startup_library_rx: Option<std::sync::mpsc::Receiver<StartupLibrarySnapshot>>,
    pub(crate) startup_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub(crate) startup_pending: std::sync::atomic::AtomicBool,
    pub(crate) startup_dirty_playlist: std::sync::atomic::AtomicBool,
}

pub(crate) struct DrawerFilterCache {
    pub playlist_gen: u64,
    pub playlist_rev: u64,
    pub playlist_len: usize,
    pub history_rev: u64,
    pub history_len: usize,
    pub media_filter: usize,
    pub watch_filter: usize,
    pub query: String,
    pub indices: Vec<usize>,
    pub all_audio: bool,
}

pub(crate) struct QuickSearchCachedHit {
    pub title: String,
    pub subtitle: String,
    pub badge: String,
    pub playlist_idx: Option<usize>,
    pub history_raw: Option<String>,
}

pub(crate) struct QuickSearchCache {
    pub playlist_gen: u64,
    pub playlist_rev: u64,
    pub playlist_len: usize,
    pub history_rev: u64,
    pub history_len: usize,
    pub query: String,
    pub queue_tag: String,
    pub recent_tag: String,
    pub hits: Vec<QuickSearchCachedHit>,
}

pub(crate) struct LyricsLayoutCache {
    pub track_gen: u64,
    pub line_count: usize,
    pub width_bits: u32,
    pub main_px_bits: u32,
    pub show_bilingual: bool,
    pub row_heights: Vec<f32>,
    pub prefix_y: Vec<f32>,
    pub total_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SmartResizeRequest {
    AutoFit {
        mode: candy_core::config::settings::OpenWindowBehavior,
        video_w: u32,
        video_h: u32,
    },
    ManualScale {
        factor: f32,
        video_w: u32,
        video_h: u32,
    },
}

impl Default for OverlayUiState {
    fn default() -> Self {
        Self {
            video_tab: 0,
            audio_tab: 0,
            sub_tab: 0,
            specs_tab: 0,
            video_scene_mode: 0,
            video_fit_mode: 0,
            audio_scene_mode: 0,
            audio_delay_ms: 0,
            audio_channel_mode: 0,
            sub_pos_top: false,
            lyrics_offset_sec: 0.0,
            sleep_timer_mins: None,
            sleep_timer_deadline: None,
            intro_skip_sec: None,
            outro_skip_sec: None,
            playlist_search_open: false,
            playlist_media_filter: 0,
            playlist_sort_mode: 0,
            playlist_select_mode: false,
            playlist_selected: std::collections::HashSet::new(),
            playlist_last_selected_idx: None,
            playlist_clear_confirm_until: None,
            playlist_loop_menu_open: false,
            playlist_sort_menu_open: false,
            playlist_more_menu_open: false,
            undo_deleted_playlist: None,
            undo_deleted_count: 0,
            folder_import_remember: false,
            show_quick_search: false,
            quick_search_query: String::new(),
            quick_search_selected: 0,
            show_contact_sheet: false,
            contact_sheet_grid: 1,
            contact_sheet_header: true,
            show_gif_snap: false,
            gif_start_sec: 0.0,
            gif_duration_idx: 2,
            gif_width_idx: 1,
            gif_fps_idx: 1,
            context_menu: None,
            toast_kind: ToastKind::Info,
            toast_meter: None,
            toast_entered_at: None,
            hold_speed_active: None,
            hold_right_pressed_at: None,
            hold_right_pre_speed: None,
            hold_right_triggered: false,
            dialog_open: false,
            export_busy: false,
            error_card: None,
            error_card_is_danger: false,
            recording_hotkey_id: None,
            hotkey_conflict_notice: None,
            factory_reset_confirm_until: None,
            assoc_expanded: [true, false, false, false, false],
            after_play_action: candy_core::state::AfterPlayAction::None,
            update_stage: candy_network::updater::UpdateStage::Idle {
                current_version: env!("CARGO_PKG_VERSION").to_string(),
            },
            update_check_rx: None,
            cached_gpu_count: None,
            cached_cache_bytes: None,
            window_scale_preset: None,
            secondary_sub_id: None,
            playlist_watch_filter: 0,
            mini_lyrics_open: false,
            mini_loop_menu_open: false,
            volume_popover_hover_until: None,
            power_countdown_until: None,
            power_countdown_action: None,
            loading_since: None,
            cached_battery: candy_platform::BatteryStatus::default(),
            cached_clock_hhmm: String::new(),
            last_clock_poll: Instant::now(),
            last_lyric_active_idx: None,
            chrome_visible: true,
            suppress_next_stage_click: false,
            lyrics_panel_rect: None,
            window_focused: true,
            cursor_inside_window: true,
            cached_monitors: None,
            last_monitor_key: None,
            mpv_error_details_open: false,
            drag_cursor_pos: None,
            drag_hovered: false,
            fit_video_pending: false,
            pending_smart_resize: None,
            boss_hidden: false,
            hold_right_key: None,
            mediainfo_cache: None,
            mediainfo_loading_for: None,
            playlist_thumbs: std::collections::HashMap::new(),
            playlist_thumbs_inflight: std::collections::HashSet::new(),
            playlist_thumbs_failed: std::collections::HashSet::new(),
            scrub_thumb_cache: std::collections::HashMap::new(),
            scrub_thumb_inflight: std::collections::HashSet::new(),
            scrub_thumb_failed: std::collections::HashSet::new(),
            current_play_count: 1,
            playlist_cache_rev: std::sync::atomic::AtomicU64::new(0),
            history_cache_rev: 0,
            drawer_filter_cache: None,
            quick_search_cache: None,
            lyrics_layout_cache: None,
            startup_library_rx: None,
            startup_cancel: None,
            startup_pending: std::sync::atomic::AtomicBool::new(false),
            startup_dirty_playlist: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl PlayerState {
    pub fn is_decoder_missing(&self) -> bool {
        self.mpv_init_error.is_some()
    }

    pub fn any_modal_open(&self) -> bool {
        self.show_settings
            || self.show_open_url
            || self.show_goto_time
            || self.pending_folder_import.is_some()
            || self.ui.show_quick_search
            || self.ui.show_contact_sheet
            || self.ui.show_gif_snap
            || self.ui.error_card.is_some()
    }

    pub fn request_mpv_reload(&mut self, custom_path: Option<PathBuf>) {
        self.pending_mpv_reload = Some(custom_path);
        self.egui_ctx.request_repaint();
    }

    /// Copy a user-supplied `libmpv` shared library into the preferred install directory when
    /// writable (so future launches work automatically), then trigger an in-place live hot-reload.
    pub fn install_or_load_libmpv(&mut self, ctx: &egui::Context, src: PathBuf) {
        let mut load_path = src.clone();
        if let Some(dir) = candy_engine::mpv::ffi::preferred_libmpv_install_dir() {
            let dest = dir.join(candy_engine::mpv::ffi::expected_libmpv_filename());
            let same_file = std::fs::canonicalize(&src)
                .ok()
                .zip(std::fs::canonicalize(&dest).ok())
                .is_some_and(|(a, b)| a == b);
            if !same_file
                && std::fs::create_dir_all(&dir).is_ok()
                && std::fs::copy(&src, &dest).is_ok()
            {
                load_path = dest;
            }
        }
        self.pending_mpv_reload = Some(Some(load_path));
        ctx.request_repaint();
    }

    pub fn pick_libmpv_dialog(&mut self, _ctx: &egui::Context) {
        let title = self.i18n.tr("decoder_pick_dialog_title").to_string();
        self.spawn_bg_dialog("candy-dlg-pick-libmpv", move || {
            let mut dlg = rfd::FileDialog::new().set_title(title);
            if cfg!(target_os = "windows") {
                dlg = dlg.add_filter("libmpv DLL (*.dll)", &["dll"]);
            } else if cfg!(target_os = "macos") {
                dlg = dlg.add_filter("libmpv dylib (*.dylib)", &["dylib"]);
            } else {
                dlg = dlg.add_filter("libmpv shared library (*.so)", &["so", "2"]);
            }
            dlg.pick_file().map(BgTaskResult::PickLibmpv)
        });
    }

    pub fn chrome_visible(&self) -> bool {
        self.ui.chrome_visible
    }

    pub fn tokens(&self) -> ThemeTokens {
        if self.hdr_dimmed {
            ThemeTokens::hdr_dimmed_120nit()
        } else {
            ThemeTokens::sdr_mineral_cobalt()
        }
    }

    pub fn save_settings(&self) {
        let _ = self.settings.save_atomic(&self.config_path);
        let _ = self.keymaps.save_atomic(&self.keymaps_path);
    }

    pub fn shutdown_db_writer(&mut self) {
        if let Some(cancel) = self.ui.startup_cancel.take() {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.ui.startup_library_rx = None;
        self.ui
            .startup_pending
            .store(false, std::sync::atomic::Ordering::Relaxed);
        self.db_tx.take();
        if let Some(handle) = self.db_worker.take() {
            let _ = handle.join();
        }
    }

    /// Non-blocking poll for the background startup library snapshot (called every frame in `poll_bg_tasks`).
    pub fn try_apply_startup_library(&mut self) {
        let snap = match self.ui.startup_library_rx.as_ref() {
            Some(rx) => match rx.try_recv() {
                Ok(s) => Some(s),
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ui.startup_library_rx = None;
                    self.ui
                        .startup_pending
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                    return;
                }
            },
            None => return,
        };
        self.ui.startup_library_rx = None;
        self.ui
            .startup_pending
            .store(false, std::sync::atomic::Ordering::Relaxed);
        if let Some(s) = snap {
            self.apply_startup_library_snapshot(s);
        }
    }

    /// On-demand synchronous barrier invoked ONLY if the user opens the Playlist Drawer, Quick Search,
    /// or mutates/steps the playlist during the ~10 ms window before startup loading completes.
    /// Guarantees zero empty-state flash.
    pub fn ensure_startup_library_loaded(&mut self) {
        let Some(rx) = self.ui.startup_library_rx.take() else {
            return;
        };
        let snap = rx.recv().ok();
        self.ui
            .startup_pending
            .store(false, std::sync::atomic::Ordering::Relaxed);
        if let Some(s) = snap {
            self.apply_startup_library_snapshot(s);
        }
    }

    fn apply_startup_library_snapshot(&mut self, snap: StartupLibrarySnapshot) {
        if !snap.recent_history.is_empty() {
            if self.recent_history.is_empty() {
                self.recent_history = snap.recent_history;
            } else {
                let existing: std::collections::HashSet<String> = self
                    .recent_history
                    .iter()
                    .map(|h| h.path.clone())
                    .collect();
                for h in snap.recent_history {
                    if !existing.contains(&h.path) {
                        self.recent_history.push(h);
                    }
                }
                if self.recent_history.len() > 200 {
                    self.recent_history.truncate(200);
                }
            }
            self.ui.history_cache_rev = self.ui.history_cache_rev.wrapping_add(1);
        }

        if !snap.playlist.is_empty() {
            if self.playlist.is_empty() {
                self.playlist = snap.playlist;
            } else {
                // Preserve any items already added on Frame 1 (e.g. `initial_targets`) and keep `current_index`.
                let active_key = self
                    .current_index
                    .and_then(|i| self.playlist.get(i))
                    .map(|e| Self::source_path_cow(&e.source).into_owned());
                let added_early = std::mem::take(&mut self.playlist);
                let mut merged = snap.playlist;
                let mut seen: std::collections::HashSet<String> = merged
                    .iter()
                    .map(|e| Self::source_path_cow(&e.source).into_owned())
                    .collect();
                for entry in added_early {
                    let key = Self::source_path_cow(&entry.source).into_owned();
                    if seen.insert(key) {
                        merged.push(entry);
                    }
                }
                self.playlist = merged;
                if let Some(ak) = active_key {
                    self.current_index = self
                        .playlist
                        .iter()
                        .position(|e| Self::source_path_cow(&e.source).as_ref() == ak);
                }
            }
            self.ui
                .playlist_cache_rev
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }

        if self
            .ui
            .startup_dirty_playlist
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            self.persist_playlist_async();
        }
    }

    pub fn clear_history_on_exit_if_configured(&mut self) {
        if self.settings.general.clear_history_on_exit {
            if let Some(repo) = &self.history {
                let _ = repo.clear_all();
            }
            let db_path = self.data_dir.join("library.sqlite");
            if let Ok(db) = candy_core::storage::db::LibraryDb::open(&db_path) {
                let _ = candy_core::storage::playlist_repo::PlaylistRepo::new(db).replace_all(&[]);
            }
            self.recent_history.clear();
            self.ui.history_cache_rev = self.ui.history_cache_rev.wrapping_add(1);
            self.playlist.clear();
            self.current_index = None;
        }
    }

    pub fn persist_playlist_async(&self) {
        self.ui
            .playlist_cache_rev
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if self
            .ui
            .startup_pending
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            // Defer persistence until the background startup snapshot has merged so we never
            // overwrite the user's persisted playlist with a partial Frame-1 list.
            self.ui
                .startup_dirty_playlist
                .store(true, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        if self.db_tx.is_none() {
            return;
        }
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let dur_map: std::collections::HashMap<&str, f64> = self
            .recent_history
            .iter()
            .map(|h| (h.path.as_str(), h.duration_sec))
            .collect();
        let items: Vec<candy_core::storage::playlist_repo::PlaylistItem> = self
            .playlist
            .iter()
            .map(|e| {
                let (path, origin) = match &e.source {
                    PlaylistSource::LocalFile(p) => {
                        (p.to_string_lossy().into_owned(), MediaOrigin::Local)
                    }
                    PlaylistSource::RemoteUri(u) => (u.clone(), MediaOrigin::Stream),
                };
                let dur = dur_map.get(path.as_str()).copied().unwrap_or(0.0);
                candy_core::storage::playlist_repo::PlaylistItem {
                    path,
                    title: e.title.clone(),
                    folder_group: e.subtitle.clone(),
                    media_kind: if e.is_audio {
                        MediaKind::Audio
                    } else {
                        MediaKind::Video
                    },
                    origin,
                    duration_sec: dur,
                    format_tags: e.badge.clone(),
                    artist: String::new(),
                    album: String::new(),
                    added_unix: now_unix,
                }
            })
            .collect();
        self.enqueue_db_write(DbWriteCmd::ReplacePlaylist(items));
    }

    pub fn remove_history_entry(&mut self, path: &str) {
        self.recent_history.retain(|h| h.path != path);
        self.ui.history_cache_rev = self.ui.history_cache_rev.wrapping_add(1);
        self.enqueue_db_write(DbWriteCmd::RemoveHistoryEntry(path.to_string()));
    }

    #[inline]
    pub(crate) fn source_path_cow(source: &PlaylistSource) -> std::borrow::Cow<'_, str> {
        match source {
            PlaylistSource::LocalFile(p) => p.to_string_lossy(),
            PlaylistSource::RemoteUri(u) => std::borrow::Cow::Borrowed(u.as_str()),
        }
    }

    /// Cached drawer filter indices + `all_audio` flag (O(1) on warm frames, O(N+H) on filter/playlist change).
    pub(crate) fn ensure_drawer_filter_cache(&mut self) {
        let playlist_rev = self
            .ui
            .playlist_cache_rev
            .load(std::sync::atomic::Ordering::Relaxed);
        let playlist_len = self.playlist.len();
        let history_len = self.recent_history.len();
        let media_filter = self.ui.playlist_media_filter;
        let watch_filter = self.ui.playlist_watch_filter;

        let cache_valid = self.ui.drawer_filter_cache.as_ref().is_some_and(|c| {
            c.playlist_gen == self.playlist_gen
                && c.playlist_rev == playlist_rev
                && c.playlist_len == playlist_len
                && c.history_rev == self.ui.history_cache_rev
                && c.history_len == history_len
                && c.media_filter == media_filter
                && c.watch_filter == watch_filter
                && c.query == self.playlist_filter
        });
        if cache_valid {
            return;
        }

        let q = self.playlist_filter.trim().to_ascii_lowercase();
        let watched_set: Option<std::collections::HashSet<&str>> = (watch_filter != 0).then(|| {
            self.recent_history
                .iter()
                .filter(|h| h.progress_ratio >= 0.90)
                .map(|h| h.path.as_str())
                .collect()
        });

        let mut indices = Vec::with_capacity(if q.is_empty() && media_filter == 0 && watch_filter == 0 {
            playlist_len
        } else {
            playlist_len.min(256)
        });
        let mut all_audio = true;
        for (i, e) in self.playlist.iter().enumerate() {
            match media_filter {
                1 if e.is_audio => continue,
                2 if !e.is_audio => continue,
                _ => {}
            }
            if let Some(ref watched) = watched_set {
                let key = Self::source_path_cow(&e.source);
                let is_watched = watched.contains(key.as_ref());
                if (watch_filter == 1 && is_watched) || (watch_filter == 2 && !is_watched) {
                    continue;
                }
            }
            if !q.is_empty()
                && !candy_core::util::contains_case_insensitive(&e.title, &q)
                && !candy_core::util::contains_case_insensitive(&e.subtitle, &q)
            {
                continue;
            }
            if !e.is_audio {
                all_audio = false;
            }
            indices.push(i);
        }
        if media_filter == 2 {
            all_audio = true;
        }

        self.ui.drawer_filter_cache = Some(DrawerFilterCache {
            playlist_gen: self.playlist_gen,
            playlist_rev,
            playlist_len,
            history_rev: self.ui.history_cache_rev,
            history_len,
            media_filter,
            watch_filter,
            query: self.playlist_filter.clone(),
            indices,
            all_audio,
        });
    }

    /// Unified visible playlist indices honoring Mini Mode audio-only filter, media-type filter,
    /// watch-status filter, and live search filter (used by Select All, Ctrl+A, step_playlist, and EOF).
    pub fn visible_playlist_indices(&self) -> Vec<usize> {
        if self.mini_mode {
            let audio_only: Vec<usize> = self
                .playlist
                .iter()
                .enumerate()
                .filter(|(_, e)| e.is_audio)
                .map(|(i, _)| i)
                .collect();
            if !audio_only.is_empty() {
                return audio_only;
            }
        }
        let q = self.playlist_filter.trim().to_ascii_lowercase();
        let q_has_space = q.contains(' ');
        let watched_set: Option<std::collections::HashSet<&str>> =
            (self.ui.playlist_watch_filter != 0).then(|| {
                self.recent_history
                    .iter()
                    .filter(|h| h.progress_ratio >= 0.90)
                    .map(|h| h.path.as_str())
                    .collect()
            });
        self.playlist
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                if self.ui.playlist_media_filter == 1 && e.is_audio {
                    return false;
                }
                if self.ui.playlist_media_filter == 2 && !e.is_audio {
                    return false;
                }
                if let Some(ref watched) = watched_set {
                    let key = Self::source_path_cow(&e.source);
                    let is_watched = watched.contains(key.as_ref());
                    if self.ui.playlist_watch_filter == 1 && is_watched {
                        return false;
                    }
                    if self.ui.playlist_watch_filter == 2 && !is_watched {
                        return false;
                    }
                }
                if !q.is_empty() {
                    let direct = candy_core::util::contains_case_insensitive(&e.title, &q)
                        || candy_core::util::contains_case_insensitive(&e.subtitle, &q)
                        || candy_core::util::contains_case_insensitive(&e.badge, &q);
                    if !direct {
                        if !q_has_space {
                            return false;
                        }
                        let hay =
                            format!("{} {} {}", e.title, e.subtitle, e.badge).to_ascii_lowercase();
                        if !hay.contains(&q) {
                            return false;
                        }
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn advance_pending_folder_queue(&mut self, ctx: &egui::Context) {
        let remaining = std::mem::take(&mut self.pending_folder_remaining);
        let auto_play = self.pending_folder_auto_play;
        self.pending_folder_auto_play = true;
        if !remaining.is_empty() {
            self.ingest_paths(ctx, &remaining, auto_play);
        }
    }

    pub fn request_mediainfo_if_needed(&mut self, ctx: &egui::Context) {
        let Some(path) = self
            .current_index
            .and_then(|i| self.playlist.get(i))
            .and_then(|e| match &e.source {
                PlaylistSource::LocalFile(p) => Some(p.clone()),
                PlaylistSource::RemoteUri(_) => None,
            })
        else {
            return;
        };
        if self
            .ui
            .mediainfo_cache
            .as_ref()
            .is_some_and(|(p, _)| *p == path)
            || self.ui.mediainfo_loading_for.as_ref() == Some(&path)
        {
            return;
        }
        self.ui.mediainfo_loading_for = Some(path.clone());
        let track_gen = self.track_gen;
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-mediainfo".into())
            .spawn(move || {
                let report = candy_engine::mediainfo::inspect_mediainfo_report(&path);
                let _ = tx.send(BgTaskResult::MediaInfoLoaded {
                    track_gen,
                    path,
                    report,
                });
                ctx_clone.request_repaint();
            });
    }

    pub fn request_playlist_thumb(&mut self, ctx: &egui::Context, path: &Path, is_audio: bool) {
        if self.ui.playlist_thumbs.contains_key(path)
            || self.ui.playlist_thumbs_inflight.contains(path)
            || self.ui.playlist_thumbs_failed.contains(path)
            || self.ui.playlist_thumbs_inflight.len() >= 4
        {
            return;
        }
        let pb = path.to_path_buf();
        self.ui.playlist_thumbs_inflight.insert(pb.clone());
        let platform = Arc::clone(&self.platform);
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-pl-thumb".into())
            .spawn(move || {
                let decoded: Option<(u32, u32, Vec<u8>)> = if is_audio {
                    candy_core::audio_meta::cover::extract_embedded_cover_bytes(&pb)
                        .or_else(|| {
                            candy_core::audio_meta::cover::find_sibling_cover(&pb)
                                .and_then(|cp| std::fs::read(cp).ok())
                        })
                        .and_then(|bytes| {
                            let img = image::load_from_memory(&bytes).ok()?;
                            let thumb = img.thumbnail(128, 128).to_rgba8();
                            let (w, h) = thumb.dimensions();
                            Some((w, h, thumb.into_raw()))
                        })
                } else {
                    platform
                        .extract_media_thumbnail_bgra(&pb, 160, 96)
                        .map(|(w, h, mut bgra)| {
                            for px in bgra.as_chunks_mut::<4>().0 {
                                px.swap(0, 2);
                            }
                            (w, h, bgra)
                        })
                        .or_else(|| extract_ffmpeg_frame_rgba(&pb, 5, 160, 90))
                };
                match decoded {
                    Some((w, h, rgba)) if w > 0 && h > 0 && rgba.len() == (w * h * 4) as usize => {
                        let _ = tx.send(BgTaskResult::PlaylistThumbLoaded {
                            path: pb,
                            rgba,
                            w,
                            h,
                        });
                    }
                    _ => {
                        let _ = tx.send(BgTaskResult::PlaylistThumbFailed(pb));
                    }
                }
                ctx_clone.request_repaint();
            });
    }

    pub fn request_scrub_thumb(&mut self, ctx: &egui::Context, path: &Path, bucket_sec: u64) {
        let key = (path.to_path_buf(), bucket_sec);
        if self.ui.scrub_thumb_cache.contains_key(&key)
            || self.ui.scrub_thumb_inflight.contains(&key)
            || self.ui.scrub_thumb_failed.contains(&key)
            || self.ui.scrub_thumb_inflight.len() >= 2
        {
            return;
        }
        self.ui.scrub_thumb_inflight.insert(key.clone());
        let pb = path.to_path_buf();
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-scrub-thumb".into())
            .spawn(move || {
                match extract_ffmpeg_frame_rgba(&pb, bucket_sec, 164, 92) {
                    Some((w, h, rgba)) => {
                        let _ = tx.send(BgTaskResult::ScrubThumbLoaded {
                            path: pb,
                            bucket_sec,
                            rgba,
                            w,
                            h,
                        });
                    }
                    None => {
                        let _ = tx.send(BgTaskResult::ScrubThumbFailed(pb, bucket_sec));
                    }
                }
                ctx_clone.request_repaint();
            });
    }

    /// Push HDR/SDR tone mapping, macOS Metal EDR PQ output, SDR gamma fix, HDR 120nit UI/subtitle
    /// dimming, Bit-Perfect/HDMI passthrough/center dialogue boost, multi-GPU `d3d11-adapter`,
    /// `audio-device`, subtitle styling, and video scene scaler to libmpv.
    pub fn apply_engine_smart_policy(&mut self) {
        use candy_core::config::settings::{DecodeStrategy, GpuPreference};
        use candy_core::state::{AudioScene, ChannelMode, VideoMode};
        use candy_engine::smart_policy::{DisplayCapabilities, build_smart_policy};

        let monitors = self.platform.enumerate_monitors();
        self.ui.cached_monitors = Some((Instant::now(), monitors.clone()));
        let gpus = self
            .cached_gpus
            .get_or_insert_with(|| self.platform.enumerate_gpus())
            .clone();
        let battery = self.ui.cached_battery.clone();

        if gpus.len() > 1 {
            let adapter_name = match self.settings.advanced.gpu_preference {
                GpuPreference::Auto => None,
                GpuPreference::Discrete => {
                    gpus.iter().find(|g| g.is_discrete).map(|g| g.name.as_str())
                }
                GpuPreference::Integrated => gpus
                    .iter()
                    .find(|g| !g.is_discrete)
                    .map(|g| g.name.as_str()),
            };
            let _ = self
                .engine
                .set_property_str("d3d11-adapter", adapter_name.unwrap_or(""));
        }

        // Logical UI device profiles ("avr-earc", "usb-dac", "headphone") describe routing intent
        // rather than libmpv `backend/device` AO IDs; only forward real backend-qualified IDs.
        let audio_dev = match self.settings.av.audio_device.as_str() {
            "" | "auto" | "avr-earc" | "usb-dac" | "headphone" => "auto",
            other => other,
        };
        let _ = self.engine.set_property_str("audio-device", audio_dev);

        let active_mon = resolve_active_monitor(&monitors, self.window_center_px);
        self.ui.last_monitor_key = active_mon.map(|m| (m.id.clone(), m.hdr_active));
        let display_hdr_enabled = active_mon.is_some_and(|m| m.hdr_active) || self.edr_headroom > 1.05;
        self.display_hdr_enabled = display_hdr_enabled;

        let caps = DisplayCapabilities {
            display_hdr_enabled,
            max_luminance_nits: active_mon.and_then(|m| m.max_luminance_nits),
            sdr_white_level_nits: active_mon.and_then(|m| m.sdr_white_level_nits),
            has_avr_passthrough_sink: self.settings.av.hdmi_passthrough
                && self.settings.av.audio_device == "avr-earc",
            is_on_battery: battery.has_battery && !battery.is_charging,
            has_multiple_gpus: gpus.len() > 1,
        };

        let video_mode = match self.ui.video_scene_mode {
            1 => VideoMode::Cinema,
            2 => VideoMode::Anime4K,
            _ => VideoMode::Original,
        };
        let audio_scene = match self.ui.audio_scene_mode {
            1 => AudioScene::ClearVoice,
            2 => AudioScene::LateNight,
            _ => AudioScene::Original,
        };
        let channel_mode = match self.ui.audio_channel_mode {
            1 => ChannelMode::StereoDownmix,
            2 => ChannelMode::Mono,
            3 => ChannelMode::LeftOnly,
            4 => ChannelMode::RightOnly,
            5 => ChannelMode::Surround51,
            6 => ChannelMode::Surround71,
            _ => ChannelMode::Auto,
        };
        let force_sw = self.settings.advanced.decode_strategy == DecodeStrategy::ForceSoftware;
        let source_is_hdr = self.telemetry.certification.is_hdr_active;
        let source_channels = self.telemetry.audio_channels.max(2);
        let suppress_video = self.audio_only_mode || self.mini_mode;

        let plan = build_smart_policy(
            &self.settings,
            caps,
            source_is_hdr,
            source_channels,
            suppress_video,
            force_sw,
            self.force_sdr_map_override,
            video_mode,
            audio_scene,
            channel_mode,
        );
        self.hdr_dimmed = plan.should_dim_hdr_ui;
        let _ = self.engine.apply_policy(&plan);

        // macOS native Metal EDR pipeline (`CAMetalLayer` RGBA16Float + ExtendedLinearDisplayP3):
        // Drive libmpv's 16-bit FBO directly in Display P3 PQ when HDR EDR is active, or Display P3 sRGB for SDR.
        if self.renderer_diag.kind == crate::renderer::RendererKind::MacosMetal {
            let use_pq_edr =
                !suppress_video && source_is_hdr && display_hdr_enabled && !self.force_sdr_map_override;
            let _ = self.engine.set_property_str("target-prim", "display-p3");
            if use_pq_edr {
                let peak = ((self.edr_headroom * 203.0).round() as u32).clamp(400, 1600);
                let _ = self.engine.set_property_str("target-trc", "pq");
                let _ = self
                    .engine
                    .set_property_str("target-peak", &peak.to_string());
                self.renderer_diag.hdr_passthrough_active = true;
            } else {
                let _ = self.engine.set_property_str("target-trc", "srgb");
                let _ = self.engine.set_property_str("target-peak", "203");
                self.renderer_diag.hdr_passthrough_active = false;
            }
        }
    }

    pub fn update_monitor_context(
        &mut self,
        center_px: Option<(i32, i32)>,
        edr_headroom: f32,
    ) {
        let headroom_changed = (edr_headroom - self.edr_headroom).abs() > 0.08;
        if center_px.is_some() {
            self.window_center_px = center_px;
        }
        if edr_headroom.is_finite() && edr_headroom >= 1.0 {
            self.edr_headroom = edr_headroom;
        }
        // Only re-run `apply_engine_smart_policy()` when crossing onto a DIFFERENT display
        // or its HDR/EDR headroom changes — never on every 1px of window dragging!
        let need_mon_refresh = self
            .ui
            .cached_monitors
            .as_ref()
            .is_none_or(|(ts, _)| ts.elapsed().as_millis() > 1500);
        if need_mon_refresh {
            let mons = self.platform.enumerate_monitors();
            self.ui.cached_monitors = Some((Instant::now(), mons));
        }
        let next_key = self
            .ui
            .cached_monitors
            .as_ref()
            .and_then(|(_, mons)| resolve_active_monitor(mons, self.window_center_px))
            .map(|m| (m.id.clone(), m.hdr_active));
        if headroom_changed || next_key != self.ui.last_monitor_key {
            self.apply_engine_smart_policy();
        }
    }

    pub fn set_debug_logging(&mut self, enabled: bool) {
        self.settings.advanced.debug_logging = enabled;
        if let Some(logger) = &self.logger {
            logger.set_enabled(enabled);
        }
        self.save_settings();
    }

    pub fn take_pending_video_surface_reset(&mut self) -> bool {
        std::mem::take(&mut self.pending_video_surface_reset)
    }

    pub fn is_active_metal_video(&self) -> bool {
        self.renderer_diag.kind == crate::renderer::RendererKind::MacosMetal
            && self.mpv_opengl.is_some()
            && self.stage_mode == StageMode::Video
            && self.video_frame_ready
            && !self.audio_only_mode
            && !self.mini_mode
            && !self.stealth_hidden
    }

    /// `(draw_video, video_is_hdr_pq, edr_headroom, ui_luminance_scale)` for macOS Metal single-pass composite.
    pub fn metal_video_params(&self) -> (bool, bool, f32, f32) {
        let draw_video = self.is_active_metal_video();
        let video_is_hdr_pq = draw_video
            && self.telemetry.certification.is_hdr_active
            && self.display_hdr_enabled
            && !self.force_sdr_map_override
            && self.edr_headroom > 1.05;
        let target_ui_scale = if video_is_hdr_pq && self.hdr_dimmed {
            120.0 / 203.0
        } else {
            1.0
        };
        let ui_scale = motion::animate_scalar(
            &self.egui_ctx,
            egui::Id::unique("candy_metal_ui_luma_scale"),
            target_ui_scale,
            250.0,
        );
        (draw_video, video_is_hdr_pq, self.edr_headroom, ui_scale)
    }

    pub fn wants_screen_awake(&self) -> bool {
        self.media_loaded
            && self.is_playing()
            && self.stage_mode == StageMode::Video
            && !self.audio_only_mode
            && !self.mini_mode
    }

    pub fn silence_before_exit(&mut self) {
        let _ = self.engine.set_muted(true);
        let _ = self.engine.set_volume(0);
        let _ = self.engine.set_paused(true);
        self.telemetry.paused = true;
    }

    pub fn request_auto_fit_video(&mut self) {
        if self.settings.general.open_window_behavior
            != candy_core::config::settings::OpenWindowBehavior::KeepWindow
        {
            self.ui.fit_video_pending = true;
        }
    }

    pub fn wants_cursor_hidden(&self) -> bool {
        self.media_loaded
            && self.stage_mode == StageMode::Video
            && !self.audio_only_mode
            && !self.mini_mode
            && !self.stealth_hidden
            && self.ui.window_focused
            && self.ui.cursor_inside_window
            && !self.ui.dialog_open
            && !self.ui.chrome_visible
            && self.active_popover.is_none()
            && self.ui.context_menu.is_none()
            && !self.show_playlist
            && !self.show_specs_card
            && !self.show_settings
            && !self.show_open_url
            && !self.show_goto_time
            && !self.ui.show_quick_search
            && !self.ui.show_contact_sheet
            && !self.ui.show_gif_snap
            && self.pending_folder_import.is_none()
    }

    pub fn on_session_locked(&mut self) {
        if self.settings.playback.pause_on_minimize_or_lock && self.is_playing() {
            self.toggle_play_pause();
        }
    }

    pub fn on_audio_endpoint_disconnected(&mut self) {
        if self.settings.playback.pause_on_headphone_unplug && self.is_playing() {
            self.toggle_play_pause();
            self.show_toast("音频输出设备已断开，已自动暂停");
        }
    }

    pub fn open_target_strings(
        &mut self,
        ctx: &egui::Context,
        targets: &[String],
        auto_play: bool,
    ) {
        let mut local_paths = Vec::new();
        let mut remote_urls = Vec::new();
        for raw in targets {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(p) = decode_file_url_to_path(trimmed) {
                if p.exists() {
                    local_paths.push(p);
                }
            } else {
                remote_urls.push(trimmed.to_string());
            }
        }
        if !local_paths.is_empty() {
            self.ingest_paths(ctx, &local_paths, auto_play);
        }
        for (idx, url) in remote_urls.into_iter().enumerate() {
            self.open_remote_uri(ctx, url);
            if !auto_play && idx > 0 {
                break;
            }
        }
    }

    pub fn refresh_recent_history(&mut self) {
        if let Some(repo) = &self.history {
            self.recent_history = repo.list_all().unwrap_or_default();
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.show_toast_kind(msg, ToastKind::Info, None);
    }

    pub fn show_toast_kind(&mut self, msg: impl Into<String>, kind: ToastKind, meter: Option<f32>) {
        if self.settings.playback.osd_style == candy_core::state::OsdStyle::Off
            && !matches!(kind, ToastKind::Warning)
        {
            return;
        }
        let now = Instant::now();
        if self.toast_message.is_none() {
            self.ui.toast_entered_at = Some(now);
        }
        self.ui.toast_kind = kind;
        self.ui.toast_meter = meter;
        self.toast_message = Some((msg.into(), now));
    }

    pub fn is_audio_stage(&self) -> bool {
        self.stage_mode == StageMode::Audio
            || (self.stage_mode == StageMode::Video && self.audio_only_mode)
    }

    pub fn active_position_sec(&self) -> f64 {
        self.telemetry.position_sec
    }

    pub fn active_duration_sec(&self) -> f64 {
        self.telemetry.duration_sec
    }

    pub fn active_paused(&self) -> bool {
        self.telemetry.paused
    }

    pub fn is_playing(&self) -> bool {
        self.current_index.is_some() && !self.active_paused()
    }

    pub fn specs_anchor_label(&self) -> String {
        if self.is_audio_stage() {
            if !self.track_spec_badge.is_empty() {
                return self.track_spec_badge.clone();
            }
            let mut parts = Vec::new();
            if let Some(ac) = format_audio_codec_badge(&self.telemetry.audio_codec) {
                parts.push(ac);
            }
            if self.telemetry.audio_sample_rate > 0 {
                let khz = f64::from(self.telemetry.audio_sample_rate) / 1000.0;
                if (khz - khz.round()).abs() < 0.05 {
                    parts.push(format!("{:.0}kHz", khz));
                } else {
                    parts.push(format!("{:.1}kHz", khz));
                }
            }
            if self.telemetry.audio_channels > 2
                && let Some(ch) = format_channel_layout_badge(self.telemetry.audio_channels)
            {
                parts.push(ch.to_string());
            }
            return if parts.is_empty() {
                "AUDIO".into()
            } else {
                parts.join(" · ")
            };
        }
        let mut parts = Vec::new();
        if self.telemetry.video_height > 0 {
            parts.push(format!("{}p", self.telemetry.video_height));
        }
        if let Some(vc) = format_video_codec_badge(&self.telemetry.video_codec) {
            parts.push(vc);
        }
        if is_hwdec_effectively_active(&self.telemetry.hwdec_current) {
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

    /// Whether the OS window should currently be pinned above normal desktop windows.
    /// Always yields (`false`) while a native OS file/folder dialog is open so system pickers
    /// are never hidden behind a pinned player or always-on-top Mini Bar.
    pub fn desired_window_always_on_top(&self) -> bool {
        compute_window_always_on_top(
            self.ui.dialog_open,
            self.mini_mode,
            self.pin_mode,
            self.is_playing(),
        )
    }

    /// Synchronize window topmost state across BOTH the native OS handle (instant Win32
    /// `ui_hwnd`+`video_hwnd` / macOS `NSWindow` update with zero frame-delay race) AND
    /// `egui` `ViewportCommand::WindowLevel` (keeps `winit` and Linux/Wayland in sync).
    pub fn sync_window_always_on_top(&mut self, ctx: &egui::Context, force: bool) {
        let want = self.desired_window_always_on_top();
        if !force && want == self.last_applied_on_top {
            return;
        }
        self.last_applied_on_top = want;
        if let Some(raw) = self.native_window_raw {
            candy_platform::video_host::set_topmost_raw(raw, want);
        }
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if want {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        }));
    }

    fn spawn_bg_dialog<F>(&mut self, name: &'static str, job: F)
    where
        F: FnOnce() -> Option<BgTaskResult> + Send + 'static,
    {
        if self.ui.dialog_open {
            return;
        }
        self.ui.dialog_open = true;
        let tx = self.bg_tx.clone();
        let ctx = self.egui_ctx.clone();
        // Synchronously drop HWND_TOPMOST / NSFloatingWindowLevel BEFORE opening the OS dialog
        // so Windows Explorer / macOS NSOpenPanel is never obscured behind our pinned window!
        self.sync_window_always_on_top(&ctx, false);

        #[cfg(target_os = "macos")]
        {
            let _ = name;
            // AppKit NSOpenPanel/NSSavePanel MUST execute on the main thread.
            let res = job().unwrap_or(BgTaskResult::DialogCancelled);
            let _ = tx.send(res);
            ctx.request_repaint();
        }
        #[cfg(not(target_os = "macos"))]
        {
            struct DialogDoneGuard {
                sent: bool,
                tx: std::sync::mpsc::Sender<BgTaskResult>,
                ctx: egui::Context,
            }
            impl Drop for DialogDoneGuard {
                fn drop(&mut self) {
                    if !self.sent {
                        let _ = self.tx.send(BgTaskResult::DialogCancelled);
                        self.ctx.request_repaint();
                    }
                }
            }
            if std::thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let mut guard = DialogDoneGuard {
                        sent: false,
                        tx: tx.clone(),
                        ctx: ctx.clone(),
                    };
                    let res = job().unwrap_or(BgTaskResult::DialogCancelled);
                    let _ = tx.send(res);
                    guard.sent = true;
                    ctx.request_repaint();
                })
                .is_err()
            {
                self.ui.dialog_open = false;
                self.sync_window_always_on_top(&self.egui_ctx.clone(), false);
                self.show_toast_kind("无法启动后台文件对话框线程", ToastKind::Warning, None);
            }
        }
    }

    pub fn ingest_paths(&mut self, ctx: &egui::Context, paths: &[PathBuf], auto_play: bool) {
        let mut added_entries = Vec::new();
        let mut handled_auxiliary = false;
        for (i, path) in paths.iter().enumerate() {
            if path.is_dir() {
                let folder_auto_play = auto_play && added_entries.is_empty();
                if !added_entries.is_empty() {
                    self.append_entries(ctx, added_entries, auto_play);
                }
                let dir = path.clone();
                let remaining = paths[i + 1..].to_vec();
                let playlist_gen = self.playlist_gen;
                let tx = self.bg_tx.clone();
                let ctx_clone = ctx.clone();
                let _ = std::thread::Builder::new()
                    .name("candy-folder-scan".into())
                    .spawn(move || {
                        let scan = scan_folder_media(&dir);
                        let _ = tx.send(BgTaskResult::FolderScanned {
                            playlist_gen,
                            scan,
                            remaining,
                            auto_play: folder_auto_play,
                        });
                        ctx_clone.request_repaint();
                    });
                return;
            }
            match classify_path(path) {
                Some(ExtensionMediaRole::Subtitle) => {
                    handled_auxiliary = true;
                    if self.current_index.is_some() {
                        match self.engine.add_external_subtitle(path) {
                            Ok(()) => {
                                self.show_toast_kind("已加载外挂字幕", ToastKind::Success, None);
                            }
                            Err(e) => {
                                self.show_toast_kind(
                                    format!("加载字幕失败: {e}"),
                                    ToastKind::Warning,
                                    None,
                                );
                            }
                        }
                    } else {
                        self.show_toast_kind("请先播放视频再拖入字幕", ToastKind::Warning, None);
                    }
                }
                Some(ExtensionMediaRole::Lyrics) => {
                    handled_auxiliary = true;
                    if let Some(doc) = load_lyrics_from_file(path) {
                        self.lyrics = Some(doc);
                        self.show_lyrics_panel = true;
                        self.show_toast_kind("已加载外挂歌词", ToastKind::Success, None);
                    } else {
                        self.show_toast_kind("歌词文件解析失败", ToastKind::Warning, None);
                    }
                }
                Some(ExtensionMediaRole::Playlist) => {
                    handled_auxiliary = true;
                    if let Ok(imported) = candy_core::playlist::io::import_playlist_file(path) {
                        for item in imported {
                            if item.path_or_url.contains("://") {
                                let title = item
                                    .title
                                    .unwrap_or_else(|| clean_remote_title(&item.path_or_url));
                                added_entries.push(PlaylistEntry {
                                    source: PlaylistSource::RemoteUri(item.path_or_url),
                                    title,
                                    subtitle: "网络流".into(),
                                    is_audio: false,
                                    badge: "STREAM".into(),
                                });
                            } else {
                                let p = PathBuf::from(&item.path_or_url);
                                if p.exists()
                                    && let Some(mut entry) = entry_from_local_path(&p, None)
                                {
                                    if let Some(t) = item.title.filter(|s| !s.trim().is_empty()) {
                                        entry.title = t;
                                    }
                                    added_entries.push(entry);
                                }
                            }
                        }
                    } else {
                        self.show_toast_kind("播放列表文件解析失败", ToastKind::Warning, None);
                    }
                }
                _ => {
                    if let Some(entry) = entry_from_local_path(path, None) {
                        added_entries.push(entry);
                    }
                }
            }
        }
        if added_entries.is_empty() && handled_auxiliary {
            return;
        }
        let single_file_for_siblings = if auto_play
            && self.settings.playback.auto_queue_siblings
            && paths.len() == 1
            && added_entries.len() == 1
            && paths[0].is_file()
        {
            Some((paths[0].clone(), added_entries[0].is_audio))
        } else {
            None
        };
        self.append_entries(ctx, added_entries, auto_play);
        if let Some((single, is_audio)) = single_file_for_siblings
            && let Some(parent) = single.parent().map(Path::to_path_buf)
        {
            let playlist_gen = self.playlist_gen;
            let tx = self.bg_tx.clone();
            let ctx_clone = ctx.clone();
            let _ = std::thread::Builder::new()
                .name("candy-auto-siblings".into())
                .spawn(move || {
                    let sibling_paths: Vec<PathBuf> = if is_audio {
                        let scan = scan_folder_media(&parent);
                        scan.direct_files
                            .into_iter()
                            .map(|(p, _)| p)
                            .filter(|p| {
                                matches!(classify_path(p), Some(ExtensionMediaRole::Audio))
                            })
                            .collect()
                    } else {
                        find_sibling_episodes(&single)
                    };
                    if sibling_paths.len() > 1 {
                        let _ = tx.send(BgTaskResult::SiblingScanned {
                            playlist_gen,
                            anchor_path: single,
                            paths: sibling_paths,
                            notify: false,
                        });
                        ctx_clone.request_repaint();
                    }
                });
        }
    }

    fn handle_folder_scanned(
        &mut self,
        ctx: &egui::Context,
        scan: FolderMediaScan,
        remaining: Vec<PathBuf>,
        auto_play: bool,
    ) {
        use candy_core::config::settings::FolderDropBehavior;
        if scan.direct_files.is_empty() && scan.subdir_files.is_empty() {
            let folder_name = scan
                .root_dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| scan.root_dir.display().to_string());
            self.show_toast_kind(
                format!("文件夹「{folder_name}」中未找到可播放的音视频文件"),
                ToastKind::Warning,
                None,
            );
            if !remaining.is_empty() {
                self.ingest_paths(ctx, &remaining, auto_play);
            }
            return;
        }
        let behavior = self.settings.playback.folder_drop_behavior;
        // Even if `CurrentOnly` is saved, prompt when only subdirectories contain playable media
        // so dropping a season-folder root never dead-ends with an error.
        let should_prompt = !scan.subdir_files.is_empty()
            && (behavior == FolderDropBehavior::Ask
                || (behavior == FolderDropBehavior::CurrentOnly && scan.direct_files.is_empty()));
        if should_prompt {
            self.ui.folder_import_remember = false;
            self.pending_folder_import = Some(scan);
            self.pending_folder_remaining = remaining;
            self.pending_folder_auto_play = auto_play;
            return;
        }
        let include_subdirs = behavior == FolderDropBehavior::IncludeSubfolders;
        self.finish_folder_scan(ctx, scan, include_subdirs, remaining, auto_play);
    }

    fn finish_folder_scan(
        &mut self,
        ctx: &egui::Context,
        scan: FolderMediaScan,
        include_subdirs: bool,
        remaining: Vec<PathBuf>,
        auto_play: bool,
    ) {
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
        let played = !entries.is_empty() && auto_play;
        self.append_entries(ctx, entries, auto_play);
        if !remaining.is_empty() {
            self.ingest_paths(ctx, &remaining, auto_play && !played);
        }
    }

    pub fn confirm_folder_import(&mut self, ctx: &egui::Context, include_subdirs: bool) {
        self.ui.folder_import_remember = false;
        let Some(scan) = self.pending_folder_import.take() else {
            return;
        };
        let remaining = std::mem::take(&mut self.pending_folder_remaining);
        let auto_play = self.pending_folder_auto_play;
        self.pending_folder_auto_play = true;
        self.finish_folder_scan(ctx, scan, include_subdirs, remaining, auto_play);
    }

    fn append_entries(
        &mut self,
        ctx: &egui::Context,
        added_entries: Vec<PlaylistEntry>,
        auto_play: bool,
    ) {
        if added_entries.is_empty() {
            self.show_toast_kind("未发现受支持的视频或音频文件", ToastKind::Warning, None);
            return;
        }
        let mut existing_keys: std::collections::HashMap<String, usize> = self
            .playlist
            .iter()
            .enumerate()
            .map(|(i, e)| (playlist_source_key(&e.source), i))
            .collect();

        let mut first_target_index: Option<usize> = None;
        let mut newly_added = 0usize;
        for entry in added_entries {
            let key = playlist_source_key(&entry.source);
            if let Some(&existing_idx) = existing_keys.get(&key) {
                if first_target_index.is_none() {
                    first_target_index = Some(existing_idx);
                }
            } else {
                let idx = self.playlist.len();
                if first_target_index.is_none() {
                    first_target_index = Some(idx);
                }
                existing_keys.insert(key, idx);
                self.playlist.push(entry);
                newly_added += 1;
            }
        }
        if newly_added > 0 {
            if matches!(self.ui.playlist_sort_mode, 1 | 2) {
                let active_key = first_target_index
                    .and_then(|i| self.playlist.get(i))
                    .map(|e| playlist_source_key(&e.source));
                self.sort_playlist(self.ui.playlist_sort_mode);
                if let Some(ak) = active_key {
                    first_target_index = self
                        .playlist
                        .iter()
                        .position(|e| playlist_source_key(&e.source) == ak);
                }
            } else {
                self.persist_playlist_async();
            }
            self.show_toast_kind(
                format!("已加入 {newly_added} 个媒体文件"),
                ToastKind::Success,
                None,
            );
        }
        if let Some(target_idx) = first_target_index
            && (auto_play || self.current_index.is_none())
        {
            self.play_index(ctx, target_idx);
        }
    }

    pub fn open_remote_uri(&mut self, ctx: &egui::Context, uri: String) {
        let trimmed = uri.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if let Some(existing_idx) = self.playlist.iter().position(|e| {
            matches!(&e.source, PlaylistSource::RemoteUri(u) if u == &trimmed)
        }) {
            self.play_index(ctx, existing_idx);
            return;
        }
        let title = clean_remote_title(&trimmed);
        let entry = PlaylistEntry {
            source: PlaylistSource::RemoteUri(trimmed),
            title,
            subtitle: "网络流 / NAS".into(),
            is_audio: false,
            badge: "STREAM".into(),
        };
        let idx = self.playlist.len();
        self.playlist.push(entry);
        self.persist_playlist_async();
        self.play_index(ctx, idx);
    }

    pub fn cancel_power_countdown(&mut self) {
        self.ui.power_countdown_until = None;
        self.ui.power_countdown_action = None;
    }

    pub fn play_index(&mut self, ctx: &egui::Context, idx: usize) {
        let Some(entry) = self.playlist.get(idx).cloned() else {
            return;
        };
        // Pre-check missing local file BEFORE tearing down active playback or polluting history.
        if let PlaylistSource::LocalFile(ref path) = entry.source
            && !path.is_file()
        {
            self.ui.error_card_is_danger = false;
            self.ui.error_card = Some((
                self.i18n.tr("err_file_missing_title").to_string(),
                self.i18n.tr("err_file_missing_body").to_string(),
                Some(path.to_string_lossy().into_owned()),
            ));
            ctx.request_repaint();
            return;
        }

        self.persist_current_position_force();
        self.cancel_power_countdown();
        // Opening a video while in Mini Audio Mode cleanly restores the main window
        // instead of trapping video playback behind a 364×58 floating bar.
        if !entry.is_audio && self.mini_mode {
            self.toggle_mini_mode(ctx);
        }
        let prev_was_video_stage = self.stage_mode == StageMode::Video && !self.audio_only_mode;
        let prev_was_audio_only = self.audio_only_mode;
        self.track_gen = self.track_gen.wrapping_add(1);
        let cur_track_gen = self.track_gen;
        self.current_index = Some(idx);
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.intro_skipped_for_track = false;
        self.outro_triggered_for_track = false;
        self.last_seek_instant = None;
        self.hardware_fallback_shown = false;
        self.audio_only_mode = false;
        self.hud_last_activity = Instant::now();
        self.active_popover = None;
        self.ui.last_lyric_active_idx = None;
        self.ui.error_card = None;
        self.ui.error_card_is_danger = false;
        self.ui.secondary_sub_id = None;
        self.ui.intro_skip_sec = None;
        self.ui.outro_skip_sec = None;
        self.ui.audio_delay_ms = 0;
        self.sub_delay_sec = 0.0;
        self.video_tune = VideoTuneState::default();
        self.ui.mediainfo_cache = None;
        self.ui.mediainfo_loading_for = None;
        self.ui.scrub_thumb_cache.clear();
        self.ui.scrub_thumb_inflight.clear();
        self.ui.scrub_thumb_failed.clear();
        self.ui.hold_right_pressed_at = None;
        self.ui.hold_right_key = None;
        self.ui.hold_right_pre_speed = None;
        self.ui.hold_right_triggered = false;
        self.ui.hold_speed_active = None;
        // Reset sticky libmpv track selection & delays so previous file settings never bleed over.
        let _ = self.engine.set_property_str("aid", "auto");
        let _ = self.engine.set_property_str("sid", "auto");
        let _ = self.engine.set_property_str("secondary-sid", "no");
        let _ = self.engine.set_property_str("audio-delay", "0");
        let _ = self.engine.set_property_str("sub-delay", "0");
        // Reset telemetry & resume-save guards cleanly so old track EOF/duration never bleed into the new track.
        self.telemetry = EngineTelemetry::default();
        self.telemetry.paused = false;
        self.media_loaded = false;
        self.video_frame_ready = false;
        self.video_reveal_deadline = None;
        self.last_saved_pos_at = Instant::now();
        self.last_persisted_pos_sec = -1.0;
        self.cached_fingerprint = None;

        // Switching to Audio ALWAYS resets speed to 1.0x even if `keep_speed_across_episodes` is enabled.
        if entry.is_audio || !self.settings.playback.keep_speed_across_episodes {
            self.speed = 1.0;
        }

        // Ephemeral volume boost above 100% resets on media switch (1:1 with CandyPlayer core rule).
        if self.volume > 100 {
            self.volume = 100;
            let _ = self.engine.set_volume(100);
        }

        match entry.source {
            PlaylistSource::RemoteUri(uri) => {
                self.ui.loading_since = Some(Instant::now());
                self.ui.current_play_count = 1;
                self.stage_mode = StageMode::Video;
                self.filename = entry.title.clone();
                self.track_title = entry.title;
                self.track_artist.clear();
                self.track_album.clear();
                self.track_spec_badge = "STREAM".into();
                self.clear_audio_stage_media(ctx);
                self.pending_video_surface_reset = true;
                if let Some(mpv) = &self.mpv_opengl {
                    mpv.clear_pending_opengl_frame();
                }
                if !prev_was_video_stage || prev_was_audio_only {
                    self.apply_engine_smart_policy();
                }
                self.request_auto_fit_video();
                if let Err(err) = self
                    .engine
                    .load_remote_uri(&uri, 0.0, &RemoteStreamOptions::default())
                {
                    self.ui.loading_since = None;
                    self.ui.error_card_is_danger = true;
                    self.ui.error_card = Some((
                        self.i18n.tr("err_network_title").to_string(),
                        format!("{err}"),
                        Some(uri),
                    ));
                }
                let _ = self.engine.set_speed(self.speed);
                let _ = self.engine.set_volume(self.volume);
                let _ = self.engine.set_muted(self.muted);
                self.apply_video_tune();
            }
            PlaylistSource::LocalFile(path) => {
                self.ui.loading_since = Some(Instant::now());
                let saved_ms = self.load_saved_media_state(&path);
                self.ui.current_play_count = saved_ms
                    .as_ref()
                    .map_or(1, |m| m.play_count.saturating_add(1));
                let start_sec = if self.settings.playback.resume_playback {
                    saved_ms
                        .as_ref()
                        .map(|ms| ms.resume_position_sec)
                        .filter(|&p| p > 3.0)
                        .unwrap_or(0.0)
                } else {
                    0.0
                };
                if let Some(ms) = &saved_ms {
                    self.ui.intro_skip_sec = ms.intro_skip_sec;
                    self.ui.outro_skip_sec = ms.outro_skip_sec;
                }

                self.filename = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| display_stem(&path));

                if entry.is_audio {
                    self.stage_mode = StageMode::Audio;
                    if prev_was_video_stage {
                        self.pending_video_surface_reset = true;
                        if let Some(mpv) = &self.mpv_opengl {
                            mpv.clear_pending_opengl_frame();
                        }
                    }
                    self.apply_engine_smart_policy();
                    self.track_title = display_stem(&path);
                    self.track_artist.clear();
                    self.track_album.clear();
                    self.track_spec_badge = entry.badge.clone();
                    self.lyrics = None;
                    self.spawn_local_audio_presentation(ctx, &path, cur_track_gen);
                } else {
                    self.stage_mode = StageMode::Video;
                    self.clear_audio_stage_media(ctx);
                    self.pending_video_surface_reset = true;
                    if let Some(mpv) = &self.mpv_opengl {
                        mpv.clear_pending_opengl_frame();
                    }
                    // On Video A -> Video B, keep the current HDR/SDR policy until the new video's
                    // `file_loaded` telemetry arrives so HDR A -> HDR B never oscillates 4×!
                    if !prev_was_video_stage || prev_was_audio_only {
                        self.apply_engine_smart_policy();
                    }
                    self.request_auto_fit_video();
                    self.track_title = display_stem(&path);
                    self.track_artist.clear();
                    self.track_album.clear();
                    self.track_spec_badge = entry.badge;
                }

                if let Err(err) = self.engine.load_media(&path, start_sec) {
                    self.ui.loading_since = None;
                    self.ui.error_card_is_danger = true;
                    self.ui.error_card = Some((
                        self.i18n.tr("err_corrupt_title").to_string(),
                        format!("{err}"),
                        Some(path.to_string_lossy().into_owned()),
                    ));
                } else if !entry.is_audio {
                    // Honor `auto_load_sibling_fonts` toggle (`mpv/client.rs` mounts sibling Fonts/ by default).
                    if !self.settings.av.auto_load_sibling_fonts {
                        let _ = self.engine.set_property_str("sub-fonts-dir", "");
                    }
                    // Auto-load fuzzy / Subs/ companion subtitles matching GPUI `controller.rs`.
                    for sub in candy_core::subtitle::matcher::find_companion_subtitles(&path) {
                        let _ = self.engine.add_external_subtitle(&sub);
                    }
                    // Probe action-camera IMU gyro metadata off the UI thread when enabled.
                    if self.settings.av.gyro_stabilization {
                        let gp = path.clone();
                        let tx = self.bg_tx.clone();
                        let ctx_clone = ctx.clone();
                        let _ = std::thread::Builder::new()
                            .name("candy-gyro-probe".into())
                            .spawn(move || {
                                use candy_engine::gyro::{GyroTrackKind, probe_gyro_metadata};
                                let label = match probe_gyro_metadata(&gp) {
                                    GyroTrackKind::None => None,
                                    GyroTrackKind::GoProGpmf => Some("GoPro GPMF"),
                                    GyroTrackKind::CameraMotionCamm => Some("CAMM IMU"),
                                    GyroTrackKind::AppleQuickTimeIMU => Some("Apple IMU"),
                                };
                                if let Some(lbl) = label {
                                    let _ = tx.send(BgTaskResult::GyroDetected {
                                        track_gen: cur_track_gen,
                                        label: lbl,
                                    });
                                    ctx_clone.request_repaint();
                                }
                            });
                    }
                }
                if let Some(ms) = &saved_ms {
                    if let Some(aid) = ms.audio_track_id {
                        let _ = self.engine.select_audio_track(aid);
                    }
                    if ms.primary_sub_id.is_some() || ms.secondary_sub_id.is_some() {
                        self.ui.secondary_sub_id = ms.secondary_sub_id;
                        let _ = self
                            .engine
                            .select_subtitles(ms.primary_sub_id, ms.secondary_sub_id);
                    }
                }
                let _ = self.engine.set_speed(self.speed);
                let _ = self.engine.set_volume(self.volume);
                let _ = self.engine.set_muted(self.muted);
                self.apply_video_tune();

                // Compute 64KB head fingerprint once off the UI thread so periodic saves never touch disk I/O.
                let fp_path = path.clone();
                let tx = self.bg_tx.clone();
                let ctx_clone = ctx.clone();
                let _ = std::thread::Builder::new()
                    .name("candy-fingerprint".into())
                    .spawn(move || {
                        let (file_size, head_hash) =
                            candy_core::state::media_state::compute_head_fingerprint(&fp_path);
                        let _ = tx.send(BgTaskResult::HeadFingerprint {
                            track_gen: cur_track_gen,
                            path: fp_path,
                            file_size,
                            head_hash,
                        });
                        ctx_clone.request_repaint();
                    });

                if !self.settings.general.stealth_mode {
                    let now_unix = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let path_str = path.to_string_lossy().into_owned();
                    // Preserve existing duration & progress_ratio so reopening a file never zeroes out Recent UI.
                    let (prev_dur, prev_ratio) = self
                        .recent_history
                        .iter()
                        .find(|h| h.path == path_str)
                        .map(|h| (h.duration_sec, h.progress_ratio))
                        .unwrap_or((0.0, 0.0));
                    let entry_rec = HistoryEntry {
                        path: path_str.clone(),
                        title: self.track_title.clone(),
                        media_kind: if entry.is_audio {
                            MediaKind::Audio
                        } else {
                            MediaKind::Video
                        },
                        origin: MediaOrigin::Local,
                        duration_sec: prev_dur,
                        progress_ratio: prev_ratio,
                        format_tags: self.track_spec_badge.clone(),
                        artist: self.track_artist.clone(),
                        album: self.track_album.clone(),
                        last_played_at: now_unix,
                    };
                    self.update_in_memory_recent_history(entry_rec.clone());
                    self.enqueue_db_write(DbWriteCmd::UpsertHistory(entry_rec));
                }
            }
        }
        // Always kick the frame scheduler immediately so playback/EOF transitions never stall.
        ctx.request_repaint();
    }

    fn update_in_memory_recent_history(&mut self, entry: HistoryEntry) {
        self.recent_history.retain(|h| h.path != entry.path);
        self.recent_history.insert(0, entry);
        if self.recent_history.len() > 200 {
            self.recent_history.truncate(200);
        }
        self.ui.history_cache_rev = self.ui.history_cache_rev.wrapping_add(1);
    }

    fn enqueue_db_write(&self, cmd: DbWriteCmd) {
        if let Some(tx) = &self.db_tx {
            let _ = tx.send(cmd);
        } else if let Some(repo) = &self.history {
            match cmd {
                DbWriteCmd::UpsertHistory(entry) => {
                    let _ = repo.upsert_history(&entry);
                }
                DbWriteCmd::RemoveHistoryEntry(path) => {
                    let _ = repo.remove_entry(&path);
                }
                DbWriteCmd::SaveMediaState(ms) => {
                    let _ = repo.save_media_state(ms);
                }
                DbWriteCmd::ReplacePlaylist(_) | DbWriteCmd::ClearPlaylist => {}
            }
        }
    }

    fn load_saved_media_state(
        &self,
        path: &Path,
    ) -> Option<candy_core::state::media_state::MediaState> {
        let repo = self.history.as_ref()?;
        let key = path.to_string_lossy();
        repo.load_media_state(&key).ok().flatten()
    }

    pub fn persist_current_position(&mut self) {
        self.persist_current_position_inner(false, false, false);
    }

    pub fn persist_current_position_force(&mut self) {
        self.persist_current_position_inner(true, false, false);
    }

    /// Persist the active item as completed (`resume_position_sec = 0.0`) so outro-skip never
    /// creates an immediate skip loop when the user reopens the episode later.
    pub fn persist_current_position_completed(&mut self) {
        self.persist_current_position_inner(true, false, true);
    }

    /// Synchronous final write used on app exit / OS sleep / shutdown so resume progress is
    /// flushed to SQLite before the process exits.
    pub fn persist_current_position_sync(&mut self) {
        self.persist_current_position_inner(true, true, false);
    }

    fn persist_current_position_inner(
        &mut self,
        force: bool,
        sync_write: bool,
        mark_completed: bool,
    ) {
        if self.settings.general.stealth_mode {
            return;
        }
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
        // Never overwrite valid resume state before libmpv has reported a real duration!
        if !self.media_loaded || dur <= 0.5 || !pos.is_finite() || !dur.is_finite() {
            return;
        }
        if !force && self.active_paused() && (pos - self.last_persisted_pos_sec).abs() < 0.25 {
            return;
        }
        self.last_persisted_pos_sec = pos;
        let ratio = if mark_completed {
            1.0
        } else {
            (pos / dur).clamp(0.0, 1.0) as f32
        };
        let now_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let path_str = path.to_string_lossy().into_owned();
        let history_entry = HistoryEntry {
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
        };
        let (save_pos, completed) = if mark_completed {
            (0.0, true)
        } else {
            candy_core::state::media_state::MediaState::normalize_resume(pos, dur)
        };
        let (file_size, head_hash) = self
            .cached_fingerprint
            .as_ref()
            .filter(|(p, _, _)| p == &path)
            .map(|(_, sz, h)| (*sz, *h))
            .unwrap_or_else(|| {
                if sync_write {
                    candy_core::state::media_state::compute_head_fingerprint(&path)
                } else {
                    (0, 0)
                }
            });
        let media_state = candy_core::state::media_state::MediaState {
            path: path_str,
            file_size,
            head_hash,
            resume_position_sec: save_pos,
            duration_sec: dur,
            completed,
            audio_track_id: self.telemetry.active_audio_id,
            primary_sub_id: self.telemetry.active_sub_id,
            secondary_sub_id: self.telemetry.secondary_sub_id,
            intro_skip_sec: self.ui.intro_skip_sec,
            outro_skip_sec: self.ui.outro_skip_sec,
            play_count: self.ui.current_play_count.max(1),
            last_played_unix: now_unix,
        };
        self.update_in_memory_recent_history(history_entry.clone());
        if sync_write {
            if let Some(repo) = &self.history {
                let _ = repo.upsert_history(&history_entry);
                let _ = repo.save_media_state(media_state);
            }
        } else {
            self.enqueue_db_write(DbWriteCmd::UpsertHistory(history_entry));
            self.enqueue_db_write(DbWriteCmd::SaveMediaState(media_state));
        }
    }

    fn clear_audio_stage_media(&mut self, ctx: &egui::Context) {
        self.lyrics = None;
        self.cover_tex = None;
        self.prev_cover_tex = None;
        self.cover_fade_started = None;
        self.cover_hash = None;
        self.current_palette = None;
        self.backdrop_tex = None;
        self.prev_backdrop_tex = None;
        self.backdrop_rgba = None;
        self.prev_backdrop_rgba = None;
        self.backdrop_fade_started = None;
        self.backdrop_dirty_while_mini = false;
        motion::reset_enter(ctx, "candy_audio_stage_enter");
    }

    fn spawn_local_audio_presentation(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        track_gen: u64,
    ) {
        let prev_hash = if self.cover_tex.is_some() {
            self.cover_hash
        } else {
            None
        };
        let had_backdrop = self.backdrop_tex.is_some() || self.backdrop_rgba.is_some();
        let path_owned = path.to_path_buf();
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-audio-meta".into())
            .spawn(move || {
                let (meta, embedded_cover): (AudioMetadata, Option<Vec<u8>>) =
                    candy_core::audio_meta::tags::read_audio_metadata_with_cover(&path_owned)
                        .unwrap_or_default();
                let ext = path_owned
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("AUDIO");
                let title = meta
                    .title
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| display_stem(&path_owned));
                let artist = meta
                    .artist
                    .clone()
                    .or_else(|| meta.album_artist.clone())
                    .unwrap_or_else(|| "未知艺术家".into());
                let album = meta.album.clone().unwrap_or_default();
                let spec_badge = meta.short_spec_badge(ext);
                let is_hires = meta.is_hires();
                let fallback_palette = if is_hires {
                    AudioBackdropPalette::hi_res_amber()
                } else {
                    AudioBackdropPalette::acoustic_indigo()
                };

                let raw_cover_bytes = embedded_cover
                    .or_else(|| find_sibling_cover(&path_owned).and_then(|p| std::fs::read(p).ok()));
                let outcome = raw_cover_bytes
                    .as_deref()
                    .and_then(|bytes| decode_cover_if_changed(bytes, prev_hash, fallback_palette));

                let (cover, palette, backdrop_rgba) = match outcome {
                    Some(CoverDecodeOutcome::Unchanged) => {
                        let need_rgba = if had_backdrop {
                            None
                        } else {
                            Some(rasterize_backdrop_rgba(
                                fallback_palette,
                                BACKDROP_W,
                                BACKDROP_H,
                            ))
                        };
                        let pal = if had_backdrop {
                            None
                        } else {
                            Some(fallback_palette)
                        };
                        (AudioCoverPayload::Unchanged, pal, need_rgba)
                    }
                    Some(CoverDecodeOutcome::Decoded(c)) => {
                        let rgba = rasterize_backdrop_rgba(c.palette, BACKDROP_W, BACKDROP_H);
                        let pal = c.palette;
                        (
                            AudioCoverPayload::Decoded {
                                content_hash: c.content_hash,
                                image: c.image,
                                palette: pal,
                            },
                            Some(pal),
                            Some(rgba),
                        )
                    }
                    None => {
                        let rgba =
                            rasterize_backdrop_rgba(fallback_palette, BACKDROP_W, BACKDROP_H);
                        (
                            AudioCoverPayload::FallbackVinyl {
                                is_hires,
                                palette: fallback_palette,
                            },
                            Some(fallback_palette),
                            Some(rgba),
                        )
                    }
                };

                let lyrics = find_companion_lyric_file(&path_owned)
                    .and_then(|p| load_lyrics_from_file(&p))
                    .or_else(|| {
                        meta.embedded_lyrics
                            .as_deref()
                            .map(|raw| parse_lyrics_str(raw, "lrc"))
                    })
                    .filter(|doc| !doc.lines.is_empty());

                let _ = tx.send(BgTaskResult::AudioPresentationLoaded {
                    track_gen,
                    path: path_owned,
                    title,
                    artist,
                    album,
                    spec_badge,
                    cover,
                    backdrop_rgba,
                    palette,
                    lyrics,
                });
                ctx_clone.request_repaint();
            });
    }

    pub fn load_external_lyrics_dialog(&mut self) {
        let track_gen = self.track_gen;
        self.spawn_bg_dialog("candy-dlg-lyrics", move || {
            rfd::FileDialog::new()
                .set_title("加载歌词文件")
                .add_filter(
                    "歌词文件",
                    &["lrc", "elrc", "ttml", "yrc", "qrc", "krc", "srt", "vtt", "ass", "txt"],
                )
                .pick_file()
                .map(|path| BgTaskResult::ExternalLyrics { track_gen, path })
        });
    }

    fn ensure_vinyl_cover_tex(&mut self, ctx: &egui::Context, is_hires: bool) -> TextureHandle {
        let slot = usize::from(is_hires);
        if let Some(tex) = &self.vinyl_cover_cache[slot] {
            return tex.clone();
        }
        let accent = if is_hires {
            (218, 148, 68)
        } else {
            (140, 118, 224)
        };
        let tex = upload_texture(
            ctx,
            if is_hires {
                "candy_vinyl_fallback_hires"
            } else {
                "candy_vinyl_fallback_std"
            },
            synthesize_vinyl_fallback_cover(accent, (32, 36, 52)),
        );
        self.vinyl_cover_cache[slot] = Some(tex.clone());
        tex
    }

    fn transition_cover_tex(&mut self, next_tex: TextureHandle) {
        let prev = self.cover_tex.take();
        let had_prev = prev.is_some();
        self.prev_cover_tex = prev;
        self.cover_tex = Some(next_tex);
        self.cover_fade_started = if had_prev {
            Some(Instant::now())
        } else {
            None
        };
    }

    pub fn transition_backdrop(&mut self, ctx: &egui::Context, next_palette: AudioBackdropPalette) {
        if self.current_palette == Some(next_palette)
            && (self.backdrop_tex.is_some() || self.mini_mode)
        {
            return;
        }
        let rgba = rasterize_backdrop_rgba(next_palette, BACKDROP_W, BACKDROP_H);
        self.transition_backdrop_rgba(ctx, next_palette, rgba);
    }

    pub fn transition_backdrop_rgba(
        &mut self,
        ctx: &egui::Context,
        next_palette: AudioBackdropPalette,
        next_rgba: Vec<u8>,
    ) {
        if self.current_palette == Some(next_palette) && self.backdrop_tex.is_some() {
            return;
        }
        if self.mini_mode {
            // Skip invisible GPU upload & 720ms crossfade repaints while collapsed to the Mini Bar;
            // restore cleanly when returning to the main window.
            self.current_palette = Some(next_palette);
            self.backdrop_rgba = Some(next_rgba);
            self.prev_backdrop_rgba = None;
            self.prev_backdrop_tex = None;
            self.backdrop_fade_started = None;
            self.backdrop_dirty_while_mini = true;
            return;
        }

        // If interrupting an in-flight crossfade (rapid track skipping), continuously blend the
        // live intermediate RGBA buffer in <0.15ms so the backdrop never flashes 100% of track B!
        let dur_secs = motion::backdrop_fade_secs();
        let mid_alpha = self
            .backdrop_fade_started
            .map(|started| ease_in_out_sine((started.elapsed().as_secs_f32() / dur_secs).clamp(0.0, 1.0)))
            .unwrap_or(1.0);
        if mid_alpha < 0.99
            && let (Some(prev_buf), Some(curr_buf)) =
                (&self.prev_backdrop_rgba, &self.backdrop_rgba)
        {
            let blended = blend_rgba(prev_buf, curr_buf, mid_alpha);
            self.prev_backdrop_tex = Some(upload_texture(
                ctx,
                format!("candy_backdrop_blend_{}", self.track_gen),
                rgba_to_color_image(&blended),
            ));
            self.prev_backdrop_rgba = Some(blended);
        } else {
            self.prev_backdrop_tex = self.backdrop_tex.clone();
            self.prev_backdrop_rgba = self.backdrop_rgba.clone();
        }

        self.current_palette = Some(next_palette);
        let next_img = rgba_to_color_image(&next_rgba);
        self.backdrop_rgba = Some(next_rgba);
        self.backdrop_tex = Some(upload_texture(
            ctx,
            format!(
                "candy_backdrop_{:?}_{:?}",
                next_palette.primary_glow, next_palette.secondary_glow
            ),
            next_img,
        ));
        self.backdrop_dirty_while_mini = false;
        self.backdrop_fade_started = Some(Instant::now());
        ctx.request_repaint();
    }

    pub fn toggle_play_pause(&mut self) {
        if self.current_index.is_none() {
            return;
        }
        self.cancel_power_countdown();
        let next = !self.telemetry.paused;
        let _ = self.engine.set_paused(next);
        self.telemetry.paused = next;
        self.hud_last_activity = Instant::now();
        if next {
            self.show_toast_kind("暂停", ToastKind::Pause, None);
        } else {
            self.show_toast_kind("播放", ToastKind::Play, None);
        }
    }

    pub fn seek_to(&mut self, target_sec: f64) {
        self.cancel_power_countdown();
        let dur = self.active_duration_sec().max(0.0);
        let clamped = target_sec.clamp(0.0, dur);
        self.last_seek_instant = Some(Instant::now());
        if let Some(intro) = self.ui.intro_skip_sec
            && clamped >= intro - 0.5
        {
            self.intro_skipped_for_track = true;
        }
        if let Some(outro) = self.ui.outro_skip_sec
            && clamped < outro - 1.0
        {
            self.outro_triggered_for_track = false;
        }
        let _ = self.engine.seek_absolute(clamped);
        self.telemetry.position_sec = clamped;
        self.hud_last_activity = Instant::now();
    }

    pub fn seek_to_with_hud(&mut self, target_sec: f64) {
        let dur = self.active_duration_sec().max(0.0);
        let clamped = target_sec.clamp(0.0, dur);
        self.seek_to(clamped);
        let meter = if dur > 0.1 {
            Some((clamped / dur) as f32)
        } else {
            None
        };
        self.show_toast_kind(
            format!(
                "{} / {}",
                format_timecode(clamped, false),
                format_timecode(dur, false)
            ),
            ToastKind::Seek,
            meter,
        );
    }

    pub fn seek_relative(&mut self, delta: f64) {
        if self.current_index.is_none() {
            return;
        }
        let dur = self.active_duration_sec().max(0.0);
        let next = (self.active_position_sec() + delta).clamp(0.0, dur);
        self.seek_to(next);
        let meter = if dur > 0.1 {
            Some((next / dur) as f32)
        } else {
            None
        };
        self.show_toast_kind(
            format!(
                "{} {}",
                if delta >= 0.0 { "快进" } else { "快退" },
                format_timecode(next, false)
            ),
            ToastKind::Seek,
            meter,
        );
    }

    pub fn step_playlist(&mut self, ctx: &egui::Context, delta: isize) {
        self.ensure_startup_library_loaded();
        if self.playlist.is_empty() {
            self.show_toast("播放列表为空");
            return;
        }
        let queue = self.visible_playlist_indices();
        let active_queue: Vec<usize> = if queue.is_empty() {
            (0..self.playlist.len()).collect()
        } else {
            queue
        };
        let len = active_queue.len();
        let pos = self
            .current_index
            .and_then(|c| active_queue.iter().position(|&i| i == c))
            .unwrap_or(0);
        let next_pos = match self.loop_mode {
            LoopMode::LoopSingle if delta == 0 => pos,
            LoopMode::Shuffle if len > 1 => {
                let seed = self.last_frame_instant.elapsed().subsec_nanos() as usize;
                (pos + 1 + (seed % (len - 1))) % len
            }
            _ => (pos as isize + delta).rem_euclid(len as isize) as usize,
        };
        self.play_index(ctx, active_queue[next_pos]);
    }

    pub fn stop_playback(&mut self) {
        self.persist_current_position_force();
        self.cancel_power_countdown();
        let _ = self.engine.stop();
        // Reset ephemeral >100% volume boost on stop (1:1 with GPUI `controller_ops.rs`).
        if self.volume > 100 {
            self.volume = 100;
            let _ = self.engine.set_volume(100);
        }
        self.track_gen = self.track_gen.wrapping_add(1);
        self.current_index = None;
        self.media_loaded = false;
        self.video_frame_ready = false;
        self.video_reveal_deadline = None;
        self.pending_video_surface_reset = true;
        if let Some(mpv) = &self.mpv_opengl {
            mpv.clear_pending_opengl_frame();
        }
        self.cached_fingerprint = None;
        self.telemetry = EngineTelemetry::default();
        self.stage_mode = StageMode::Empty;
        self.audio_only_mode = false;
        self.hdr_dimmed = false;
        self.force_sdr_map_override = false;
        self.ab_loop_a = None;
        self.ab_loop_b = None;
        self.intro_skipped_for_track = false;
        self.outro_triggered_for_track = false;
        self.active_popover = None;
        self.show_specs_card = false;
        self.show_goto_time = false;
        self.ui.show_contact_sheet = false;
        self.ui.show_gif_snap = false;
        self.ui.intro_skip_sec = None;
        self.ui.outro_skip_sec = None;
        self.ui.lyrics_offset_sec = 0.0;
        self.ui.loading_since = None;
        self.ui.last_lyric_active_idx = None;
        self.ui.hold_right_pressed_at = None;
        self.ui.hold_right_key = None;
        self.ui.hold_right_pre_speed = None;
        self.ui.hold_right_triggered = false;
        self.ui.hold_speed_active = None;
        self.ui.error_card = None;
        self.ui.error_card_is_danger = false;
        self.ui.mediainfo_cache = None;
        self.ui.mediainfo_loading_for = None;
        let ctx = self.egui_ctx.clone();
        self.clear_audio_stage_media(&ctx);
        motion::reset_enter(&ctx, "candy_empty_stage_enter");
        self.filename.clear();
        self.track_title.clear();
        self.track_artist.clear();
        self.track_album.clear();
        self.track_spec_badge.clear();
        self.apply_engine_smart_policy();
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
        let meter = (f32::from(self.volume) / 100.0).clamp(0.0, 1.0);
        let kind = if self.volume == 0 {
            ToastKind::VolumeMute
        } else {
            ToastKind::Volume
        };
        self.show_toast_kind(format!("音量 {}%", self.volume), kind, Some(meter));
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        let _ = self.engine.set_muted(self.muted);
        let meter = if self.muted {
            0.0
        } else {
            (f32::from(self.volume) / 100.0).clamp(0.0, 1.0)
        };
        self.show_toast_kind(
            if self.muted { "已静音" } else { "已恢复音量" },
            if self.muted {
                ToastKind::VolumeMute
            } else {
                ToastKind::Volume
            },
            Some(meter),
        );
    }

    pub fn set_speed(&mut self, next: f64) {
        self.set_speed_quiet(next);
        let rate = format!("{:.2}", self.speed);
        let msg = self.i18n.tr_fmt("hud_speed_fmt", &[("rate", &rate)]);
        self.show_toast_kind(msg, ToastKind::Speed, None);
    }

    pub fn set_speed_quiet(&mut self, next: f64) {
        let snapped = (next.clamp(0.25, 4.0) * 20.0).round() / 20.0;
        self.speed = snapped.clamp(0.25, 4.0);
        let _ = self.engine.set_speed(self.speed);
    }

    pub fn apply_window_scale_preset(&mut self, ctx: &egui::Context, idx: usize) {
        if self.mini_mode {
            return;
        }
        if self.is_fullscreen {
            self.toggle_fullscreen(ctx);
        }
        let scales = [0.5f32, 1.0, 1.5, 2.0];
        let factor = scales.get(idx).copied().unwrap_or(1.0);
        self.ui.window_scale_preset = Some(idx);
        let vw = if self.telemetry.video_width >= 64 {
            self.telemetry.video_width
        } else {
            1280
        };
        let vh = if self.telemetry.video_height >= 64 {
            self.telemetry.video_height
        } else {
            720
        };
        self.ui.fit_video_pending = false;
        self.ui.pending_smart_resize = Some(SmartResizeRequest::ManualScale {
            factor,
            video_w: vw,
            video_h: vh,
        });
        ctx.request_repaint();
    }

    pub fn set_audio_only_mode(&mut self, enabled: bool) {
        if self.audio_only_mode == enabled {
            return;
        }
        let ctx = self.egui_ctx.clone();
        self.audio_only_mode = enabled;
        if enabled {
            if matches!(
                self.active_popover,
                Some(ActivePopover::Video | ActivePopover::Subtitle)
            ) {
                self.active_popover = None;
            }
            self.hdr_dimmed = false;
            self.pending_video_surface_reset = true;
            if let Some(mpv) = &self.mpv_opengl {
                mpv.clear_pending_opengl_frame();
            }
            self.apply_engine_smart_policy();
            if self.backdrop_tex.is_none() {
                let vinyl = self.ensure_vinyl_cover_tex(&ctx, false);
                if self.cover_tex.is_none() {
                    self.cover_tex = Some(vinyl);
                    self.cover_hash = Some(0xCA7D_F001_0000_0002);
                }
                self.transition_backdrop(&ctx, AudioBackdropPalette::mineral_cobalt());
            }
        } else {
            if matches!(self.active_popover, Some(ActivePopover::Lyrics)) {
                self.active_popover = None;
            }
            self.clear_audio_stage_media(&ctx);
            self.video_frame_ready = false;
            self.video_reveal_deadline =
                Some(Instant::now() + std::time::Duration::from_millis(180));
            self.pending_video_surface_reset = true;
            if let Some(mpv) = &self.mpv_opengl {
                mpv.clear_pending_opengl_frame();
            }
            self.apply_engine_smart_policy();
            // Force immediate keyframe decode & render even when paused so returning from
            // audio-only mode never shows a permanent black frame!
            let _ = self.engine.seek_exact_refresh();
            ctx.request_repaint();
        }
    }

    pub fn apply_video_tune(&self) {
        let vt = &self.video_tune;
        let _ = self.engine.set_property_str("brightness", &vt.brightness.to_string());
        let _ = self.engine.set_property_str("contrast", &vt.contrast.to_string());
        let _ = self.engine.set_property_str("saturation", &vt.saturation.to_string());
        let _ = self.engine.set_property_str("hue", &vt.hue.to_string());
        let _ = self.engine.set_property_str("gamma", &vt.gamma.to_string());
        let _ = self.engine.set_property_str("video-rotate", &vt.rotate_deg.to_string());
        let aspect_val = if vt.aspect == "auto" {
            "-1"
        } else {
            vt.aspect.as_str()
        };
        let _ = self.engine.set_property_str("video-aspect-override", aspect_val);
        let mut vf = Vec::new();
        if vt.flip_h {
            vf.push("hflip");
        }
        if vt.flip_v {
            vf.push("vflip");
        }
        let _ = self.engine.set_property_str("vf", &vf.join(","));
    }

    pub fn set_sleep_timer(&mut self, mins: Option<u32>) {
        self.ui.sleep_timer_mins = mins;
        self.ui.sleep_timer_deadline =
            mins.map(|m| Instant::now() + std::time::Duration::from_secs(u64::from(m) * 60));
        match mins {
            Some(m) => {
                let ms = m.to_string();
                let msg = self.i18n.tr_fmt("hud_sleep_set_fmt", &[("mins", &ms)]);
                self.show_toast(msg);
            }
            None => {
                let msg = self.i18n.tr("hud_sleep_canceled").to_string();
                self.show_toast(msg);
            }
        }
    }

    pub fn desired_mini_size(&self) -> Vec2 {
        let mut h = 58.0; // 54px main capsule + 2px top/bottom inset (mini bar capsule)
        if self.ui.mini_lyrics_open {
            h += 50.0; // 44px slim lyrics dock + 6px gap
        }
        if self.mini_show_playlist {
            h += 178.0; // 172px mini tracklist dock + 6px gap
        }
        Vec2::new(364.0, h)
    }

    pub fn sync_mini_window_size(&self, ctx: &egui::Context) {
        if self.mini_mode {
            // `shell.rs` observes `desired_mini_size()` changes and applies clamped position + size
            // atomically so bottom-edge dock expansion grows cleanly upward into the work area.
            ctx.request_repaint();
        }
    }

    pub fn execute_after_play_action(
        &mut self,
        ctx: &egui::Context,
        action: candy_core::state::AfterPlayAction,
    ) {
        use candy_core::state::AfterPlayAction;
        self.cancel_power_countdown();
        match action {
            AfterPlayAction::None => {}
            AfterPlayAction::QuitPlayer => {
                self.close_requested = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            AfterPlayAction::SystemSleep => {
                let _ = self.engine.set_paused(true);
                self.telemetry.paused = true;
                self.persist_current_position_sync();
                self.save_settings();
                let _ = self
                    .platform
                    .execute_system_power_action(candy_platform::SystemPowerAction::Sleep);
            }
            AfterPlayAction::LockScreen => {
                let _ = self.engine.set_paused(true);
                self.telemetry.paused = true;
                self.persist_current_position_sync();
                self.save_settings();
                let _ = self
                    .platform
                    .execute_system_power_action(candy_platform::SystemPowerAction::LockScreen);
            }
            AfterPlayAction::Shutdown => {
                let _ = self.engine.set_paused(true);
                self.telemetry.paused = true;
                self.persist_current_position_sync();
                self.save_settings();
                let _ = self
                    .platform
                    .execute_system_power_action(candy_platform::SystemPowerAction::Shutdown);
            }
        }
    }

    pub fn import_m3u8_dialog(&mut self, _ctx: &egui::Context) {
        self.spawn_bg_dialog("candy-dlg-import-m3u8", || {
            rfd::FileDialog::new()
                .set_title("导入播放列表 (.m3u8 / .dpl / .xspf / .pls / .cue) — CandyPlayer")
                .add_filter("播放列表", &["m3u8", "m3u", "dpl", "xspf", "pls", "cue", "wpl", "asx"])
                .pick_file()
                .map(BgTaskResult::ImportM3u8)
        });
    }

    fn apply_imported_m3u8(&mut self, ctx: &egui::Context, path: &Path) {
        let imported = match candy_core::playlist::io::import_playlist_file(path) {
            Ok(list) => list,
            Err(err) => {
                self.show_toast_kind(format!("读取播放列表失败: {err}"), ToastKind::Warning, None);
                return;
            }
        };
        let mut local_paths = Vec::new();
        let mut remote_added = 0usize;
        for item in imported {
            if item.path_or_url.contains("://") {
                let title = item.title.unwrap_or_else(|| item.path_or_url.clone());
                self.playlist.push(PlaylistEntry {
                    source: PlaylistSource::RemoteUri(item.path_or_url),
                    title,
                    subtitle: "网络流".into(),
                    is_audio: false,
                    badge: "STREAM".into(),
                });
                remote_added += 1;
            } else {
                let p = PathBuf::from(&item.path_or_url);
                if p.exists() {
                    local_paths.push(p);
                }
            }
        }
        if !local_paths.is_empty() {
            self.ingest_paths(ctx, &local_paths, false);
        } else if remote_added == 0 {
            self.show_toast_kind("播放列表中未找到有效条目", ToastKind::Warning, None);
            return;
        }
        self.show_toast("已导入播放列表");
    }

    pub fn export_m3u8_dialog(&mut self) {
        if self.playlist.is_empty() {
            self.show_toast("播放列表为空");
            return;
        }
        self.spawn_bg_dialog("candy-dlg-export-m3u8", || {
            rfd::FileDialog::new()
                .set_title("导出播放列表 (.m3u8) — CandyPlayer")
                .set_file_name("CandyPlayer.m3u8")
                .add_filter("M3U8 播放列表", &["m3u8"])
                .save_file()
                .map(BgTaskResult::ExportM3u8)
        });
    }

    fn write_exported_m3u8(&mut self, path: &Path) {
        let entries: Vec<candy_core::playlist::io::ImportedEntry> = self
            .playlist
            .iter()
            .map(|item| {
                let path_or_url = match &item.source {
                    PlaylistSource::LocalFile(p) => p.to_string_lossy().into_owned(),
                    PlaylistSource::RemoteUri(u) => u.clone(),
                };
                let duration_sec = self
                    .recent_history
                    .iter()
                    .find(|h| h.path == path_or_url)
                    .map(|h| h.duration_sec)
                    .filter(|&d| d > 0.5);
                candy_core::playlist::io::ImportedEntry {
                    path_or_url,
                    title: Some(item.title.clone()),
                    duration_sec,
                }
            })
            .collect();
        let out = candy_core::playlist::io::export_m3u8(&entries);
        match candy_core::config::atomic_write_bytes(path, out.as_bytes()) {
            Ok(()) => self.show_toast_kind("已导出播放列表", ToastKind::Success, None),
            Err(err) => self.show_toast_kind(
                format!("导出播放列表失败: {err}"),
                ToastKind::Warning,
                None,
            ),
        }
    }

    pub fn prune_missing_playlist_items(&mut self) {
        let before = self.playlist.len();
        let snapshot_before = self.playlist.clone();
        let orig_cur = self.current_index;
        let orig_stage = self.stage_mode;
        let active_is_missing = orig_cur.and_then(|i| self.playlist.get(i)).is_some_and(
            |e| matches!(&e.source, PlaylistSource::LocalFile(p) if !p.exists()),
        );
        if active_is_missing {
            self.stop_playback();
        }
        let mut new_cur = None;
        let mut kept = Vec::with_capacity(self.playlist.len());
        for (i, item) in self.playlist.drain(..).enumerate() {
            let exists = match &item.source {
                PlaylistSource::LocalFile(p) => p.exists(),
                PlaylistSource::RemoteUri(_) => true,
            };
            if exists {
                if !active_is_missing && orig_cur == Some(i) {
                    new_cur = Some(kept.len());
                }
                kept.push(item);
            }
        }
        self.playlist = kept;
        self.ui.playlist_selected.clear();
        if !active_is_missing {
            self.current_index = new_cur;
        }
        let removed = before.saturating_sub(self.playlist.len());
        if removed > 0 {
            self.ui.undo_deleted_playlist =
                Some((snapshot_before, orig_cur, orig_stage, Instant::now()));
            self.ui.undo_deleted_count = removed;
            self.persist_playlist_async();
            self.show_toast_kind(format!("已清理 {removed} 个失效项"), ToastKind::Success, None);
        } else {
            self.show_toast("未发现失效媒体项");
        }
    }

    pub fn move_selected_playlist_items(&mut self, delta: isize) {
        let len = self.playlist.len();
        self.ui.playlist_selected.retain(|&i| i < len);
        if self.ui.playlist_selected.is_empty() || len < 2 {
            return;
        }
        let mut cur_idx = self.current_index;
        let mut indices: Vec<usize> = self.ui.playlist_selected.iter().copied().collect();
        indices.sort_unstable();
        if delta < 0 {
            for &idx in &indices {
                if idx > 0 && idx < len && !self.ui.playlist_selected.contains(&(idx - 1)) {
                    self.playlist.swap(idx, idx - 1);
                    if cur_idx == Some(idx) {
                        cur_idx = Some(idx - 1);
                    } else if cur_idx == Some(idx - 1) {
                        cur_idx = Some(idx);
                    }
                    self.ui.playlist_selected.remove(&idx);
                    self.ui.playlist_selected.insert(idx - 1);
                }
            }
        } else {
            for &idx in indices.iter().rev() {
                if idx + 1 < len && !self.ui.playlist_selected.contains(&(idx + 1)) {
                    self.playlist.swap(idx, idx + 1);
                    if cur_idx == Some(idx) {
                        cur_idx = Some(idx + 1);
                    } else if cur_idx == Some(idx + 1) {
                        cur_idx = Some(idx);
                    }
                    self.ui.playlist_selected.remove(&idx);
                    self.ui.playlist_selected.insert(idx + 1);
                }
            }
        }
        self.current_index = cur_idx;
        self.persist_playlist_async();
    }

    pub fn move_playlist_item(&mut self, from: usize, to: usize) {
        let len = self.playlist.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let item = self.playlist.remove(from);
        self.playlist.insert(to, item);
        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && cur <= to {
                cur - 1
            } else if to <= cur && cur < from {
                cur + 1
            } else {
                cur
            });
        }
        self.ui.playlist_selected.clear();
        self.persist_playlist_async();
    }

    pub fn add_sibling_episodes_for_index(&mut self, ctx: &egui::Context, index: usize) {
        let Some((path, is_audio)) = self.playlist.get(index).and_then(|e| match &e.source {
            PlaylistSource::LocalFile(p) => Some((p.clone(), e.is_audio)),
            _ => None,
        }) else {
            return;
        };
        let Some(parent) = path.parent().map(Path::to_path_buf) else {
            return;
        };
        let playlist_gen = self.playlist_gen;
        let tx = self.bg_tx.clone();
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-sibling-scan".into())
            .spawn(move || {
                let paths: Vec<PathBuf> = if is_audio {
                    let scan = scan_folder_media(&parent);
                    scan.direct_files
                        .into_iter()
                        .map(|(p, _)| p)
                        .filter(|p| matches!(classify_path(p), Some(ExtensionMediaRole::Audio)))
                        .collect()
                } else {
                    find_sibling_episodes(&path)
                };
                let _ = tx.send(BgTaskResult::SiblingScanned {
                    playlist_gen,
                    anchor_path: path,
                    paths,
                    notify: true,
                });
                ctx_clone.request_repaint();
            });
    }

    pub fn open_external_audio_dialog(&mut self, _ctx: &egui::Context) {
        self.spawn_bg_dialog("candy-dlg-ext-audio", || {
            rfd::FileDialog::new()
                .set_title("加载外挂音轨 — CandyPlayer")
                .add_filter(
                    "音频文件",
                    &["mka", "flac", "mp3", "aac", "ogg", "opus", "wav", "ac3", "dts"],
                )
                .pick_file()
                .map(BgTaskResult::ExternalAudio)
        });
    }

    pub fn open_external_subtitle_dialog(&mut self, _ctx: &egui::Context) {
        self.spawn_bg_dialog("candy-dlg-ext-sub", || {
            rfd::FileDialog::new()
                .set_title("加载外挂字幕 — CandyPlayer")
                .add_filter("字幕文件", &["srt", "ass", "ssa", "vtt", "sup", "sub"])
                .pick_file()
                .map(BgTaskResult::ExternalSubtitle)
        });
    }

    pub fn remove_playlist_index(&mut self, idx: usize) {
        if idx >= self.playlist.len() {
            return;
        }
        self.playlist_gen = self.playlist_gen.wrapping_add(1);
        self.ui.undo_deleted_playlist = Some((
            self.playlist.clone(),
            self.current_index,
            self.stage_mode,
            Instant::now(),
        ));
        self.ui.undo_deleted_count = 1;
        let orig_cur = self.current_index;
        // Stop & persist resume position BEFORE mutating `self.playlist` when removing the active track!
        if orig_cur == Some(idx) {
            self.stop_playback();
        }
        self.playlist.remove(idx);
        if !self.ui.playlist_selected.is_empty() {
            self.ui.playlist_selected = self
                .ui
                .playlist_selected
                .iter()
                .filter_map(|&i| {
                    if i == idx {
                        None
                    } else if i > idx {
                        Some(i - 1)
                    } else {
                        Some(i)
                    }
                })
                .collect();
        }
        if let Some(cur) = orig_cur
            && cur > idx
        {
            self.current_index = Some(cur - 1);
        }
        self.persist_playlist_async();
    }

    pub fn remove_selected_playlist_items(&mut self) {
        if self.ui.playlist_selected.is_empty() {
            return;
        }
        self.playlist_gen = self.playlist_gen.wrapping_add(1);
        self.ui.undo_deleted_playlist = Some((
            self.playlist.clone(),
            self.current_index,
            self.stage_mode,
            Instant::now(),
        ));
        let sel = std::mem::take(&mut self.ui.playlist_selected);
        self.ui.undo_deleted_count = sel.len();
        let orig_cur = self.current_index;
        let active_removed = orig_cur.is_some_and(|c| sel.contains(&c));
        // Persist & stop BEFORE draining `self.playlist` so the active track's progress is never lost!
        if active_removed {
            self.stop_playback();
        }
        let mut new_cur = None;
        let mut kept = Vec::with_capacity(self.playlist.len());
        for (i, item) in self.playlist.drain(..).enumerate() {
            if !sel.contains(&i) {
                if orig_cur == Some(i) {
                    new_cur = Some(kept.len());
                }
                kept.push(item);
            }
        }
        self.playlist = kept;
        if active_removed || self.playlist.is_empty() {
            if !active_removed {
                self.stop_playback();
            }
        } else {
            self.current_index = new_cur;
        }
        self.ui.playlist_select_mode = false;
        self.persist_playlist_async();
    }

    pub fn clear_playlist_with_undo(&mut self) {
        if self.playlist.is_empty() {
            return;
        }
        self.playlist_gen = self.playlist_gen.wrapping_add(1);
        self.ui.undo_deleted_count = self.playlist.len();
        self.ui.undo_deleted_playlist = Some((
            self.playlist.clone(),
            self.current_index,
            self.stage_mode,
            Instant::now(),
        ));
        // Persist & stop BEFORE clearing `self.playlist` so the active track's progress is saved!
        self.stop_playback();
        self.playlist.clear();
        self.ui.playlist_selected.clear();
        self.ui.playlist_select_mode = false;
        self.enqueue_db_write(DbWriteCmd::ClearPlaylist);
    }

    pub fn undo_playlist_delete(&mut self, ctx: &egui::Context) {
        if let Some((prev_list, prev_idx, prev_stage, _)) = self.ui.undo_deleted_playlist.take() {
            self.playlist_gen = self.playlist_gen.wrapping_add(1);
            let was_stopped = self.current_index.is_none();
            self.playlist = prev_list;
            self.current_index = prev_idx;
            self.ui.playlist_selected.clear();
            self.persist_playlist_async();
            if was_stopped
                && prev_stage != StageMode::Empty
                && let Some(idx) = prev_idx
            {
                self.play_index(ctx, idx);
            }
            self.show_toast_kind("已撤销播放列表移除", ToastKind::Success, None);
        }
    }

    pub fn is_playlist_entry_watched(&self, entry: &PlaylistEntry) -> bool {
        let key = Self::source_path_cow(&entry.source);
        self.recent_history
            .iter()
            .find(|h| h.path == key.as_ref())
            .is_some_and(|h| h.progress_ratio >= 0.90)
    }

    pub fn sort_playlist(&mut self, mode: usize) {
        let n = self.playlist.len();
        if n > 1 && matches!(mode, 0 | 1 | 2) {
            let mut order: Vec<usize> = (0..n).collect();
            match mode {
                // 0 = Name Asc (natural sort), 1 = Name Desc, 2 = Duration Desc
                0 => {
                    let pl = &self.playlist;
                    order.sort_by(|&a, &b| natural_cmp_title(&pl[a].title, &pl[b].title));
                }
                1 => {
                    let pl = &self.playlist;
                    order.sort_by(|&a, &b| natural_cmp_title(&pl[b].title, &pl[a].title));
                }
                2 => {
                    let dur_map: std::collections::HashMap<&str, f64> = self
                        .recent_history
                        .iter()
                        .map(|h| (h.path.as_str(), h.duration_sec))
                        .collect();
                    let durs: Vec<f64> = self
                        .playlist
                        .iter()
                        .map(|e| {
                            let key = Self::source_path_cow(&e.source);
                            dur_map.get(key.as_ref()).copied().unwrap_or(0.0)
                        })
                        .collect();
                    let pl = &self.playlist;
                    order.sort_by(|&a, &b| {
                        durs[b]
                            .partial_cmp(&durs[a])
                            .unwrap_or(std::cmp::Ordering::Equal)
                            .then_with(|| natural_cmp_title(&pl[a].title, &pl[b].title))
                    });
                }
                _ => {}
            }
            let orig_cur = self.current_index;
            let mut new_cur = None;
            let mut slots: Vec<Option<PlaylistEntry>> =
                self.playlist.drain(..).map(Some).collect();
            self.playlist.reserve(n);
            for (new_idx, old_idx) in order.into_iter().enumerate() {
                if orig_cur == Some(old_idx) {
                    new_cur = Some(new_idx);
                }
                if let Some(entry) = slots[old_idx].take() {
                    self.playlist.push(entry);
                }
            }
            self.current_index = new_cur;
        }
        self.ui.playlist_selected.clear();
        self.persist_playlist_async();
        let key = match mode {
            0 => "pl_sort_name_asc",
            1 => "pl_sort_name_desc",
            2 => "pl_sort_duration_desc",
            _ => "pl_sort_added",
        };
        let label = self.i18n.tr(key).to_string();
        let msg = self.i18n.tr_fmt("hud_pl_sort_fmt", &[("mode", &label)]);
        self.show_toast_kind(msg, ToastKind::Success, None);
    }

    pub fn set_ab_loop_point(&mut self) {
        let now = self.active_position_sec();
        match (self.ab_loop_a, self.ab_loop_b) {
            (None, _) => {
                self.ab_loop_a = Some(now);
                let tc = format_timecode(now, false);
                let msg = self.i18n.tr_fmt("hud_ab_a_set_fmt", &[("tc", &tc)]);
                self.show_toast(msg);
            }
            (Some(a), None) => {
                if now > a + 0.2 {
                    self.ab_loop_b = Some(now);
                    let a_tc = format_timecode(a, false);
                    let b_tc = format_timecode(now, false);
                    let msg = self
                        .i18n
                        .tr_fmt("hud_ab_loop_fmt", &[("a", &a_tc), ("b", &b_tc)]);
                    self.show_toast(msg);
                } else {
                    let msg = self.i18n.tr("hud_ab_b_invalid").to_string();
                    self.show_toast_kind(msg, ToastKind::Warning, None);
                }
            }
            (Some(_), Some(_)) => {
                // clicking main button when A+B active resets A to current pos!
                self.ab_loop_a = Some(now);
                self.ab_loop_b = None;
                let tc = format_timecode(now, false);
                let msg = self.i18n.tr_fmt("hud_ab_a_reset_fmt", &[("tc", &tc)]);
                self.show_toast(msg);
            }
        }
    }

    pub fn take_screenshot(&mut self) {
        self.take_screenshot_with_sub(self.settings.playback.screenshot_include_subtitles);
    }

    pub fn take_screenshot_with_sub(&mut self, include_sub: bool) {
        let ts_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dir = self.resolved_screenshot_dir();
        let ext = match self.settings.playback.screenshot_format {
            candy_core::config::settings::ScreenshotFormat::PngLossless => "png",
            candy_core::config::settings::ScreenshotFormat::Jpeg => "jpg",
        };
        let out = dir.join(format!("candy_shot_{ts_ms}.{ext}"));
        match self.engine.take_screenshot(&out, include_sub) {
            Ok(()) => self.show_toast(format!("截图已保存: {}", out.display())),
            Err(e) => self.show_toast_kind(format!("截图失败: {e}"), ToastKind::Warning, None),
        }
    }

    pub fn frame_step(&mut self, forward: bool) {
        if self.current_index.is_none() {
            return;
        }
        if let Err(err) = self.engine.frame_step(forward) {
            self.show_toast_kind(format!("逐帧失败: {err}"), ToastKind::Warning, None);
            return;
        }
        self.telemetry.paused = true;
        self.show_toast(if forward { "下一帧" } else { "上一帧" });
    }

    pub fn toggle_hwdec_quick(&mut self) {
        use candy_core::config::settings::DecodeStrategy;
        let next = match self.settings.advanced.decode_strategy {
            DecodeStrategy::ForceSoftware => DecodeStrategy::AutoHardwareZeroCopy,
            _ => DecodeStrategy::ForceSoftware,
        };
        self.settings.advanced.decode_strategy = next;
        self.apply_engine_smart_policy();
        self.save_settings();
        self.show_toast(match next {
            DecodeStrategy::ForceSoftware => "已切换为软件解码",
            _ => "已切换为硬件解码（自动安全）",
        });
    }

    pub fn export_contact_sheet_async(&mut self) {
        if self.ui.export_busy {
            return;
        }
        let media_path = self
            .current_index
            .and_then(|i| self.playlist.get(i))
            .and_then(|e| match &e.source {
                PlaylistSource::LocalFile(p) => Some(p.clone()),
                _ => None,
            });
        let Some(src) = media_path else {
            self.show_toast_kind(
                self.i18n.tr("gif_local_only").to_string(),
                ToastKind::Warning,
                None,
            );
            return;
        };
        let grid = [3u32, 4, 5][self.ui.contact_sheet_grid.min(2)];
        let with_header = self.ui.contact_sheet_header;
        let raw_dur = self.active_duration_sec();
        let dur = if raw_dur > 1.0 { raw_dur } else { 30.0 };
        let dir = self.resolved_screenshot_dir();
        let ts_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dest = dir.join(format!("candy_grid_{grid}x{grid}_{ts_ms}.png"));
        self.ui.export_busy = true;
        let tx = self.bg_tx.clone();
        let ctx = self.egui_ctx.clone();
        if std::thread::Builder::new()
            .name("candy-contact-sheet".into())
            .spawn(move || {
                let res = save_contact_sheet_ffmpeg(&dest, &src, dur, grid, with_header)
                    .map(|()| dest);
                let _ = tx.send(BgTaskResult::ContactSheetDone(res));
                ctx.request_repaint();
            })
            .is_err()
        {
            self.ui.export_busy = false;
            self.show_toast_kind("无法启动预览墙导出线程", ToastKind::Warning, None);
        }
    }

    pub fn export_gif_clip_async(&mut self) {
        if self.ui.export_busy {
            return;
        }
        let media_path = self
            .current_index
            .and_then(|i| self.playlist.get(i))
            .and_then(|e| match &e.source {
                PlaylistSource::LocalFile(p) => Some(p.clone()),
                _ => None,
            });
        let Some(src) = media_path else {
            self.show_toast_kind(
                self.i18n.tr("gif_local_only").to_string(),
                ToastKind::Warning,
                None,
            );
            return;
        };
        let durs = [2.0f64, 3.0, 5.0, 8.0, 10.0];
        let widths = [480u16, 640, 720];
        let fpss = [10u8, 15, 24];
        let dur_sec = durs[self.ui.gif_duration_idx.min(durs.len() - 1)];
        let width = widths[self.ui.gif_width_idx.min(widths.len() - 1)];
        let fps = fpss[self.ui.gif_fps_idx.min(fpss.len() - 1)];
        let start_sec = self.ui.gif_start_sec.max(0.0);
        let dir = self.resolved_screenshot_dir();
        let ts_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dest = dir.join(format!("candy_clip_{ts_ms}.gif"));
        self.ui.export_busy = true;
        let tx = self.bg_tx.clone();
        let ctx = self.egui_ctx.clone();
        if std::thread::Builder::new()
            .name("candy-gif-export".into())
            .spawn(move || {
                let res =
                    run_ffmpeg_gif_export(&src, &dest, start_sec, dur_sec, width, fps).map(|()| dest);
                let _ = tx.send(BgTaskResult::GifExportDone(res));
                ctx.request_repaint();
            })
            .is_err()
        {
            self.ui.export_busy = false;
            self.show_toast_kind("无法启动 GIF 导出线程", ToastKind::Warning, None);
        }
    }

    pub fn toggle_boss_key(&mut self, ctx: &egui::Context) {
        if !self.settings.general.boss_key_enabled {
            return;
        }
        self.ui.boss_hidden = !self.ui.boss_hidden;
        if self.ui.boss_hidden {
            let _ = self.engine.set_paused(true);
            let _ = self.engine.set_muted(true);
            self.telemetry.paused = true;
            self.muted = true;
            self.stealth_hidden = true;
            if let Some(raw) = self.native_window_raw {
                candy_platform::video_host::set_stealth_cloaked_raw(raw, true);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        } else {
            self.stealth_hidden = false;
            if let Some(raw) = self.native_window_raw {
                candy_platform::video_host::set_stealth_cloaked_raw(raw, false);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    }

    pub fn toggle_pin(&mut self, ctx: &egui::Context) {
        self.pin_mode = match self.pin_mode {
            PinMode::Off => PinMode::Always,
            PinMode::Always | PinMode::WhilePlaying => PinMode::Off,
        };
        self.settings.general.pin_mode = self.pin_mode;
        self.save_settings();
        let on_top = self.pin_mode != PinMode::Off;
        self.sync_window_always_on_top(ctx, false);
        self.show_toast_kind(
            if on_top {
                "窗口已置顶"
            } else {
                "已取消窗口置顶"
            },
            ToastKind::Success,
            None,
        );
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.mini_mode {
            return;
        }
        self.is_fullscreen = !self.is_fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen));
        if !self.is_fullscreen {
            // Re-assert AlwaysOnTop when leaving OS fullscreen in case DWM/AppKit cleared it.
            self.sync_window_always_on_top(ctx, true);
        }
    }

    pub fn toggle_mini_mode(&mut self, ctx: &egui::Context) {
        // Guard entering Mini Audio Mode strictly to Audio stage (never collapse Empty or active Video).
        if !self.mini_mode && !self.is_audio_stage() {
            return;
        }
        let was_fullscreen = self.is_fullscreen;
        if was_fullscreen {
            self.is_fullscreen = false;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        self.mini_mode = !self.mini_mode;
        self.active_popover = None;
        self.ui.mini_loop_menu_open = false;
        self.ui.context_menu = None;
        self.ui.lyrics_panel_rect = None;
        if self.mini_mode {
            self.saved_was_maximized = self.is_maximized;
            if !self.is_maximized
                && !was_fullscreen
                && let Some(rect) = ctx.input(|i| i.viewport().inner_rect)
            {
                self.saved_normal_size = rect.size();
            }
            self.is_maximized = false;
            self.show_specs_card = false;
            self.show_settings = false;
            self.pending_video_surface_reset = true;
            if let Some(mpv) = &self.mpv_opengl {
                mpv.clear_pending_opengl_frame();
            }
            motion::reset_presence(ctx, "candy_playlist_drawer_presence");
            motion::reset_presence(ctx, "candy_bottom_popover_presence");
            motion::reset_presence(ctx, "candy_specs_card_presence");
            self.apply_engine_smart_policy();
            // Position, size, and maximize restoration are applied atomically in `shell.rs`
            // using live monitor work-area clamping (zero stale-size Frame N flash).
            self.sync_window_always_on_top(ctx, false);
        } else {
            self.sync_window_always_on_top(ctx, false);
            if self.backdrop_dirty_while_mini
                && self.is_audio_stage()
                && let (Some(pal), Some(rgba)) = (self.current_palette, self.backdrop_rgba.as_ref())
            {
                let img = rgba_to_color_image(rgba);
                self.backdrop_tex = Some(upload_texture(
                    ctx,
                    format!(
                        "candy_backdrop_mini_restore_{:?}_{:?}",
                        pal.primary_glow, pal.secondary_glow
                    ),
                    img,
                ));
                self.prev_backdrop_tex = None;
                self.prev_backdrop_rgba = None;
                self.backdrop_fade_started = None;
                self.backdrop_dirty_while_mini = false;
            }
            if self.stage_mode == StageMode::Video && !self.audio_only_mode {
                self.video_frame_ready = false;
                self.video_reveal_deadline =
                    Some(Instant::now() + std::time::Duration::from_millis(180));
                self.pending_video_surface_reset = true;
                if let Some(mpv) = &self.mpv_opengl {
                    mpv.clear_pending_opengl_frame();
                }
            }
            self.apply_engine_smart_policy();
            if self.stage_mode == StageMode::Video && !self.audio_only_mode {
                let _ = self.engine.seek_exact_refresh();
            }
        }
        ctx.request_repaint();
    }

    pub fn open_files_dialog(&mut self, _ctx: &egui::Context) {
        self.spawn_bg_dialog("candy-dlg-open-files", || {
            let exts: Vec<&'static str> = candy_core::associations::FORMAT_CATALOG
                .iter()
                .filter(|e| {
                    matches!(
                        e.role,
                        ExtensionMediaRole::Video
                            | ExtensionMediaRole::Audio
                            | ExtensionMediaRole::Playlist
                    )
                })
                .map(|e| e.ext)
                .collect();
            rfd::FileDialog::new()
                .set_title("选择视频、音频或播放列表 — CandyPlayer")
                .add_filter("媒体与播放列表", &exts)
                .add_filter("所有文件", &["*"])
                .pick_files()
                .map(BgTaskResult::OpenFiles)
        });
    }

    pub fn open_folder_dialog(&mut self, _ctx: &egui::Context) {
        self.spawn_bg_dialog("candy-dlg-open-folder", || {
            rfd::FileDialog::new()
                .set_title("选择媒体文件夹 — CandyPlayer")
                .pick_folder()
                .map(BgTaskResult::OpenFolder)
        });
    }

    pub fn resume_last_or_open(&mut self, ctx: &egui::Context) {
        if let Some(entry) = self.recent_history.first().cloned() {
            if candy_network::is_remote_uri(&entry.path) || entry.path.contains("://") {
                self.open_remote_uri(ctx, entry.path);
                return;
            }
            let p = PathBuf::from(&entry.path);
            if p.exists() {
                self.ingest_paths(ctx, &[p], true);
                return;
            }
        }
        self.open_files_dialog(ctx);
    }

    pub fn screenshot_dir_path(&self) -> PathBuf {
        if let Some(custom) = &self.settings.playback.screenshot_dir
            && !custom.as_os_str().is_empty()
        {
            return custom.clone();
        }
        let default_dir = candy_core::config::settings::default_screenshot_dir();
        if default_dir.as_os_str().is_empty() {
            self.data_dir.join("screenshots")
        } else {
            default_dir
        }
    }

    pub fn resolved_screenshot_dir(&self) -> PathBuf {
        let dir = self.screenshot_dir_path();
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    pub fn pick_screenshot_dir(&mut self) {
        self.spawn_bg_dialog("candy-dlg-shot-dir", || {
            rfd::FileDialog::new()
                .set_title("选择截图与 GIF 保存目录 — CandyPlayer")
                .pick_folder()
                .map(BgTaskResult::PickScreenshotDir)
        });
    }

    pub fn poll_bg_tasks(&mut self, ctx: &egui::Context) {
        self.try_apply_startup_library();
        let mut results = Vec::new();
        while let Ok(res) = self.bg_rx.try_recv() {
            results.push(res);
        }
        for res in results {
            match res {
                BgTaskResult::DialogCancelled => {
                    self.ui.dialog_open = false;
                }
                BgTaskResult::OpenFiles(paths) => {
                    self.ui.dialog_open = false;
                    self.ingest_paths(ctx, &paths, true);
                }
                BgTaskResult::OpenFolder(folder) => {
                    self.ui.dialog_open = false;
                    self.ingest_paths(ctx, &[folder], true);
                }
                BgTaskResult::PickLibmpv(path) => {
                    self.ui.dialog_open = false;
                    self.install_or_load_libmpv(ctx, path);
                }
                BgTaskResult::FolderScanned {
                    playlist_gen,
                    scan,
                    remaining,
                    auto_play,
                } => {
                    if playlist_gen == self.playlist_gen {
                        self.handle_folder_scanned(ctx, scan, remaining, auto_play);
                    }
                }
                BgTaskResult::SiblingScanned {
                    playlist_gen,
                    anchor_path,
                    paths,
                    notify,
                } => {
                    if playlist_gen != self.playlist_gen {
                        continue;
                    }
                    let mut existing: std::collections::HashSet<PathBuf> = self
                        .playlist
                        .iter()
                        .filter_map(|e| match &e.source {
                            PlaylistSource::LocalFile(p) => Some(p.clone()),
                            _ => None,
                        })
                        .collect();
                    let anchor_in_paths = paths.iter().position(|p| p == &anchor_path);
                    let mut before_entries = Vec::new();
                    let mut after_entries = Vec::new();
                    for (i, p) in paths.into_iter().enumerate() {
                        if existing.insert(p.clone())
                            && let Some(entry) = entry_from_local_path(&p, None)
                        {
                            if anchor_in_paths.is_some_and(|a| i < a) {
                                before_entries.push(entry);
                            } else {
                                after_entries.push(entry);
                            }
                        }
                    }
                    let added_count = before_entries.len() + after_entries.len();
                    if added_count > 0 {
                        let anchor_idx = self.playlist.iter().position(|e| {
                            matches!(&e.source, PlaylistSource::LocalFile(p) if *p == anchor_path)
                        });
                        if let Some(a_idx) = anchor_idx {
                            let before_len = before_entries.len();
                            if !before_entries.is_empty() {
                                self.playlist.splice(a_idx..a_idx, before_entries);
                                if let Some(cur) = self.current_index
                                    && cur >= a_idx
                                {
                                    self.current_index = Some(cur + before_len);
                                }
                            }
                            let insert_after = a_idx + before_len + 1;
                            if !after_entries.is_empty() {
                                let after_len = after_entries.len();
                                self.playlist.splice(insert_after..insert_after, after_entries);
                                if let Some(cur) = self.current_index
                                    && cur >= insert_after
                                {
                                    self.current_index = Some(cur + after_len);
                                }
                            }
                        } else {
                            self.playlist.extend(before_entries);
                            self.playlist.extend(after_entries);
                        }
                        self.persist_playlist_async();
                        if notify {
                            let n_s = added_count.to_string();
                            let msg = self
                                .i18n
                                .tr_fmt("hud_siblings_added_fmt", &[("n", &n_s)]);
                            self.show_toast_kind(msg, ToastKind::Success, None);
                        }
                    } else if notify {
                        let msg = self.i18n.tr("hud_siblings_none").to_string();
                        self.show_toast(msg);
                    }
                }
                BgTaskResult::AudioPresentationLoaded {
                    track_gen,
                    path,
                    title,
                    artist,
                    album,
                    spec_badge,
                    cover,
                    backdrop_rgba,
                    palette,
                    lyrics,
                } => {
                    if track_gen != self.track_gen || self.stage_mode != StageMode::Audio {
                        continue;
                    }
                    self.track_title = title;
                    self.track_artist = artist;
                    self.track_album = album;
                    self.track_spec_badge = spec_badge;
                    if self.lyrics.is_none() {
                        self.lyrics = lyrics;
                    }
                    match cover {
                        AudioCoverPayload::Unchanged => {}
                        AudioCoverPayload::Decoded {
                            content_hash,
                            image,
                            ..
                        } => {
                            self.cover_hash = Some(content_hash);
                            let tex = upload_texture(
                                ctx,
                                format!("candy_cover_{:016x}", content_hash),
                                image,
                            );
                            self.transition_cover_tex(tex);
                        }
                        AudioCoverPayload::FallbackVinyl { is_hires, .. } => {
                            let fallback_hash: u64 = if is_hires {
                                0xCA7D_F001_0000_0001
                            } else {
                                0xCA7D_F001_0000_0002
                            };
                            if self.cover_hash != Some(fallback_hash) || self.cover_tex.is_none() {
                                self.cover_hash = Some(fallback_hash);
                                let tex = self.ensure_vinyl_cover_tex(ctx, is_hires);
                                self.transition_cover_tex(tex);
                            }
                        }
                    }
                    if let (Some(pal), Some(rgba)) = (palette, backdrop_rgba) {
                        self.transition_backdrop_rgba(ctx, pal, rgba);
                    }
                    if !self.settings.general.stealth_mode {
                        let path_str = path.to_string_lossy().into_owned();
                        if let Some(existing) =
                            self.recent_history.iter_mut().find(|h| h.path == path_str)
                        {
                            existing.title = self.track_title.clone();
                            existing.artist = self.track_artist.clone();
                            existing.album = self.track_album.clone();
                            existing.format_tags = self.track_spec_badge.clone();
                            let updated = existing.clone();
                            self.ui.history_cache_rev = self.ui.history_cache_rev.wrapping_add(1);
                            self.enqueue_db_write(DbWriteCmd::UpsertHistory(updated));
                        }
                    }
                    ctx.request_repaint();
                }
                BgTaskResult::ExternalLyrics { track_gen, path } => {
                    self.ui.dialog_open = false;
                    if track_gen != self.track_gen {
                        continue;
                    }
                    if let Some(doc) = load_lyrics_from_file(&path) {
                        self.lyrics = Some(doc);
                        self.show_lyrics_panel = true;
                        self.show_toast_kind("已加载外挂歌词", ToastKind::Success, None);
                    } else {
                        self.show_toast_kind("歌词文件解析失败", ToastKind::Warning, None);
                    }
                }
                BgTaskResult::ExternalAudio(path) => {
                    self.ui.dialog_open = false;
                    match self.engine.add_external_audio(&path) {
                        Ok(()) => self.show_toast_kind("已加载外挂音轨", ToastKind::Success, None),
                        Err(e) => {
                            self.show_toast_kind(format!("加载音轨失败: {e}"), ToastKind::Warning, None)
                        }
                    }
                }
                BgTaskResult::ExternalSubtitle(path) => {
                    self.ui.dialog_open = false;
                    match self.engine.add_external_subtitle(&path) {
                        Ok(()) => self.show_toast_kind("已加载外挂字幕", ToastKind::Success, None),
                        Err(e) => {
                            self.show_toast_kind(format!("加载字幕失败: {e}"), ToastKind::Warning, None)
                        }
                    }
                }
                BgTaskResult::ImportM3u8(path) => {
                    self.ui.dialog_open = false;
                    self.apply_imported_m3u8(ctx, &path);
                }
                BgTaskResult::ExportM3u8(path) => {
                    self.ui.dialog_open = false;
                    self.write_exported_m3u8(&path);
                }
                BgTaskResult::PickScreenshotDir(folder) => {
                    self.ui.dialog_open = false;
                    self.settings.playback.screenshot_dir = Some(folder);
                    self.save_settings();
                    self.show_toast_kind("已更新截图保存目录", ToastKind::Success, None);
                }
                BgTaskResult::HeadFingerprint {
                    track_gen,
                    path,
                    file_size,
                    head_hash,
                } => {
                    if track_gen != self.track_gen {
                        continue;
                    }
                    let is_current = self
                        .current_index
                        .and_then(|i| self.playlist.get(i))
                        .is_some_and(|e| matches!(&e.source, PlaylistSource::LocalFile(p) if *p == path));
                    if is_current {
                        self.cached_fingerprint = Some((path, file_size, head_hash));
                    }
                }
                BgTaskResult::ContactSheetDone(result) => {
                    self.ui.export_busy = false;
                    self.ui.show_contact_sheet = false;
                    match result {
                        Ok(out) => self.show_toast_kind(
                            format!("缩略图已保存: {}", out.display()),
                            ToastKind::Success,
                            None,
                        ),
                        Err(err) => self.show_toast_kind(
                            format!("缩略图生成失败: {err}"),
                            ToastKind::Warning,
                            None,
                        ),
                    }
                }
                BgTaskResult::GifExportDone(result) => {
                    self.ui.export_busy = false;
                    self.ui.show_gif_snap = false;
                    match result {
                        Ok(out) => self.show_toast_kind(
                            format!("GIF 已导出: {}", out.display()),
                            ToastKind::Success,
                            None,
                        ),
                        Err(err) => self.show_toast_kind(
                            format!("GIF 导出失败: {err}"),
                            ToastKind::Warning,
                            None,
                        ),
                    }
                }
                BgTaskResult::MediaInfoLoaded {
                    track_gen,
                    path,
                    report,
                } => {
                    if self.ui.mediainfo_loading_for.as_ref() == Some(&path) {
                        self.ui.mediainfo_loading_for = None;
                    }
                    if track_gen == self.track_gen {
                        self.ui.mediainfo_cache = Some((path, report));
                    }
                }
                BgTaskResult::PlaylistThumbLoaded { path, rgba, w, h } => {
                    self.ui.playlist_thumbs_inflight.remove(&path);
                    if self.ui.playlist_thumbs.len() >= 192 {
                        self.ui.playlist_thumbs.clear();
                    }
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        &rgba,
                    );
                    let tex = upload_texture(
                        ctx,
                        format!("candy_pl_thumb_{}", path.display()),
                        img,
                    );
                    self.ui.playlist_thumbs.insert(path, tex);
                }
                BgTaskResult::PlaylistThumbFailed(path) => {
                    self.ui.playlist_thumbs_inflight.remove(&path);
                    self.ui.playlist_thumbs_failed.insert(path);
                }
                BgTaskResult::ScrubThumbLoaded {
                    path,
                    bucket_sec,
                    rgba,
                    w,
                    h,
                } => {
                    let key = (path.clone(), bucket_sec);
                    self.ui.scrub_thumb_inflight.remove(&key);
                    if self.ui.scrub_thumb_cache.len() >= 64 {
                        self.ui.scrub_thumb_cache.clear();
                    }
                    let img = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        &rgba,
                    );
                    let tex = upload_texture(
                        ctx,
                        format!("candy_scrub_{}_{}", path.display(), bucket_sec),
                        img,
                    );
                    self.ui.scrub_thumb_cache.insert(key, tex);
                }
                BgTaskResult::ScrubThumbFailed(path, bucket_sec) => {
                    let key = (path, bucket_sec);
                    self.ui.scrub_thumb_inflight.remove(&key);
                    self.ui.scrub_thumb_failed.insert(key);
                }
                BgTaskResult::GyroDetected { track_gen, label } => {
                    if track_gen == self.track_gen {
                        self.show_toast_kind(
                            format!("检测到陀螺仪防抖元数据 ({label})"),
                            ToastKind::Success,
                            None,
                        );
                    }
                }
            }
        }
    }

    pub fn refresh_advanced_caches(&mut self) {
        if self.ui.cached_gpu_count.is_none() {
            let gpus = self
                .cached_gpus
                .get_or_insert_with(|| self.platform.enumerate_gpus());
            self.ui.cached_gpu_count = Some(gpus.len().max(1));
        }
        self.ui.cached_cache_bytes = Some(dir_total_bytes(&self.cache_dir));
    }

    pub fn clear_local_cache(&mut self) {
        if self.cache_dir.exists() {
            let _ = std::fs::remove_dir_all(&self.cache_dir);
            let _ = std::fs::create_dir_all(&self.cache_dir);
        }
        self.ui.cached_cache_bytes = Some(0);
        self.show_toast("已清理本地缩略图与元数据缓存");
    }

    pub fn start_update_check(&mut self, ctx: &egui::Context) {
        if matches!(
            self.ui.update_stage,
            candy_network::updater::UpdateStage::Checking { .. }
        ) {
            return;
        }
        let cur = env!("CARGO_PKG_VERSION").to_string();
        self.ui.update_stage = candy_network::updater::UpdateStage::Checking {
            current_version: cur.clone(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.ui.update_check_rx = Some(rx);
        let ctx_clone = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("candy-update-check".into())
            .spawn(move || {
                let started = Instant::now();
                let res = candy_network::updater::check_updates_blocking(&cur);
                let elapsed = started.elapsed();
                let min_dur = std::time::Duration::from_millis(420);
                if elapsed < min_dur {
                    std::thread::sleep(min_dur - elapsed);
                }
                let _ = tx.send(res);
                ctx_clone.request_repaint();
            });
    }

    pub fn poll_update_check(&mut self) {
        if let Some(rx) = &self.ui.update_check_rx {
            match rx.try_recv() {
                Ok(stage) => {
                    self.ui.update_stage = stage;
                    self.ui.update_check_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ui.update_stage =
                        candy_network::updater::UpdateStage::VerificationFailed {
                            reason: "aborted".to_string(),
                        };
                    self.ui.update_check_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    pub fn tick_playback(&mut self, ctx: &egui::Context, d3d11_hud_hidden: bool) {
        self.poll_bg_tasks(ctx);
        self.poll_update_check();
        let now = Instant::now();
        self.last_frame_instant = now;

        let seek_cooling_down = self
            .last_seek_instant
            .is_some_and(|t| t.elapsed().as_millis() < 300);

        if self.current_index.is_some() {
            let prev_eof = self.telemetry.eof_reached;
            let prev_loaded = self.telemetry.file_loaded;
            let prev_hdr = self.telemetry.certification.is_hdr_active;
            let prev_surround = self.telemetry.audio_channels >= 6;
            self.telemetry = self.engine.poll_telemetry();
            self.ui.secondary_sub_id = self.telemetry.secondary_sub_id;
            let just_loaded = self.telemetry.file_loaded && !prev_loaded;
            if self.telemetry.file_loaded || self.telemetry.duration_sec > 0.5 {
                self.media_loaded = true;
                self.ui.loading_since = None;
            } else if let Some(ls) = self.ui.loading_since
                && ls.elapsed().as_secs() >= 15
            {
                self.ui.loading_since = None;
            }

            // Detect audio-only network streams / radio stations after `file_loaded` so they
            // transition smoothly into the Audio Stage with a vinyl cover & mineral-cobalt backdrop
            // instead of sitting on a black video canvas forever!
            if self.telemetry.file_loaded
                && self.stage_mode == StageMode::Video
                && !self.audio_only_mode
                && !self.telemetry.has_video_track
                && self.telemetry.video_width == 0
                && !self.telemetry.audio_codec.is_empty()
            {
                self.stage_mode = StageMode::Audio;
                self.pending_video_surface_reset = true;
                if let Some(mpv) = &self.mpv_opengl {
                    mpv.clear_pending_opengl_frame();
                }
                if let Some(title) = self
                    .telemetry
                    .media_title
                    .as_deref()
                    .filter(|s| !s.is_empty())
                {
                    self.track_title = title.to_string();
                }
                if self.track_artist.is_empty() {
                    self.track_artist = self
                        .telemetry
                        .meta_artist
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| "网络音频流".into());
                }
                if self.track_album.is_empty()
                    && let Some(album) = self
                        .telemetry
                        .meta_album
                        .as_deref()
                        .filter(|s| !s.is_empty())
                {
                    self.track_album = album.to_string();
                }
                self.track_spec_badge.clear();
                let vinyl = self.ensure_vinyl_cover_tex(ctx, false);
                self.cover_hash = Some(0xCA7D_F001_0000_0002);
                self.transition_cover_tex(vinyl);
                self.transition_backdrop(ctx, AudioBackdropPalette::mineral_cobalt());
                self.apply_engine_smart_policy();
                ctx.request_repaint();
            } else if self.stage_mode == StageMode::Audio
                && self.telemetry.file_loaded
                && let Some(title) = self
                    .telemetry
                    .media_title
                    .as_deref()
                    .filter(|s| !s.is_empty())
                && self.current_index.and_then(|i| self.playlist.get(i)).is_some_and(|e| {
                    matches!(e.source, PlaylistSource::RemoteUri(_))
                })
            {
                // Update ICY/stream live track titles cleanly when radio streams change songs.
                if self.track_title != title {
                    self.track_title = title.to_string();
                }
                if let Some(artist) = self
                    .telemetry
                    .meta_artist
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    && self.track_artist != artist
                {
                    self.track_artist = artist.to_string();
                }
            }

            if let Some(err_msg) = self.telemetry.load_error.clone() {
                self.ui.loading_since = None;
                if self.ui.error_card.is_none() {
                    let src_key = self
                        .current_index
                        .and_then(|i| self.playlist.get(i))
                        .map(|e| match &e.source {
                            PlaylistSource::LocalFile(p) => p.to_string_lossy().into_owned(),
                            PlaylistSource::RemoteUri(u) => u.clone(),
                        });
                    self.ui.error_card = Some((
                        self.i18n.tr("err_file_missing_title").to_string(),
                        err_msg,
                        src_key,
                    ));
                }
            }
            if !self.hardware_fallback_shown
                && let Some(notice) = self.telemetry.hardware_fallback_notice.clone()
                && !notice.is_empty()
            {
                self.hardware_fallback_shown = true;
                self.show_toast_kind(notice, ToastKind::Warning, None);
            }
            // Re-evaluate HDR dimming & 5.1/7.1 downmix boost once `file_loaded` is true (or on
            // live HDR/channel transitions after load) so HDR A -> HDR B never oscillates!
            let metadata_ready = self.telemetry.file_loaded || self.telemetry.duration_sec > 0.5;
            if metadata_ready
                && (just_loaded
                    || self.telemetry.certification.is_hdr_active != prev_hdr
                    || (self.telemetry.audio_channels >= 6) != prev_surround)
            {
                self.apply_engine_smart_policy();
            }

            let video_stage_active = self.stage_mode == StageMode::Video
                && !self.audio_only_mode
                && !self.mini_mode
                && !self.stealth_hidden;
            let pending_gl_frame = self
                .mpv_opengl
                .as_ref()
                .is_some_and(|m| m.has_pending_opengl_frame());
            if !video_stage_active && pending_gl_frame {
                // Drain/clear stale GL dirty flag when video stage is inactive so OpenGL/Metal
                // never spins at 60Hz while showing Audio Stage or Mini Mode!
                if let Some(mpv) = &self.mpv_opengl {
                    mpv.clear_pending_opengl_frame();
                }
            } else if video_stage_active && !self.video_frame_ready {
                let deadline_elapsed = self
                    .video_reveal_deadline
                    .is_some_and(|d| now >= d);
                let has_video_dims =
                    self.telemetry.has_video_track || self.telemetry.video_width > 0;
                let ready = if self.video_reveal_deadline.is_some() {
                    pending_gl_frame || deadline_elapsed
                } else {
                    (self.telemetry.file_loaded && has_video_dims)
                        || (self.media_loaded && pending_gl_frame)
                };
                if ready {
                    self.video_frame_ready = true;
                    self.video_reveal_deadline = None;
                    ctx.request_repaint();
                } else if let Some(d) = self.video_reveal_deadline {
                    ctx.request_repaint_after(d.saturating_duration_since(now));
                }
            }

            if !seek_cooling_down
                && let (Some(a), Some(b)) = (self.ab_loop_a, self.ab_loop_b)
                && self.telemetry.position_sec >= b
            {
                self.seek_to(a);
            }
            if !seek_cooling_down
                && self.media_loaded
                && self.telemetry.eof_reached
                && !prev_eof
            {
                self.handle_eof(ctx, false);
            }
            if self.last_saved_pos_at.elapsed().as_secs() >= 5 {
                self.persist_current_position();
                self.last_saved_pos_at = Instant::now();
            }
            let has_gl_frame = video_stage_active && !d3d11_hud_hidden && pending_gl_frame;
            if has_gl_frame {
                ctx.request_repaint();
            } else if !self.telemetry.paused {
                // Match polling cadence to active stage:
                // - D3D11 DirectComposition with HUD hidden / minimized: 5Hz (200ms)
                // - Audio stage / Mini Mode: 20Hz (50ms) when timed lyrics are visible, else 10Hz (100ms)
                // - Video stage with visible HUD: 30Hz (33ms)
                let interval_ms = if d3d11_hud_hidden {
                    200
                } else if self.is_audio_stage() || self.mini_mode {
                    let lyrics_visible = if self.mini_mode {
                        self.ui.mini_lyrics_open
                    } else {
                        self.show_lyrics_panel
                    };
                    let has_timed_lyrics =
                        lyrics_visible && self.lyrics.as_ref().is_some_and(|l| l.is_timed);
                    if has_timed_lyrics { 50 } else { 100 }
                } else {
                    33
                };
                ctx.request_repaint_after(std::time::Duration::from_millis(interval_ms));
            }
        }

        // Sync always-on-top state (PinMode::Always / WhilePlaying / Mini Mode) while yielding
        // whenever a native OS file/folder dialog is open (`dialog_open == true`).
        self.sync_window_always_on_top(ctx, false);

        // Smart Window Sizing (`OpenWindowBehavior::FitVideo` / `FitAspect`): trigger centered
        // DPI-aware resize once decoded video dimensions (`>= 64×64`) arrive.
        if self.ui.fit_video_pending
            && self.stage_mode == StageMode::Video
            && !self.audio_only_mode
            && !self.mini_mode
            && !self.is_fullscreen
            && !self.is_maximized
            && self.telemetry.video_width >= 64
            && self.telemetry.video_height >= 64
        {
            self.ui.fit_video_pending = false;
            let mode = self.settings.general.open_window_behavior;
            if mode != candy_core::config::settings::OpenWindowBehavior::KeepWindow {
                self.ui.pending_smart_resize = Some(SmartResizeRequest::AutoFit {
                    mode,
                    video_w: self.telemetry.video_width,
                    video_h: self.telemetry.video_height,
                });
                ctx.request_repaint();
            }
        }

        if let Some(started) = self.backdrop_fade_started {
            let fade_secs = motion::backdrop_fade_secs();
            if !self.mini_mode && started.elapsed().as_secs_f32() < fade_secs + 0.05 {
                ctx.request_repaint();
            } else {
                self.prev_backdrop_tex = None;
                self.prev_backdrop_rgba = None;
                self.backdrop_fade_started = None;
            }
        }

        if let Some(started) = self.cover_fade_started {
            let fade_secs = if motion::is_reduced_motion() { 0.0 } else { 0.26 };
            if started.elapsed().as_secs_f32() < fade_secs + 0.04 {
                ctx.request_repaint();
            } else {
                self.prev_cover_tex = None;
                self.cover_fade_started = None;
            }
        }

        if self.is_fullscreen
            && (self.ui.cached_clock_hhmm.is_empty()
                || self.ui.last_clock_poll.elapsed().as_secs() >= 10)
        {
            self.ui.cached_clock_hhmm = self.platform.local_clock_hhmm();
            self.ui.cached_battery = self.platform.read_battery_status();
            self.ui.last_clock_poll = now;
        }

        if let Some(deadline) = self.ui.sleep_timer_deadline {
            if now >= deadline {
                self.ui.sleep_timer_deadline = None;
                self.ui.sleep_timer_mins = None;
                let act = match self.ui.after_play_action {
                    candy_core::state::AfterPlayAction::None => {
                        candy_core::state::AfterPlayAction::QuitPlayer
                    }
                    other => other,
                };
                // Arm cancelable 15-second safe countdown banner instead of abruptly quitting/sleeping.
                self.ui.power_countdown_action = Some(act);
                self.ui.power_countdown_until =
                    Some(now + std::time::Duration::from_secs(15));
                ctx.request_repaint();
            } else {
                // Always schedule wakeup even on Empty stage or paused playback.
                let rem = deadline
                    .saturating_duration_since(now)
                    .min(std::time::Duration::from_secs(5));
                ctx.request_repaint_after(rem);
            }
        }

        if let (Some(deadline), Some(action)) = (
            self.ui.power_countdown_until,
            self.ui.power_countdown_action,
        ) {
            if now >= deadline {
                self.execute_after_play_action(ctx, action);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }

        // Intro/outro auto-skip (`outro_skip_sec` stores exact outro start timestamp, exact outro timestamp)
        // Suppressed while A-B loop is active and re-checks seek cooldown so A-B wraps never skip!
        let ab_loop_active = self.ab_loop_a.is_some() && self.ab_loop_b.is_some();
        let seek_still_cooling = self
            .last_seek_instant
            .is_some_and(|t| t.elapsed().as_millis() < 300);
        if !ab_loop_active
            && !seek_still_cooling
            && !self.active_paused()
            && self.current_index.is_some()
        {
            let pos = self.active_position_sec();
            let dur = self.active_duration_sec();
            if !self.intro_skipped_for_track
                && let Some(intro) = self.ui.intro_skip_sec
                && intro > 1.0
                && pos > 0.2
                && pos < intro - 0.5
                && dur > intro + 5.0
            {
                self.intro_skipped_for_track = true;
                self.seek_to(intro);
                self.show_toast(format!("已自动跳过片头 ({})", format_timecode(intro, false)));
            } else if !self.outro_triggered_for_track
                && let Some(outro) = self.ui.outro_skip_sec
                && outro > 1.0
                && pos >= outro
                && pos < dur - 0.5
            {
                self.outro_triggered_for_track = true;
                self.handle_eof(ctx, true);
            }
        }

        if let Some((_, ts)) = &self.toast_message
            && ts.elapsed().as_secs_f32() > 2.6
        {
            self.toast_message = None;
            self.ui.toast_entered_at = None;
        }
    }

    fn handle_eof(&mut self, ctx: &egui::Context, from_outro_skip: bool) {
        // Persist completed progress BEFORE switching or pausing on EOF!
        if from_outro_skip {
            self.persist_current_position_completed();
        } else {
            self.persist_current_position_force();
        }
        let mut queue_finished = false;
        match self.loop_mode {
            LoopMode::LoopSingle => {
                self.seek_to(0.0);
                let _ = self.engine.set_paused(false);
                self.telemetry.paused = false;
                self.telemetry.eof_reached = false;
                ctx.request_repaint();
            }
            LoopMode::PauseAfterCurrent => {
                queue_finished = true;
                let _ = self.engine.set_paused(true);
                self.telemetry.paused = true;
            }
            LoopMode::Sequential => {
                let queue = self.visible_playlist_indices();
                let active_queue: Vec<usize> = if queue.is_empty() {
                    (0..self.playlist.len()).collect()
                } else {
                    queue
                };
                let cur_pos = self
                    .current_index
                    .and_then(|c| active_queue.iter().position(|&i| i == c));
                let start_pos = cur_pos.map_or(0, |p| p + 1);
                let mut skipped_missing = 0usize;
                let mut next_valid = None;
                for &idx in active_queue.iter().skip(start_pos) {
                    if is_playlist_entry_playable(&self.playlist[idx]) {
                        next_valid = Some(idx);
                        break;
                    }
                    skipped_missing += 1;
                }
                if skipped_missing > 0 {
                    self.show_toast_kind(
                        format!("已跳过 {skipped_missing} 个失效文件"),
                        ToastKind::Warning,
                        None,
                    );
                }
                if let Some(next) = next_valid {
                    self.play_index(ctx, next);
                } else {
                    queue_finished = true;
                    let _ = self.engine.set_paused(true);
                    self.telemetry.paused = true;
                }
            }
            LoopMode::LoopPlaylist | LoopMode::Shuffle => {
                let queue = self.visible_playlist_indices();
                let active_queue: Vec<usize> = if queue.is_empty() {
                    (0..self.playlist.len()).collect()
                } else {
                    queue
                };
                if active_queue.len() <= 1 {
                    self.seek_to(0.0);
                    let _ = self.engine.set_paused(false);
                    self.telemetry.paused = false;
                    self.telemetry.eof_reached = false;
                    ctx.request_repaint();
                } else {
                    let cur_pos = self
                        .current_index
                        .and_then(|c| active_queue.iter().position(|&i| i == c))
                        .unwrap_or(0);
                    let len = active_queue.len();
                    let mut skipped_missing = 0usize;
                    let mut next_valid = None;
                    let offset_base = if self.loop_mode == LoopMode::Shuffle && len > 2 {
                        1 + (self.last_frame_instant.elapsed().subsec_nanos() as usize % (len - 1))
                    } else {
                        1
                    };
                    for step in 0..len {
                        let cand_idx = active_queue[(cur_pos + offset_base + step) % len];
                        if is_playlist_entry_playable(&self.playlist[cand_idx]) {
                            next_valid = Some(cand_idx);
                            break;
                        }
                        skipped_missing += 1;
                    }
                    if skipped_missing > 0 {
                        self.show_toast_kind(
                            format!("已跳过 {skipped_missing} 个失效文件"),
                            ToastKind::Warning,
                            None,
                        );
                    }
                    if let Some(next) = next_valid {
                        self.play_index(ctx, next);
                    } else {
                        queue_finished = true;
                        let _ = self.engine.set_paused(true);
                        self.telemetry.paused = true;
                    }
                }
            }
        }
        if queue_finished
            && self.ui.after_play_action != candy_core::state::AfterPlayAction::None
        {
            if self.mini_mode {
                self.toggle_mini_mode(ctx);
            }
            self.ui.power_countdown_action = Some(self.ui.after_play_action);
            self.ui.power_countdown_until =
                Some(Instant::now() + std::time::Duration::from_secs(15));
        }
    }
}

fn is_playlist_entry_playable(entry: &PlaylistEntry) -> bool {
    match &entry.source {
        PlaylistSource::LocalFile(p) => p.is_file(),
        PlaylistSource::RemoteUri(_) => true,
    }
}

pub fn playlist_source_key(source: &PlaylistSource) -> String {
    match source {
        PlaylistSource::LocalFile(p) => p.to_string_lossy().into_owned(),
        PlaylistSource::RemoteUri(u) => u.clone(),
    }
}

/// Extract clean display title from HTTP/RTSP/SMB/WebDAV URLs or Windows UNC paths (`\\server\share\file.mkv`),
/// stripping trailing `?query` and `#fragment` parameters (matches GPUI `controller.rs`).
pub fn clean_remote_title(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_query = trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches(['/', '\\']);
    let leaf = without_query
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed);
    candy_core::util::percent_decode(leaf)
}

pub fn load_persisted_playlist(db_path: &Path) -> Vec<PlaylistEntry> {
    let Ok(db) = candy_core::storage::db::LibraryDb::open(db_path) else {
        return Vec::new();
    };
    load_persisted_playlist_from_db(&db)
}

pub fn load_persisted_playlist_from_db(
    db: &candy_core::storage::db::LibraryDb,
) -> Vec<PlaylistEntry> {
    let Ok(items) = candy_core::storage::playlist_repo::PlaylistRepo::new(db.clone()).list_all()
    else {
        return Vec::new();
    };
    items
        .into_iter()
        .map(|item| {
            let is_remote = item.origin != MediaOrigin::Local
                || candy_network::is_remote_uri(&item.path)
                || item.path.contains("://");
            let source = if is_remote {
                PlaylistSource::RemoteUri(item.path)
            } else {
                PlaylistSource::LocalFile(PathBuf::from(item.path))
            };
            let is_audio = item.media_kind == MediaKind::Audio;
            PlaylistEntry {
                source,
                title: item.title,
                subtitle: item.folder_group,
                is_audio,
                badge: if item.format_tags.is_empty() {
                    if is_remote {
                        "STREAM".into()
                    } else if is_audio {
                        "AUDIO".into()
                    } else {
                        "VIDEO".into()
                    }
                } else {
                    item.format_tags
                },
            }
        })
        .collect()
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

/// Extract a single RGBA video frame at `at_sec` scaled/padded into `w×h` using `ffmpeg` (no console window).
fn extract_ffmpeg_frame_rgba(
    src: &Path,
    at_sec: u64,
    w: u32,
    h: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    let vf = format!(
        "scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black"
    );
    let out = ffmpeg_cmd()
        .args([
            "-ss",
            &at_sec.to_string(),
            "-i",
            &src.to_string_lossy(),
            "-an",
            "-sn",
            "-frames:v",
            "1",
            "-vf",
            &vf,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .output()
        .ok()?;
    let expected = (w as usize) * (h as usize) * 4;
    if out.status.success() && out.stdout.len() == expected {
        Some((w, h, out.stdout))
    } else {
        None
    }
}

fn run_ffmpeg_gif_export(
    src: &Path,
    dest: &Path,
    start_sec: f64,
    dur_sec: f64,
    width: u16,
    fps: u8,
) -> Result<(), String> {
    let filter = format!(
        "fps={fps},scale={width}:-1:flags=lanczos,split[s0][s1];[s0]palettegen=stats_mode=diff[p];[s1][p]paletteuse=dither=bayer:bayer_scale=3"
    );
    let status = ffmpeg_cmd()
        .args([
            "-ss",
            &format!("{start_sec:.2}"),
            "-t",
            &format!("{dur_sec:.2}"),
            "-i",
        ])
        .arg(src)
        .args(["-vf", &filter, "-loop", "0"])
        .arg(dest)
        .status()
        .map_err(|_| "未检测到 ffmpeg，请确认系统 PATH 中已安装 ffmpeg".to_string())?;
    if status.success() && dest.is_file() {
        Ok(())
    } else {
        Err("ffmpeg 转码失败，请检查文件权限与输出目录".to_string())
    }
}

fn save_contact_sheet_ffmpeg(
    dest: &Path,
    src: &Path,
    duration_sec: f64,
    grid: u32,
    with_header: bool,
) -> Result<(), String> {
    if !src.is_file() {
        return Err("源文件不存在".to_string());
    }
    let total = (grid * grid) as usize;
    let stamps = candy_engine::thumbnail::plan_contact_sheet_timestamps(
        duration_sec.max(30.0),
        grid as usize,
    );
    let mut tiles: Vec<image::RgbImage> = Vec::with_capacity(total);
    for (idx, ts) in stamps.into_iter().enumerate() {
        if let Some(frame) = extract_ffmpeg_frame_non_black(src, ts, idx) {
            tiles.push(frame);
        } else {
            break;
        }
    }
    if tiles.is_empty() {
        return Err("未检测到 ffmpeg 或无法解码视频帧".to_string());
    }
    if tiles.len() < total {
        tiles.resize_with(total, || {
            image::RgbImage::from_pixel(320, 180, image::Rgb([22, 28, 38]))
        });
    }
    let sheet = candy_engine::thumbnail::compose_contact_sheet(&tiles, grid, with_header)
        .map_err(|e| format!("{e}"))?;
    sheet.save(dest).map_err(|e| format!("{e}"))
}

fn extract_ffmpeg_frame_non_black(
    src: &Path,
    ts_sec: f64,
    idx: usize,
) -> Option<image::RgbImage> {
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

#[inline]
pub fn natural_cmp_title(a: &str, b: &str) -> std::cmp::Ordering {
    candy_core::playlist::sort::natural_cmp(a, b)
}

pub fn parse_time_input(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    let parse_non_neg = |tok: &str| -> Option<f64> {
        tok.trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
    };
    match parts.len() {
        1 => parse_non_neg(parts[0]),
        2 => {
            let m = parse_non_neg(parts[0])?;
            let sec = parse_non_neg(parts[1])?;
            let total = m * 60.0 + sec;
            total.is_finite().then_some(total)
        }
        3 => {
            let h = parse_non_neg(parts[0])?;
            let m = parse_non_neg(parts[1])?;
            let sec = parse_non_neg(parts[2])?;
            let total = h * 3600.0 + m * 60.0 + sec;
            total.is_finite().then_some(total)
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

fn dir_total_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        // Use `file_type()` (does not follow symlinks) to prevent cyclic directory symlink hangs!
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            total = total.saturating_add(dir_total_bytes(&entry.path()));
        } else if ft.is_file()
            && let Ok(meta) = entry.metadata()
        {
            total = total.saturating_add(meta.len());
        }
    }
    total
}

/// `middle_elide_path`: keeps head + tail of long filesystem paths cleanly inside hints.
pub fn middle_elide_path(path: &str, max_chars: usize) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= max_chars || max_chars < 8 {
        return path.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let head = keep / 2;
    let tail = keep - head;
    let mut out = String::with_capacity(path.len());
    for &c in &chars[..head] {
        out.push(c);
    }
    out.push('…');
    for &c in &chars[chars.len() - tail..] {
        out.push(c);
    }
    out
}

/// Normalize a raw libmpv `video-format` or `video-codec` string into a concise badge (`HEVC`, `AVC`, `AV1`, `VP9`, etc.).
pub fn format_video_codec_badge(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("hevc") || lower.contains("h.265") || lower.contains("h265") {
        return Some("HEVC".into());
    }
    if lower.contains("h.264") || lower.contains("h264") || lower.contains("avc") {
        return Some("AVC".into());
    }
    if lower == "av1" || lower.starts_with("av1 ") || lower.contains("av01") || lower.contains("aom") || lower.contains("dav1d") {
        return Some("AV1".into());
    }
    if lower.contains("vp9") {
        return Some("VP9".into());
    }
    if lower.contains("vp8") {
        return Some("VP8".into());
    }
    if lower.contains("prores") {
        return Some("ProRes".into());
    }
    if lower.contains("mpeg2") || lower.contains("mpeg-2") {
        return Some("MPEG-2".into());
    }
    if lower.contains("mpeg4") || lower.contains("mpeg-4") || lower.contains("xvid") {
        return Some("MPEG-4".into());
    }
    if lower.contains("vc1") || lower.contains("vc-1") {
        return Some("VC-1".into());
    }
    if lower.contains("wmv") {
        return Some("WMV".into());
    }
    if lower.contains("theora") {
        return Some("Theora".into());
    }
    if lower.contains("mjpeg") {
        return Some("MJPEG".into());
    }
    short_fallback_codec_token(trimmed)
}

/// Normalize a raw libmpv `audio-codec-name` or `audio-codec` string into a concise badge (`TrueHD`, `EAC3`, `FLAC`, `AAC`, `MP3`, etc.).
pub fn format_audio_codec_badge(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("truehd") {
        return Some("TrueHD".into());
    }
    if lower.contains("eac3") || lower.contains("e-ac-3") || lower.contains("ec-3") || lower.contains("ddp") {
        return Some("EAC3".into());
    }
    if lower.contains("ac3") || lower.contains("ac-3") || lower.contains("a52") {
        return Some("AC3".into());
    }
    if lower.contains("dts-hd") || lower.contains("dtshd") {
        return Some("DTS-HD".into());
    }
    if lower.contains("dts") || lower == "dca" || lower.starts_with("dca ") {
        return Some("DTS".into());
    }
    if lower.contains("flac") {
        return Some("FLAC".into());
    }
    if lower.contains("alac") {
        return Some("ALAC".into());
    }
    if lower.contains("aac") {
        return Some("AAC".into());
    }
    if lower.contains("opus") {
        return Some("Opus".into());
    }
    if lower.contains("mp3") || lower.contains("mp3float") {
        return Some("MP3".into());
    }
    if lower.contains("vorbis") {
        return Some("Vorbis".into());
    }
    if lower.starts_with("pcm") || lower.contains(" pcm") {
        return Some("PCM".into());
    }
    if lower.contains("wavpack") || lower == "wv" {
        return Some("WavPack".into());
    }
    if lower.contains("monkey") || lower == "ape" {
        return Some("APE".into());
    }
    if lower.contains("dsd") {
        return Some("DSD".into());
    }
    if lower.contains("wma") {
        return Some("WMA".into());
    }
    short_fallback_codec_token(trimmed)
}

fn short_fallback_codec_token(raw: &str) -> Option<String> {
    let token = raw
        .split(|c: char| c.is_whitespace() || c == '(' || c == '/' || c == ',')
        .find(|s| !s.is_empty())?
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '.');
    if token.is_empty() {
        return None;
    }
    let clipped: String = token.chars().take(8).collect();
    Some(clipped.to_ascii_uppercase())
}

/// Format an integer audio channel count into a compact speaker-layout badge (`2.0`, `5.1`, `7.1`, etc.).
pub fn format_channel_layout_badge(channels: u8) -> Option<&'static str> {
    match channels {
        1 => Some("1.0"),
        2 => Some("2.0"),
        3 => Some("2.1"),
        4 => Some("4.0"),
        5 => Some("5.0"),
        6 => Some("5.1"),
        7 => Some("6.1"),
        8 => Some("7.1"),
        _ => None,
    }
}

/// True only when `hwdec-current` names an actually engaged hardware decoder backend
/// (e.g. `d3d11va`, `videotoolbox`, `nvdec`), excluding `""`, `"no"`, `"none"`, and `"auto*"`.
pub fn is_hwdec_effectively_active(hwdec: &str) -> bool {
    let s = hwdec.trim();
    !s.is_empty()
        && !s.eq_ignore_ascii_case("no")
        && !s.eq_ignore_ascii_case("none")
        && !s.eq_ignore_ascii_case("auto")
        && !s.eq_ignore_ascii_case("auto-safe")
        && !s.eq_ignore_ascii_case("auto-copy")
}

/// Pure policy for whether the player window should currently be `AlwaysOnTop`.
/// Always returns `false` while an OS file/folder dialog is open so native dialogs are
/// never obscured behind a pinned player or Mini Bar.
#[inline]
pub fn compute_window_always_on_top(
    dialog_open: bool,
    mini_mode: bool,
    pin_mode: PinMode,
    is_playing: bool,
) -> bool {
    if dialog_open {
        return false;
    }
    if mini_mode {
        return true;
    }
    match pin_mode {
        PinMode::Off => false,
        PinMode::Always => true,
        PinMode::WhilePlaying => is_playing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_on_top_yields_to_native_dialogs_and_restores_cleanly() {
        // Pinned always -> yields when dialog opens, restores when dialog closes.
        assert!(compute_window_always_on_top(false, false, PinMode::Always, false));
        assert!(!compute_window_always_on_top(true, false, PinMode::Always, false));

        // Pinned while playing -> yields when dialog opens even mid-playback.
        assert!(compute_window_always_on_top(false, false, PinMode::WhilePlaying, true));
        assert!(!compute_window_always_on_top(true, false, PinMode::WhilePlaying, true));
        assert!(!compute_window_always_on_top(false, false, PinMode::WhilePlaying, false));

        // Mini Mode is always-on-top normally, yet yields when an OS picker opens.
        assert!(compute_window_always_on_top(false, true, PinMode::Off, false));
        assert!(!compute_window_always_on_top(true, true, PinMode::Off, false));
    }

    #[test]
    fn goto_time_parser_supports_sec_mmss_and_hhmmss() {
        assert_eq!(parse_time_input("95"), Some(95.0));
        assert_eq!(parse_time_input("02:15"), Some(135.0));
        assert_eq!(parse_time_input("1:02:03"), Some(3723.0));
        assert_eq!(parse_time_input("-1:00"), None);
        assert_eq!(parse_time_input("01:-5"), None);
        assert_eq!(parse_time_input("NaN:00"), None);
        assert_eq!(parse_time_input("bad"), None);
    }

    #[test]
    fn natural_sort_handles_episode_numbers() {
        let mut names = vec!["EP10.mkv", "EP2.mkv", "EP1.mkv", "EP12.mkv"];
        names.sort_by(|a, b| natural_cmp_title(a, b));
        assert_eq!(names, vec!["EP1.mkv", "EP2.mkv", "EP10.mkv", "EP12.mkv"]);
    }

    #[test]
    fn codec_and_hwdec_normalization_produces_compact_badges() {
        assert_eq!(
            format_video_codec_badge("H.265 / HEVC (High Efficiency Video Coding)"),
            Some("HEVC".into())
        );
        assert_eq!(format_video_codec_badge("hevc"), Some("HEVC".into()));
        assert_eq!(format_video_codec_badge("h264"), Some("AVC".into()));
        assert_eq!(format_video_codec_badge("av1"), Some("AV1".into()));
        assert_eq!(
            format_video_codec_badge("superlongunknowncodecname (v2)"),
            Some("SUPERLON".into())
        );
        assert_eq!(format_video_codec_badge("   "), None);

        assert_eq!(format_audio_codec_badge("eac3"), Some("EAC3".into()));
        assert_eq!(
            format_audio_codec_badge("ATSC A/52B (AC-3, E-AC-3)"),
            Some("EAC3".into())
        );
        assert_eq!(format_audio_codec_badge("truehd"), Some("TrueHD".into()));
        assert_eq!(format_audio_codec_badge("flac"), Some("FLAC".into()));
        assert_eq!(format_audio_codec_badge("pcm_s24le"), Some("PCM".into()));
        assert_eq!(format_audio_codec_badge("mp3float"), Some("MP3".into()));

        assert_eq!(format_channel_layout_badge(2), Some("2.0"));
        assert_eq!(format_channel_layout_badge(6), Some("5.1"));
        assert_eq!(format_channel_layout_badge(8), Some("7.1"));
        assert_eq!(format_channel_layout_badge(0), None);

        assert!(is_hwdec_effectively_active("d3d11va"));
        assert!(is_hwdec_effectively_active("videotoolbox"));
        assert!(!is_hwdec_effectively_active(""));
        assert!(!is_hwdec_effectively_active("no"));
        assert!(!is_hwdec_effectively_active("auto-safe"));
        assert!(!is_hwdec_effectively_active("auto-copy"));
    }

    #[test]
    fn remote_title_and_source_key_normalize_urls_and_unc_paths() {
        assert_eq!(
            clean_remote_title("https://cdn.example.com/movies/Dune.Part.Two.2024.mkv?token=abc#t=10"),
            "Dune.Part.Two.2024.mkv"
        );
        assert_eq!(
            clean_remote_title(r"\\NAS01\Media\Anime\EP01.mkv"),
            "EP01.mkv"
        );
        assert_eq!(clean_remote_title("http://stream.local/live/"), "live");
        assert_eq!(
            playlist_source_key(&PlaylistSource::RemoteUri(
                "https://Example.COM/Video.MKV".into()
            )),
            "https://Example.COM/Video.MKV"
        );
    }
}
