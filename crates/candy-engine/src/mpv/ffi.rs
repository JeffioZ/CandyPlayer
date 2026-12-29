//! Minimal, rock-solid runtime dynamic FFI (`libloading`) for `libmpv` C API v2 (`mpv/client.h`).
//! Zero compile-time `.lib` or `libclang` dependency — green portable `libmpv-2.dll` / `libmpv.2.dylib`.

#![allow(non_camel_case_types)]

use anyhow::{Context, Result};
use libloading::Library;
use std::env;
use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::PathBuf;
use std::sync::Arc;

pub type mpv_handle = c_void;
#[cfg(target_os = "macos")]
pub type mpv_render_context = c_void;
#[cfg(target_os = "macos")]
pub type mpv_render_update_fn = unsafe extern "C" fn(*mut c_void);

#[cfg(target_os = "macos")]
#[repr(C)]
pub struct mpv_render_param {
    pub param_type: c_int,
    pub data: *mut c_void,
}

pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;
pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_STOP: c_int = 2;
pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
}

#[repr(C)]
pub struct mpv_event_log_message {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

#[derive(Clone)]
pub struct MpvApi {
    _lib: Arc<Library>,
    pub create: unsafe extern "C" fn() -> *mut mpv_handle,
    pub initialize: unsafe extern "C" fn(*mut mpv_handle) -> c_int,
    pub terminate_destroy: unsafe extern "C" fn(*mut mpv_handle),
    pub set_option: unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int,
    pub set_option_string: unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int,
    pub command: unsafe extern "C" fn(*mut mpv_handle, *mut *const c_char) -> c_int,
    pub get_property: unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int,
    pub get_property_string: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> *mut c_char,
    pub set_property: unsafe extern "C" fn(*mut mpv_handle, *const c_char, c_int, *mut c_void) -> c_int,
    pub set_property_string: unsafe extern "C" fn(*mut mpv_handle, *const c_char, *const c_char) -> c_int,
    pub observe_property: unsafe extern "C" fn(*mut mpv_handle, u64, *const c_char, c_int) -> c_int,
    pub wait_event: unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event,
    pub request_log_messages: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int,
    pub free: unsafe extern "C" fn(*mut c_void),
    pub error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    #[cfg(target_os = "macos")]
    pub render_context_create: unsafe extern "C" fn(
        *mut *mut mpv_render_context,
        *mut mpv_handle,
        *mut mpv_render_param,
    ) -> c_int,
    #[cfg(target_os = "macos")]
    pub render_context_set_update_callback:
        unsafe extern "C" fn(*mut mpv_render_context, Option<mpv_render_update_fn>, *mut c_void),
    #[cfg(target_os = "macos")]
    pub render_context_update: unsafe extern "C" fn(*mut mpv_render_context) -> u64,
    #[cfg(target_os = "macos")]
    pub render_context_render:
        unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int,
    #[cfg(target_os = "macos")]
    pub render_context_report_swap: unsafe extern "C" fn(*mut mpv_render_context),
    #[cfg(target_os = "macos")]
    pub render_context_free: unsafe extern "C" fn(*mut mpv_render_context),
}

impl MpvApi {
    pub fn load() -> Result<Self> {
        let candidates = candidate_library_paths();
        let mut existing_err = None;
        let mut last_err = None;

        for candidate in candidates {
            let existed = candidate.is_file();
            // SAFETY: Loading shared C library from standard candidate path and resolving documented `mpv_*` symbols.
            let attempt = unsafe { Library::new(&candidate) };
            match attempt {
                Ok(lib) => {
                    #[cfg(target_os = "macos")]
                    configure_macos_moltenvk_icd(&candidate);
                    return unsafe { Self::from_library(lib) };
                }
                Err(e) => {
                    if existed && existing_err.is_none() {
                        existing_err = Some((candidate, e));
                    } else {
                        last_err = Some((candidate, e));
                    }
                }
            }
        }

        let detail = existing_err
            .or(last_err)
            .map(|(p, e)| format!("{} ({e})", p.display()))
            .unwrap_or_else(|| "no candidate library paths".into());
        anyhow::bail!("libmpv-2 shared library not found: {detail}")
    }

