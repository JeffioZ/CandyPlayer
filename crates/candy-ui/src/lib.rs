//! CandyPlayer native GPU interface layer (`gpui` 0.3 · DirectX 11 + DirectWrite / Metal + CoreText).

pub mod app_shell;
pub mod audio_view;
pub mod child_window;
pub mod chrome;
pub mod components;
pub mod controller;
mod controller_ops;
pub use controller_ops::{
    format_audio_codec_badge, format_channel_layout_badge, format_video_codec_badge,
    is_hwdec_effectively_active, parse_timecode_input,
};
pub mod file_dialog;
mod hotkey_router;
pub mod overlays;
pub mod playlist;
pub mod settings;
pub mod theme;
