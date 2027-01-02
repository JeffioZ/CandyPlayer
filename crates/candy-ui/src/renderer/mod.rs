//! Cross-platform GPU UI renderer abstraction:
//! - Windows 10/11: `D3D11 + DirectComposition` (`vo=gpu-next` D3D11 Flip 10-bit HDR)
//! - macOS 13.0+ (Apple Silicon & Intel): Native `Metal` (`CAMetalLayer` RGBA16Float EDR + zero-copy `IOSurface`)
//! - Windows 7 SP1 / 8 / 8.1 / Compat Mode / Linux: Single-window `OpenGL glow` (`vo=libmpv`)

#[cfg(target_family = "windows")]
pub mod d3d11_dcomp;
#[cfg(target_os = "macos")]
pub mod macos_metal;
pub mod opengl_glow;

use anyhow::Result;
use candy_engine::mpv::client::MpvPlaybackEngine;
use candy_engine::mpv::opengl_render::GlProcAddressLoader;
use egui::{ClippedPrimitive, TexturesDelta};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererKind {
    D3d11Dcomp,
    MacosMetal,
    OpenGlGlow,
}

impl RendererKind {
    #[allow(dead_code)]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::D3d11Dcomp => "D3D11 + DirectComposition (Win10/11 10-bit HDR 直通)",
            Self::MacosMetal => "Metal EDR (CAMetalLayer RGBA16F + 零拷贝 IOSurface)",
            Self::OpenGlGlow => "OpenGL (单窗口合成 · Win7/跨平台兼容)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RendererPreference {
    #[default]
    Auto,
    D3d11,
    Metal,
    OpenGl,
}

