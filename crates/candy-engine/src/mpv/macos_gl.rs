//! Safe Rust wrapper around the macOS `CAOpenGLLayer` (`macos_gl_layer.m`) bridge for `libmpv` `vo=libmpv`.

use crate::mpv::ffi::{MpvApi, mpv_handle, mpv_render_context, mpv_render_param, mpv_render_update_fn};
use anyhow::{Result, bail};
use std::ffi::{c_int, c_void};

#[repr(C)]
struct CandyMpvRenderApi {
    create: unsafe extern "C" fn(
        *mut *mut mpv_render_context,
        *mut mpv_handle,
        *mut mpv_render_param,
    ) -> c_int,
    set_update_callback:
        unsafe extern "C" fn(*mut mpv_render_context, Option<mpv_render_update_fn>, *mut c_void),
    update: unsafe extern "C" fn(*mut mpv_render_context) -> u64,
    render: unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int,
    report_swap: unsafe extern "C" fn(*mut mpv_render_context),
    free_ctx: unsafe extern "C" fn(*mut mpv_render_context),
}

unsafe extern "C" {
    fn candy_macos_gl_create(
        mpv_handle: *mut mpv_handle,
        api: *const CandyMpvRenderApi,
        ns_view_raw: isize,
        out_error_code: *mut c_int,
    ) -> *mut c_void;
    fn candy_macos_gl_attach_view(host: *mut c_void, ns_view_raw: isize);
    fn candy_macos_gl_destroy(host: *mut c_void);
}

pub struct MacosGlRenderHost {
    raw: *mut c_void,
}

// SAFETY: `CandyMpvGlState` synchronizes OpenGL/CoreAnimation access internally using `NSRecursiveLock`,
// atomics, and a dedicated serial GCD render queue, and dispatches AppKit view ops to the main queue.
unsafe impl Send for MacosGlRenderHost {}
unsafe impl Sync for MacosGlRenderHost {}

impl MacosGlRenderHost {
    /// # Safety
    /// `handle` must be a valid initialized `mpv_handle` owned by the caller, and `ns_view_raw`
    /// (when non-zero) must be a valid AppKit `NSView*` pointer.
    pub(crate) unsafe fn create(
        api: &MpvApi,
        handle: *mut mpv_handle,
        ns_view_raw: Option<i64>,
    ) -> Result<Self> {
        let render_api = CandyMpvRenderApi {
            create: api.render_context_create,
            set_update_callback: api.render_context_set_update_callback,
            update: api.render_context_update,
            render: api.render_context_render,
            report_swap: api.render_context_report_swap,
            free_ctx: api.render_context_free,
        };
        let view_ptr = ns_view_raw.unwrap_or(0) as isize;
        let mut err_code: c_int = 0;
        let raw = unsafe { candy_macos_gl_create(handle, &render_api, view_ptr, &mut err_code) };
        if raw.is_null() {
            match err_code {
                -1001 => bail!("failed to choose macOS CGL pixel format for libmpv"),
                -1002 => bail!("failed to create macOS CGL OpenGL context for libmpv"),
                code if code < 0 => {
                    api.check_err(code, "mpv_render_context_create")?;
                    bail!("mpv_render_context_create returned null context ({code})");
                }
                _ => bail!("failed to initialize macOS OpenGL render host for libmpv"),
            }
        }
        Ok(Self { raw })
    }

    pub fn attach_view(&self, ns_view_raw: i64) {
        if !self.raw.is_null() && ns_view_raw != 0 {
            unsafe { candy_macos_gl_attach_view(self.raw, ns_view_raw as isize) };
        }
    }
}

impl Drop for MacosGlRenderHost {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            let ptr = std::mem::replace(&mut self.raw, std::ptr::null_mut());
            unsafe { candy_macos_gl_destroy(ptr) };
        }
    }
}
