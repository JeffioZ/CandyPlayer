//! On-demand lazy dynamic FFI (`libloading`) for `libmediainfo` (`MediaInfoA_*`) with pure-Rust fallback report.

use candy_core::audio_meta::tags::read_audio_metadata;
use libloading::Library;
use std::env;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static MEDIAINFO_LIB: OnceLock<Option<Library>> = OnceLock::new();

fn load_mediainfo_lib() -> Option<&'static Library> {
    MEDIAINFO_LIB
        .get_or_init(|| {
            let candidates: &[&str] = if cfg!(target_os = "windows") {
                &["MediaInfo.dll", "libmediainfo-0.dll"]
            } else if cfg!(target_os = "macos") {
                &[
                    "libmediainfo.0.dylib",
                    "libmediainfo.dylib",
                    "/opt/homebrew/lib/libmediainfo.dylib",
                ]
            } else {
                &["libmediainfo.so.0", "libmediainfo.so"]
            };

            let mut search = Vec::new();
            if let Ok(exe) = env::current_exe()
                && let Some(dir) = exe.parent()
            {
                for name in candidates {
                    search.push(dir.join(name));
                }
            }
            for name in candidates {
                search.push(PathBuf::from(name));
            }
            search
                .into_iter()
                .find_map(|p| unsafe { Library::new(p).ok() })
        })
        .as_ref()
}

/// Inspect a media file via `MediaInfo.dll` / `libmediainfo.dylib` if available, else generate a clean built-in report.
pub fn inspect_mediainfo_report(path: &Path) -> String {
    if let Some(native_report) = try_native_mediainfo(path)
        && !native_report.trim().is_empty()
    {
        return native_report;
    }
    build_fallback_report(path)
}

fn try_native_mediainfo(path: &Path) -> Option<String> {
    let lib = load_mediainfo_lib()?;

    unsafe {
        let mi_new: unsafe extern "C" fn() -> *mut c_void = *lib.get(b"MediaInfoA_New\0").ok()?;
        let mi_open: unsafe extern "C" fn(*mut c_void, *const c_char) -> usize =
            *lib.get(b"MediaInfoA_Open\0").ok()?;
        let mi_inform: unsafe extern "C" fn(*mut c_void, usize) -> *const c_char =
            *lib.get(b"MediaInfoA_Inform\0").ok()?;
        let mi_close: unsafe extern "C" fn(*mut c_void) = *lib.get(b"MediaInfoA_Close\0").ok()?;
        let mi_delete: unsafe extern "C" fn(*mut c_void) = *lib.get(b"MediaInfoA_Delete\0").ok()?;
        let mi_option: Option<
            unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> *const c_char,
        > = lib.get(b"MediaInfoA_Option\0").ok().map(|s| *s);

        let handle = mi_new();
        if handle.is_null() {
            return None;
        }
        if let Some(opt_fn) = mi_option
            && let (Ok(k), Ok(v)) = (CString::new("CharSet"), CString::new("UTF-8"))
        {
            let _ = opt_fn(handle, k.as_ptr(), v.as_ptr());
        }
        let out = CString::new(path.to_string_lossy().as_ref())
            .ok()
            .and_then(|c_path| {
                let opened = mi_open(handle, c_path.as_ptr());
                if opened != 0 {
                    let ptr = mi_inform(handle, 0);
                    (!ptr.is_null()).then(|| CStr::from_ptr(ptr).to_string_lossy().into_owned())
                } else {
                    None
                }
            });
        mi_close(handle);
        mi_delete(handle);
        out
    }
}

fn build_fallback_report(path: &Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("unknown")
        .to_ascii_uppercase();

    let Ok(meta) = fs::metadata(path) else {
        return format!(
            "General\nComplete name : {}\nFormat        : {ext}\nStatus        : 文件不存在或无法访问\n",
            path.display()
        );
    };

    let size_mb = meta.len() as f64 / (1024.0 * 1024.0);
    let mut report = format!(
        "General\nComplete name : {}\nFormat        : {ext}\nFile size     : {size_mb:.2} MiB\n",
        path.display()
    );

    if let Some(audio) = read_audio_metadata(path) {
        report.push_str("\nAudio\n");
        if let Some(sr) = audio.sample_rate_hz {
            report.push_str(&format!("Sampling rate : {sr} Hz\n"));
        }
        if let Some(bd) = audio.bit_depth {
            report.push_str(&format!("Bit depth     : {bd} bits\n"));
        }
        if let Some(ch) = audio.channels {
            report.push_str(&format!("Channel(s)    : {ch}\n"));
        }
        if let Some(rg) = audio.replaygain_track_db {
            report.push_str(&format!("ReplayGain    : {rg:+.2} dB\n"));
        }
    }
    report
}
