//! Single-window `libmpv` OpenGL video compositor (`egui::PaintCallback` + `egui_glow::CallbackFn`).
//!
//! Renders `vo=libmpv` frames directly into the active OpenGL window backbuffer before `egui`
//! paints CandyPlayer's translucent Obsidian Glass HUD on top — zero DirectComposition or dual-HWND needed!

use candy_engine::mpv::client::MpvPlaybackEngine;
use eframe::glow::{self, HasContext as _};
use egui::{PaintCallback, Rect};
use egui_glow::CallbackFn;
use std::sync::Arc;

/// Runtime OpenGL capabilities captured from the live `glow::Context` for diagnostics.
#[derive(Debug, Clone)]
pub struct GlDiagnostics {
    pub vendor: String,
    pub renderer: String,
    pub version: String,
}

impl Default for GlDiagnostics {
    fn default() -> Self {
        Self {
            vendor: "Unknown".into(),
            renderer: "Unavailable".into(),
            version: "OpenGL (not initialized)".into(),
        }
    }
}

impl GlDiagnostics {
    pub fn probe(gl: &glow::Context) -> Self {
        unsafe {
            Self {
                vendor: gl.get_parameter_string(glow::VENDOR),
                renderer: gl.get_parameter_string(glow::RENDERER),
                version: gl.get_parameter_string(glow::VERSION),
            }
        }
    }
}

/// Build an `egui::PaintCallback` that asks `libmpv` to paint the latest decoded video frame
/// into the full-window OpenGL backbuffer (`fbo = current draw FBO`).
pub fn make_mpv_video_paint_callback(
    stage_rect: Rect,
    mpv: Arc<MpvPlaybackEngine>,
) -> PaintCallback {
    let cb = CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        let width = info.screen_size_px[0] as i32;
        let height = info.screen_size_px[1] as i32;
        if width <= 0 || height <= 0 {
            return;
        }

        // Query active draw FBO (usually 0 for the main window backbuffer) and isolate scissor / sRGB state.
        let (fbo, srgb_was_enabled) = unsafe {
            let fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let srgb = gl.is_enabled(glow::FRAMEBUFFER_SRGB);
            gl.disable(glow::SCISSOR_TEST);
            if srgb {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            (fbo, srgb)
        };

        if let Err(err) = mpv.render_opengl_frame(fbo, width, height, true) {
            tracing::debug!("mpv OpenGL render frame skipped: {err:#}");
        }

        if srgb_was_enabled {
            unsafe {
                gl.enable(glow::FRAMEBUFFER_SRGB);
            }
        }
        // `egui_glow::Painter` immediately calls `prepare_painting(...)` right after this callback,
        // restoring shader program, VAO, blend mode, viewport, and scissor for all floating HUD overlays.
    });

    PaintCallback {
        rect: stage_rect,
        callback: Arc::new(cb),
    }
}
