//! Windows 7 SP1 compatibility delay-load hook for `combase.dll` -> `ole32.dll`.
//!
//! `windows-sys` emits `raw-dylib` imports for `CoTaskMemAlloc` / `CoTaskMemFree` against
//! `combase.dll` (introduced in Windows 8), even though both symbols have lived in `ole32.dll`
//! since Windows 95. By linking with `/DELAYLOAD:combase.dll` + `delayimp.lib` and installing
//! MSVC's standard `__pfnDliNotifyHook2`, `CandyPlayer-Win7.exe` has ZERO static `combase.dll`
//! dependency and transparently falls back to `ole32.dll` on Windows 7 SP1.

#![cfg(target_family = "windows")]

use std::ffi::{CStr, c_char, c_uint, c_void};
use std::ptr;

const DLI_NOTE_PRE_LOAD_LIBRARY: c_uint = 1;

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

unsafe extern "system" fn combase_win7_delay_hook(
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
        // Windows 7 SP1: `combase.dll` does not exist; `CoTaskMemAlloc` & `CoTaskMemFree` live in `ole32.dll`.
        return unsafe { LoadLibraryA(c"ole32.dll".as_ptr()) };
    }
    ptr::null()
}

/// Standard MSVC delay-load helper notification hook (`<delayimp.h>`).
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
#[used]
pub static __pfnDliNotifyHook2: PfnDliHook = combase_win7_delay_hook;
