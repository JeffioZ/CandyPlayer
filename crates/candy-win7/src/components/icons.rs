//! 1:1 Embedded vector SVG icon catalog (all 62 CandyPlayer Lucide icons + V3-B Brand Mark)
//! rasterized via `usvg`/`resvg`/`tiny-skia` into a cached white alpha `IconAtlas` for razor-sharp
//! HiDPI OpenGL rendering with arbitrary `Color32` tinting in `egui`.

#![allow(dead_code)]

use crate::theme::tokens::{RADIUS_PILL, RADIUS_SM, ThemeTokens};
use egui::{
    Color32, ColorImage, CornerRadius, Pos2, Rect, Response, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2,
};
use std::collections::HashMap;

pub const BRAND_LOGO_V3B: &[u8] = include_bytes!("../../../../assets/icons/logo-dark.svg");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    pub fn svg_str(self) -> &'static str {
        match self {
            Self::Play => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><path d="M6.4 4.2a1 1 0 0 1 1.52-.85l8.4 5.8a1 1 0 0 1 0 1.7l-8.4 5.8a1 1 0 0 1-1.52-.85V4.2z"/></svg>"#,
            Self::Pause => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="5" y="4" width="3.4" height="12" rx="1.1"/><rect x="11.6" y="4" width="3.4" height="12" rx="1.1"/></svg>"#,
            Self::Stop => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="5" y="5" width="10" height="10" rx="2.2"/></svg>"#,
            Self::Prev => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="4" y="4.5" width="2" height="11" rx="0.8"/><path d="M15.2 4.8a.9.9 0 0 0-1.38-.75L7 9.25a.9.9 0 0 0 0 1.5l6.82 5.2a.9.9 0 0 0 1.38-.75V4.8z"/></svg>"#,
            Self::Next => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><rect x="14" y="4.5" width="2" height="11" rx="0.8"/><path d="M4.8 4.8a.9.9 0 0 1 1.38-.75L13 9.25a.9.9 0 0 1 0 1.5l-6.82 5.2a.9.9 0 0 1-1.38-.75V4.8z"/></svg>"#,
            Self::VolumeOn => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.8h3l4-3.3v11l-4-3.3h-3z"/><path d="M13.8 7.2a4 4 0 0 1 0 5.6"/><path d="M16 5.2a7 7 0 0 1 0 9.6"/></svg>"#,
            Self::VolumeMute => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.8h3l4-3.3v11l-4-3.3h-3z"/><path d="M13.5 7.5l4 5M17.5 7.5l-4 5"/></svg>"#,
            Self::Sliders => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="3.5" y1="6.5" x2="16.5" y2="6.5"/><circle cx="7.5" cy="6.5" r="1.9"/><line x1="3.5" y1="13.5" x2="16.5" y2="13.5"/><circle cx="12.5" cy="13.5" r="1.9"/></svg>"#,
            Self::Waveform => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 11v-2M7 14V6M10 16V4M13 13V7M16 11v-2"/></svg>"#,
            Self::Captions => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3.8" width="16" height="12.4" rx="2.5"/><line x1="5.2" y1="8.8" x2="12.2" y2="8.8"/><line x1="5.2" y1="12.4" x2="14.8" y2="12.4"/></svg>"#,
            Self::LyricsNote => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M8 14.5a2 2 0 1 1-4 0 2 2 0 0 1 4 0zm0 0V5.5l8-1.5v8.5m0 0a2 2 0 1 1-4 0 2 2 0 0 1 4 0z"/></svg>"#,
            Self::MoreDots => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor"><circle cx="4.5" cy="10" r="1.4"/><circle cx="10" cy="10" r="1.4"/><circle cx="15.5" cy="10" r="1.4"/></svg>"#,
            Self::Playlist => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><line x1="3.5" y1="5.5" x2="16.5" y2="5.5"/><line x1="3.5" y1="10" x2="12" y2="10"/><line x1="3.5" y1="14.5" x2="10" y2="14.5"/><path d="M13.5 11.5l3.5 2.2-3.5 2.2v-4.4z" fill="currentColor" stroke="none"/></svg>"#,
            Self::Settings => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>"#,
            Self::Fullscreen => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.5v-4h4M16.5 7.5v-4h-4M3.5 12.5v4h4M16.5 12.5v4h-4"/></svg>"#,
            Self::Pin => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5l4 4-4.5 4.5-.8 3.2-2.7-2.7-4 4 4-4-2.7-2.7 3.2-.8 3.5-5.5z"/></svg>"#,
            Self::PinOff => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5l4 4-4.5 4.5-.8 3.2-2.7-2.7-4 4 4-4-2.7-2.7 3.2-.8 3.5-5.5z"/><line x1="3.5" y1="3.5" x2="16.5" y2="16.5"/></svg>"#,
            Self::Plus => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><path d="M9 3.5v11M3.5 9h11"/></svg>"#,
            Self::ChevronDown => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>"#,
            Self::ChevronUp => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 10l4-4 4 4"/></svg>"#,
            Self::ChevronLeft => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 4L6 8l4 4"/></svg>"#,
            Self::Search => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><circle cx="9" cy="9" r="5"/><line x1="13" y1="13" x2="16.5" y2="16.5"/></svg>"#,
            Self::Close => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>"#,
            Self::Minimize => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"><line x1="2" y1="6" x2="10" y2="6"/></svg>"#,
            Self::Maximize => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2"><rect x="2.2" y="2.2" width="7.6" height="7.6" rx="1"/></svg>"#,
            Self::Restore => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2"><rect x="2" y="3.5" width="6.5" height="6.5" rx="1"/><path d="M3.8 3.5V2.5a1 1 0 0 1 1-1H9.5a1 1 0 0 1 1 1V7.2a1 1 0 0 1-1 1H8.5"/></svg>"#,
            Self::MiniPlayer => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="4" width="15" height="12" rx="2.2"/><rect x="10" y="9.5" width="5.5" height="4" rx="1" fill="currentColor" stroke="none"/></svg>"#,
            Self::ExpandWindow => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 3.5h4v4M16.5 3.5L11 9M7.5 16.5h-4v-4M3.5 16.5L9 11"/></svg>"#,
            Self::Folder => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M2.5 5.5A1.5 1.5 0 0 1 4 4h4l1.8 2H16a1.5 1.5 0 0 1 1.5 1.5v7A1.5 1.5 0 0 1 16 16H4a1.5 1.5 0 0 1-1.5-1.5v-9z"/></svg>"#,
            Self::CheckSquare => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="3.5" width="13" height="13" rx="2.5"/><path d="M7 10.2l2.1 2.1 4.1-4.3"/></svg>"#,
            Self::ArrowUp => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 12.5V3.5M4.2 7.2L8 3.4l3.8 3.8"/></svg>"#,
            Self::ArrowDown => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3.5v9M4.2 8.8L8 12.6l3.8-3.8"/></svg>"#,
            Self::Trash => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 5.5h13M7.5 5.5V4a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1.5M5.5 5.5l.8 10.5a1.5 1.5 0 0 0 1.5 1.4h4.4a1.5 1.5 0 0 0 1.5-1.4l.8-10.5"/></svg>"#,
            Self::Repeat => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 3.5L17 6.2 14.2 9"/><path d="M3.2 9.8V8.4a2.2 2.2 0 0 1 2.2-2.2H17"/><path d="M5.8 16.5L3 13.8 5.8 11"/><path d="M16.8 10.2v1.4a2.2 2.2 0 0 1-2.2 2.2H3"/></svg>"#,
            Self::RepeatOne => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 2.4L17 4.8 14.2 7.2"/><path d="M3.2 8.4V7a2.2 2.2 0 0 1 2.2-2.2H17"/><path d="M5.8 17.6L3 15.2 5.8 12.8"/><path d="M16.8 11.6V13a2.2 2.2 0 0 1-2.2 2.2H3"/><path d="M10.4 7.8v4.4M9.1 8.9l1.3-1.1" stroke-width="1.5"/></svg>"#,
            Self::Shuffle => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M14.2 3.8H17v2.8M14.2 16.2H17v-2.8"/><path d="M3 5.8h2.4c1.5 0 2.6.9 3.5 2.2l2.2 3.2c.9 1.3 2 2.2 3.5 2.2H17"/><path d="M17 5.8h-2.4c-1.5 0-2.6.9-3.5 2.2l-.4.6M3 14.2h2.4c1.5 0 2.6-.9 3.5-2.2l.4-.6"/></svg>"#,
            Self::ListOrdered => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><line x1="3.2" y1="5.5" x2="12.5" y2="5.5"/><line x1="3.2" y1="10" x2="10.2" y2="10"/><line x1="3.2" y1="14.5" x2="12.5" y2="14.5"/><path d="M13.6 7.4L16.8 10l-3.2 2.6"/></svg>"#,
            Self::PauseCircle => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="7.2"/><line x1="8" y1="7" x2="8" y2="13"/><line x1="12" y1="7" x2="12" y2="13"/></svg>"#,
            Self::Check => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 8.2l3 3 6-6.2"/></svg>"#,
            Self::FilterSort => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="M6.8 15.5v-11M3.8 7.5l3-3 3 3"/><path d="M13.2 4.5v11M10.2 12.5l3 3 3-3"/></svg>"#,
            Self::ViewThumb => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="5.8" height="5.8" rx="1.4"/><rect x="11.2" y="3" width="5.8" height="5.8" rx="1.4"/><rect x="3" y="11.2" width="5.8" height="5.8" rx="1.4"/><rect x="11.2" y="11.2" width="5.8" height="5.8" rx="1.4"/></svg>"#,
            Self::ViewCompact => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><line x1="3.5" y1="6" x2="16.5" y2="6"/><line x1="3.5" y1="10" x2="16.5" y2="10"/><line x1="3.5" y1="14" x2="16.5" y2="14"/></svg>"#,
            Self::TabWindow => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2.5" y="3" width="13" height="12" rx="2.5"/><line x1="2.5" y1="7" x2="15.5" y2="7"/></svg>"#,
            Self::TabPlayCircle => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="9" cy="9" r="6.5"/><path d="M7.5 6.5l4 2.5-4 2.5v-5z"/></svg>"#,
            Self::TabMonitorAv => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2" y="3.5" width="14" height="11" rx="2"/><circle cx="9" cy="9" r="2.2"/></svg>"#,
            Self::TabKeyboard => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><rect x="2" y="4.2" width="14" height="9.6" rx="2"/><line x1="4.8" y1="7.8" x2="7.2" y2="7.8"/><line x1="10.8" y1="7.8" x2="13.2" y2="7.8"/><line x1="5.5" y1="11" x2="12.5" y2="11"/></svg>"#,
            Self::TabLink => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 10.5l3-3"/><path d="M9.8 6.2l1.4-1.4a2.4 2.4 0 1 1 3.4 3.4l-1.4 1.4"/><path d="M8.2 11.8l-1.4 1.4a2.4 2.4 0 1 1-3.4-3.4l1.4-1.4"/></svg>"#,
            Self::TabCode => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6 6L3 9l3 3M12 6l3 3-3 3M10 4l-2 10"/></svg>"#,
            Self::RotateCcw => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>"#,
            Self::RotateCw => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/></svg>"#,
            Self::FlipH => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m3.5 7 5 5-5 5V7"/><path d="m20.5 7-5 5 5 5V7"/><path d="M12 4v3M12 10.5v3M12 17v3"/></svg>"#,
            Self::FlipV => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m17 3.5-5 5-5-5h10"/><path d="m17 20.5-5-5-5 5h10"/><path d="M4 12h3M10.5 12h3M17 12h3"/></svg>"#,
            Self::Camera => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h2l1.2-1.8h4.6L13.5 5h2A1.5 1.5 0 0 1 17 6.5v8a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5v-8z"/><circle cx="10" cy="10.5" r="2.8"/></svg>"#,
            Self::GridSheet => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3.5" width="14" height="13" rx="2"/><line x1="3" y1="10" x2="17" y2="10"/><line x1="10" y1="3.5" x2="10" y2="16.5"/></svg>"#,
            Self::Copy => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="7" y="7" width="9.5" height="9.5" rx="1.8"/><path d="M4.5 13H4a1.5 1.5 0 0 1-1.5-1.5v-7A1.5 1.5 0 0 1 4 3h7a1.5 1.5 0 0 1 1.5 1.5v.5"/></svg>"#,
            Self::WarningTriangle => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.2L2.4 16.5h15.2L10 3.2z"/><line x1="10" y1="8.2" x2="10" y2="11.8"/><circle cx="10" cy="14.3" r="0.8" fill="currentColor" stroke="none"/></svg>"#,
            Self::FastForward => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor"><path d="M2 3.5l5.5 4.5L2 12.5v-9zm6.5 0L14 8l-5.5 4.5v-9z"/></svg>"#,
            Self::DolbyDoubleD => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 20" fill="currentColor"><path d="M2 2h6.8c4.6 0 7.2 3.1 7.2 8s-2.6 8-7.2 8H2V2zm3.2 3v10h3.4c2.6 0 4.1-1.9 4.1-5s-1.5-5-4.1-5H5.2z"/><path d="M30 2h-6.8c-4.6 0-7.2 3.1-7.2 8s2.6 8 7.2 8H30V2zm-3.2 3v10h-3.4c-2.6 0-4.1-1.9-4.1-5s1.5-5 4.1-5h3.4z"/></svg>"#,
            Self::Hdr10Badge => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 34 20" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="1" y="2.5" width="32" height="15" rx="3.5"/><path d="M6 13V7M10 13V7M6 10h4M14 13V7h2.2a2.1 2.1 0 0 1 0 4.2H14M21 7v6M26.5 7a2.5 3 0 1 0 0 6 2.5 3 0 1 0 0-6z" stroke-linecap="round"/></svg>"#,
            Self::DtsBadge => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><rect x="1.5" y="2.5" width="25" height="15" rx="3.5"/><path d="M6.5 13V7h2a2.5 3 0 0 1 0 6h-2M13.5 7v6M11.8 7h3.4"/></svg>"#,
            Self::HiResWave => r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M3 12v-4M7 15V5M11 17V3M15 14V6M19 12v-4"/></svg>"#,
        }
    }

    pub fn aspect_ratio(self) -> f32 {
        match self {
            Self::DolbyDoubleD => 32.0 / 20.0,
            Self::Hdr10Badge => 34.0 / 20.0,
            Self::DtsBadge => 28.0 / 20.0,
            Self::HiResWave => 24.0 / 20.0,
            _ => 1.0,
        }
    }
}

