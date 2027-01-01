//! Windows 7 SP1+ dynamic API loaders for Win8.1+/Win10+ DPI & OS version queries.
//!
//! Avoids static imports of `shcore.dll` (`GetDpiForMonitor`) and Win10 `user32.dll`
//! (`GetDpiForWindow`, `GetSystemMetricsForDpi`) so `candy-platform` passes strict
//! Windows 7 SP1 PE import table audits while delivering full Per-Monitor V2 DPI on Win10/11.

use std::mem::{size_of, transmute};
use std::sync::OnceLock;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    GetDC, GetDeviceCaps, HMONITOR, LOGPIXELSX, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
    ReleaseDC,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SYSTEM_METRICS_INDEX};
use windows::core::{HRESULT, s, w};

type FnGetDpiForWindow = unsafe extern "system" fn(HWND) -> u32;
type FnGetSystemMetricsForDpi = unsafe extern "system" fn(i32, u32) -> i32;
type FnGetDpiForMonitor = unsafe extern "system" fn(HMONITOR, i32, *mut u32, *mut u32) -> HRESULT;
type FnRtlGetVersion = unsafe extern "system" fn(*mut OsVersionInfoW) -> i32;

const MDT_EFFECTIVE_DPI: i32 = 0;

#[repr(C)]
struct OsVersionInfoW {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
}

/// True OS version `(major, minor, build)` queried directly from `ntdll.dll!RtlGetVersion`
/// (unaffected by Windows manifest version-lie shims).
pub fn os_version() -> (u32, u32, u32) {
    static VER: OnceLock<(u32, u32, u32)> = OnceLock::new();
    *VER.get_or_init(|| unsafe {
        let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) else {
            return (6, 1, 7601);
        };
        let Some(proc) = GetProcAddress(ntdll, s!("RtlGetVersion")) else {
            return (6, 1, 7601);
        };
        let rtl_get_version: FnRtlGetVersion = transmute(proc);
        let mut info = OsVersionInfoW {
            dw_os_version_info_size: size_of::<OsVersionInfoW>() as u32,
            dw_major_version: 0,
            dw_minor_version: 0,
            dw_build_number: 0,
            dw_platform_id: 0,
            sz_csd_version: [0; 128],
        };
        if rtl_get_version(&mut info) == 0 {
            (
                info.dw_major_version,
                info.dw_minor_version,
                info.dw_build_number,
            )
        } else {
            (6, 1, 7601)
        }
    })
}

/// True on Windows 10 (10.0.*) and Windows 11.
pub fn is_win10_or_later() -> bool {
    os_version().0 >= 10
}

/// True on Windows 11 (build >= 22000).
pub fn is_win11_or_later() -> bool {
    let (maj, _, build) = os_version();
    maj > 10 || (maj == 10 && build >= 22000)
}

fn system_gdi_dpi() -> u32 {
    unsafe {
        let hdc = GetDC(None);
        if hdc.is_invalid() {
            return 96;
        }
        let dpi = GetDeviceCaps(Some(hdc), LOGPIXELSX);
        let _ = ReleaseDC(None, hdc);
        if dpi >= 96 { dpi as u32 } else { 96 }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(lp_buffer: *mut u16, u_size: u32) -> u32;
}

/// Load a Windows inbox DLL strictly from `%SystemRoot%\System32\` (Win7 SP1-safe without
/// KB2533623's `LOAD_LIBRARY_SEARCH_SYSTEM32`), preventing DLL search-order hijacking when the
/// optional DLL (`shcore.dll`, `dcomp.dll`, etc.) does not exist on stock Windows 7 SP1.
pub fn load_system32_dll(dll_name: &str) -> Option<windows::Win32::Foundation::HMODULE> {
    let mut buf = [0u16; 320];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), 260) } as usize;
    if len == 0 || len >= 260 {
        return None;
    }
    let mut full: Vec<u16> = Vec::with_capacity(len + 1 + dll_name.len() + 1);
    full.extend_from_slice(&buf[..len]);
    if full.last().copied() != Some(b'\\' as u16) {
        full.push(b'\\' as u16);
    }
    full.extend(dll_name.encode_utf16());
    full.push(0);
    unsafe { LoadLibraryW(windows::core::PCWSTR(full.as_ptr())).ok() }
}

/// Win7-safe `GetDpiForMonitor`: dynamically calls `shcore.dll!GetDpiForMonitor` on Win8.1+,
/// falling back cleanly to system GDI DPI on Windows 7 SP1.
pub fn dpi_for_monitor(hmon: HMONITOR) -> u32 {
    static FN_PTR: OnceLock<Option<FnGetDpiForMonitor>> = OnceLock::new();
    let func = *FN_PTR.get_or_init(|| unsafe {
        let hmod = load_system32_dll("shcore.dll")?;
        let proc = GetProcAddress(hmod, s!("GetDpiForMonitor"))?;
        Some(transmute::<
            unsafe extern "system" fn() -> isize,
            FnGetDpiForMonitor,
        >(proc))
    });

    if let Some(f) = func {
        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        if unsafe { f(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok() && dpi_x >= 96 {
            return dpi_x;
        }
    }
    system_gdi_dpi()
}

/// Win7-safe `GetDpiForWindow`: dynamically calls `user32.dll!GetDpiForWindow` on Win10 1607+,
/// falling back to `dpi_for_monitor` (Win8.1) and system GDI DPI (Win7 SP1).
pub fn dpi_for_window(hwnd: HWND) -> u32 {
    static FN_PTR: OnceLock<Option<FnGetDpiForWindow>> = OnceLock::new();
    let func = *FN_PTR.get_or_init(|| unsafe {
        let hmod = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(hmod, s!("GetDpiForWindow"))?;
        Some(transmute::<
            unsafe extern "system" fn() -> isize,
            FnGetDpiForWindow,
        >(proc))
    });

    if let Some(f) = func {
        let dpi = unsafe { f(hwnd) };
        if dpi >= 96 {
            return dpi;
        }
    }
    let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if !hmon.is_invalid() {
        return dpi_for_monitor(hmon);
    }
    system_gdi_dpi()
}

/// Win7-safe `GetSystemMetricsForDpi`: dynamically calls `user32.dll!GetSystemMetricsForDpi` on
/// Win10 1607+, falling back to DPI-scaled `GetSystemMetrics` on Windows 7/8.
pub fn system_metrics_for_dpi(index: SYSTEM_METRICS_INDEX, dpi: u32) -> i32 {
    static FN_PTR: OnceLock<Option<FnGetSystemMetricsForDpi>> = OnceLock::new();
    let func = *FN_PTR.get_or_init(|| unsafe {
        let hmod = GetModuleHandleW(w!("user32.dll")).ok()?;
        let proc = GetProcAddress(hmod, s!("GetSystemMetricsForDpi"))?;
        Some(transmute::<
            unsafe extern "system" fn() -> isize,
            FnGetSystemMetricsForDpi,
        >(proc))
    });

    let safe_dpi = dpi.max(96);
    if let Some(f) = func {
        return unsafe { f(index.0, safe_dpi) };
    }
    let base = unsafe { GetSystemMetrics(index) };
    let sys_dpi = system_gdi_dpi().max(96);
    ((i64::from(base) * i64::from(safe_dpi) + i64::from(sys_dpi / 2)) / i64::from(sys_dpi)) as i32
}
