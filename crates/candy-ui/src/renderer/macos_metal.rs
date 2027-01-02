//! Native macOS Metal (`CAMetalLayer` + `RGBA16Float` 1600-nit EDR) + zero-copy `IOSurface`
//! (`GL_RGBA16F` -> `MTLTexture`) single-window renderer for Apple Silicon & Intel Macs (macOS 13.0+).

#![cfg(target_os = "macos")]

use crate::renderer::{RendererDiagnostics, RendererKind, UiRenderer, current_os_label};
use anyhow::{Result, anyhow};
use candy_engine::mpv::opengl_render::GlProcAddressLoader;
use egui::{ClippedPrimitive, ImageData, TextureId, TexturesDelta, epaint::Primitive};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// OpenGL `GL_RGBA16F` constant passed to `MPV_RENDER_PARAM_OPENGL_FBO` for 16-bit half-float EDR.
pub const GL_RGBA16F: i32 = 0x881A;

#[repr(C)]
#[derive(Clone, Copy)]
struct CandyEguiVertex {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CandyDrawCall {
    clip_min_x: f32,
    clip_min_y: f32,
    clip_max_x: f32,
    clip_max_y: f32,
    texture_id: u64,
    index_offset: u32,
    index_count: u32,
}

type OpenUrlCb = extern "C" fn(*const c_char);

unsafe extern "C" {
    fn candy_macos_install_open_url_handler(cb: OpenUrlCb);
    fn candy_macos_metal_create(
        ns_view_ptr: *mut c_void,
        width: u32,
        height: u32,
        scale: f32,
    ) -> *mut c_void;
    fn candy_macos_metal_destroy(bridge: *mut c_void);
    fn candy_macos_metal_device_name(bridge: *mut c_void, buf: *mut c_char, buf_len: usize);
    fn candy_macos_metal_resize(bridge: *mut c_void, width: u32, height: u32, scale: f32);
    fn candy_macos_metal_set_transparent(bridge: *mut c_void, enabled: c_int);
    fn candy_macos_metal_set_edr(bridge: *mut c_void, enabled: c_int);
    fn candy_macos_metal_get_gl_proc(bridge: *mut c_void, name: *const c_char) -> *mut c_void;
    fn candy_macos_metal_make_gl_current(bridge: *mut c_void) -> c_int;
    fn candy_macos_metal_begin_gl_video(
        bridge: *mut c_void,
        out_fbo: *mut i32,
        out_w: *mut i32,
        out_h: *mut i32,
    ) -> c_int;
    fn candy_macos_metal_end_gl_video(bridge: *mut c_void, drew_frame: c_int);
    fn candy_macos_metal_clear_video_flag(bridge: *mut c_void);
    fn candy_macos_metal_upload_texture(
        bridge: *mut c_void,
        tex_id: u64,
        full_w: u32,
        full_h: u32,
        sub_x: u32,
        sub_y: u32,
        sub_w: u32,
        sub_h: u32,
        rgba_bytes: *const u8,
    );
    fn candy_macos_metal_free_texture(bridge: *mut c_void, tex_id: u64);
    fn candy_macos_metal_present(
        bridge: *mut c_void,
        clear_r: f32,
        clear_g: f32,
        clear_b: f32,
        clear_a: f32,
        pixels_per_point: f32,
        draw_video: c_int,
        video_is_hdr_pq: c_int,
        edr_headroom: f32,
        ui_luminance_scale: f32,
        vertices: *const CandyEguiVertex,
        vertex_count: u32,
        indices: *const u32,
        index_count: u32,
        draws: *const CandyDrawCall,
        draw_count: u32,
    ) -> c_int;
}

/// Install macOS `NSAppleEventManager` open-documents/open-URL handler once per process.
pub fn install_open_url_handler(cb: OpenUrlCb) {
    unsafe { candy_macos_install_open_url_handler(cb) };
}

#[inline]
fn texture_id_to_u64(id: TextureId) -> u64 {
    match id {
        TextureId::Managed(n) => n,
        TextureId::User(n) => n | (1u64 << 63),
    }
}

pub struct MacosMetalRenderer {
    bridge: *mut c_void,
    scale: f32,
    diag: RendererDiagnostics,
    proc_loader: GlProcAddressLoader,
    draw_video: bool,
    video_is_hdr_pq: bool,
    edr_headroom: f32,
    ui_luminance_scale: f32,
    vertices: Vec<CandyEguiVertex>,
    indices: Vec<u32>,
    draws: Vec<CandyDrawCall>,
}

impl MacosMetalRenderer {
    pub fn create_with_window(
        event_loop: &ActiveEventLoop,
        window_attrs: WindowAttributes,
    ) -> Result<(Arc<Window>, Self)> {
        let window = Arc::new(
            event_loop
                .create_window(window_attrs)
                .map_err(|e| anyhow!("winit create_window failed: {e}"))?,
        );
        let ns_view_ptr = match window
            .window_handle()
            .map_err(|e| anyhow!("window_handle failed: {e}"))?
            .as_raw()
        {
            RawWindowHandle::AppKit(h) => h.ns_view.as_ptr(),
            other => anyhow::bail!("expected AppKit window handle on macOS, got {other:?}"),
        };

        let size = window.inner_size();
        let scale = (window.scale_factor() as f32).clamp(1.0, 4.0);
        let w = size.width.max(1);
        let h = size.height.max(1);

        let bridge = unsafe { candy_macos_metal_create(ns_view_ptr, w, h, scale) };
        if bridge.is_null() {
            anyhow::bail!("Failed to initialize macOS Metal CAMetalLayer renderer");
        }

        let mut name_buf = [0u8; 160];
        unsafe {
            candy_macos_metal_device_name(
                bridge,
                name_buf.as_mut_ptr().cast::<c_char>(),
                name_buf.len(),
            );
        }
        let gpu_name = CStr::from_bytes_until_nul(&name_buf)
            .ok()
            .and_then(|c| c.to_str().ok())
            .filter(|s| !s.is_empty())
            .unwrap_or("Apple Metal GPU")
            .to_string();

        let bridge_addr = bridge as usize;
        let proc_loader: GlProcAddressLoader = Arc::new(move |name: &CStr| unsafe {
            candy_macos_metal_get_gl_proc(bridge_addr as *mut c_void, name.as_ptr())
        });

        let diag = RendererDiagnostics {
            kind: RendererKind::MacosMetal,
            backend_label: "Metal EDR 单窗口零拷贝合成 (CAMetalLayer RGBA16F + IOSurface)".into(),
            vendor: if gpu_name.contains("Apple") {
                "Apple".into()
            } else if gpu_name.contains("AMD") || gpu_name.contains("Radeon") {
                "AMD".into()
            } else if gpu_name.contains("Intel") {
                "Intel".into()
            } else {
                "Apple Metal".into()
            },
            renderer: gpu_name,
            version: "Metal / RGBA16Float EDR".into(),
            os_label: current_os_label(),
            hdr_passthrough_active: false,
        };

        Ok((
            window,
            Self {
                bridge,
                scale,
                diag,
                proc_loader,
                draw_video: false,
                video_is_hdr_pq: false,
                edr_headroom: 1.0,
                ui_luminance_scale: 1.0,
                vertices: Vec::with_capacity(4096),
                indices: Vec::with_capacity(8192),
                draws: Vec::with_capacity(128),
            },
        ))
    }

