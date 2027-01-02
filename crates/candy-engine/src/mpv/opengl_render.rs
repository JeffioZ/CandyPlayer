//! Cross-platform `libmpv` OpenGL Render API host (`vo=libmpv` + `MPV_RENDER_API_TYPE_OPENGL`).
//!
//! Renders decoded video frames directly into an existing OpenGL framebuffer (such as an `eframe`/`glow`
//! window backbuffer on Windows 7 SP1+, Windows 10/11, Linux, and macOS), enabling single-window
//! true-alpha HUD compositing with zero DirectComposition or dual-HWND requirements.

use crate::mpv::ffi::{
    MPV_RENDER_PARAM_API_TYPE, MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, MPV_RENDER_PARAM_FLIP_Y,
    MPV_RENDER_PARAM_INVALID, MPV_RENDER_PARAM_OPENGL_FBO, MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    MPV_RENDER_UPDATE_FRAME, MpvApi, mpv_handle, mpv_opengl_fbo, mpv_opengl_init_params,
    mpv_render_context, mpv_render_param,
};
use anyhow::{Result, bail};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Thread-safe OpenGL symbol loader passed into `libmpv` during `mpv_render_context_create`.
pub type GlProcAddressLoader = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

/// Thread-safe callback triggered by `libmpv` whenever a new video frame is ready to render.
pub type RenderWakeCallback = Arc<dyn Fn() + Send + Sync>;

struct WakeBox {
    callback: RenderWakeCallback,
    dirty: Arc<AtomicBool>,
}

/// Owned `mpv_render_context` bound to an external OpenGL context.
///
/// Per `mpv/render.h`, this MUST be dropped (calling `mpv_render_context_free`) while the
/// OpenGL context is still current and BEFORE `mpv_terminate_destroy` runs.
pub struct MpvOpenGlContext {
    api: MpvApi,
    ctx: *mut mpv_render_context,
    wake_box: *mut WakeBox,
    proc_loader: *mut GlProcAddressLoader,
    frame_dirty: Arc<AtomicBool>,
}

// SAFETY: `MpvOpenGlContext` is only accessed through external synchronization (`Mutex`) on the
// thread holding the active OpenGL context; `wake_box` and `proc_loader` only touch `Send + Sync` closures/atomics.
unsafe impl Send for MpvOpenGlContext {}
unsafe impl Sync for MpvOpenGlContext {}

unsafe extern "C" fn tramp_get_proc_address(
    ctx: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return ptr::null_mut();
    }
    let loader = unsafe { &*(ctx.cast::<GlProcAddressLoader>()) };
    let c_name = unsafe { CStr::from_ptr(name) };
    loader(c_name) as *mut c_void
}

unsafe extern "C" fn tramp_update_callback(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    let wake = unsafe { &*(cb_ctx.cast::<WakeBox>()) };
    wake.dirty.store(true, Ordering::Release);
    (wake.callback)();
}

impl MpvOpenGlContext {
    /// Create a `libmpv` OpenGL render context bound to the currently active OpenGL context.
    ///
    /// # Safety
    /// - `handle` must be an initialized `mpv_handle` configured with `vo=libmpv`.
    /// - The caller's OpenGL context MUST be current on the calling thread.
    pub(crate) unsafe fn create(
        api: &MpvApi,
        handle: *mut mpv_handle,
        get_proc_address: GlProcAddressLoader,
        on_update: RenderWakeCallback,
    ) -> Result<Self> {
        // Heap-allocate the proc-address loader so `libmpv` may safely invoke it lazily after
        // `mpv_render_context_create()` returns (e.g. during first-frame `gpu-hwdec-interop` init).
        let proc_loader = Box::into_raw(Box::new(get_proc_address));
        let mut gl_init = mpv_opengl_init_params {
            get_proc_address: tramp_get_proc_address,
            get_proc_address_ctx: proc_loader.cast::<c_void>(),
        };
        let api_type = c"opengl";
        let mut params = [
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_API_TYPE,
                data: api_type.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: (&mut gl_init as *mut mpv_opengl_init_params).cast::<c_void>(),
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];

        let mut raw_ctx: *mut mpv_render_context = ptr::null_mut();
        let rc = unsafe { (api.render_context_create)(&mut raw_ctx, handle, params.as_mut_ptr()) };
        if let Err(err) = api.check_err(rc, "mpv_render_context_create(opengl)") {
            // SAFETY: Context creation failed so libmpv holds no live reference to `proc_loader`.
            unsafe { drop(Box::from_raw(proc_loader)) };
            return Err(err);
        }
        if raw_ctx.is_null() {
            unsafe { drop(Box::from_raw(proc_loader)) };
            bail!("mpv_render_context_create(opengl) returned null");
        }

        let frame_dirty = Arc::new(AtomicBool::new(true));
        let wake_box = Box::into_raw(Box::new(WakeBox {
            callback: on_update,
            dirty: Arc::clone(&frame_dirty),
        }));

        unsafe {
            (api.render_context_set_update_callback)(
                raw_ctx,
                Some(tramp_update_callback),
                wake_box.cast::<c_void>(),
            );
        }

        Ok(Self {
            api: api.clone(),
            ctx: raw_ctx,
            wake_box,
            proc_loader,
            frame_dirty,
        })
    }