/// Rasterize an arbitrary SVG (full-color or monochrome) into a premultiplied `egui::ColorImage`.
pub fn rasterize_svg_color_image(svg_bytes: &[u8], width_px: u32, height_px: u32) -> ColorImage {
    let w = width_px.max(1);
    let h = height_px.max(1);
    let opts = usvg::Options::default();
    if let Ok(tree) = usvg::Tree::from_data(svg_bytes, &opts)
        && let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h)
    {
        let sz = tree.size();
        if sz.width() > 0.0 && sz.height() > 0.0 {
            let tx = tiny_skia::Transform::from_scale(w as f32 / sz.width(), h as f32 / sz.height());
            resvg::render(&tree, tx, &mut pixmap.as_mut());
        }
        return ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data());
    }
    ColorImage::filled([1, 1], Color32::TRANSPARENT)
}

/// Build a `winit::window::Icon` directly from `assets/icons/logo-dark.svg`.
pub fn build_winit_window_icon() -> Option<winit::window::Icon> {
    let img = rasterize_svg_color_image(BRAND_LOGO_V3B, 64, 64);
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for c in img.pixels() {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        rgba.extend_from_slice(&[r, g, b, a]);
    }
    winit::window::Icon::from_rgba(rgba, 64, 64).ok()
}

