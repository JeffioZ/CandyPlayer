//! Laptop battery telemetry (shown ONLY in fullscreen) and `SetThreadExecutionState` display sleep inhibition.

use crate::BatteryStatus;
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetSystemPowerStatus,
    SYSTEM_POWER_STATUS, SetThreadExecutionState,
};

pub fn query_win32_battery() -> BatteryStatus {
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_err() {
        return BatteryStatus::default();
    }
    // BatteryFlag 128 = No system battery (desktop PC -> hide battery chip even in fullscreen!)
    if (st.BatteryFlag & 128) != 0 || st.BatteryLifePercent > 100 {
        return BatteryStatus::default();
    }
    let pct = st.BatteryLifePercent;
    let charging = st.ACLineStatus == 1 || (st.BatteryFlag & 8) != 0;
    let remaining_minutes = (st.BatteryLifeTime != u32::MAX && st.BatteryLifeTime > 0)
        .then_some(st.BatteryLifeTime / 60);

    BatteryStatus {
        has_battery: true,
        is_charging: charging,
        percent: pct,
        is_low_20_percent: !charging && pct <= 20,
        remaining_minutes,
    }
}

/// Prevent screen turn-off & sleep during active video playback; release immediately when paused or in pure-audio mode.
pub fn update_execution_wake_lock(prevent_display_sleep: bool) {
    let flags = if prevent_display_sleep {
        ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    unsafe {
        let _ = SetThreadExecutionState(flags);
    }
}

#[repr(C)]
struct WinSystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(lp_system_time: *mut WinSystemTime);
    fn CreateMutexW(
        lp_mutex_attributes: *const std::ffi::c_void,
        b_initial_owner: i32,
        lp_name: *const u16,
    ) -> isize;
    fn CloseHandle(h_object: isize) -> i32;
    fn GetLastError() -> u32;
}

#[link(name = "powrprof")]
unsafe extern "system" {
    fn SetSuspendState(b_hibernate: u8, b_force: u8, b_wakeup_events_disabled: u8) -> u8;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenInputDesktop(dw_flags: u32, f_inherit: i32, dw_desired_access: u32) -> isize;
    fn CloseDesktop(h_desktop: isize) -> i32;
    fn LockWorkStation() -> i32;
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> isize;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
}

/// Format current local wall-clock time as `HH:MM` via Win32 `GetLocalTime`.
pub fn win32_local_clock_hhmm() -> String {
    let mut st = WinSystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}", st.hour, st.minute)
}

/// Returns seconds elapsed since local midnight via Win32 `GetLocalTime`.
pub fn win32_seconds_since_midnight() -> i64 {
    let mut st = WinSystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    i64::from(st.hour) * 3600 + i64::from(st.minute) * 60 + i64::from(st.second)
}

/// Returns `true` when the Windows interactive desktop is locked (Win+L / screensaver / UAC secure desktop).
pub fn is_win32_session_locked() -> bool {
    unsafe {
        let hdesk = OpenInputDesktop(0, 0, 0x0001);
        if hdesk == 0 {
            true
        } else {
            let _ = CloseDesktop(hdesk);
            false
        }
    }
}

/// Reveal a file in Windows Explorer with the item selected, or open the folder if it is a directory.
pub fn reveal_in_explorer(path: &std::path::Path) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new("explorer.exe");
    if path.is_dir() {
        cmd.arg(path);
    } else {
        cmd.arg(format!("/select,{}", path.display()));
    }
    cmd.creation_flags(0x0800_0000);
    let _ = cmd.spawn()?;
    Ok(())
}

/// Open a directory in Windows Explorer (creating it first if missing).
pub fn open_directory_in_explorer(dir: &std::path::Path) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    if !dir.exists() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.arg(dir).creation_flags(0x0800_0000);
    let _ = cmd.spawn()?;
    Ok(())
}

/// Execute OS power action (`Sleep` / `LockScreen` / `Shutdown`).
pub fn execute_win32_power_action(action: crate::SystemPowerAction) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    match action {
        crate::SystemPowerAction::LockScreen => {
            if unsafe { LockWorkStation() } == 0 {
                anyhow::bail!("LockWorkStation failed");
            }
            Ok(())
        }
        crate::SystemPowerAction::Sleep => {
            // Direct Win32 `SetSuspendState(Hibernate=0, Force=0, DisableWake=0)` enters S3/S0ix Sleep
            // instead of rundll32's broken calling convention that accidentally triggers Hibernate.
            if unsafe { SetSuspendState(0, 0, 0) } == 0 {
                anyhow::bail!("SetSuspendState(Sleep) failed");
            }
            Ok(())
        }
        crate::SystemPowerAction::Shutdown => {
            let mut cmd = std::process::Command::new("shutdown.exe");
            cmd.args(["/s", "/t", "0"]).creation_flags(0x0800_0000);
            let _ = cmd.spawn()?;
            Ok(())
        }
    }
}

/// Acquire named Win32 mutex for single-instance mode; if already running, restore & focus existing window.
pub fn try_acquire_single_instance_mutex() -> bool {
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const SW_RESTORE: i32 = 9;
    let name: Vec<u16> = "Local\\CandyPlayer_SingleInstance_Mutex\0"
        .encode_utf16()
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if handle != 0 && GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            let title: Vec<u16> = "CandyPlayer\0".encode_utf16().collect();
            let existing = FindWindowW(std::ptr::null(), title.as_ptr());
            if existing != 0 {
                crate::windows::video_host::DualLayerHdrHost::set_stealth_cloaked_raw(
                    existing, false,
                );
                let _ = ShowWindow(existing, SW_RESTORE);
                let _ = SetForegroundWindow(existing);
            }
            return false;
        }
    }
    true
}