impl RendererPreference {
    pub fn from_env_or_str(raw: Option<&str>) -> Self {
        if let Ok(env_val) = std::env::var("CANDY_RENDERER") {
            match env_val.trim().to_ascii_lowercase().as_str() {
                "d3d11" | "dx11" | "hdr" => return Self::D3d11,
                "metal" | "edr" => return Self::Metal,
                "opengl" | "gl" | "compat" => return Self::OpenGl,
                _ => {}
            }
        }
        match raw.unwrap_or("auto").trim().to_ascii_lowercase().as_str() {
            "d3d11" | "dx11" => Self::D3d11,
            "metal" | "edr" => Self::Metal,
            "opengl" | "gl" => Self::OpenGl,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RendererDiagnostics {
    pub kind: RendererKind,
    pub backend_label: String,
    pub vendor: String,
    pub renderer: String,
    pub version: String,
    pub os_label: String,
    pub hdr_passthrough_active: bool,
}

impl Default for RendererDiagnostics {
    fn default() -> Self {
        Self {
            kind: RendererKind::OpenGlGlow,
            backend_label: "OpenGL (未初始化)".into(),
            vendor: "Unknown".into(),
            renderer: "Unavailable".into(),
            version: "OpenGL".into(),
            os_label: current_os_label(),
            hdr_passthrough_active: false,
        }
    }
}

pub trait UiRenderer {
    fn kind(&self) -> RendererKind;
    fn diagnostics(&self) -> RendererDiagnostics;
    fn resize(&mut self, width_px: u32, height_px: u32);
    fn update_scale_factor(&mut self, width_px: u32, height_px: u32, _scale: f32) {
        self.resize(width_px, height_px);
    }
    /// Safe upper bound for `egui` font/image atlas textures (guards legacy Win7/GL 2048px GPUs).
    fn max_texture_side(&self) -> usize {
        4096
    }
    /// Clear any latched video frame surface when switching tracks or leaving Video mode
    /// (prevents stale PQ-as-sRGB flashes on macOS Metal IOSurface transitions).
    fn reset_video_surface(&mut self) {}
    /// Toggle per-pixel transparent floating window chrome (used by macOS Metal in Mini Mode).
    fn set_mini_transparent(&mut self, _enabled: bool) {}
    fn paint(
        &mut self,
        clear_rgba: [f32; 4],
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &mut TexturesDelta,
    ) -> Result<()>;

    /// Non-`None` for backends that host `libmpv` OpenGL Render API (`OpenGlGlow` & `MacosMetal` IOSurface).
    fn mpv_gl_proc_loader(&self) -> Option<GlProcAddressLoader> {
        None
    }

    /// Make the GL context current prior to `mpv.attach_opengl_render_context` (used by offscreen CGL on macOS Metal).
    fn make_mpv_gl_context_current(&self) -> bool {
        true
    }

    /// Render the latest `libmpv` video frame into the backend's zero-copy video surface before `paint`
    /// (used by macOS Metal `IOSurface` EDR; no-op on D3D11/OpenGL).
    fn prepare_video_pass(
        &mut self,
        _mpv: Option<&MpvPlaybackEngine>,
        _draw_video: bool,
        _video_is_hdr_pq: bool,
        _edr_headroom: f32,
        _ui_luminance_scale: f32,
    ) {
    }

    /// Returns `true` once after a `DXGI_ERROR_DEVICE_REMOVED` recovery so the app can re-upload
    /// cached cover/backdrop/icon textures onto the newly created GPU device.
    fn take_needs_texture_reload(&mut self) -> bool {
        false
    }

    fn destroy(&mut self) {}
}

pub fn current_os_label() -> String {
    #[cfg(target_family = "windows")]
    {
        let (maj, min, build) = candy_platform::windows::win_compat::os_version();
        let name = if maj > 10 || (maj == 10 && build >= 22000) {
            "Windows 11"
        } else if maj == 10 {
            "Windows 10"
        } else if maj == 6 && min == 3 {
            "Windows 8.1"
        } else if maj == 6 && min == 2 {
            "Windows 8"
        } else if maj == 6 && min == 1 {
            "Windows 7 SP1"
        } else {
            "Windows"
        };
        format!("{name} ({maj}.{min}.{build})")
    }
    #[cfg(target_os = "macos")]
    {
        let arch = if cfg!(target_arch = "aarch64") {
            "Apple Silicon"
        } else {
            "Intel x86_64"
        };
        format!("macOS ({arch})")
    }
    #[cfg(all(not(target_family = "windows"), not(target_os = "macos")))]
    {
        "Linux".into()
    }
}

/// Decide whether startup should attempt Windows 10/11 D3D11 + DirectComposition before falling back to OpenGL.
pub fn should_try_d3d11_dcomp(pref: RendererPreference, data_dir: &Path) -> bool {
    #[cfg(not(target_family = "windows"))]
    {
        let _ = (pref, data_dir);
        false
    }
    #[cfg(target_family = "windows")]
    {
        match pref {
            RendererPreference::OpenGl | RendererPreference::Metal => false,
            RendererPreference::D3d11 => true,
            RendererPreference::Auto => {
                if !candy_platform::windows::win_compat::is_win10_or_later() {
                    return false;
                }
                let probe = data_dir.join(".d3d11_probe");
                if probe.exists() {
                    let _ = std::fs::remove_file(&probe);
                    tracing::warn!(
                        "Detected incomplete prior D3D11 startup probe; auto-falling back to OpenGL"
                    );
                    return false;
                }
                d3d11_dcomp::is_dcomp_available()
            }
        }
    }
}

/// Decide whether startup should attempt native macOS Metal (`CAMetalLayer` EDR) before falling back to OpenGL.
#[allow(dead_code)]
pub fn should_try_macos_metal(pref: RendererPreference, data_dir: &Path) -> bool {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (pref, data_dir);
        false
    }
    #[cfg(target_os = "macos")]
    {
        match pref {
            RendererPreference::OpenGl | RendererPreference::D3d11 => false,
            RendererPreference::Metal => true,
            RendererPreference::Auto => {
                let probe = data_dir.join(".metal_probe");
                if probe.exists() {
                    let _ = std::fs::remove_file(&probe);
                    tracing::warn!(
                        "Detected incomplete prior Metal startup probe; auto-falling back to OpenGL"
                    );
                    return false;
                }
                true
            }
        }
    }
}

#[cfg(target_family = "windows")]
pub fn write_d3d11_probe(data_dir: &Path) {
    let _ = std::fs::write(data_dir.join(".d3d11_probe"), b"1");
}

pub fn clear_d3d11_probe(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(".d3d11_probe"));
}

#[cfg(target_os = "macos")]
pub fn write_metal_probe(data_dir: &Path) {
    let _ = std::fs::write(data_dir.join(".metal_probe"), b"1");
}

#[allow(dead_code)]
pub fn clear_metal_probe(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(".metal_probe"));
}