    /// Ensure the offscreen CGL 3.2 Core context is current before attaching `libmpv`'s OpenGL render context.
    pub fn make_gl_context_current(&self) -> bool {
        if self.bridge.is_null() {
            return false;
        }
        unsafe { candy_macos_metal_make_gl_current(self.bridge) != 0 }
    }

    /// Configure whether the video quad should composite over the background and whether EDR PQ HDR is active.
    pub fn set_video_presentation_state(
        &mut self,
        draw_video: bool,
        video_is_hdr_pq: bool,
        edr_headroom: f32,
        ui_luminance_scale: f32,
    ) {
        self.draw_video = draw_video;
        self.video_is_hdr_pq = draw_video && video_is_hdr_pq && edr_headroom > 1.05;
        self.edr_headroom = edr_headroom.max(1.0);
        self.ui_luminance_scale = ui_luminance_scale.clamp(0.35, 1.0);
        self.diag.hdr_passthrough_active = self.video_is_hdr_pq;
        if !self.bridge.is_null() {
            unsafe {
                candy_macos_metal_set_edr(self.bridge, i32::from(self.video_is_hdr_pq));
                if !draw_video {
                    candy_macos_metal_clear_video_flag(self.bridge);
                }
            }
        }
    }

    /// Bind the zero-copy `GL_RGBA16F` IOSurface FBO, let caller invoke `mpv.render_opengl_frame_with_format`,
    /// and flush CGL cleanly before Metal encodes the frame.
    pub fn render_video_into_iosurface(
        &self,
        render_fn: impl FnOnce(i32, i32, i32, i32) -> Result<bool>,
    ) -> Result<bool> {
        if self.bridge.is_null() {
            return Ok(false);
        }
        let mut fbo = 0i32;
        let mut w = 0i32;
        let mut h = 0i32;
        let ok = unsafe { candy_macos_metal_begin_gl_video(self.bridge, &mut fbo, &mut w, &mut h) };
        if ok == 0 || fbo == 0 || w <= 0 || h <= 0 {
            return Ok(false);
        }
        let res = render_fn(fbo, w, h, GL_RGBA16F);
        let drew = matches!(res, Ok(true));
        unsafe {
            candy_macos_metal_end_gl_video(self.bridge, i32::from(drew));
        }
        res
    }

