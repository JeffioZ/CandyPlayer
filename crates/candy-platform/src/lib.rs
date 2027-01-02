//! Cross-platform OS capabilities Trait + Windows 10/11 & macOS conditional implementations.

#[cfg(target_os = "macos")]
pub mod macos;
pub mod video_host;
#[cfg(target_os = "windows")]
pub mod windows;

pub use video_host::VideoHost;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuAdapterInfo {
    pub index: u32,
    pub name: String,
    pub vendor_id: u32,
    pub dedicated_vram_mb: u64,
    pub is_discrete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RectPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectPx {
    pub fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorDescriptor {
    pub id: String,
    pub name: String,
    pub bounds: RectPx,
    pub work_area: RectPx,
    pub scale_factor: f32,
    pub hdr_active: bool,
    pub max_luminance_nits: Option<u32>,
    #[serde(default)]
    pub sdr_white_level_nits: Option<u32>,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BatteryStatus {
    pub has_battery: bool,
    pub is_charging: bool,
    pub percent: u8,
    pub is_low_20_percent: bool,
    pub remaining_minutes: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskbarPlaybackState {
    #[default]
    NoProgress,
    NormalPlaying,
    PausedAmber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemPowerAction {
    Sleep,
    LockScreen,
    Shutdown,
}

pub trait PlatformServices: Send + Sync {
    fn enumerate_gpus(&self) -> Vec<GpuAdapterInfo> {
        Vec::new()
    }
    fn enumerate_monitors(&self) -> Vec<MonitorDescriptor>;
    fn monitor_work_area_at(&self, screen_x: i32, screen_y: i32) -> RectPx;
    fn read_battery_status(&self) -> BatteryStatus {
        BatteryStatus::default()
    }
    fn set_keep_screen_awake(&self, _prevent_display_sleep: bool) {}
    fn enumerate_system_ui_fonts(&self) -> Vec<String> {
        Vec::new()
    }
    fn apply_file_associations(&self, _extensions: &[String]) -> Result<usize> {
        Ok(0)
    }
    fn open_os_default_apps_settings(&self) -> Result<()> {
        Ok(())
    }
    fn open_os_hdr_calibration_tool(&self) -> Result<()> {
        Ok(())
    }
    fn store_credential(&self, _target: &str, _username: &str, _secret: &str) -> Result<()> {
        Ok(())
    }
    fn load_credential(&self, _target: &str) -> Result<Option<(String, String)>> {
        Ok(None)
    }
    fn set_cursor_visible(&self, _visible: bool) {}
    fn extract_media_thumbnail_bgra(
        &self,
        _path: &std::path::Path,
        _width: u32,
        _height: u32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        None
    }
    fn reveal_in_file_manager(&self, _path: &std::path::Path) -> Result<()> {
        Ok(())
    }
    fn open_directory(&self, _dir: &std::path::Path) -> Result<()> {
        Ok(())
    }
    fn execute_system_power_action(&self, _action: SystemPowerAction) -> Result<()> {
        Ok(())
    }
    fn is_session_locked(&self) -> bool {
        false
    }
    fn set_explorer_context_menu(&self, _enabled: bool) -> Result<()> {
        Ok(())
    }
    fn local_clock_hhmm(&self) -> String {
        #[cfg(unix)]
        {
            posix_local_clock_hhmm()
        }
        #[cfg(not(unix))]
        {
            String::new()
        }
    }
}

/// Zero-subprocess POSIX local wall-clock `HH:MM` via `time()` + `localtime_r()` (replaces 8.3/s `/bin/date` spawns).
#[cfg(unix)]
pub(crate) fn posix_local_clock_hhmm() -> String {
    #[repr(C)]
    struct PosixTm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: isize,
        tm_zone: *const std::ffi::c_char,
    }
    unsafe extern "C" {
        fn time(tloc: *mut i64) -> i64;
        fn localtime_r(timep: *const i64, result: *mut PosixTm) -> *mut PosixTm;
    }
    let mut now = 0i64;
    let mut tm = PosixTm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        tm_gmtoff: 0,
        tm_zone: std::ptr::null(),
    };
    unsafe {
        time(&mut now);
        if localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
    }
    format!("{:02}:{:02}", tm.tm_hour.clamp(0, 23), tm.tm_min.clamp(0, 59))
}

/// Returns the Unix timestamp (seconds) of today's local midnight (`00:00:00` local time)
/// without adding external date/time dependencies, so history grouping aligns to local calendar days.
pub fn local_day_start_unix_secs() -> i64 {
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    #[cfg(unix)]
    {
        #[repr(C)]
        struct PosixTm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: isize,
            tm_zone: *const std::ffi::c_char,
        }
        unsafe extern "C" {
            fn localtime_r(timep: *const i64, result: *mut PosixTm) -> *mut PosixTm;
        }
        let mut tm = PosixTm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: std::ptr::null(),
        };
        let ok = unsafe { !localtime_r(&now_unix, &mut tm).is_null() };
        if ok {
            let secs_since_midnight = i64::from(tm.tm_hour.clamp(0, 23)) * 3600
                + i64::from(tm.tm_min.clamp(0, 59)) * 60
                + i64::from(tm.tm_sec.clamp(0, 59));
            return now_unix - secs_since_midnight;
        }
    }
    #[cfg(target_os = "windows")]
    {
        return now_unix - windows::power::win32_seconds_since_midnight();
    }
    #[allow(unreachable_code)]
    {
        now_unix - now_unix.rem_euclid(86_400)
    }
}

/// Query whether the OS user prefers reduced motion (cached with a lightweight 3s refresh on Windows).
pub fn prefers_reduced_motion() -> bool {
    #[cfg(target_os = "windows")]
    {
        return windows::window_anim::query_os_reduced_motion();
    }
    #[cfg(target_os = "macos")]
    {
        use std::sync::OnceLock;
        static REDUCED: OnceLock<bool> = OnceLock::new();
        return *REDUCED.get_or_init(|| {
            std::process::Command::new("/usr/bin/defaults")
                .args(["read", "com.apple.universalaccess", "reduceMotion"])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .is_some_and(|s| s.trim() == "1")
        });
    }
    #[allow(unreachable_code)]
    false
}

/// Attempt to acquire the single-instance OS mutex. Returns `false` if another instance is already active.
pub fn acquire_single_instance_lock() -> bool {
    #[cfg(target_os = "windows")]
    {
        return windows::power::try_acquire_single_instance_mutex();
    }
    #[cfg(target_os = "macos")]
    {
        return macos::power::try_acquire_single_instance_lock();
    }
    #[allow(unreachable_code)]
    true
}

pub fn create_platform_services() -> Arc<dyn PlatformServices> {
    #[cfg(target_os = "windows")]
    {
        return Arc::new(windows::WindowsPlatformServices::new());
    }
    #[cfg(target_os = "macos")]
    {
        return Arc::new(macos::MacPlatformServices::new());
    }
    #[allow(unreachable_code)]
    Arc::new(FallbackPlatformServices)
}

struct FallbackPlatformServices;

impl PlatformServices for FallbackPlatformServices {
    fn enumerate_monitors(&self) -> Vec<MonitorDescriptor> {
        vec![MonitorDescriptor {
            id: "primary".into(),
            name: "Primary Display".into(),
            bounds: RectPx { left: 0, top: 0, right: 1920, bottom: 1080 },
            work_area: RectPx { left: 0, top: 0, right: 1920, bottom: 1040 },
            scale_factor: 1.0,
            hdr_active: false,
            max_luminance_nits: None,
            sdr_white_level_nits: None,
            is_primary: true,
        }]
    }

    fn monitor_work_area_at(&self, _x: i32, _y: i32) -> RectPx {
        RectPx { left: 0, top: 0, right: 1920, bottom: 1040 }
    }
}
