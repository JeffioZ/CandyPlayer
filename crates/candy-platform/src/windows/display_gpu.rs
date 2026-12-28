//! DXGI multi-GPU adapter enumeration, single-GPU detection, and per-monitor HDR10 / luminance probing.

use crate::{GpuAdapterInfo, MonitorDescriptor, RectPx};
use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DisplayConfigGetDeviceInfo,
    GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput6,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW,
    MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::core::Interface;

pub fn enumerate_dxgi_gpus() -> Vec<GpuAdapterInfo> {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut gpus = Vec::new();
    let mut idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
        idx += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let name = utf16_z_to_string(&desc.Description);
        let vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
        // Intel Arc discrete GPUs (0x8086) have >= 4 GB dedicated VRAM; AMD/NVIDIA dGPUs >= 2 GB.
        let is_discrete = if desc.VendorId == 0x8086 {
            vram_mb >= 4096
        } else {
            vram_mb >= 2048
        };
        gpus.push(GpuAdapterInfo {
            index: idx - 1,
            name,
            vendor_id: desc.VendorId,
            dedicated_vram_mb: vram_mb,
            is_discrete,
        });
    }
    gpus
}

pub fn enumerate_win32_monitors() -> Vec<MonitorDescriptor> {
    let hdr_outputs = probe_dxgi_hdr_outputs();
    let sdr_white_levels = probe_win32_sdr_white_levels();
    let mut monitors: Vec<MonitorDescriptor> = Vec::new();

    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> windows::core::BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<MonitorDescriptor>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, (&mut info as *mut MONITORINFOEXW).cast()).as_bool() } {
            let name = utf16_z_to_string(&info.szDevice);
            let mut dpi_x = 96u32;
            let mut dpi_y = 96u32;
            let _ = unsafe { GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
            let rc = info.monitorInfo.rcMonitor;
            let work = info.monitorInfo.rcWork;
            let is_primary = (info.monitorInfo.dwFlags & 1) != 0;
            list.push(MonitorDescriptor {
                id: name.clone(),
                name,
                bounds: RectPx {
                    left: rc.left,
                    top: rc.top,
                    right: rc.right,
                    bottom: rc.bottom,
                },
                work_area: RectPx {
                    left: work.left,
                    top: work.top,
                    right: work.right,
                    bottom: work.bottom,
                },
                scale_factor: dpi_x as f32 / 96.0,
                hdr_active: false,
                max_luminance_nits: None,
                sdr_white_level_nits: None,
                is_primary,
            });
        }
        true.into()
    }

    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_proc),
            LPARAM((&mut monitors as *mut Vec<MonitorDescriptor>) as isize),
        );
    }

    for mon in &mut monitors {
        if let Some((_, hdr, nits)) = hdr_outputs.iter().find(|(dev, _, _)| dev == &mon.id) {
            mon.hdr_active = *hdr;
            mon.max_luminance_nits = *nits;
        }
        if let Some((_, sdr_nits)) = sdr_white_levels.iter().find(|(dev, _)| dev == &mon.id) {
            mon.sdr_white_level_nits = Some(*sdr_nits);
        }
    }
    monitors
}

pub fn query_work_area_at(screen_x: i32, screen_y: i32) -> RectPx {
    let pt = windows::Win32::Foundation::POINT {
        x: screen_x,
        y: screen_y,
    };
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(hmon, (&mut info as *mut MONITORINFOEXW).cast()).as_bool() } {
        let w = info.monitorInfo.rcWork;
        RectPx {
            left: w.left,
            top: w.top,
            right: w.right,
            bottom: w.bottom,
        }
    } else {
        RectPx {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }
    }
}

pub fn query_monitor_full_rect_at(screen_x: i32, screen_y: i32) -> RectPx {
    let pt = windows::Win32::Foundation::POINT {
        x: screen_x,
        y: screen_y,
    };
    let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(hmon, (&mut info as *mut MONITORINFOEXW).cast()).as_bool() } {
        let m = info.monitorInfo.rcMonitor;
        RectPx {
            left: m.left,
            top: m.top,
            right: m.right,
            bottom: m.bottom,
        }
    } else {
        RectPx {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    }
}

fn probe_dxgi_hdr_outputs() -> Vec<(String, bool, Option<u32>)> {
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut a_idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(a_idx) } {
        a_idx += 1;
        out.extend(probe_adapter_outputs(&adapter));
    }
    out
}

fn probe_adapter_outputs(adapter: &IDXGIAdapter1) -> Vec<(String, bool, Option<u32>)> {
    let mut list = Vec::new();
    let mut o_idx = 0u32;
    while let Ok(output) = unsafe { adapter.EnumOutputs(o_idx) } {
        o_idx += 1;
        if let Ok(out6) = output.cast::<IDXGIOutput6>()
            && let Ok(desc1) = unsafe { out6.GetDesc1() }
        {
            let dev = utf16_z_to_string(&desc1.DeviceName);
            let hdr = desc1.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
            let nits = (desc1.MaxLuminance > 100.0).then_some(desc1.MaxLuminance.round() as u32);
            list.push((dev, hdr, nits));
        }
    }
    list
}

fn probe_win32_sdr_white_levels() -> Vec<(String, u32)> {
    let mut path_count = 0u32;
    let mut mode_count = 0u32;
    let rc = unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
    };
    if rc != ERROR_SUCCESS || path_count == 0 {
        return Vec::new();
    }

    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    let rc = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
    };
    if rc != ERROR_SUCCESS {
        return Vec::new();
    }
    paths.truncate(path_count as usize);

    let mut out = Vec::with_capacity(paths.len());
    for path in &paths {
        let mut src_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        let src_rc = unsafe {
            DisplayConfigGetDeviceInfo(
                (&mut src_name as *mut DISPLAYCONFIG_SOURCE_DEVICE_NAME).cast(),
            )
        };
        if src_rc != 0 {
            continue;
        }
        let dev_name = utf16_z_to_string(&src_name.viewGdiDeviceName);
        if dev_name.is_empty() {
            continue;
        }

        let mut sdr_info = DISPLAYCONFIG_SDR_WHITE_LEVEL {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                size: size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            SDRWhiteLevel: 0,
        };
        let sdr_rc = unsafe {
            DisplayConfigGetDeviceInfo(
                (&mut sdr_info as *mut DISPLAYCONFIG_SDR_WHITE_LEVEL).cast(),
            )
        };
        if sdr_rc == 0 && sdr_info.SDRWhiteLevel > 0 {
            // Microsoft spec: SDRWhiteLevel is in units of 1/1000 of 80 nits (e.g. 2500 => 200 nits).
            let nits = ((sdr_info.SDRWhiteLevel as f64 / 1000.0) * 80.0)
                .round()
                .clamp(80.0, 480.0) as u32;
            out.push((dev_name, nits));
        }
    }
    out
}

fn utf16_z_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}
