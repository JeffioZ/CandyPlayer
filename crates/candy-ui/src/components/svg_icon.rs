//! Embedded vector SVGs: Candy V3-B Brand Mark, Lucide 1.5px stroke icons, Format Certification badges, and Vinyl fallback.

use gpui::{
    ImageSource, InteractiveElement, IntoElement, Pixels, RenderImage, Rgba, SharedString, Styled,
    img, px, svg, swap_rgba_pa_to_bgra,
};
use image::{Frame, ImageBuffer};
use smallvec::SmallVec;
use std::sync::{Arc, LazyLock};

pub const BRAND_LOGO_V3B: &[u8] = include_bytes!("../../../../assets/icons/logo-dark.svg");

static BRAND_LOGO_RENDER: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(BRAND_LOGO_V3B, 320, 320));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Play,
    Pause,
    Stop,
    Prev,
    Next,
    VolumeOn,
    VolumeMute,
    Sliders,
    Waveform,
    Captions,
    LyricsNote,
    MoreDots,
    Playlist,
    Settings,
    Fullscreen,
    Pin,
    PinOff,
    Plus,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    Search,
    Close,
    Minimize,
    Maximize,
    Restore,
    MiniPlayer,
    ExpandWindow,
    Folder,
    CheckSquare,
    ArrowUp,
    ArrowDown,
    Trash,
    Repeat,
    RepeatOne,
    Shuffle,
    ListOrdered,
    PauseCircle,
    Check,
    FilterSort,
    ViewThumb,
    ViewCompact,
    TabWindow,
    TabPlayCircle,
    TabMonitorAv,
    TabKeyboard,
    TabLink,
    TabCode,
    RotateCcw,
    RotateCw,
    FlipH,
    FlipV,
    Camera,
    GridSheet,
    Copy,
    WarningTriangle,
    FastForward,
    DolbyDoubleD,
    Hdr10Badge,
    DtsBadge,
    HiResWave,
}

