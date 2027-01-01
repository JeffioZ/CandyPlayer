//! Windows 10 1903+ / Windows 11 platform services bundle.

pub mod assoc;
pub mod audio_endpoints;
pub mod display_gpu;
pub mod fonts;
pub mod keychain;
pub mod media_keys;
pub mod power;
pub mod taskbar;
pub mod thumbnails;
pub mod touch;
pub mod video_host;
pub mod win_compat;
pub mod window_anim;
pub mod window_snap;

use crate::{BatteryStatus, GpuAdapterInfo, MonitorDescriptor, PlatformServices, RectPx};
use anyhow::Result;
use parking_lot::Once;
use std::sync::Arc;
use parking_lot::Mutex;

pub struct WindowsPlatformServices {
    cached_fonts: Arc<Mutex<Vec<String>>>,
    fonts_once: Once,
}

impl Default for WindowsPlatformServices {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsPlatformServices {
    pub fn new() -> Self {
        Self {
            cached_fonts: Arc::new(Mutex::new(Vec::new())),
            fonts_once: Once::new(),
        }
    }
}

impl PlatformServices for WindowsPlatformServices {
    fn enumerate_gpus(&self) -> Vec<GpuAdapterInfo> {
        display_gpu::enumerate_dxgi_gpus()
    }

    fn enumerate_monitors(&self) -> Vec<MonitorDescriptor> {
        let list = display_gpu::enumerate_win32_monitors();
        if list.is_empty() {
            vec![MonitorDescriptor {
                id: "DISPLAY1".into(),
                name: "Primary Display".into(),
                bounds: RectPx { left: 0, top: 0, right: 1920, bottom: 1080 },
                work_area: RectPx { left: 0, top: 0, right: 1920, bottom: 1040 },
                scale_factor: 1.0,
                hdr_active: false,
                max_luminance_nits: None,
                sdr_white_level_nits: None,
                is_primary: true,
            }]
        } else {
            list
        }
    }

    fn monitor_work_area_at(&self, screen_x: i32, screen_y: i32) -> RectPx {
        display_gpu::query_work_area_at(screen_x, screen_y)
    }

    fn read_battery_status(&self) -> BatteryStatus {
        power::query_win32_battery()
    }

    fn set_keep_screen_awake(&self, prevent_display_sleep: bool) {
        power::update_execution_wake_lock(prevent_display_sleep);
    }

    fn enumerate_system_ui_fonts(&self) -> Vec<String> {
        let cache = Arc::clone(&self.cached_fonts);
        self.fonts_once.call_once(|| {
            let list = fonts::enumerate_directwrite_fonts();
            *cache.lock() = list;
        });
        self.cached_fonts.lock().clone()
    }

    fn apply_file_associations(&self, extensions: &[String]) -> Result<usize> {
        assoc::register_hkcu_associations(extensions)
    }

    fn open_os_default_apps_settings(&self) -> Result<()> {
        assoc::launch_win11_default_apps()
    }

    fn open_os_hdr_calibration_tool(&self) -> Result<()> {
        assoc::launch_win11_hdr_calibration()
    }

    fn store_credential(&self, target: &str, username: &str, secret: &str) -> Result<()> {
        keychain::save_win_credential(target, username, secret)
    }

    fn load_credential(&self, target: &str) -> Result<Option<(String, String)>> {
        keychain::read_win_credential(target)
    }

    fn set_cursor_visible(&self, visible: bool) {
        touch::set_win32_cursor_visible(visible);
    }

    fn extract_media_thumbnail_bgra(
        &self,
        path: &std::path::Path,
        width: u32,
        height: u32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        thumbnails::extract_shell_thumbnail_bgra(path, width, height)
    }

    fn reveal_in_file_manager(&self, path: &std::path::Path) -> Result<()> {
        power::reveal_in_explorer(path)
    }

    fn open_directory(&self, dir: &std::path::Path) -> Result<()> {
        power::open_directory_in_explorer(dir)
    }

    fn execute_system_power_action(&self, action: crate::SystemPowerAction) -> Result<()> {
        power::execute_win32_power_action(action)
    }

    fn is_session_locked(&self) -> bool {
        power::is_win32_session_locked()
    }

    fn set_explorer_context_menu(&self, enabled: bool) -> Result<()> {
        assoc::set_hkcu_explorer_context_menu(enabled)
    }

    fn local_clock_hhmm(&self) -> String {
        power::win32_local_clock_hhmm()
    }
}
