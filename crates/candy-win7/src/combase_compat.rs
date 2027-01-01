//! Windows 7 SP1 compatibility delay-load hooks for `combase.dll` -> `ole32.dll`.
//!
//! `windows` / `windows-sys` emit `raw-dylib` imports against `combase.dll` (introduced in
//! Windows 8) for COM allocators (`CoTaskMemAlloc`/`CoTaskMemFree`, `CoInitializeEx`, etc.)
//! and optional WinRT error-info helpers (`RoOriginateLanguageException`, `GetRestrictedErrorInfo`).
//! By linking with `/DELAYLOAD:combase.dll` + `delayimp.lib` and installing MSVC's standard
//! `__pfnDliNotifyHook2` + `__pfnDliFailureHook2`, `CandyPlayer-Win7.exe` has ZERO static
//! `combase.dll` dependency:
//! - Loads strictly from `%SystemRoot%\System32\` via `GetSystemDirectoryW` to prevent DLL
//!   search-order hijacking on stock Windows 7 SP1 (where `combase.dll` does not exist).
//! - On Windows 8/10/11: native `System32\combase.dll` loads normally.
//! - On Windows 7 SP1: redirects to `System32\ole32.dll`; known Win8+ WinRT error-info helpers
//!   resolve to a safe `0` (`S_OK`/`FALSE`) no-op stub, while any unexpected missing symbol
//!   returns `E_NOTIMPL` (`0x80004001`) instead of falsely succeeding.

#![cfg(target_family = "windows")]

use std::ffi::{CStr, c_char, c_uint, c_void};
use std::ptr;

const DLI_NOTE_PRE_LOAD_LIBRARY: c_uint = 1;
const DLI_FAIL_GET_PROC: c_uint = 4;

#[repr(C)]
union DelayLoadProcName {
    sz_proc_name: *const c_char,
    dw_ordinal: u32,
}

#[repr(C)]
struct DelayLoadProc {
    f_import_by_name: i32,
    proc: DelayLoadProcName,
}

#[repr(C)]
pub struct DelayLoadInfo {
    cb: u32,
    pidd: *const c_void,
    ppfn: *const c_void,
    sz_dll: *const c_char,
    dlp: DelayLoadProc,
}

type PfnDliHook = unsafe extern "system" fn(c_uint, *const DelayLoadInfo) -> *const c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(lp_buffer: *mut u16, u_size: u32) -> u32;
    fn LoadLibraryW(lp_lib_file_name: *const u16) -> *const c_void;
}

unsafe fn load_system32_dll_w(dll_ascii: &str) -> *const c_void {
    let mut buf = [0u16; 320];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), 260) } as usize;
    if len == 0 || len >= 260 {
        return ptr::null();
    }
    let mut path_utf16: Vec<u16> = Vec::with_capacity(len + 1 + dll_ascii.len() + 1);
    path_utf16.extend_from_slice(&buf[..len]);
    if path_utf16.last().copied() != Some(b'\\' as u16) {
        path_utf16.push(b'\\' as u16);
    }
    path_utf16.extend(dll_ascii.encode_utf16());
    path_utf16.push(0);
    unsafe { LoadLibraryW(path_utf16.as_ptr()) }
}

/// Safe no-op stub for Win8+ WinRT error-info helpers (`GetRestrictedErrorInfo`,
/// `SetRestrictedErrorInfo`, `RoOriginateLanguageException`, etc.) on Windows 7 SP1.
unsafe extern "system" fn win7_error_info_noop_stub() -> isize {
    0
}

/// Fallback stub returning `E_NOTIMPL` (`0x80004001`) for any unexpected missing `combase.dll` symbol.
unsafe extern "system" fn win7_not_impl_stub() -> isize {
    0x8000_4001u32 as i32 as isize
}

fn is_safe_winrt_error_helper(name: &[u8]) -> bool {
    matches!(
        name,
        b"GetRestrictedErrorInfo"
            | b"SetRestrictedErrorInfo"
            | b"RoOriginateLanguageException"
            | b"RoOriginateError"
            | b"RoOriginateErrorW"
            | b"RoTransformError"
            | b"RoTransformErrorW"
    )
}

unsafe extern "system" fn combase_win7_delay_notify(
    dli_notify: c_uint,
    pdli: *const DelayLoadInfo,
) -> *const c_void {
    if dli_notify != DLI_NOTE_PRE_LOAD_LIBRARY || pdli.is_null() {
        return ptr::null();
    }
    let sz_dll = unsafe { (*pdli).sz_dll };
    if sz_dll.is_null() {
        return ptr::null();
    }
    let dll_name = unsafe { CStr::from_ptr(sz_dll) }.to_bytes();
    if dll_name.eq_ignore_ascii_case(b"combase.dll") {
        let hmod = unsafe { load_system32_dll_w("combase.dll") };
        if !hmod.is_null() {
            return hmod;
        }
        // Windows 7 SP1: `combase.dll` does not exist; COM core exports live in `System32\ole32.dll`.
        return unsafe { load_system32_dll_w("ole32.dll") };
    }
    ptr::null()
}

unsafe extern "system" fn combase_win7_delay_failure(
    dli_notify: c_uint,
    pdli: *const DelayLoadInfo,
) -> *const c_void {
    if dli_notify != DLI_FAIL_GET_PROC || pdli.is_null() {
        return ptr::null();
    }
    let sz_dll = unsafe { (*pdli).sz_dll };
    if sz_dll.is_null()
        || !unsafe { CStr::from_ptr(sz_dll) }
            .to_bytes()
            .eq_ignore_ascii_case(b"combase.dll")
    {
        return ptr::null();
    }
    let dlp = unsafe { &(*pdli).dlp };
    if dlp.f_import_by_name != 0 {
        let proc_ptr = unsafe { dlp.proc.sz_proc_name };
        if !proc_ptr.is_null() {
            let sym = unsafe { CStr::from_ptr(proc_ptr) }.to_bytes();
            if is_safe_winrt_error_helper(sym) {
                return win7_error_info_noop_stub as *const c_void;
            }
        }
    }
    win7_not_impl_stub as *const c_void
}

/// Standard MSVC delay-load helper notification hook (`<delayimp.h>`).
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
#[used]
pub static __pfnDliNotifyHook2: PfnDliHook = combase_win7_delay_notify;

/// Standard MSVC delay-load helper failure hook (`<delayimp.h>`).
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
#[used]
pub static __pfnDliFailureHook2: PfnDliHook = combase_win7_delay_failure;