impl IconKind {
    pub fn svg_bytes(self) -> &'static [u8] {
        match self {
            Self::Play => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><path d="M6.4 4.2a1 1 0 0 1 1.52-.85l8.4 5.8a1 1 0 0 1 0 1.7l-8.4 5.8a1 1 0 0 1-1.52-.85V4.2z"/></svg>"#,
            Self::Pause => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="5" y="4" width="3.4" height="12" rx="1.1"/><rect x="11.6" y="4" width="3.4" height="12" rx="1.1"/></svg>"#,
            Self::Stop => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="5" y="5" width="10" height="10" rx="2.2"/></svg>"#,
            Self::Prev => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="4" y="4.5" width="2" height="11" rx="0.8"/><path d="M15.2 4.8a.9.9 0 0 0-1.38-.75L7 9.25a.9.9 0 0 0 0 1.5l6.82 5.2a.9.9 0 0 0 1.38-.75V4.8z"/></svg>"#,
            Self::Next => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="14" y="4.5" width="2" height="11" rx="0.8"/><path d="M4.8 4.8a.9.9 0 0 1 1.38-.75L13 9.25a.9.9 0 0 1 0 1.5l-6.82 5.2a.9.9 0 0 1-1.38-.75V4.8z"/></svg>"#,
            Self::VolumeOn => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.8h3l4-3.3v11l-4-3.3h-3z"/><path d="M13.8 7.2a4 4 0 0 1 0 5.6"/><path d="M16 5.2a7 7 0 0 1 0 9.6"/></svg>"#,
            Self::VolumeMute => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.8h3l4-3.3v11l-4-3.3h-3z"/><path d="M13.5 7.5l4 5M17.5 7.5l-4 5"/></svg>"#,
            Self::Sliders => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="3.5" y1="6.5" x2="16.5" y2="6.5"/><circle cx="7.5" cy="6.5" r="1.9"/><line x1="3.5" y1="13.5" x2="16.5" y2="13.5"/><circle cx="12.5" cy="13.5" r="1.9"/></svg>"#,
            Self::Waveform => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 11v-2M7 14V6M10 16V4M13 13V7M16 11v-2"/></svg>"#,
            Self::Captions => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3.8" width="16" height="12.4" rx="2.5"/><line x1="5.2" y1="8.8" x2="12.2" y2="8.8"/><line x1="5.2" y1="12.4" x2="14.8" y2="12.4"/></svg>"#,
            Self::LyricsNote => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M8 14.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0zm0 0V5.5l8-1.5v8.5m0 0a2 2 0 1 1-4 0 2 2 0 0 1 4 0z"/></svg>"#,
            Self::MoreDots => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><circle cx="4.5" cy="10" r="1.4"/><circle cx="10" cy="10" r="1.4"/><circle cx="15.5" cy="10" r="1.4"/></svg>"#,
            Self::Playlist => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="3.5" y1="5.5" x2="16.5" y2="5.5"/><line x1="3.5" y1="10" x2="12" y2="10"/><line x1="3.5" y1="14.5" x2="10" y2="14.5"/><path d="M13.5 11.5l3.5 2.2-3.5 2.2v-4.4z" fill="currentColor" stroke="none"/></svg>"#,
            Self::Settings => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>"#,
            Self::Fullscreen => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.5v-4h4M16.5 7.5v-4h-4M3.5 12.5v4h4M16.5 12.5v4h-4"/></svg>"#,
            Self::Pin => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5l4 4-4.5 4.5-.8 3.2-2.7-2.7-4 4 4-4-2.7-2.7 3.2-.8 3.5-5.5z"/></svg>"#,
            Self::PinOff => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5l4 4-4.5 4.5-.8 3.2-2.7-2.7-4 4 4-4-2.7-2.7 3.2-.8 3.5-5.5z"/><line x1="3.5" y1="3.5" x2="16.5" y2="16.5"/></svg>"#,
            Self::Plus => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M9 3.5v11M3.5 9h11"/></svg>"#,
            Self::ChevronDown => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>"#,
            Self::ChevronUp => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 10l4-4 4 4"/></svg>"#,
            Self::ChevronLeft => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 4L6 8l4 4"/></svg>"#,
            Self::Search => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><circle cx="9" cy="9" r="5"/><line x1="13" y1="13" x2="16.5" y2="16.5"/></svg>"#,
            Self::Close => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>"#,
            Self::Minimize => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"><line x1="2" y1="6" x2="10" y2="6"/></svg>"#,
            Self::Maximize => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1"/></svg>"#,
            Self::Restore => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2"><rect x="2" y="3.5" width="6.5" height="6.5" rx="1"/><path d="M3.8 3.5V2.5a1 1 0 0 1 1-1H9.5a1 1 0 0 1 1 1V7.2a1 1 0 0 1-1 1H8.5"/></svg>"#,
            Self::MiniPlayer => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="4" width="15" height="12" rx="2.2"/><rect x="10" y="9.5" width="5.5" height="4" rx="1" fill="currentColor" stroke="none"/></svg>"#,
            Self::ExpandWindow => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5h4v4M16.5 3.5L11 9M7.5 16.5h-4v-4M3.5 16.5L9 11"/></svg>"#,
            Self::Folder => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M2.5 5.5A1.5 1.5 0 0 1 4 4h4l1.8 2H16a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 16 16H4a1.5 1.5 0 0 1-1.5-1.5v-9z"/></svg>"#,
            Self::CheckSquare => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="3.5" width="13" height="13" rx="2.5"/><path d="M7 10.2l2.1 2.1 4.1-4.3"/></svg>"#,
            Self::ArrowUp => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 12.5V3.5M4.2 7.2L8 3.4l3.8 3.8"/></svg>"#,
            Self::ArrowDown => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3.5v9M4.2 8.8L8 12.6l3.8-3.8"/></svg>"#,
            Self::Trash => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 5.5h13M7.5 5.5V4a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1.5M5.5 5.5l.8 10.5a1.5 1.5 0 0 0 1.5 1.4h4.4a1.5 1.5 0 0 0 1.5-1.4l.8-10.5"/></svg>"#,
            Self::Repeat => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 3.5L17 6.2 14.2 9"/><path d="M3.2 9.8V8.4a2.2 2.2 0 0 1 2.2-2.2H17"/><path d="M5.8 16.5L3 13.8 5.8 11"/><path d="M16.8 10.2v1.4a2.2 2.2 0 0 1-2.2 2.2H3"/></svg>"#,
            Self::RepeatOne => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 2.4L17 4.8 14.2 7.2"/><path d="M3.2 8.4V7a2.2 2.2 0 0 1 2.2-2.2H17"/><path d="M5.8 17.6L3 15.2 5.8 12.8"/><path d="M16.8 11.6V13a2.2 2.2 0 0 1-2.2 2.2H3"/><path d="M10.4 7.8v4.4M9.1 8.9l1.3-1.1" stroke-width="1.5"/></svg>"#,
            Self::Shuffle => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 3.8H17v2.8M14.2 16.2H17v-2.8"/><path d="M3 5.8h2.4c1.5 0 2.6.9 3.5 2.2l2.2 3.2c.9 1.3 2 2.2 3.5 2.2H17"/><path d="M17 5.8h-2.4c-1.5 0-2.6.9-3.5 2.2l-.4.6M3 14.2h2.4c1.5 0 2.6-.9 3.5-2.2l.4-.6"/></svg>"#,
            Self::ListOrdered => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><line x1="3.2" y1="5.5" x2="12.5" y2="5.5"/><line x1="3.2" y1="10" x2="10.2" y2="10"/><line x1="3.2" y1="14.5" x2="12.5" y2="14.5"/><path d="M13.6 7.4L16.8 10l-3.2 2.6"/></svg>"#,
            Self::PauseCircle => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="7.2"/><line x1="8" y1="7" x2="8" y2="13"/><line x1="12" y1="7" x2="12" y2="13"/></svg>"#,
            Self::Check => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 8.2l3 3 6-6.2"/></svg>"#,
            Self::FilterSort => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 15.5v-11M3.8 7.5l3-3 3 3"/><path d="M13.2 4.5v11M10.2 12.5l3 3 3-3"/></svg>"#,
            Self::ViewThumb => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="5.8" height="5.8" rx="1.4"/><rect x="11.2" y="3" width="5.8" height="5.8" rx="1.4"/><rect x="3" y="11.2" width="5.8" height="5.8" rx="1.4"/><rect x="11.2" y="11.2" width="5.8" height="5.8" rx="1.4"/></svg>"#,
            Self::ViewCompact => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><line x1="3.5" y1="6" x2="16.5" y2="6"/><line x1="3.5" y1="10" x2="16.5" y2="10"/><line x1="3.5" y1="14" x2="16.5" y2="14"/></svg>"#,
            Self::TabWindow => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2.5" y="3" width="13" height="12" rx="2.5"/><line x1="2.5" y1="7" x2="15.5" y2="7"/></svg>"#,
            Self::TabPlayCircle => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="9" r="6.5"/><path d="M7.5 6.5l4 2.5-4 2.5v-5z"/></svg>"#,
            Self::TabMonitorAv => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2" y="3.5" width="14" height="11" rx="2"/><circle cx="9" cy="9" r="2.2"/></svg>"#,
            Self::TabKeyboard => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2" y="4.2" width="14" height="9.6" rx="2"/><line x1="4.8" y1="7.8" x2="7.2" y2="7.8"/><line x1="10.8" y1="7.8" x2="13.2" y2="7.8"/><line x1="5.5" y1="11" x2="12.5" y2="11"/></svg>"#,
            Self::TabLink => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 10.5l3-3"/><path d="M9.8 6.2l1.4-1.4a2.4 2.4 0 1 1 3.4 3.4l-1.4 1.4"/><path d="M8.2 11.8l-1.4 1.4a2.4 2.4 0 1 1-3.4-3.4l1.4-1.4"/></svg>"#,
            Self::TabCode => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6 6L3 9l3 3M12 6l3 3-3 3M10 4l-2 10"/></svg>"#,
            Self::RotateCcw => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>"#,
            Self::RotateCw => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/></svg>"#,
            Self::FlipH => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m3.5 7 5 5-5 5V7"/><path d="m20.5 7-5 5 5 5V7"/><path d="M12 4v3M12 10.5v3M12 17v3"/></svg>"#,
            Self::FlipV => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m17 3.5-5 5-5-5h10"/><path d="m17 20.5-5-5-5 5h10"/><path d="M4 12h3M10.5 12h3M17 12h3"/></svg>"#,
            Self::Camera => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h2l1.2-1.8h4.6L13.5 5h2A1.5 1.5 0 0 1 17 6.5v8a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5v-8z"/><circle cx="10" cy="10.5" r="2.8"/></svg>"#,
            Self::GridSheet => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3.5" width="14" height="13" rx="2"/><line x1="3" y1="10" x2="17" y2="10"/><line x1="10" y1="3.5" x2="10" y2="16.5"/></svg>"#,
            Self::Copy => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="7" width="9.5" height="9.5" rx="1.8"/><path d="M4.5 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3h7a1.5 1.5 0 0 1 1.5 1.5v.5"/></svg>"#,
            Self::WarningTriangle => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.2L2.4 16.5h15.2L10 3.2z"/><line x1="10" y1="8.2" x2="10" y2="11.8"/><circle cx="10" cy="14.3" r="0.8" fill="currentColor" stroke="none"/></svg>"#,
            Self::FastForward => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><path d="M2 3.5l5.5 4.5L2 12.5v-9zm6.5 0L14 8l-5.5 4.5v-9z"/></svg>"#,
            Self::DolbyDoubleD => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 20" fill="currentColor"><path d="M2 2h6.8c4.6 0 7.2 3.1 7.2 8s-2.6 8-7.2 8H2V2zm3.2 3v10h3.4c2.6 0 4.1-1.9 4.1-5s-1.5-5-4.1-5H5.2z"/><path d="M30 2h-6.8c-4.6 0-7.2 3.1-7.2 8s2.6 8 7.2 8H30V2zm-3.2 3v10h-3.4c-2.6 0-4.1-1.9-4.1-5s1.5-5 4.1-5h3.4z"/></svg>"#,
            Self::Hdr10Badge => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 34 20" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="1" y="2.5" width="32" height="15" rx="3.5"/><path d="M6 13V7M10 13V7M6 10h4M14 13V7h2.2a2.1 2.1 0 0 1 0 4.2H14M21 7v6M26.5 7a2.5 3 0 1 0 0 6 2.5 3 0 1 0 0-6z" stroke-linecap="round"/></svg>"#,
            Self::DtsBadge => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><rect x="1.5" y="2.5" width="25" height="15" rx="3.5"/><path d="M6.5 13V7h2a2.5 3 0 0 1 0 6h-2M13.5 7v6M11.8 7h3.4"/></svg>"#,
            Self::HiResWave => br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3 12v-4M7 15V5M11 17V3M15 14V6M19 12v-4"/></svg>"#,
        }
    }
}

