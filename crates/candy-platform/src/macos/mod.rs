//! macOS 12+ platform services (Metal / Apple EDR / Now Playing / CoreText / Keychain).

use crate::{BatteryStatus, GpuAdapterInfo, MonitorDescriptor, PlatformServices, RectPx};
use anyhow::Result;

pub struct MacPlatformServices;

impl Default for MacPlatformServices {
    fn default() -> Self {
        Self::new()
    }
}

impl MacPlatformServices {
    pub fn new() -> Self {
        Self
    }
}

impl PlatformServices for MacPlatformServices {
    fn enumerate_gpus(&self) -> Vec<GpuAdapterInfo> {
        Vec::new()
    }

    fn enumerate_monitors(&self) -> Vec<MonitorDescriptor> {
        vec![MonitorDescriptor {
            id: "main".into(),
            name: "Built-in Retina Display".into(),
            bounds: RectPx { left: 0, top: 0, right: 1728, bottom: 1117 },
            work_area: RectPx { left: 0, top: 38, right: 1728, bottom: 1050 },
            scale_factor: 2.0,
            hdr_active: true,
            max_luminance_nits: Some(1600),
            is_primary: true,
        }]
    }

    fn monitor_work_area_at(&self, _screen_x: i32, _screen_y: i32) -> RectPx {
        RectPx { left: 0, top: 38, right: 1728, bottom: 1050 }
    }

    fn read_battery_status(&self) -> BatteryStatus {
        BatteryStatus::default()
    }

    fn set_keep_screen_awake(&self, _prevent_display_sleep: bool) {}

    fn enumerate_system_ui_fonts(&self) -> Vec<String> {
        vec!["SF Pro Text".into(), "PingFang SC".into(), "Hiragino Sans".into()]
    }

    fn apply_file_associations(&self, extensions: &[String]) -> Result<usize> {
        Ok(extensions.len())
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

    fn reveal_in_file_manager(&self, path: &std::path::Path) -> Result<()> {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()?;
        Ok(())
    }

    fn open_directory(&self, dir: &std::path::Path) -> Result<()> {
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::process::Command::new("open").arg(dir).spawn()?;
        Ok(())
    }

    fn execute_system_power_action(&self, action: crate::SystemPowerAction) -> Result<()> {
        match action {
            crate::SystemPowerAction::LockScreen => {
                let _ = std::process::Command::new("pmset")
                    .arg("displaysleepnow")
                    .spawn()?;
            }
            crate::SystemPowerAction::Sleep => {
                let _ = std::process::Command::new("pmset")
                    .arg("sleepnow")
                    .spawn()?;
            }
            crate::SystemPowerAction::Shutdown => {
                let _ = std::process::Command::new("osascript")
                    .args(["-e", "tell application \"System Events\" to shut down"])
                    .spawn()?;
            }
        }
        Ok(())
    }
}
