//! Single-window `libmpv` OpenGL video compositor (`egui::PaintCallback` + `egui_glow::CallbackFn`).
//!
//! Used on Windows 7 SP1, compatibility mode, macOS, and Linux (`OpenGlGlow` backend).
//! On Windows 10/11 `D3d11Dcomp` mode, video renders directly into `DualLayerHdrHost`'s 10-bit HDR
//! `video_hwnd` underlay while `ui_hwnd` clears transparent (`RGBA(0,0,0,0)`) over the video region.

use candy_engine::mpv::client::MpvPlaybackEngine;
use egui::{PaintCallback, Rect};
use egui_glow::CallbackFn;
use glow::HasContext as _;
use std::sync::Arc;

/// Build an `egui::PaintCallback` that asks `libmpv` to paint the latest decoded video frame
/// into the active OpenGL window backbuffer (`fbo = current draw FBO`).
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
    });

    PaintCallback {
        rect: stage_rect,
        callback: Arc::new(cb),
    }
}
