//! Dual-backend UI renderer abstraction (`D3D11 + DirectComposition` on Win10/11, `OpenGL glow`
//! on Win7 SP1 / compat mode / macOS / Linux) with runtime OS detection and crash-safe fallback.

#[cfg(target_family = "windows")]
pub mod d3d11_dcomp;
pub mod opengl_glow;

use anyhow::Result;
use candy_engine::mpv::opengl_render::GlProcAddressLoader;
use egui::{ClippedPrimitive, TexturesDelta};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererKind {
    D3d11Dcomp,
    OpenGlGlow,
}

impl RendererKind {
    #[allow(dead_code)]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::D3d11Dcomp => "D3D11 + DirectComposition (Win10/11 10-bit HDR 直通)",
            Self::OpenGlGlow => "OpenGL (单窗口合成 · Win7/跨平台兼容)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RendererPreference {
    #[default]
    Auto,
    D3d11,
    OpenGl,
}

impl RendererPreference {
    pub fn from_env_or_str(raw: Option<&str>) -> Self {
        if let Ok(env_val) = std::env::var("CANDY_RENDERER") {
            match env_val.trim().to_ascii_lowercase().as_str() {
                "d3d11" | "dx11" | "hdr" => return Self::D3d11,
                "opengl" | "gl" | "compat" => return Self::OpenGl,
                _ => {}
            }
        }
        match raw.unwrap_or("auto").trim().to_ascii_lowercase().as_str() {
            "d3d11" | "dx11" => Self::D3d11,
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
    fn paint(
        &mut self,
        clear_rgba: [f32; 4],
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &mut TexturesDelta,
    ) -> Result<()>;

    /// Non-`None` only for the OpenGL backend (`vo=libmpv` single-window compositing).
    fn mpv_gl_proc_loader(&self) -> Option<GlProcAddressLoader> {
        None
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
        "macOS".into()
    }
    #[cfg(all(not(target_family = "windows"), not(target_os = "macos")))]
    {
        "Linux".into()
    }
}

/// Decide whether the startup sequence should attempt the Windows 10/11 D3D11 + DirectComposition
/// dual-layer HDR path before falling back to single-window OpenGL.
pub fn should_try_d3d11_dcomp(pref: RendererPreference, data_dir: &Path) -> bool {
    #[cfg(not(target_family = "windows"))]
    {
        let _ = (pref, data_dir);
        false
    }
    #[cfg(target_family = "windows")]
    {
        match pref {
            RendererPreference::OpenGl => false,
            RendererPreference::D3d11 => true,
            RendererPreference::Auto => {
                if !candy_platform::windows::win_compat::is_win10_or_later() {
                    return false;
                }
                // Crash-guard: if a previous D3D11 startup crashed before its first present,
                // automatically fall back to OpenGL once and clear the probe file.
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

#[cfg(target_family = "windows")]
pub fn write_d3d11_probe(data_dir: &Path) {
    let _ = std::fs::write(data_dir.join(".d3d11_probe"), b"1");
}

pub fn clear_d3d11_probe(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(".d3d11_probe"));
}