/// Lazy GPU texture cache for all 62 monochrome SVG icons (rasterized in crisp `#FFFFFF` @ 48px
/// so `egui` tints them cleanly at zero per-frame CPU cost) plus the full-color Brand Logo.
#[derive(Default)]
pub struct IconAtlas {
    icons: HashMap<IconKind, TextureHandle>,
    brand_logo: Option<TextureHandle>,
}

impl IconAtlas {
    pub fn clear(&mut self) {
        self.icons.clear();
        self.brand_logo = None;
    }

    pub fn get_icon(&mut self, ctx: &egui::Context, kind: IconKind) -> &TextureHandle {
        self.icons.entry(kind).or_insert_with(|| {
            let white_svg = kind.svg_str().replace("currentColor", "#FFFFFF");
            let h = 48u32;
            let w = ((h as f32) * kind.aspect_ratio()).round().max(1.0) as u32;
            let img = rasterize_svg_color_image(white_svg.as_bytes(), w, h);
            ctx.load_texture(format!("candy_icon_{kind:?}"), img, TextureOptions::LINEAR)
        })
    }

    pub fn brand_logo(&mut self, ctx: &egui::Context) -> &TextureHandle {
        self.brand_logo.get_or_insert_with(|| {
            let img = rasterize_svg_color_image(BRAND_LOGO_V3B, 256, 256);
            ctx.load_texture("candy_brand_logo_v3b", img, TextureOptions::LINEAR)
        })
    }
}

