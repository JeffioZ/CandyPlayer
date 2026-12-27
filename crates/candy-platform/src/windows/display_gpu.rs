//! DXGI multi-GPU adapter enumeration, single-GPU detection, and per-monitor HDR10 / luminance probing.

use crate::{GpuAdapterInfo, MonitorDescriptor, RectPx};
use windows::Win32::Foundation::{LPARAM, RECT};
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

fn utf16_z_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}
