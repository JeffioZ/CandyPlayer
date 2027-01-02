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
pub type mpv_render_context = c_void;
pub type mpv_render_update_fn = unsafe extern "C" fn(*mut c_void);
pub type mpv_opengl_get_proc_address_fn =
    unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

#[repr(C)]
pub struct mpv_render_param {
    pub param_type: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_opengl_init_params {
    pub get_proc_address: mpv_opengl_get_proc_address_fn,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub struct mpv_opengl_fbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;
pub const MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;

pub const MPV_RENDER_UPDATE_FRAME: u64 = 1 << 0;

pub const MPV_FORMAT_STRING: c_int = 1;
pub const MPV_FORMAT_FLAG: c_int = 3;
pub const MPV_FORMAT_INT64: c_int = 4;
pub const MPV_FORMAT_DOUBLE: c_int = 5;

pub const MPV_EVENT_NONE: c_int = 0;
pub const MPV_EVENT_SHUTDOWN: c_int = 1;
pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
pub const MPV_EVENT_START_FILE: c_int = 6;
pub const MPV_EVENT_END_FILE: c_int = 7;
pub const MPV_EVENT_FILE_LOADED: c_int = 8;

pub const MPV_END_FILE_REASON_ERROR: c_int = 4;

#[repr(C)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct mpv_event_start_file {
    pub playlist_entry_id: i64,
}

#[repr(C)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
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
    pub wait_event: unsafe extern "C" fn(*mut mpv_handle, c_double) -> *mut mpv_event,
    pub request_log_messages: unsafe extern "C" fn(*mut mpv_handle, *const c_char) -> c_int,
    pub free: unsafe extern "C" fn(*mut c_void),
    pub error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    pub render_context_create: unsafe extern "C" fn(
        *mut *mut mpv_render_context,
        *mut mpv_handle,
        *mut mpv_render_param,
    ) -> c_int,
    pub render_context_set_update_callback:
        unsafe extern "C" fn(*mut mpv_render_context, Option<mpv_render_update_fn>, *mut c_void),
    pub render_context_update: unsafe extern "C" fn(*mut mpv_render_context) -> u64,
    pub render_context_render:
        unsafe extern "C" fn(*mut mpv_render_context, *mut mpv_render_param) -> c_int,
    pub render_context_report_swap: unsafe extern "C" fn(*mut mpv_render_context),
    pub render_context_free: unsafe extern "C" fn(*mut mpv_render_context),
}

macro_rules! load_sym {
    ($lib:expr, $sym:literal) => {
        *$lib
            .get(concat!($sym, "\0").as_bytes())
            .with_context(|| concat!("missing ", $sym))?
    };
}

impl MpvApi {
    pub fn load() -> Result<Self> {
        Self::load_with_override(None)
    }

    pub fn load_with_override(custom_path: Option<&std::path::Path>) -> Result<Self> {
        if let Some(path) = custom_path {
            let existed = path.is_file();
            // SAFETY: Loading shared C library from user-selected path and resolving documented `mpv_*` symbols.
            return match unsafe { Library::new(path) } {
                Ok(lib) => unsafe { Self::from_library(lib) },
                Err(e) if existed => {
                    anyhow::bail!("libmpv found at {} but failed to load: {e}", path.display())
                }
                Err(e) => {
                    anyhow::bail!("libmpv shared library not found: {} ({e})", path.display())
                }
            };
        }

        let mut existing_err = None;
        let mut last_err = None;

        for candidate in candidate_library_paths() {
            let existed = candidate.is_file();
            // SAFETY: Loading shared C library from trusted candidate paths and resolving documented `mpv_*` symbols.
            match unsafe { Library::new(&candidate) } {
                Ok(lib) => return unsafe { Self::from_library(lib) },
                Err(e) => {
                    if existed && existing_err.is_none() {
                        existing_err = Some((candidate, e));
                    } else {
                        last_err = Some((candidate, e));
                    }
                }
            }
        }

        if let Some((p, e)) = existing_err {
            anyhow::bail!("libmpv found at {} but failed to load: {e}", p.display());
        }
        let detail = last_err
            .map(|(p, e)| format!("{} ({e})", p.display()))
            .unwrap_or_else(|| "no candidate library paths".into());
        anyhow::bail!("libmpv shared library not found: {detail}")
    }

    unsafe fn from_library(lib: Library) -> Result<Self> {
        unsafe {
            let create = load_sym!(lib, "mpv_create");
            let initialize = load_sym!(lib, "mpv_initialize");
            let terminate_destroy = load_sym!(lib, "mpv_terminate_destroy");
            let set_option = load_sym!(lib, "mpv_set_option");
            let set_option_string = load_sym!(lib, "mpv_set_option_string");
            let command = load_sym!(lib, "mpv_command");
            let get_property = load_sym!(lib, "mpv_get_property");
            let get_property_string = load_sym!(lib, "mpv_get_property_string");
            let set_property = load_sym!(lib, "mpv_set_property");
            let set_property_string = load_sym!(lib, "mpv_set_property_string");
            let wait_event = load_sym!(lib, "mpv_wait_event");
            let request_log_messages = load_sym!(lib, "mpv_request_log_messages");
            let free = load_sym!(lib, "mpv_free");
            let error_string = load_sym!(lib, "mpv_error_string");
            let render_context_create = load_sym!(lib, "mpv_render_context_create");
            let render_context_set_update_callback =
                load_sym!(lib, "mpv_render_context_set_update_callback");
            let render_context_update = load_sym!(lib, "mpv_render_context_update");
            let render_context_render = load_sym!(lib, "mpv_render_context_render");
            let render_context_report_swap = load_sym!(lib, "mpv_render_context_report_swap");
            let render_context_free = load_sym!(lib, "mpv_render_context_free");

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
                wait_event,
                request_log_messages,
                free,
                error_string,
                render_context_create,
                render_context_set_update_callback,
                render_context_update,
                render_context_render,
                render_context_report_swap,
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
    // Development workspace subdirs only (never bare CWD to avoid DLL search-order hijacking).
    if let Ok(cwd) = env::current_dir() {
        for name in names {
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

pub fn expected_libmpv_filename() -> &'static str {
    if cfg!(target_os = "windows") {
        "libmpv-2.dll"
    } else if cfg!(target_os = "macos") {
        "libmpv.2.dylib"
    } else {
        "libmpv.so.2"
    }
}

/// Canonical directory where the user should place the shared `libmpv` library.
/// On macOS `.app` bundles this resolves to `Contents/Frameworks`; everywhere else it resolves to
/// the executable directory.
pub fn preferred_libmpv_install_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;
    if cfg!(target_os = "macos")
        && dir.file_name().and_then(|s| s.to_str()) == Some("MacOS")
        && let Some(contents) = dir.parent()
        && contents.file_name().and_then(|s| s.to_str()) == Some("Contents")
    {
        return Some(contents.join("Frameworks"));
    }
    Some(dir.to_path_buf())
}

/// Returns `true` if `path` looks like a platform shared library that the user dragged or picked
/// to supply `libmpv` (`*.dll` on Windows, `*.dylib` on macOS, `*.so` / `*.so.*` on Linux).
pub fn is_candidate_libmpv_file(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    if cfg!(target_os = "windows") {
        lower.ends_with(".dll")
    } else if cfg!(target_os = "macos") {
        lower.ends_with(".dylib")
    } else {
        lower.ends_with(".so") || lower.contains(".so.")
    }
}

pub fn to_cstring(s: &str) -> Result<CString> {
    CString::new(s).context("interior NUL byte in mpv string")
}