/// Paint a crisp SVG icon centered inside `rect` with exact `icon_height` and `tint`.
pub fn paint_icon_in_rect(
    ui: &Ui,
    atlas: &mut IconAtlas,
    kind: IconKind,
    rect: Rect,
    icon_height: f32,
    tint: Color32,
) {
    let tex = atlas.get_icon(ui.ctx(), kind);
    let size = Vec2::new(icon_height * kind.aspect_ratio(), icon_height);
    let icon_rect = Rect::from_center_size(rect.center(), size);
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    ui.painter().image(tex.id(), icon_rect, uv, tint);
}

/// 1:1 GPUI-equivalent square icon button (`30px` or `32px`) with borderless hover/active,
/// pressed-inset border, and `0.32` disabled alpha (`candy-ui/src/components/button.rs:182-236`).
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    kind: IconKind,
    box_px: f32,
    icon_px: f32,
    tokens: &ThemeTokens,
    active: bool,
    disabled: bool,
) -> Response {
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_px), sense);
    let hovered = !disabled && resp.hovered();
    let pressed = !disabled && resp.is_pointer_button_down_on();

    let (bg, border, fg) = if disabled {
        (
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            tokens.fg_icon.gamma_multiply(0.32),
        )
    } else if pressed {
        (
            tokens.icon_pressed,
            tokens.border_control_pressed,
            if active {
                tokens.accent_primary_hover
            } else {
                tokens.fg_icon_hover
            },
        )
    } else if active {
        (
            if hovered {
                tokens.icon_hover
            } else {
                tokens.pin_active_bg
            },
            Color32::TRANSPARENT,
            tokens.accent_primary_hover,
        )
    } else if hovered {
        (tokens.icon_hover, Color32::TRANSPARENT, tokens.fg_icon_hover)
    } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, tokens.fg_icon)
    };

    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    }
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS_SM),
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect = if pressed {
        rect.translate(Vec2::new(0.0, 1.5))
    } else {
        rect
    };
    paint_icon_in_rect(ui, atlas, kind, icon_rect, icon_px, fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 1:1 GPUI-equivalent `34×34` circular Candy Blue primary play/pause anchor button.
pub fn primary_play_button(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    is_playing: bool,
    tokens: &ThemeTokens,
) -> Response {
    primary_play_button_sized(ui, atlas, is_playing, 34.0, 15.0, tokens)
}

/// Circular Candy Blue primary play/pause button with explicit diameter & icon size (`28px` in Mini Bar).
pub fn primary_play_button_sized(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    is_playing: bool,
    diameter: f32,
    icon_px: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let fill = if pressed {
        tokens.accent_primary_active
    } else if hovered {
        tokens.accent_primary_hover
    } else {
        tokens.accent_primary
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_PILL), fill);
    let icon_rect = if pressed {
        rect.translate(Vec2::new(0.0, 1.5))
    } else {
        rect
    };
    let kind = if is_playing {
        IconKind::Pause
    } else {
        IconKind::Play
    };
    paint_icon_in_rect(ui, atlas, kind, icon_rect, icon_px, tokens.fg_inverse);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// 1:1 GPUI-equivalent Windows caption button (`30×30`, `r: 8`, `11px` Min/Max/Restore, `12px` Close).
pub fn window_caption_button(
    ui: &mut Ui,
    atlas: &mut IconAtlas,
    kind: IconKind,
    is_close: bool,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let (bg, border, fg) = if is_close {
        if pressed {
            (tokens.danger_surface_active, Color32::TRANSPARENT, tokens.fg_icon_hover)
        } else if hovered {
            (tokens.danger_surface, Color32::TRANSPARENT, tokens.fg_icon_hover)
        } else {
            (Color32::TRANSPARENT, Color32::TRANSPARENT, tokens.fg_icon)
        }
    } else if pressed {
        (tokens.icon_pressed, tokens.border_control_pressed, tokens.fg_icon_hover)
    } else if hovered {
        (tokens.icon_hover, Color32::TRANSPARENT, tokens.fg_icon_hover)
    } else {
        (Color32::TRANSPARENT, Color32::TRANSPARENT, tokens.fg_icon)
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_SM), bg);
    }
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS_SM),
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
    }
    let icon_px = if is_close { 12.0 } else { 11.0 };
    let icon_rect = if pressed {
        rect.translate(Vec2::new(0.0, 1.5))
    } else {
        rect
    };
    paint_icon_in_rect(ui, atlas, kind, icon_rect, icon_px, fg);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Subtle keyboard shortcut pill (`Space`, `Ctrl+U`, `Tab`, `Esc`) matching GPUI `kbd_badge`
