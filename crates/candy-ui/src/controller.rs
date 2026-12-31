//! Central UI domain controller bridging GPUI views to `candy-core`, `candy-engine`, and `candy-platform`.

pub use crate::chrome::cadence_aura::CadenceAuraState;
use crate::child_window::ChildWindowKind;
use crate::components::spinner::MinDisplayLatch;
pub use crate::controller_ops::{file_name_str, format_timecode, middle_elide_path};
use crate::theme::hdr_dimming::resolve_tokens;
use crate::theme::loader::I18nDict;
use crate::theme::tokens::ThemeTokens;
use candy_core::associations::{ExtensionMediaRole, classify_path};
use candy_core::audio_meta::cover::{CoverSource, resolve_album_cover};
use candy_core::audio_meta::tags::{AudioMetadata, read_audio_metadata};
use candy_core::cache::lru_cache::DiskLruCache;
use candy_core::config::DataPaths;
use candy_core::config::keymaps::{KeymapTable, ShortcutAction};
use candy_core::config::settings::Settings;
use candy_core::logging::LogController;
use candy_core::playlist::filter::PlaylistFilterSpec;
use candy_core::playlist::io::import_playlist_file;
use candy_core::playlist::sibling_matcher::find_sibling_episodes;
use candy_core::playlist::sort::PlaylistSortMode;
use candy_core::state::persistence::apply_media_switch_reset;
use candy_core::state::{
    AfterPlayAction, ErrorKind, ErrorRecoveryState, LoopMode, MediaKind, PinMode, PlaybackSnapshot,
};
use candy_core::storage::db::LibraryDb;
use candy_core::storage::history_repo::HistoryRepo;
use candy_core::storage::playlist_repo::{PlaylistItem, PlaylistRepo};
use candy_core::storage::search_fts::{QuickSearchHit, QuickSearchIndex};
use candy_core::subtitle::lyrics::{
    LyricDocument, find_companion_lyric_file, load_lyrics_from_file, parse_lyrics_str,
};
use candy_core::subtitle::matcher::find_companion_subtitles;
use candy_engine::backend::PlaybackEngine;
use candy_engine::mediainfo::inspect_mediainfo_report;
use candy_engine::smart_policy::{DisplayCapabilities, build_smart_policy};
use candy_network::updater::UpdateStage;
use gpui::{Bounds, Pixels, RenderImage, ScrollHandle};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Real painted `Bounds<Pixels>` cache for 1px-accurate continuous scrubbing without hardcoded offsets.
#[derive(Default, Clone)]
pub struct InteractiveBoundsCache {
    pub timeline_rail: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub volume_rail: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// Active hover tooltip state for chrome, titlebar, and drawer buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveTooltip {
    pub label: String,
    pub shortcut: Option<String>,
    pub anchor_id: gpui::SharedString,
    pub anchor_x: Option<f32>,
    pub anchor_y: Option<f32>,
    pub below: bool,
    pub seq: u32,
}

