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
