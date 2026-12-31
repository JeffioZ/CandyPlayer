//! Windows 7 SP1 compatibility delay-load hooks for `combase.dll` -> `ole32.dll`.
//!
//! `windows` / `windows-sys` emit `raw-dylib` imports against `combase.dll` (introduced in
//! Windows 8) for COM allocators (`CoTaskMemAlloc`/`CoTaskMemFree`, `CoInitializeEx`, etc.)
//! and optional WinRT error-info helpers (`RoOriginateLanguageException`, `GetRestrictedErrorInfo`).
//! By linking with `/DELAYLOAD:combase.dll` + `delayimp.lib` and installing MSVC's standard
//! `__pfnDliNotifyHook2` + `__pfnDliFailureHook2`, `CandyPlayer-Win7.exe` has ZERO static
//! `combase.dll` dependency:
//! - On Windows 8/10/11: native `combase.dll` loads normally.
//! - On Windows 7 SP1: `combase.dll` transparently redirects to `ole32.dll`; any Win8+ WinRT
//!   error-reporting symbol absent from `ole32.dll` resolves to a safe no-op stub returning `0`.

#![cfg(target_family = "windows")]

use std::ffi::{CStr, c_char, c_uint, c_void};
use std::ptr;

const DLI_NOTE_PRE_LOAD_LIBRARY: c_uint = 1;
const DLI_FAIL_GET_PROC: c_uint = 4;

#[repr(C)]
pub struct DelayLoadInfo {
    cb: u32,
    pidd: *const c_void,
    ppfn: *const c_void,
    sz_dll: *const c_char,
}

type PfnDliHook = unsafe extern "system" fn(c_uint, *const DelayLoadInfo) -> *const c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(lp_lib_file_name: *const c_char) -> *const c_void;
}

/// Safe no-op stub for Win8+ WinRT error-info helpers (`GetRestrictedErrorInfo`, `SetRestrictedErrorInfo`,
/// `RoOriginateLanguageException`, etc.) if ever invoked on Windows 7 SP1 via `windows-core`.
unsafe extern "system" fn win7_noop_stub() -> isize {
    0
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
        let hmod = unsafe { LoadLibraryA(c"combase.dll".as_ptr()) };
        if !hmod.is_null() {
            return hmod;
        }
        // Windows 7 SP1: `combase.dll` does not exist; COM core exports live in `ole32.dll`.
        return unsafe { LoadLibraryA(c"ole32.dll".as_ptr()) };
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
    if !sz_dll.is_null()
        && unsafe { CStr::from_ptr(sz_dll) }
            .to_bytes()
            .eq_ignore_ascii_case(b"combase.dll")
    {
        return win7_noop_stub as *const c_void;
    }
    ptr::null()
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
