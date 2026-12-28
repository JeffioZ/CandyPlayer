//! macOS 13+ platform services (Metal / Apple EDR / Keychain / Caffeinate / CoreText).

pub mod display;
pub mod fonts;
pub mod keychain;
pub mod power;
pub mod video_host;

use crate::{BatteryStatus, GpuAdapterInfo, MonitorDescriptor, PlatformServices, RectPx};
use anyhow::Result;
use parking_lot::{Mutex, Once};
use std::sync::Arc;

pub struct MacPlatformServices {
    cached_fonts: Arc<Mutex<Vec<String>>>,
    fonts_once: Once,
    cached_display_info: Arc<Mutex<(Vec<GpuAdapterInfo>, Vec<MonitorDescriptor>)>>,
    display_once: Once,
}

impl Default for MacPlatformServices {
    fn default() -> Self {
        Self::new()
    }
}

impl MacPlatformServices {
    pub fn new() -> Self {
        Self {
            cached_fonts: Arc::new(Mutex::new(Vec::new())),
            fonts_once: Once::new(),
            cached_display_info: Arc::new(Mutex::new((Vec::new(), Vec::new()))),
            display_once: Once::new(),
        }
    }

    fn ensure_display_info(&self) {
        self.display_once.call_once(|| {
            let info = display::enumerate_gpus_and_monitors();
            *self.cached_display_info.lock() = info;
        });
    }
}

impl PlatformServices for MacPlatformServices {
    fn enumerate_gpus(&self) -> Vec<GpuAdapterInfo> {
        self.ensure_display_info();
        self.cached_display_info.lock().0.clone()
    }

    fn enumerate_monitors(&self) -> Vec<MonitorDescriptor> {
        self.ensure_display_info();
        let monitors = self.cached_display_info.lock().1.clone();
        if monitors.is_empty() {
            display::default_retina_monitors()
        } else {
            monitors
        }
    }

    fn monitor_work_area_at(&self, screen_x: i32, screen_y: i32) -> RectPx {
        let monitors = self.enumerate_monitors();
        monitors
            .iter()
            .find(|m| {
                screen_x >= m.bounds.left
                    && screen_x < m.bounds.right
                    && screen_y >= m.bounds.top
                    && screen_y < m.bounds.bottom
            })
            .or_else(|| monitors.first())
            .map(|m| m.work_area)
            .unwrap_or(RectPx {
                left: 0,
                top: 76,
                right: 3456,
                bottom: 2100,
            })
    }

    fn read_battery_status(&self) -> BatteryStatus {
        power::read_battery_status()
    }

    fn set_keep_screen_awake(&self, prevent_display_sleep: bool) {
        power::set_keep_screen_awake(prevent_display_sleep);
    }

    fn enumerate_system_ui_fonts(&self) -> Vec<String> {
        self.fonts_once.call_once(|| {
            let list = fonts::enumerate_macos_ui_fonts();
            *self.cached_fonts.lock() = list;
        });
        self.cached_fonts.lock().clone()
    }

    fn apply_file_associations(&self, extensions: &[String]) -> Result<usize> {
        // macOS file associations are declared statically in `CandyPlayer.app/Contents/Info.plist`.
        Ok(extensions.len())
    }

    fn open_os_default_apps_settings(&self) -> Result<()> {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.general")
            .status()?;
        Ok(())
    }

    fn open_os_hdr_calibration_tool(&self) -> Result<()> {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.Displays-Settings.extension")
            .status()?;
        Ok(())
    }

    fn store_credential(&self, target: &str, username: &str, secret: &str) -> Result<()> {
        keychain::store_keychain_credential(target, username, secret)
    }

    fn load_credential(&self, target: &str) -> Result<Option<(String, String)>> {
        keychain::load_keychain_credential(target)
    }

    fn set_cursor_visible(&self, visible: bool) {
        video_host::set_cursor_visible(visible);
    }

    fn is_session_locked(&self) -> bool {
        power::is_session_locked()
    }

    fn reveal_in_file_manager(&self, path: &std::path::Path) -> Result<()> {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status()?;
        Ok(())
    }

    fn open_directory(&self, dir: &std::path::Path) -> Result<()> {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(dir)
            .status()?;
        Ok(())
    }

    fn execute_system_power_action(&self, action: crate::SystemPowerAction) -> Result<()> {
        match action {
            crate::SystemPowerAction::LockScreen => {
                let _ = std::process::Command::new("/usr/bin/pmset")
                    .arg("displaysleepnow")
                    .status()?;
            }
            crate::SystemPowerAction::Sleep => {
                let _ = std::process::Command::new("/usr/bin/pmset")
                    .arg("sleepnow")
                    .status()?;
            }
            crate::SystemPowerAction::Shutdown => {
                let _ = std::process::Command::new("/usr/bin/osascript")
                    .args(["-e", "tell application \"System Events\" to shut down"])
                    .status()?;
            }
        }
        Ok(())
    }

    fn local_clock_hhmm(&self) -> String {
        power::local_clock_hhmm()
    }
}
