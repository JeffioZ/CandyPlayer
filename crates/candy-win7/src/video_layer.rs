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
/// into the active OpenGL window backbuffer (`fbo = current draw FBO` on GL 3+, `0` on GL 2.1).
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

        let ver = gl.version();
        let is_gl3_plus = ver.major >= 3;

        // Isolate scissor / sRGB state and safely query active draw FBO (GL 3.0+ only to avoid
        // GL_INVALID_ENUM on legacy OpenGL 2.1 Windows 7 drivers).
        let (fbo, srgb_was_enabled, scissor_was_enabled) = unsafe {
            let fbo = if is_gl3_plus {
                gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING)
            } else {
                0
            };
            let srgb = if is_gl3_plus {
                gl.is_enabled(glow::FRAMEBUFFER_SRGB)
            } else {
                false
            };
            let scissor = gl.is_enabled(glow::SCISSOR_TEST);
            gl.disable(glow::SCISSOR_TEST);
            if srgb {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            (fbo, srgb, scissor)
        };

        if let Err(err) = mpv.render_opengl_frame(fbo, width, height, true) {
            tracing::debug!("mpv OpenGL render frame skipped: {err:#}");
        }

        // Cleanly reset pixel unpack / PBO / scissor / sRGB state mutated by libmpv (`ra_gl`) so
        // subsequent `egui_glow` `glTexSubImage2D` uploads never misinterpret a CPU pointer as a PBO offset.
        unsafe {
            if is_gl3_plus || ver.major == 2 && ver.minor >= 1 {
                gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            }
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            if scissor_was_enabled {
                gl.enable(glow::SCISSOR_TEST);
            }
            if srgb_was_enabled {
                gl.enable(glow::FRAMEBUFFER_SRGB);
            }
        }
    });

    PaintCallback {
        rect: stage_rect,
        callback: Arc::new(cb),
    }
}