#[derive(Default)]
pub struct UiScrollHandles {
    pub settings: ScrollHandle,
    pub playlist_queue: ScrollHandle,
    pub mini_playlist: ScrollHandle,
    pub playlist_recent: ScrollHandle,
    pub playlist_chapters: ScrollHandle,
    pub video_tune: ScrollHandle,
    pub audio_tracks: ScrollHandle,
    pub sub_tracks: ScrollHandle,
    pub sub_tune: ScrollHandle,
    pub tools: ScrollHandle,
    pub specs_mi: ScrollHandle,
    pub quick_search: ScrollHandle,
    pub lyrics: ScrollHandle,
    pub context_menu: ScrollHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePopover {
    Speed, Video, Audio, Subtitle, Tools, Playlist, Settings, QuickSearch, ContactSheet, OpenSplitMenu, OpenUrl, GoToTime, GifSnap, FolderImport,
}

impl ActivePopover {
    /// True for blocking in-window modal dialogs (with `l4_scrim`) that isolate the main stage from
    /// stray clicks, right-click menus, scroll wheel, drag-drop, and playback shortcuts.
    /// Standalone tool/preference dialogs (`Settings`, `ContactSheet`, `GifSnap`, `OpenUrl`,
    /// `GoToTime`, `FolderImport`) live in independent GPUI child windows (`ChildWindowKind`).
    pub fn is_modal(self) -> bool {
        matches!(self, Self::QuickSearch)
    }
}

#[derive(Debug, Clone)]
pub struct PendingFolderImport {
    pub scan: candy_core::playlist::FolderMediaScan,
    pub play_first: bool,
    pub remember_choice: bool,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General, Playback, AudioVideo, Hotkeys, Associations, Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaylistTab {
    #[default]
    Queue, Recent, Chapters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudKind {
    #[default]
    Default,
    Play,
    Pause,
    Volume,
    Mute,
    Speed,
    Seek,
    Warning,
}

#[derive(Debug, Clone)]
pub struct StatusHudToast {
    pub seq: u32,
    pub kind: HudKind,
    pub message: String,
    pub meter_ratio: Option<f32>,
    pub is_warning: bool,
    pub fade_out_at: Instant,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct UndoBanner {
    pub message: String,
    pub expires_at: Instant,
}

pub struct AppController {
    pub paths: DataPaths,
    pub settings: Settings,
    pub keymaps: KeymapTable,
    pub i18n: I18nDict,
    pub snapshot: PlaybackSnapshot,
    pub engine: Arc<dyn PlaybackEngine>,
    pub platform: Arc<dyn candy_platform::PlatformServices>,
    pub history_repo: HistoryRepo,
    pub playlist_repo: PlaylistRepo,
    pub search_index: QuickSearchIndex,
    pub cache: DiskLruCache,
    pub logger: LogController,
    pub playlist_items: Vec<PlaylistItem>,
    pub playlist_filter: PlaylistFilterSpec,
    pub playlist_sort: PlaylistSortMode,
    pub playlist_tab: PlaylistTab,
    pub playlist_search_open: bool,
    pub playlist_search_closing_at: Option<Instant>,
    pub playlist_search_seq: u32,
    pub playlist_loop_menu_open: bool,
    pub playlist_filter_menu_open: bool,
    pub playlist_more_menu_open: bool,
    pub playlist_select_mode: bool,
    pub playlist_selected: HashSet<String>,
    pub playlist_select_anchor: Option<String>,
    pub playlist_clear_confirm_until: Option<Instant>,
    pub playlist_row_menu: Option<(String, f32, f32)>,
    pub watched_paths: HashSet<String>,
    pub playlist_thumbs: HashMap<String, Option<Arc<RenderImage>>>,
    pub playlist_thumb_order: std::collections::VecDeque<String>,
    pub playlist_visible_thumb_paths: HashSet<String>,
    pub thumb_loading: HashSet<String>,
    pub pending_drop_images: Vec<Arc<RenderImage>>,
    pub loop_mode: LoopMode,
    pub after_play_action: AfterPlayAction,
    pub sleep_timer_deadline: Option<Instant>,
    pub pending_power_countdown: Option<(AfterPlayAction, Instant)>,
    pub show_remaining_time: bool,
    pub is_fullscreen: bool,
    pub fullscreen_transition_seq: u32,
    pub pending_window_drag: Option<(f32, f32)>,
    pub chrome_visible: bool,
    pub chrome_hidden_since: Option<Instant>,
    pub pointer_inside_window: bool,
    pub last_pointer_pos: (f32, f32),
    pub last_pointer_activity: Instant,
    pub timeline_hovered: bool,
    pub control_bar_hovered: bool,
    pub titlebar_hovered: bool,
    pub timeline_hover_ratio: Option<f32>,
    pub timeline_dragging: bool,
    pub timeline_menu: Option<(f64, f32, f32)>,
    pub scrub_thumb: Option<(u32, Arc<RenderImage>)>,
    pub scrub_thumb_pending_bucket: Option<u32>,
    pub scrub_thumb_queued_bucket: Option<u32>,
    pub scrub_thumb_cache: HashMap<(String, u32), Arc<RenderImage>>,
    pub scrub_thumb_order: std::collections::VecDeque<(String, u32)>,
    pub volume_hover_open: bool,
    pub volume_btn_hovered: bool,
    pub volume_card_hovered: bool,
    pub volume_leave_close_at: Option<Instant>,
    pub volume_closing_until: Option<Instant>,
    pub volume_seq: u32,
    pub active_popover: Option<ActivePopover>,
    pub closing_popover: Option<(ActivePopover, Instant)>,
    pub open_child_windows: HashSet<ChildWindowKind>,
    pub pending_focus_child: Option<ChildWindowKind>,
    pub closing_specs_until: Option<Instant>,
    pub mini_lyrics_closing_until: Option<Instant>,
    pub mini_playlist_closing_until: Option<Instant>,
    pub mini_lyrics_seq: u32,
    pub mini_playlist_seq: u32,
    pub popover_sibling_switch: bool,
    pub popover_seq: u32,
    pub popover_tab_switch_seq: u32,
    pub settings_tab_seq: u32,
    pub format_osd_seq: u32,
    pub context_menu_seq: u32,
    pub window_scale_preset: Option<u8>,
    pub video_source_size: (u32, u32),
    pub fit_video_pending: bool,
    pub close_fade_pump_started: bool,
    pub assoc_cat_open: [bool; 5],
    pub assoc_cat_closing_at: [Option<Instant>; 5],
    pub assoc_cat_seq: [u32; 5],
    pub sub_top_position: bool,
    pub lyric_delay_ms: i64,
    pub intro_skip_sec: Option<f64>,
    pub intro_skipped_for_media: bool,
    pub outro_skip_sec: Option<f64>,
    pub hold_speed_key: Option<String>,
    pub scrolls: UiScrollHandles,
    pub bounds_cache: InteractiveBoundsCache,
    pub hovered_tooltip: Option<ActiveTooltip>,
    pub tooltip_seq: u32,
    pub tooltip_ready_at: Option<Instant>,
    pub tooltip_last_visible_at: Option<Instant>,
    pub hovered_scrollbar: Option<gpui::SharedString>,
    pub active_scrollbar: Option<gpui::SharedString>,
    pub active_scrollbar_handle: Option<gpui::ScrollHandle>,
    pub lang_dropdown_open: bool,
    pub stealth_hidden: bool,
    /// Armed only after the user's cursor enters/interacts with the window (or toggles Stealth ON),
    /// preventing cold-start flash-and-vanish when launched from Explorer outside the window bounds.
    pub stealth_armed: bool,
    pub specs_card_open: bool,
    pub specs_mediainfo_tab: bool,
    pub cached_mediainfo_text: String,
    pub context_menu_pos: Option<(f32, f32)>,
    pub drag_hover_active: bool,
    pub settings_tab: SettingsTab,
    pub video_popover_color_tab: bool,
    pub audio_popover_tune_tab: bool,
    pub sub_popover_tune_tab: bool,
    pub recording_hotkey_action: Option<ShortcutAction>,
    pub hotkey_conflict_notice: Option<String>,
    pub quick_search_query: String,
    pub quick_search_hits: Vec<QuickSearchHit>,
    pub quick_search_selected_idx: usize,
    pub open_url_input: String,
    pub goto_time_input: String,
    pub pending_folder_import: Option<PendingFolderImport>,
    pub queued_folder_imports: std::collections::VecDeque<PendingFolderImport>,
    pub gif_start_sec: f64,
    pub gif_duration_sec: f64,
    pub gif_width: u16,
    pub gif_fps: u8,
    pub gif_exporting: bool,
    pub contact_sheet_exporting: bool,
    pub contact_sheet_grid: u8,
    pub contact_sheet_header: bool,
    pub mini_lyrics_dock_open: bool,
    pub mini_playlist_dock_open: bool,
    pub mini_loop_menu_open: bool,
    pub current_audio_meta: Option<AudioMetadata>,
    pub current_cover: CoverSource,
    pub current_cover_image: Option<Arc<RenderImage>>,
    pub current_cover_hash: Option<u64>,
    pub current_audio_backdrop: Option<Arc<RenderImage>>,
    pub current_audio_backdrop_palette: Option<crate::audio_view::backdrop::AudioBackdropPalette>,
    pub prev_audio_backdrop: Option<Arc<RenderImage>>,
    pub audio_backdrop_seq: u32,
    pub audio_backdrop_fade_started_at: Option<Instant>,
    pub current_lyrics: Option<LyricDocument>,
    pub last_auto_scrolled_lyric_idx: Option<usize>,
    pub lyrics_user_scroll_until: Option<Instant>,
    pub status_hud: Option<StatusHudToast>,
    pub hud_seq: u32,
    pub closing_hold_speed_until: Option<Instant>,
    pub last_hold_speed: f64,
    pub factory_reset_confirm_until: Option<Instant>,
    pub format_osd_until: Option<Instant>,
    pub undo_banner: Option<UndoBanner>,
    pub loading_latch: MinDisplayLatch,
    pub cadence: CadenceAuraState,
    pub boss_hidden: bool,
    pub shutdown_done: bool,
    pub update_stage: UpdateStage,
    pub cached_battery: candy_platform::BatteryStatus,
    pub cached_clock_hhmm: String,
    pub last_battery_poll: Instant,
    pub auto_paused_by_system: bool,
    pub cached_recent_groups: Vec<(
        candy_core::storage::history_repo::HistoryDateGroup,
        Vec<candy_core::storage::history_repo::HistoryEntry>,
    )>,
    pub recent_cache_dirty: bool,
    pub cached_gpus: Option<Vec<candy_platform::GpuAdapterInfo>>,
    pub cached_cache_bytes: Option<u64>,
    pub settings_dirty_save_at: Option<Instant>,
    pub focus_initialized: bool,
    pub eof_handled_for_media: bool,
    pub display_hdr_enabled: bool,
    pub window_center_px: Option<(i32, i32)>,
}

impl AppController {
    pub fn new(
        paths: DataPaths,
        settings: Settings,
        keymaps: KeymapTable,
        db: LibraryDb,
        logger: LogController,
        engine: Arc<dyn PlaybackEngine>,
        platform_svc: Arc<dyn candy_platform::PlatformServices>,
    ) -> Self {
        let i18n = I18nDict::load(settings.general.language);
        let playlist_repo = PlaylistRepo::new(db.clone());
        let mut playlist_items = playlist_repo.list_all().unwrap_or_default();
        let before_len = playlist_items.len();
        playlist_items.retain(|item| {
            !(item.origin == candy_core::state::MediaOrigin::Local
                && std::path::Path::new(&item.path).is_dir())
        });
        if playlist_items.len() != before_len {
            let _ = playlist_repo.replace_all(&playlist_items);
        }
        let initial_monitors = platform_svc.enumerate_monitors();
        let display_hdr_enabled =
            resolve_active_monitor(&initial_monitors, None).is_some_and(|m| m.hdr_active);
        let snapshot = PlaybackSnapshot {
            volume_percent: u16::from(settings.playback.volume_percent),
            ..Default::default()
        };

        Self {
            cache: DiskLruCache::with_default_limit(paths.cache_dir.clone()),
            history_repo: HistoryRepo::new(db.clone()),
            playlist_repo,
            search_index: QuickSearchIndex::new(db),
            paths,
            settings,
            keymaps,
            i18n,
            snapshot,
            engine,
            logger,
            playlist_items,
            playlist_filter: PlaylistFilterSpec::default(),
            playlist_sort: PlaylistSortMode::NaturalNameAsc,
            playlist_tab: PlaylistTab::Queue,
            playlist_search_open: false,
            playlist_search_closing_at: None,
            playlist_search_seq: 0,
            playlist_loop_menu_open: false,
            playlist_filter_menu_open: false,
            playlist_more_menu_open: false,
            playlist_select_mode: false,
            playlist_selected: HashSet::new(),
            playlist_select_anchor: None,
            playlist_clear_confirm_until: None,
            playlist_row_menu: None,
            watched_paths: HashSet::new(),
            playlist_thumbs: HashMap::new(),
            playlist_thumb_order: std::collections::VecDeque::new(),
            playlist_visible_thumb_paths: HashSet::new(),
            thumb_loading: HashSet::new(),
            pending_drop_images: Vec::new(),
            loop_mode: LoopMode::Sequential,
            after_play_action: AfterPlayAction::None,
            sleep_timer_deadline: None,
            pending_power_countdown: None,
            show_remaining_time: false,
            is_fullscreen: false,
            fullscreen_transition_seq: 0,
            pending_window_drag: None,
            chrome_visible: true,
            chrome_hidden_since: None,
            pointer_inside_window: true,
            last_pointer_pos: (0.0, 0.0),
            last_pointer_activity: Instant::now(),
            timeline_hovered: false,
            control_bar_hovered: false,
            titlebar_hovered: false,
            timeline_hover_ratio: None,
            timeline_dragging: false,
            timeline_menu: None,
            scrub_thumb: None,
            scrub_thumb_pending_bucket: None,
            scrub_thumb_queued_bucket: None,
            scrub_thumb_cache: HashMap::new(),
            scrub_thumb_order: std::collections::VecDeque::new(),
            volume_hover_open: false,
            volume_btn_hovered: false,
            volume_card_hovered: false,
            volume_leave_close_at: None,
            volume_closing_until: None,
            volume_seq: 0,
            active_popover: None,
            closing_popover: None,
            open_child_windows: HashSet::new(),
            pending_focus_child: None,
            closing_specs_until: None,
            mini_lyrics_closing_until: None,
            mini_playlist_closing_until: None,
            mini_lyrics_seq: 0,
            mini_playlist_seq: 0,
            popover_sibling_switch: false,
            popover_seq: 0,
            popover_tab_switch_seq: 0,
            settings_tab_seq: 0,
            format_osd_seq: 0,
            context_menu_seq: 0,
            window_scale_preset: None,
            video_source_size: (0, 0),
            fit_video_pending: false,
            close_fade_pump_started: false,
            assoc_cat_open: [true, true, true, false, false],
            assoc_cat_closing_at: [None; 5],
            assoc_cat_seq: [0; 5],
            sub_top_position: false,
            lyric_delay_ms: 0,
            intro_skip_sec: None,
            intro_skipped_for_media: false,
            outro_skip_sec: None,
            hold_speed_key: None,
            scrolls: UiScrollHandles::default(),
            bounds_cache: InteractiveBoundsCache::default(),
            hovered_tooltip: None,
            tooltip_seq: 0,
            tooltip_ready_at: None,
            tooltip_last_visible_at: None,
            hovered_scrollbar: None,
            active_scrollbar: None,
            active_scrollbar_handle: None,
            lang_dropdown_open: false,
            stealth_hidden: false,
            stealth_armed: false,
            specs_card_open: false,
            specs_mediainfo_tab: false,
            cached_mediainfo_text: String::new(),
            context_menu_pos: None,
            drag_hover_active: false,
            settings_tab: SettingsTab::General,
            video_popover_color_tab: false,
            audio_popover_tune_tab: false,
            sub_popover_tune_tab: false,
            recording_hotkey_action: None,
            hotkey_conflict_notice: None,
            quick_search_query: String::new(),
            quick_search_hits: Vec::new(),
            quick_search_selected_idx: 0,
            open_url_input: String::new(),
            goto_time_input: String::new(),
            pending_folder_import: None,
            queued_folder_imports: std::collections::VecDeque::new(),
            gif_start_sec: 0.0,
            gif_duration_sec: 3.0,
            gif_width: 640,
            gif_fps: 15,
            gif_exporting: false,
            contact_sheet_exporting: false,
            contact_sheet_grid: 4,
            contact_sheet_header: true,
            mini_lyrics_dock_open: true,
            mini_playlist_dock_open: false,
            mini_loop_menu_open: false,
            current_audio_meta: None,
            current_cover: CoverSource::VinylVectorFallback,
            current_cover_image: None,
            current_cover_hash: None,
            current_audio_backdrop: None,
            current_audio_backdrop_palette: None,
            prev_audio_backdrop: None,
            audio_backdrop_seq: 0,
            audio_backdrop_fade_started_at: None,
            current_lyrics: None,
            last_auto_scrolled_lyric_idx: None,
            lyrics_user_scroll_until: None,
            status_hud: None,
            hud_seq: 0,
            closing_hold_speed_until: None,
            last_hold_speed: 2.0,
            factory_reset_confirm_until: None,
            format_osd_until: None,
            undo_banner: None,
            loading_latch: MinDisplayLatch::with_defer(std::time::Duration::from_millis(150)),
            cadence: CadenceAuraState::default(),
            boss_hidden: false,
            shutdown_done: false,
            update_stage: UpdateStage::default(),
            cached_battery: platform_svc.read_battery_status(),
            cached_clock_hhmm: platform_svc.local_clock_hhmm(),
            last_battery_poll: Instant::now(),
            auto_paused_by_system: false,
            cached_recent_groups: Vec::new(),
            recent_cache_dirty: true,
            cached_gpus: None,
            cached_cache_bytes: None,
            settings_dirty_save_at: None,
            focus_initialized: false,
            eof_handled_for_media: false,
            display_hdr_enabled,
            window_center_px: None,
            platform: platform_svc,
        }
    }

    pub fn refresh_display_hdr_state(&mut self) -> bool {
        let monitors = self.platform.enumerate_monitors();
        self.display_hdr_enabled =
            resolve_active_monitor(&monitors, self.window_center_px).is_some_and(|m| m.hdr_active);
        self.display_hdr_enabled
    }

    pub fn effective_hdr_passthrough(&self) -> bool {
        self.display_hdr_enabled && self.snapshot.hdr_passthrough_active
    }

    pub fn tokens(&self) -> ThemeTokens {
        resolve_tokens(
            self.snapshot.certification.is_hdr_active && self.effective_hdr_passthrough(),
            self.settings.av.hdr_ui_dim_120nit,
        )
    }

    pub fn is_pinned(&self) -> bool {
        matches!(self.settings.general.pin_mode, PinMode::Always)
            || (self.settings.general.pin_mode == PinMode::WhilePlaying && self.snapshot.is_playing)
    }

    /// Mutate persisted `Settings` and atomically flush `config.toml`.
    pub fn mutate_settings(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.settings);
        let _ = self.settings.save_atomic(&self.paths.config_toml);
    }

    /// Update `chrome_visible` while tracking when chrome began hiding so offscreen render short-circuiting works smoothly.
    pub fn set_chrome_visible(&mut self, visible: bool) {
        if self.chrome_visible == visible {
            return;
        }
        self.chrome_visible = visible;
        self.chrome_hidden_since = (!visible).then(Instant::now);
    }

    pub fn show_hud(&mut self, msg: impl Into<String>, meter: Option<f32>, warn: bool) {
        let kind = if warn {
            HudKind::Warning
        } else {
            HudKind::Default
        };
        self.show_hud_typed(kind, msg, meter, warn);
    }

    pub fn show_hud_typed(
        &mut self,
        kind: HudKind,
        msg: impl Into<String>,
        meter: Option<f32>,
        warn: bool,
    ) {
        let now = Instant::now();
        // Reuse the active animation seq while the HUD is already on screen so rapid
        // volume/seek/speed updates never re-trigger the 0->1 opacity fade-in and flicker.
        let keep_seq = self
            .status_hud
            .as_ref()
            .is_some_and(|existing| now < existing.fade_out_at);
        if !keep_seq {
            self.hud_seq = self.hud_seq.wrapping_add(1);
        }
        let fade_out_at = now + Duration::from_millis(1250);
        self.status_hud = Some(StatusHudToast {
            seq: self.hud_seq,
            kind,
            message: msg.into(),
            meter_ratio: meter,
            is_warning: warn,
            fade_out_at,
            expires_at: fade_out_at + Duration::from_millis(180),
        });
    }

    pub fn open_child_window(&mut self, kind: ChildWindowKind) {
        self.platform.set_cursor_visible(true);
        self.context_menu_pos = None;
        self.playlist_row_menu = None;
        self.timeline_menu = None;
        self.playlist_loop_menu_open = false;
        self.playlist_filter_menu_open = false;
        self.playlist_more_menu_open = false;
        if let Some(prev) = self.active_popover
            && prev != ActivePopover::Playlist
        {
            self.closing_popover = Some((prev, Instant::now()));
            self.active_popover = None;
        }
        let freshly_opened = self.open_child_windows.insert(kind);
        self.pending_focus_child = Some(kind);
        if freshly_opened {
            match kind {
                ChildWindowKind::Settings => {
                    self.refresh_advanced_caches();
                }
                ChildWindowKind::GoToTime => {
                    self.goto_time_input = format_timecode(self.snapshot.position_sec, false);
                }
                ChildWindowKind::GifSnap => {
                    self.gif_start_sec = self.snapshot.position_sec.max(0.0);
                }
                _ => {}
            }
        }
    }

    pub fn close_child_window(&mut self, kind: ChildWindowKind) -> bool {
        let removed = self.open_child_windows.remove(&kind);
        if self.pending_focus_child == Some(kind) {
            self.pending_focus_child = None;
        }
        self.hovered_scrollbar = None;
        self.active_scrollbar = None;
        self.active_scrollbar_handle = None;
        match kind {
            ChildWindowKind::Settings => {
                self.lang_dropdown_open = false;
                self.recording_hotkey_action = None;
                self.hotkey_conflict_notice = None;
            }
            ChildWindowKind::FolderImport => {
                // Keep `pending_folder_import` intact while the 140ms child-window close fade plays;
                // `sync_child_windows` clears it right after the OS window is removed.
            }
            _ => {}
        }
        removed
    }

    pub fn is_child_window_open(&self, kind: ChildWindowKind) -> bool {
        self.open_child_windows.contains(&kind)
    }

    pub fn toggle_popover(&mut self, target: ActivePopover) {
        self.platform.set_cursor_visible(true);
        if let Some(child_kind) = ChildWindowKind::from_popover(target) {
            self.open_child_window(child_kind);
            return;
        }
        self.context_menu_pos = None;
        self.playlist_row_menu = None;
        self.timeline_menu = None;
        self.playlist_loop_menu_open = false;
        self.playlist_filter_menu_open = false;
        self.playlist_more_menu_open = false;
        let prev = self.active_popover;
        let next = (prev != Some(target)).then_some(target);
        self.popover_sibling_switch = match (prev, next) {
            (Some(a), Some(b)) if a != b => is_bottom_bar_popover(a) && is_bottom_bar_popover(b),
            _ => false,
        };
        if self.popover_sibling_switch {
            self.closing_popover = None;
        } else if let Some(old) = prev {
            self.closing_popover = Some((old, Instant::now()));
        } else if next.is_some_and(is_bottom_bar_popover) {
            // Avoid colliding with a still-fading bottom popover if re-opened within 150ms.
            self.closing_popover = None;
        }
        self.popover_seq = self.popover_seq.wrapping_add(1);
        self.popover_tab_switch_seq = 0;
        self.active_popover = next;
        match self.active_popover {
            Some(ActivePopover::QuickSearch) => {
                self.quick_search_selected_idx = 0;
                self.refresh_quick_search();
            }
            Some(ActivePopover::Playlist) => {
                self.refresh_recent_groups_if_dirty();
            }
            _ => {}
        }
    }

    pub fn handle_escape_hierarchy(&mut self) -> bool {
        if self.recording_hotkey_action.take().is_some() {
            self.hotkey_conflict_notice = None;
            true
        } else if self.dismiss_active_error() {
            true
        } else if self.playlist_row_menu.take().is_some()
            || self.timeline_menu.take().is_some()
            || self.playlist_loop_menu_open
            || self.playlist_filter_menu_open
            || self.playlist_more_menu_open
            || self.mini_loop_menu_open
        {
            self.playlist_loop_menu_open = false;
            self.playlist_filter_menu_open = false;
            self.playlist_more_menu_open = false;
            self.mini_loop_menu_open = false;
            true
        } else if self.active_popover == Some(ActivePopover::Playlist)
            && self.playlist_search_open
        {
            self.set_playlist_search_open(false);
            true
        } else if self.active_popover == Some(ActivePopover::Playlist)
            && (self.playlist_select_mode || !self.playlist_selected.is_empty())
        {
            self.clear_playlist_selection();
            true
        } else if self.context_menu_pos.take().is_some() || self.close_active_popover() {
            true
        } else if !self.open_child_windows.is_empty() {
            let closable: Vec<ChildWindowKind> = self
                .open_child_windows
                .iter()
                .copied()
                .filter(|&k| {
                    !(k == ChildWindowKind::GifSnap && self.gif_exporting)
                        && !(k == ChildWindowKind::ContactSheet && self.contact_sheet_exporting)
                })
                .collect();
            for k in closable {
                self.close_child_window(k);
            }
            true
        } else if self.specs_card_open {
            self.close_specs_card();
            true
        } else {
            false
        }
    }

    pub fn set_playlist_search_open(&mut self, open: bool) {
        if self.playlist_search_open == open {
            return;
        }
        self.playlist_search_open = open;
        self.playlist_search_seq = self.playlist_search_seq.wrapping_add(1);
        if open {
            self.playlist_search_closing_at = None;
        } else {
            self.playlist_filter.query.clear();
            self.playlist_search_closing_at = Some(Instant::now());
        }
    }

    pub fn has_modal_open(&self) -> bool {
        self.active_popover.is_some_and(ActivePopover::is_modal)
            || !self.open_child_windows.is_empty()
    }

    pub fn is_playlist_search_closing(&self) -> bool {
        !self.playlist_search_open
            && self
                .playlist_search_closing_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(165))
    }

    pub fn toggle_assoc_category(&mut self, idx: usize) {
        if idx >= self.assoc_cat_open.len() {
            return;
        }
        let next = !self.assoc_cat_open[idx];
        self.assoc_cat_open[idx] = next;
        self.assoc_cat_seq[idx] = self.assoc_cat_seq[idx].wrapping_add(1);
        self.assoc_cat_closing_at[idx] = if next { None } else { Some(Instant::now()) };
    }

    pub fn is_assoc_cat_closing(&self, idx: usize) -> bool {
        idx < self.assoc_cat_open.len()
            && !self.assoc_cat_open[idx]
            && self.assoc_cat_closing_at[idx]
                .is_some_and(|t| t.elapsed() < Duration::from_millis(180))
    }

    pub fn open_url(&mut self, raw_url: &str) {
        let url = raw_url.trim();
        let is_unc = url.starts_with(r"\\") && url.len() > 4;
        if !url.contains("://") && !is_unc {
            let msg = self.i18n.tr("open_url_invalid").to_string();
            self.show_hud(msg, None, true);
            return;
        }
        self.persist_current_media_progress();
        self.scrub_thumb = None;
        self.scrub_thumb_pending_bucket = None;
        self.scrub_thumb_queued_bucket = None;
        apply_media_switch_reset(&mut self.snapshot, MediaKind::Video, &self.settings);
        self.snapshot.origin = candy_core::state::MediaOrigin::Stream;
        self.eof_handled_for_media = false;
        self.intro_skipped_for_media = false;
        self.loading_latch.set_active(true);

        self.apply_engine_smart_policy();
        let _ = self.engine.set_volume(self.snapshot.volume_percent);
        let _ = self.engine.set_speed(self.snapshot.speed);
        let target = PathBuf::from(url);
        let _ = self.engine.load_media(&target, 0.0);

        let display_name = url
            .rsplit(['/', '\\'])
            .find(|seg| !seg.is_empty())
            .unwrap_or(url)
            .split('?')
            .next()
            .unwrap_or(url)
            .to_string();
        self.snapshot.filename = if display_name.is_empty() {
            url.to_string()
        } else {
            display_name
        };
        self.snapshot.media_path = Some(target);
        self.snapshot.media_kind = MediaKind::Video;
        self.snapshot.is_playing = true;
        self.video_source_size = (0, 0);
        self.window_scale_preset = None;
        self.fit_video_pending = self.settings.general.open_window_behavior
            != candy_core::config::settings::OpenWindowBehavior::KeepWindow;
        self.cached_mediainfo_text = format!("Stream URL: {url}");
        self.format_osd_seq = self.format_osd_seq.wrapping_add(1);
        self.format_osd_until = Some(Instant::now() + Duration::from_millis(4600));
        self.platform.set_keep_screen_awake(true);
        self.show_hud("正在连接流媒体…", None, false);
    }

    pub(crate) fn is_remote_uri_path(path: &std::path::Path) -> bool {
        path.to_string_lossy().contains("://")
    }

    pub(crate) fn report_missing_file(&mut self, path: PathBuf) {
        if self.snapshot.media_path.is_some() && self.snapshot.is_playing {
            let _ = self.engine.set_paused(true);
            self.snapshot.is_playing = false;
            self.platform.set_keep_screen_awake(false);
        }
        self.loading_latch.set_active(false);
        self.refresh_recent_groups_if_dirty();
        self.snapshot.active_error = Some(ErrorRecoveryState {
            kind: ErrorKind::MissingFile,
            title: "找不到该文件".into(),
            display_path: middle_elide_path(&path.to_string_lossy(), 54),
            detail: "文件可能已移动、删除，或外接存储设备已断开。".into(),
            technical_detail: None,
            raw_path: path,
        });
    }

    pub fn open_path(&mut self, path: PathBuf, play_now: bool) {
        if Self::is_remote_uri_path(&path) {
            if play_now {
                self.open_url(&path.to_string_lossy());
            } else {
                self.enqueue_paths(std::slice::from_ref(&path), "");
            }
            return;
        }
        if path.is_dir() {
            self.enqueue_directory(&path, play_now);
            return;
        }
        match classify_path(&path) {
            Some(ExtensionMediaRole::Subtitle) => {
                let _ = self.engine.add_external_subtitle(&path);
                self.show_hud(format!("已挂载字幕 · {}", file_name_str(&path)), None, false);
                return;
            }
            Some(ExtensionMediaRole::Lyrics) => {
                self.current_lyrics = load_lyrics_from_file(&path);
                self.show_hud(format!("已加载歌词 · {}", file_name_str(&path)), None, false);
                return;
            }
            Some(ExtensionMediaRole::Playlist) => {
                if let Ok(entries) = import_playlist_file(&path) {
                    let paths: Vec<PathBuf> =
                        entries.into_iter().map(|e| PathBuf::from(e.path_or_url)).collect();
                    self.enqueue_paths(&paths, "导入列表");
                    if play_now && let Some(first) = paths.first() {
                        self.start_single_media(first.clone());
                    }
                }
                return;
            }
            _ => {}
        }

        if !path.is_file() {
            self.report_missing_file(path);
            return;
        }

        let path_str = path.to_string_lossy();
        let already_in_queue = self.playlist_items.iter().any(|i| i.path == path_str.as_ref());
        if !already_in_queue {
            if self.settings.playback.auto_queue_siblings {
                let siblings = find_sibling_episodes(&path);
                self.enqueue_paths(&siblings, "");
            } else {
                self.enqueue_paths(std::slice::from_ref(&path), "");
            }
        }

        if play_now {
            self.start_single_media(path);
        }
    }

    pub(crate) fn start_single_media(&mut self, path: PathBuf) {
        if Self::is_remote_uri_path(&path) {
            self.open_url(&path.to_string_lossy());
            return;
        }
        if !path.is_file() {
            self.report_missing_file(path);
            return;
        }

        self.persist_current_media_progress();
        self.scrub_thumb = None;
        self.scrub_thumb_pending_bucket = None;
        self.scrub_thumb_queued_bucket = None;
        let next_kind = match classify_path(&path) {
            Some(ExtensionMediaRole::Audio) => MediaKind::Audio,
            _ if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("iso")) =>
            {
                MediaKind::Disc
            }
            _ => MediaKind::Video,
        };

        apply_media_switch_reset(&mut self.snapshot, next_kind, &self.settings);
        self.snapshot.origin = candy_core::state::MediaOrigin::Local;
        self.eof_handled_for_media = false;
        self.intro_skipped_for_media = false;
        if next_kind != MediaKind::Audio || !self.engine.is_live_mpv() {
            self.loading_latch.set_active(true);
        } else {
            self.loading_latch.set_active(false);
        }

        let path_str = path.to_string_lossy().into_owned();
        let start_sec = if self.settings.playback.resume_playback {
            self.history_repo
                .load_media_state(&path_str)
                .ok()
                .flatten()
                .map(|s| s.resume_position_sec)
                .unwrap_or(0.0)
        } else {
            0.0
        };

        if next_kind == MediaKind::Audio {
            let meta = read_audio_metadata(&path);
            let next_cover = resolve_album_cover(&path, Some(&self.cache));
            let fallback_kind = crate::components::media_cover::CoverArtKind::from_path_and_kind(
                &path,
                next_kind,
            );

            // Zero-flicker cover + palette pipeline:
            // 1. Identical external cover path -> reuse pre-decoded RenderImage & backdrop directly.
            // 2. Different cache path with identical image bytes (same album embedded art) -> reuse directly.
            // 3. Different cover -> single-pass decode into Retina BGRA8 RenderImage + palette (zero async blank frame!).
            let next_palette = match &next_cover {
                CoverSource::CachedImage(p) | CoverSource::ExternalImage(p) => {
                    if self.current_cover == next_cover && self.current_cover_image.is_some() {
                        self.current_audio_backdrop_palette
                    } else if let Some((bytes, hash)) =
                        crate::audio_view::backdrop::read_cover_bytes_and_hash(p)
                    {
                        if self.current_cover_hash == Some(hash)
                            && self.current_cover_image.is_some()
                        {
                            self.current_audio_backdrop_palette
                        } else if let Some(decoded) =
                            crate::audio_view::backdrop::decode_cover_art_from_bytes(
                                &bytes,
                                hash,
                                fallback_kind,
                            )
                        {
                            if let Some(old_cover) = self.current_cover_image.take() {
                                self.pending_drop_images.push(old_cover);
                            }
                            self.current_cover_image = Some(decoded.render_image);
                            self.current_cover_hash = Some(decoded.content_hash);
                            Some(decoded.palette)
                        } else {
                            if let Some(old_cover) = self.current_cover_image.take() {
                                self.pending_drop_images.push(old_cover);
                            }
                            self.current_cover_hash = None;
                            Some(crate::audio_view::backdrop::fallback_palette(fallback_kind))
                        }
                    } else {
                        if let Some(old_cover) = self.current_cover_image.take() {
                            self.pending_drop_images.push(old_cover);
                        }
                        self.current_cover_hash = None;
                        Some(crate::audio_view::backdrop::fallback_palette(fallback_kind))
                    }
                }
                CoverSource::VinylVectorFallback => {
                    if let Some(old_cover) = self.current_cover_image.take() {
                        self.pending_drop_images.push(old_cover);
                    }
                    self.current_cover_hash = None;
                    Some(crate::audio_view::backdrop::fallback_palette(fallback_kind))
                }
            };
            self.current_cover = next_cover;

            let palette = next_palette
                .unwrap_or_else(|| crate::audio_view::backdrop::fallback_palette(fallback_kind));
            if self.current_audio_backdrop.is_none()
                || self.current_audio_backdrop_palette != Some(palette)
            {
                if let Some(old_prev) = self.prev_audio_backdrop.take() {
                    self.pending_drop_images.push(old_prev);
                }
                self.prev_audio_backdrop = self.current_audio_backdrop.take();
                self.current_audio_backdrop =
                    Some(crate::audio_view::backdrop::build_backdrop_image(palette));
                self.current_audio_backdrop_palette = Some(palette);
                self.audio_backdrop_seq = self.audio_backdrop_seq.wrapping_add(1);
                self.audio_backdrop_fade_started_at =
                    self.prev_audio_backdrop.as_ref().map(|_| Instant::now());
            }
            self.current_lyrics = find_companion_lyric_file(&path)
                .and_then(|p| load_lyrics_from_file(&p))
                .or_else(|| {
                    meta.as_ref()
                        .and_then(|m| m.embedded_lyrics.as_deref())
                        .map(|raw| parse_lyrics_str(raw, "lrc"))
                });
            self.current_audio_meta = meta;
        } else {
            self.current_audio_meta = None;
            self.current_cover = CoverSource::VinylVectorFallback;
            if let Some(im) = self.current_cover_image.take() {
                self.pending_drop_images.push(im);
            }
            self.current_cover_hash = None;
            if let Some(im) = self.current_audio_backdrop.take() {
                self.pending_drop_images.push(im);
            }
            self.current_audio_backdrop_palette = None;
            if let Some(im) = self.prev_audio_backdrop.take() {
                self.pending_drop_images.push(im);
            }
            self.audio_backdrop_fade_started_at = None;
            self.current_lyrics = None;
            self.snapshot.mini_audio_mode = false;
        }

        self.apply_engine_smart_policy();
        let _ = self.engine.set_volume(self.snapshot.volume_percent);
        let _ = self.engine.set_speed(self.snapshot.speed);
        let _ = self.engine.load_media(&path, start_sec);
        if !self.settings.av.auto_load_sibling_fonts {
            let _ = self.engine.set_property_str("sub-fonts-dir", "");
        }
        if self.settings.av.gyro_stabilization && next_kind == MediaKind::Video {
            let gyro = candy_engine::gyro::probe_gyro_metadata(&path);
            let gyro_label = match gyro {
                candy_engine::gyro::GyroTrackKind::None => None,
                candy_engine::gyro::GyroTrackKind::GoProGpmf => Some("GoPro GPMF"),
                candy_engine::gyro::GyroTrackKind::CameraMotionCamm => Some("CAMM 陀螺仪"),
                candy_engine::gyro::GyroTrackKind::AppleQuickTimeIMU => Some("Apple QuickTime IMU"),
            };
            if let Some(label) = gyro_label {
                self.show_hud(format!("检测到陀螺仪元数据 · {label}"), None, false);
            }
        }
        if next_kind != MediaKind::Audio {
            for sub in find_companion_subtitles(&path) {
                let _ = self.engine.add_external_subtitle(&sub);
            }
        }

        self.snapshot.filename = file_name_str(&path);
        self.snapshot.media_path = Some(path.clone());
        self.snapshot.media_kind = next_kind;
        self.snapshot.is_playing = true;
        self.video_source_size = (0, 0);
        self.window_scale_preset = None;
        self.fit_video_pending = next_kind == MediaKind::Video
            && self.settings.general.open_window_behavior
                != candy_core::config::settings::OpenWindowBehavior::KeepWindow;
        self.cached_mediainfo_text.clear();
        self.sync_from_engine();
        self.format_osd_seq = self.format_osd_seq.wrapping_add(1);
        self.format_osd_until = Some(Instant::now() + Duration::from_millis(4600));
        self.record_history_entry(&path);
        self.platform
            .set_keep_screen_awake(next_kind != MediaKind::Audio);
    }