    /// Returns true if `libmpv` signaled a fresh frame since the last check.
    pub fn has_pending_frame(&self) -> bool {
        self.frame_dirty.load(Ordering::Acquire)
    }

    /// Clear any stale frame-dirty flag when leaving active video presentation
    /// (prevents 60/120/240 FPS busy repaints in Audio / Audio-Only / Mini modes).
    pub fn clear_pending_frame(&self) {
        self.frame_dirty.store(false, Ordering::Release);
    }

    /// Render the current video frame into OpenGL framebuffer `fbo` (`width x height` physical pixels).
    /// Uses `BLOCK_FOR_TARGET_TIME = 0` so the host UI event loop never stalls waiting on vsync.
    pub fn render(&self, fbo: i32, width: i32, height: i32, flip_y: bool) -> Result<bool> {
        self.render_with_format(fbo, width, height, 0, flip_y)
    }

    /// Render the current video frame into OpenGL framebuffer `fbo` with an explicit OpenGL
    /// `internal_format` (e.g. `GL_RGBA16F = 0x881A` for 16-bit half-float macOS IOSurface EDR).
    /// Returns `Ok(true)` iff `libmpv` actually produced a fresh video frame on this pass.
    pub fn render_with_format(
        &self,
        fbo: i32,
        width: i32,
        height: i32,
        internal_format: i32,
        flip_y: bool,
    ) -> Result<bool> {
        if self.ctx.is_null() || width <= 0 || height <= 0 {
            return Ok(false);
        }
        let flags = unsafe { (self.api.render_context_update)(self.ctx) };
        let had_update = (flags & MPV_RENDER_UPDATE_FRAME) != 0;
        self.frame_dirty.store(false, Ordering::Release);

        let mut fbo_param = mpv_opengl_fbo {
            fbo: fbo as c_int,
            w: width as c_int,
            h: height as c_int,
            internal_format: internal_format as c_int,
        };
        let mut flip_flag: c_int = i32::from(flip_y);
        let mut block_target_time: c_int = 0;

        let mut params = [
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_OPENGL_FBO,
                data: (&mut fbo_param as *mut mpv_opengl_fbo).cast::<c_void>(),
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_FLIP_Y,
                data: (&mut flip_flag as *mut c_int).cast::<c_void>(),
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                data: (&mut block_target_time as *mut c_int).cast::<c_void>(),
            },
            mpv_render_param {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];

        let rc = unsafe { (self.api.render_context_render)(self.ctx, params.as_mut_ptr()) };
        self.api.check_err(rc, "mpv_render_context_render(opengl)")?;
        if had_update {
            unsafe { (self.api.render_context_report_swap)(self.ctx) };
        }
        Ok(had_update)
    }
}

impl Drop for MpvOpenGlContext {
    fn drop(&mut self) {
        if !self.ctx.is_null() {
            unsafe {
                (self.api.render_context_set_update_callback)(self.ctx, None, ptr::null_mut());
                (self.api.render_context_free)(self.ctx);
            }
            self.ctx = ptr::null_mut();
        }
        if !self.wake_box.is_null() {
            // SAFETY: Callback was detached above before freeing `wake_box`.
            unsafe {
                drop(Box::from_raw(self.wake_box));
            }
            self.wake_box = ptr::null_mut();
        }
        if !self.proc_loader.is_null() {
            // SAFETY: `mpv_render_context_free` completed above, so libmpv will never call
            // `tramp_get_proc_address` again.
            unsafe {
                drop(Box::from_raw(self.proc_loader));
            }
            self.proc_loader = ptr::null_mut();
        }
    }
}