    pub fn update_scale_factor(&mut self, width_px: u32, height_px: u32, scale: f32) {
        self.scale = scale.clamp(1.0, 4.0);
        if !self.bridge.is_null() {
            unsafe {
                candy_macos_metal_resize(self.bridge, width_px.max(1), height_px.max(1), self.scale);
            }
        }
    }

    fn apply_textures_delta(&mut self, delta: &mut TexturesDelta) {
        for (id, deltas) in delta.set.drain() {
            let tex_id = texture_id_to_u64(id);
            for img_delta in deltas {
                let (sub_w, sub_h, rgba_ptr): (usize, usize, *const u8) = match &img_delta.image {
                    ImageData::Color(c) => {
                        let [w, h] = c.resolution();
                        let pixels = c.pixels();
                        if w == 0 || h == 0 || pixels.is_empty() {
                            continue;
                        }
                        // SAFETY: `Color32` is `#[repr(C)]` `[u8; 4]` (sRGBA premultiplied).
                        (w, h, pixels.as_ptr().cast::<u8>())
                    }
                };
                if self.bridge.is_null() {
                    continue;
                }
                let (sub_x, sub_y) = img_delta
                    .pos
                    .map(|[x, y]| (x as u32, y as u32))
                    .unwrap_or((0, 0));
                let (full_w, full_h) = if img_delta.pos.is_none() {
                    (sub_w as u32, sub_h as u32)
                } else {
                    (0, 0)
                };
                unsafe {
                    candy_macos_metal_upload_texture(
                        self.bridge,
                        tex_id,
                        full_w,
                        full_h,
                        sub_x,
                        sub_y,
                        sub_w as u32,
                        sub_h as u32,
                        rgba_ptr,
                    );
                }
            }
        }
    }
}

impl UiRenderer for MacosMetalRenderer {
    fn kind(&self) -> RendererKind {
        RendererKind::MacosMetal
    }

    fn diagnostics(&self) -> RendererDiagnostics {
        self.diag.clone()
    }

    fn resize(&mut self, width_px: u32, height_px: u32) {
        if !self.bridge.is_null() {
            unsafe {
                candy_macos_metal_resize(self.bridge, width_px.max(1), height_px.max(1), self.scale);
            }
        }
    }

    fn update_scale_factor(&mut self, width_px: u32, height_px: u32, scale: f32) {
        MacosMetalRenderer::update_scale_factor(self, width_px, height_px, scale);
    }

    fn make_mpv_gl_context_current(&self) -> bool {
        MacosMetalRenderer::make_gl_context_current(self)
    }

    fn reset_video_surface(&mut self) {
        if !self.bridge.is_null() {
            unsafe {
                candy_macos_metal_clear_video_flag(self.bridge);
            }
        }
    }