    /// Lazily inspect and cache the full MediaInfo report only when the user actually views the MediaInfo tab.
    pub fn ensure_mediainfo_loaded(&mut self) {
        if !self.cached_mediainfo_text.is_empty() {
            return;
        }
        let Some(path) = self.snapshot.media_path.as_ref() else {
            return;
        };
        if self.snapshot.origin == candy_core::state::MediaOrigin::Stream
            || Self::is_remote_uri_path(path)
        {
            self.cached_mediainfo_text = format!("Stream URL: {}", path.display());
        } else {
            self.cached_mediainfo_text = inspect_mediainfo_report(path);
        }
    }

    pub fn apply_engine_smart_policy(&mut self) {
        let monitors = self.platform.enumerate_monitors();
        let gpus = self
            .cached_gpus
            .get_or_insert_with(|| self.platform.enumerate_gpus())
            .clone();
        let battery = self.cached_battery.clone();

        // Honor Multi-GPU preference on Windows D3D11 when multiple adapters are present
        if gpus.len() > 1 {
            use candy_core::config::settings::GpuPreference;
            let adapter_name = match self.settings.advanced.gpu_preference {
                GpuPreference::Auto => None,
                GpuPreference::Discrete => gpus.iter().find(|g| g.is_discrete).map(|g| g.name.as_str()),
                GpuPreference::Integrated => gpus.iter().find(|g| !g.is_discrete).map(|g| g.name.as_str()),
            };
            if let Some(name) = adapter_name {
                let _ = self.engine.set_property_str("d3d11-adapter", name);
            } else {
                let _ = self.engine.set_property_str("d3d11-adapter", "");
            }
        }
        let active_mon = resolve_active_monitor(&monitors, self.window_center_px);
        let display_hdr_enabled = active_mon.is_some_and(|m| m.hdr_active);
        self.display_hdr_enabled = display_hdr_enabled;
        let caps = DisplayCapabilities {
            display_hdr_enabled,
            max_luminance_nits: active_mon.and_then(|m| m.max_luminance_nits),
            sdr_white_level_nits: active_mon.and_then(|m| m.sdr_white_level_nits),
            // Only send WASAPI exclusive bitstream SPDIF when user explicitly routes to an HDMI AVR/eARC sink!
            has_avr_passthrough_sink: self.settings.av.hdmi_passthrough
                && self.settings.av.audio_device == "avr-earc",
            is_on_battery: battery.has_battery && !battery.is_charging,
            has_multiple_gpus: gpus.len() > 1,
        };
        let plan = build_smart_policy(
            &self.settings,
            caps,
            self.snapshot.certification.is_hdr_active,
            6,
            self.snapshot.audio_only_mode,
            !self.snapshot.hwdec_active,
            !self.snapshot.hdr_passthrough_active,
            self.snapshot.video_mode,
            self.snapshot.audio_scene,
            self.snapshot.channel_mode,
        );
        let _ = self.engine.apply_policy(&plan);
    }
}

pub fn resolve_active_monitor(
    monitors: &[candy_platform::MonitorDescriptor],
    window_center_px: Option<(i32, i32)>,
) -> Option<&candy_platform::MonitorDescriptor> {
    if let Some((cx, cy)) = window_center_px
        && let Some(mon) = monitors.iter().find(|m| {
            cx >= m.bounds.left
                && cx < m.bounds.right
                && cy >= m.bounds.top
                && cy < m.bounds.bottom
        })
    {
        return Some(mon);
    }
    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
}

pub fn is_bottom_bar_popover(p: ActivePopover) -> bool {
    matches!(
        p,
        ActivePopover::Speed
            | ActivePopover::Video
            | ActivePopover::Audio
            | ActivePopover::Subtitle
            | ActivePopover::Tools
    )
}