/// (`h = 19px`, `min_w = 19px`, `r = 4px`, `tokens.pill_track`, optical ink vertical centering).
#[allow(dead_code)]
pub fn kbd_badge(ui: &mut Ui, shortcut: &str, tokens: &ThemeTokens) {
    let _ = crate::components::widgets::kbd_badge_inline(ui, shortcut, tokens);
}

/// Exact GPUI rounded toggle switch (`38×22`, `1px border_glass` when off, `16×16` circular knob)
/// with smooth `145ms ease_out_cubic` knob slide & track color blend (0 FPS at rest).
pub fn toggle_switch(ui: &mut Ui, checked: &mut bool, tokens: &ThemeTokens) -> Response {
    toggle_switch_ex(ui, checked, false, tokens)
}

/// Toggle switch with explicit `disabled` state matching GPUI `toggle_switch(..., disabled, ...)`.
pub fn toggle_switch_ex(
    ui: &mut Ui,
    checked: &mut bool,
    disabled: bool,
    tokens: &ThemeTokens,
) -> Response {
    let sense = if disabled {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), sense);
    if !disabled && resp.clicked() {
        *checked = !*checked;
    }
    let t = ui.ctx().animate_bool_with_time_and_easing(
        resp.id,
        *checked,
        crate::components::motion::motion_secs(145.0),
        crate::components::motion::ease_out_cubic,
    );
    let alpha_scale = if disabled {
        0.35
    } else if resp.is_pointer_button_down_on() {
        0.84
    } else {
        1.0
    };
    let off_bg = if !disabled && resp.hovered() {
        tokens.switch_track_hover
    } else {
        tokens.switch_track
    };
    let on_bg = if !disabled && resp.hovered() {
        tokens.accent_primary_hover
    } else {
        tokens.accent_primary
    };
    let bg = crate::components::motion::lerp_color(off_bg, on_bg, t).gamma_multiply(alpha_scale);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS_PILL), bg);
    if t < 0.99 {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS_PILL),
            Stroke::new(
                1.0,
                tokens.border_glass.gamma_multiply((1.0 - t) * alpha_scale),
            ),
            egui::StrokeKind::Inside,
        );
    }
    let knob_x = (rect.left() + 11.0) + ((rect.right() - 11.0) - (rect.left() + 11.0)) * t;
    let knob_color = crate::components::motion::lerp_color(tokens.fg_primary, tokens.fg_inverse, t)
        .gamma_multiply(alpha_scale);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 8.0, knob_color);
    if !disabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