    fn set_mini_transparent(&mut self, enabled: bool) {
        if !self.bridge.is_null() {
            unsafe {
                candy_macos_metal_set_transparent(self.bridge, i32::from(enabled));
            }
        }
    }

    fn prepare_video_pass(
        &mut self,
        mpv: Option<&candy_engine::mpv::client::MpvPlaybackEngine>,
        draw_video: bool,
        video_is_hdr_pq: bool,
        edr_headroom: f32,
        ui_luminance_scale: f32,
    ) {
        self.set_video_presentation_state(
            draw_video,
            video_is_hdr_pq,
            edr_headroom,
            ui_luminance_scale,
        );
        if draw_video && let Some(mpv) = mpv {
            // `flip_y = false` writes top of video to memory row 0, which matches Metal UV (0, 0).
            if let Err(err) = self.render_video_into_iosurface(|fbo, w, h, fmt| {
                mpv.render_opengl_frame_with_format(fbo, w, h, fmt, false)
            }) {
                tracing::debug!("macOS Metal IOSurface video frame skipped: {err:#}");
            }
        }
    }

    fn paint(
        &mut self,
        clear_rgba: [f32; 4],
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &mut TexturesDelta,
    ) -> Result<()> {
        // Always drain `textures_delta.set` and `textures_delta.free` so `TexturesDelta::drop` never panics.
        self.apply_textures_delta(textures_delta);
        if self.bridge.is_null() {
            let _ = textures_delta.free.drain();
            return Ok(());
        }

        self.vertices.clear();
        self.indices.clear();
        self.draws.clear();

        for cp in clipped_primitives {
            if let Primitive::Mesh(mesh) = &cp.primitive {
                if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                    continue;
                }
                let base_v = self.vertices.len() as u32;
                let idx_off = self.indices.len() as u32;
                for v in &mesh.vertices {
                    let c = v.color.to_array();
                    self.vertices.push(CandyEguiVertex {
                        x: v.pos.x,
                        y: v.pos.y,
                        u: v.uv.x,
                        v: v.uv.y,
                        r: c[0],
                        g: c[1],
                        b: c[2],
                        a: c[3],
                    });
                }
                for &idx in &mesh.indices {
                    self.indices.push(base_v + idx);
                }
                self.draws.push(CandyDrawCall {
                    clip_min_x: cp.clip_rect.min.x,
                    clip_min_y: cp.clip_rect.min.y,
                    clip_max_x: cp.clip_rect.max.x,
                    clip_max_y: cp.clip_rect.max.y,
                    texture_id: texture_id_to_u64(mesh.texture_id),
                    index_offset: idx_off,
                    index_count: mesh.indices.len() as u32,
                });
            }
        }

        let ok = unsafe {
            candy_macos_metal_present(
                self.bridge,
                clear_rgba[0],
                clear_rgba[1],
                clear_rgba[2],
                clear_rgba[3],
                pixels_per_point,
                i32::from(self.draw_video),
                i32::from(self.video_is_hdr_pq),
                self.edr_headroom,
                self.ui_luminance_scale,
                self.vertices.as_ptr(),
                self.vertices.len() as u32,
                self.indices.as_ptr(),
                self.indices.len() as u32,
                self.draws.as_ptr(),
                self.draws.len() as u32,
            )
        };

        for id in textures_delta.free.drain() {
            unsafe {
                candy_macos_metal_free_texture(self.bridge, texture_id_to_u64(id));
            }
        }

        if ok == 0 {
            anyhow::bail!("macOS Metal present failed");
        }
        Ok(())
    }

    fn mpv_gl_proc_loader(&self) -> Option<GlProcAddressLoader> {
        Some(Arc::clone(&self.proc_loader))
    }

    fn destroy(&mut self) {
        if !self.bridge.is_null() {
            let ptr = std::mem::replace(&mut self.bridge, std::ptr::null_mut());
            unsafe { candy_macos_metal_destroy(ptr) };
        }
    }
}

impl Drop for MacosMetalRenderer {
    fn drop(&mut self) {
        self.destroy();
    }
}