pub fn icon_svg_bytes(kind: IconKind) -> &'static [u8] {
    kind.svg_bytes()
}

pub fn render_icon(kind: IconKind, size_px: f32, color: Rgba) -> impl IntoElement {
    svg()
        .data(kind.svg_bytes())
        .size(Pixels::from(size_px))
        .text_color(color)
}

/// Renders an SVG icon with explicit resting color and group-hover highlight color.
/// (In GPUI, `svg()` reads `style.text.color` directly rather than inheriting parent `div` text color.)
pub fn render_icon_hoverable(
    kind: IconKind,
    size_px: f32,
    color: Rgba,
    hover_color: Option<Rgba>,
    group_name: impl Into<SharedString>,
) -> impl IntoElement {
    let el = svg()
        .data(kind.svg_bytes())
        .size(Pixels::from(size_px))
        .text_color(color);
    if let Some(hc) = hover_color {
        el.group_hover(group_name, move |s| s.text_color(hc))
    } else {
        el
    }
}

pub fn render_brand_logo(size_px: f32) -> impl IntoElement {
    img(ImageSource::Render(Arc::clone(&BRAND_LOGO_RENDER))).size(px(size_px))
}

/// Rasterize a full-color multi-gradient SVG (zero system fontdb scan) into a cached `gpui::RenderImage`.
pub fn rasterize_color_svg(svg_bytes: &[u8], width_px: u32, height_px: u32) -> Arc<RenderImage> {
    let w = width_px.max(1);
    let h = height_px.max(1);
    let opts = usvg::Options::default();
    if let Ok(tree) = usvg::Tree::from_data(svg_bytes, &opts)
        && let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h)
    {
        let sz = tree.size();
        if sz.width() > 0.0 && sz.height() > 0.0 {
            let tx =
                tiny_skia::Transform::from_scale(w as f32 / sz.width(), h as f32 / sz.height());
            resvg::render(&tree, tx, &mut pixmap.as_mut());
        }
        let mut raw = pixmap.take();
        for px_rgba in raw.as_chunks_mut::<4>().0 {
            swap_rgba_pa_to_bgra(px_rgba);
        }
        if let Some(buf) = ImageBuffer::from_raw(w, h, raw) {
            return Arc::new(RenderImage::new(SmallVec::from_const([Frame::new(buf)])));
        }
    }
    let fallback = ImageBuffer::from_pixel(1, 1, image::Rgba([0, 0, 0, 0]));
    Arc::new(RenderImage::new(SmallVec::from_const([Frame::new(
        fallback,
    )])))
}
