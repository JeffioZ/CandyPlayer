//! Category-aware default cover art (`MainVideo`, `DiscBroadcast`, `HiResAudio`, `StandardAudio`,
//! `PlaylistOrLegacy`, and `Universal`), aligned with CandyPlayer's 5 file-association categories.
//!
//! Each artwork is a 320x320 full-color SVG with its focal emblem centered inside `r <= 58`
//! (`y = 102..218`) so `ObjectFit::Cover` frames cleanly in both `16:9` thumbnails (`80x45`)
//! and `1:1` album covers (`36x36`..`272x272`).

use crate::components::svg_icon::rasterize_color_svg;
use candy_core::associations::{AssocCategory, classify_assoc_category};
use candy_core::state::MediaKind;
use gpui::{AnyElement, ImageSource, IntoElement, ObjectFit, RenderImage, Styled, StyledImage as _, img, px};
use std::path::Path;
use std::sync::{Arc, LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverArtKind {
    MainVideo,
    DiscBroadcast,
    HiResAudio,
    StandardAudio,
    PlaylistOrLegacy,
    Universal,
}

impl CoverArtKind {
    pub fn from_path_and_kind(path: &Path, kind: MediaKind) -> Self {
        if let Some(cat) = classify_assoc_category(path) {
            return match cat {
                AssocCategory::MainVideo => Self::MainVideo,
                AssocCategory::DiscBroadcastVideo => Self::DiscBroadcast,
                AssocCategory::HiResAudio => Self::HiResAudio,
                AssocCategory::StandardAudio => Self::StandardAudio,
                AssocCategory::LegacyVideoAndPlaylist => Self::PlaylistOrLegacy,
            };
        }
        match kind {
            MediaKind::Audio => Self::StandardAudio,
            MediaKind::Video => Self::MainVideo,
            MediaKind::Disc => Self::DiscBroadcast,
            MediaKind::Empty => Self::Universal,
        }
    }

    fn render_image(self) -> Arc<RenderImage> {
        match self {
            Self::MainVideo => Arc::clone(&COVER_MAIN_VIDEO),
            Self::DiscBroadcast => Arc::clone(&COVER_DISC_BROADCAST),
            Self::HiResAudio => Arc::clone(&COVER_HIRES_AUDIO),
            Self::StandardAudio => Arc::clone(&COVER_STANDARD_AUDIO),
            Self::PlaylistOrLegacy => Arc::clone(&COVER_PLAYLIST_LEGACY),
            Self::Universal => Arc::clone(&COVER_UNIVERSAL),
        }
    }
}

pub fn render_default_cover(kind: CoverArtKind, rounded_px: f32) -> AnyElement {
    img(ImageSource::Render(kind.render_image()))
        .size_full()
        .rounded(px(rounded_px))
        .object_fit(ObjectFit::Cover)
        .into_any_element()
}

// 1. Mainstream Video — Deep Cinema Indigo + Candy Blue aperture & play prism
const SVG_MAIN_VIDEO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="38%" cy="32%" r="78%">
      <stop offset="0%" stop-color="#1D2B4A"/>
      <stop offset="55%" stop-color="#111829"/>
      <stop offset="100%" stop-color="#0A0E18"/>
    </radialGradient>
    <linearGradient id="accent" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#8AB4FF"/>
      <stop offset="100%" stop-color="#5B8DEF"/>
    </linearGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <circle cx="160" cy="160" r="88" fill="none" stroke="#6FA0FF" stroke-opacity="0.10" stroke-width="1.5"/>
  <rect x="104" y="122" width="112" height="76" rx="14" fill="#0F172A" fill-opacity="0.72" stroke="#6FA0FF" stroke-opacity="0.34" stroke-width="2"/>
  <circle cx="160" cy="160" r="24" fill="#6FA0FF" fill-opacity="0.14"/>
  <path d="M153 147.5L173.5 160L153 172.5Z" fill="url(#accent)"/>
</svg>"##;

// 2. Blu-ray / DVD & Broadcast — Deep Sapphire + Optical Cyan disc sheen
const SVG_DISC_BROADCAST: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="35%" cy="30%" r="80%">
      <stop offset="0%" stop-color="#123044"/>
      <stop offset="55%" stop-color="#0C1B28"/>
      <stop offset="100%" stop-color="#081018"/>
    </radialGradient>
    <linearGradient id="disc" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#7EE0FF" stop-opacity="0.32"/>
      <stop offset="48%" stop-color="#295975" stop-opacity="0.22"/>
      <stop offset="100%" stop-color="#56CCF2" stop-opacity="0.40"/>
    </linearGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <circle cx="160" cy="160" r="56" fill="url(#disc)" stroke="#56CCF2" stroke-opacity="0.46" stroke-width="2"/>
  <path d="M124 128 A48 48 0 0 1 188 122" fill="none" stroke="#A5ECFF" stroke-opacity="0.55" stroke-width="3" stroke-linecap="round"/>
  <path d="M196 192 A48 48 0 0 1 132 198" fill="none" stroke="#56CCF2" stroke-opacity="0.30" stroke-width="2.5" stroke-linecap="round"/>
  <circle cx="160" cy="160" r="20" fill="#0B1824" stroke="#56CCF2" stroke-opacity="0.60" stroke-width="1.8"/>
  <circle cx="160" cy="160" r="7" fill="#081018" stroke="#8CE4FF" stroke-opacity="0.75" stroke-width="1.5"/>
</svg>"##;

// 3. Hi-Res & Lossless Audio — Studio Obsidian-Amber + Audiophile Vinyl Master Disc
const SVG_HIRES_AUDIO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="38%" cy="30%" r="80%">
      <stop offset="0%" stop-color="#2E2215"/>
      <stop offset="56%" stop-color="#17130E"/>
      <stop offset="100%" stop-color="#0D0B09"/>
    </radialGradient>
    <linearGradient id="gold" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#F7CE76"/>
      <stop offset="100%" stop-color="#D99430"/>
    </linearGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <circle cx="160" cy="160" r="56" fill="#14110E" stroke="#F0B44C" stroke-opacity="0.44" stroke-width="2"/>
  <circle cx="160" cy="160" r="45" fill="none" stroke="#F0B44C" stroke-opacity="0.16" stroke-width="1.2"/>
  <circle cx="160" cy="160" r="35" fill="none" stroke="#F0B44C" stroke-opacity="0.14" stroke-width="1.2"/>
  <path d="M122 132 A47 47 0 0 1 178 117" fill="none" stroke="#F7D58B" stroke-opacity="0.34" stroke-width="2.2" stroke-linecap="round"/>
  <circle cx="160" cy="160" r="21" fill="url(#gold)"/>
  <circle cx="160" cy="160" r="6" fill="#14110E"/>
</svg>"##;

// 4. Standard Audio — Cool Acoustic Violet + Soundwave Disc & Music Note
const SVG_STANDARD_AUDIO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="38%" cy="32%" r="80%">
      <stop offset="0%" stop-color="#251F42"/>
      <stop offset="56%" stop-color="#141225"/>
      <stop offset="100%" stop-color="#0C0B15"/>
    </radialGradient>
    <linearGradient id="vio" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#BCAEFF"/>
      <stop offset="100%" stop-color="#8773F5"/>
    </linearGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <circle cx="160" cy="160" r="56" fill="#131124" stroke="#9D8BFF" stroke-opacity="0.40" stroke-width="2"/>
  <circle cx="160" cy="160" r="41" fill="none" stroke="#9D8BFF" stroke-opacity="0.16" stroke-width="1.4"/>
  <path d="M150 176V144L176 139V171" fill="none" stroke="url(#vio)" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"/>
  <circle cx="144" cy="176" r="6.5" fill="url(#vio)"/>
  <circle cx="170" cy="171" r="6.5" fill="url(#vio)"/>
</svg>"##;

// 5. Playlist & Legacy Streams — Deep Emerald Slate + Layered Queue Cards
const SVG_PLAYLIST_LEGACY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="38%" cy="32%" r="80%">
      <stop offset="0%" stop-color="#13302A"/>
      <stop offset="56%" stop-color="#0D1C1A"/>
      <stop offset="100%" stop-color="#091111"/>
    </radialGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <rect x="116" y="122" width="88" height="12" rx="6" fill="#4DD19D" fill-opacity="0.26"/>
  <rect x="116" y="146" width="88" height="12" rx="6" fill="#4DD19D" fill-opacity="0.46"/>
  <rect x="116" y="170" width="56" height="12" rx="6" fill="#4DD19D" fill-opacity="0.32"/>
  <path d="M184 168L204 179.5L184 191Z" fill="#5FE3AE"/>
</svg>"##;

// 6. Universal Fallback — Neutral Obsidian-Blue + Minimal Candy Prism
const SVG_UNIVERSAL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320">
  <defs>
    <radialGradient id="bg" cx="38%" cy="32%" r="80%">
      <stop offset="0%" stop-color="#1E2534"/>
      <stop offset="58%" stop-color="#121620"/>
      <stop offset="100%" stop-color="#0A0D13"/>
    </radialGradient>
  </defs>
  <rect width="320" height="320" fill="url(#bg)"/>
  <circle cx="160" cy="160" r="48" fill="#131823" stroke="#8BA3C7" stroke-opacity="0.34" stroke-width="2"/>
  <path d="M151 144.5L176 160L151 175.5Z" fill="#9BB3D6"/>
</svg>"##;

static COVER_MAIN_VIDEO: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_MAIN_VIDEO, 320, 320));
static COVER_DISC_BROADCAST: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_DISC_BROADCAST, 320, 320));
static COVER_HIRES_AUDIO: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_HIRES_AUDIO, 320, 320));
static COVER_STANDARD_AUDIO: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_STANDARD_AUDIO, 320, 320));
static COVER_PLAYLIST_LEGACY: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_PLAYLIST_LEGACY, 320, 320));
static COVER_UNIVERSAL: LazyLock<Arc<RenderImage>> =
    LazyLock::new(|| rasterize_color_svg(SVG_UNIVERSAL, 320, 320));