    unsafe fn from_library(lib: Library) -> Result<Self> {
        unsafe {
            let create = *lib.get(b"mpv_create\0").context("missing mpv_create")?;
            let initialize = *lib.get(b"mpv_initialize\0").context("missing mpv_initialize")?;
            let terminate_destroy = *lib
                .get(b"mpv_terminate_destroy\0")
                .context("missing mpv_terminate_destroy")?;
            let set_option = *lib.get(b"mpv_set_option\0").context("missing mpv_set_option")?;
            let set_option_string = *lib
                .get(b"mpv_set_option_string\0")
                .context("missing mpv_set_option_string")?;
            let command = *lib.get(b"mpv_command\0").context("missing mpv_command")?;
            let get_property = *lib
                .get(b"mpv_get_property\0")
                .context("missing mpv_get_property")?;
            let get_property_string = *lib
                .get(b"mpv_get_property_string\0")
                .context("missing mpv_get_property_string")?;
            let set_property = *lib
                .get(b"mpv_set_property\0")
                .context("missing mpv_set_property")?;
            let set_property_string = *lib
                .get(b"mpv_set_property_string\0")
                .context("missing mpv_set_property_string")?;
            let observe_property = *lib
                .get(b"mpv_observe_property\0")
                .context("missing mpv_observe_property")?;
            let wait_event = *lib.get(b"mpv_wait_event\0").context("missing mpv_wait_event")?;
            let request_log_messages = *lib
                .get(b"mpv_request_log_messages\0")
                .context("missing mpv_request_log_messages")?;
            let free = *lib.get(b"mpv_free\0").context("missing mpv_free")?;
            let error_string = *lib
                .get(b"mpv_error_string\0")
                .context("missing mpv_error_string")?;
            #[cfg(target_os = "macos")]
            let render_context_create = *lib
                .get(b"mpv_render_context_create\0")
                .context("missing mpv_render_context_create")?;
            #[cfg(target_os = "macos")]
            let render_context_set_update_callback = *lib
                .get(b"mpv_render_context_set_update_callback\0")
                .context("missing mpv_render_context_set_update_callback")?;
            #[cfg(target_os = "macos")]
            let render_context_update = *lib
                .get(b"mpv_render_context_update\0")
                .context("missing mpv_render_context_update")?;
            #[cfg(target_os = "macos")]
            let render_context_render = *lib
                .get(b"mpv_render_context_render\0")
                .context("missing mpv_render_context_render")?;
            #[cfg(target_os = "macos")]
            let render_context_report_swap = *lib
                .get(b"mpv_render_context_report_swap\0")
                .context("missing mpv_render_context_report_swap")?;
            #[cfg(target_os = "macos")]
            let render_context_free = *lib
                .get(b"mpv_render_context_free\0")
                .context("missing mpv_render_context_free")?;

            Ok(Self {
                _lib: Arc::new(lib),
                create,
                initialize,
                terminate_destroy,
                set_option,
                set_option_string,
                command,
                get_property,
                get_property_string,
                set_property,
                set_property_string,
                observe_property,
                wait_event,
                request_log_messages,
                free,
                error_string,
                #[cfg(target_os = "macos")]
                render_context_create,
                #[cfg(target_os = "macos")]
                render_context_set_update_callback,
                #[cfg(target_os = "macos")]
                render_context_update,
                #[cfg(target_os = "macos")]
                render_context_render,
                #[cfg(target_os = "macos")]
                render_context_report_swap,
                #[cfg(target_os = "macos")]
                render_context_free,
            })
        }
    }

    pub fn check_err(&self, code: c_int, op: &str) -> Result<()> {
        if code >= 0 {
            return Ok(());
        }
        let msg = unsafe {
            let ptr = (self.error_string)(code);
            if ptr.is_null() {
                "unknown mpv error".to_string()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        };
        anyhow::bail!("mpv {op} failed ({code}): {msg}")
    }
}

fn candidate_library_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(custom) = env::var_os("CANDY_MPV_DLL") {
        out.push(PathBuf::from(custom));
    }

    let names: &[&str] = if cfg!(target_os = "windows") {
        &["libmpv-2.dll", "mpv-2.dll"]
    } else if cfg!(target_os = "macos") {
        &["libmpv.2.dylib", "libmpv.dylib"]
    } else {
        &["libmpv.so.2", "libmpv.so"]
    };

    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for name in names {
            out.push(dir.join(name));
            out.push(dir.join("lib").join(name));
            if cfg!(target_os = "macos")
                && let Some(contents_dir) = dir.parent()
            {
                out.push(contents_dir.join("Frameworks").join(name));
            }
        }
    }
    if let Ok(cwd) = env::current_dir() {
        for name in names {
            out.push(cwd.join(name));
            out.push(cwd.join("bin").join(name));
            out.push(cwd.join("target").join("debug").join(name));
            out.push(cwd.join("target").join("release").join(name));
        }
    }
    for name in names {
        out.push(PathBuf::from(name));
    }
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/opt/homebrew/lib/libmpv.2.dylib"));
        out.push(PathBuf::from("/usr/local/lib/libmpv.2.dylib"));
    }
    out
}

#[cfg(target_os = "macos")]
fn configure_macos_moltenvk_icd(candidate: &std::path::Path) {
    let Some(dir) = candidate.parent() else {
        return;
    };
    let icd = dir.join("vulkan").join("icd.d").join("MoltenVK_icd.json");
    if !icd.is_file() {
        return;
    }
    if env::var_os("VK_DRIVER_FILES").is_none() {
        // SAFETY: Called once during libmpv initialization before Vulkan loader reads ICD paths.
        unsafe { env::set_var("VK_DRIVER_FILES", &icd) };
    }
    if env::var_os("VK_ICD_FILENAMES").is_none() {
        // SAFETY: Called once during libmpv initialization before Vulkan loader reads ICD paths.
        unsafe { env::set_var("VK_ICD_FILENAMES", &icd) };
    }
}

pub fn to_cstring(s: &str) -> Result<CString> {
    CString::new(s).context("interior NUL byte in mpv string")
}
