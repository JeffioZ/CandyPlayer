//! Windows Super Taskbar (`ITaskbarList3`) progress indicator (Normal playing vs Paused amber).

use crate::TaskbarPlaybackState;
use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, TaskbarList,
};

pub fn update_taskbar_progress(
    hwnd_raw: isize,
    state: TaskbarPlaybackState,
    position_sec: f64,
    duration_sec: f64,
) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(taskbar) = CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER) else {
            return;
        };
        let _ = taskbar.HrInit();
        let flag = match state {
            TaskbarPlaybackState::NoProgress => TBPF_NOPROGRESS,
            TaskbarPlaybackState::NormalPlaying => TBPF_NORMAL,
            TaskbarPlaybackState::PausedAmber => TBPF_PAUSED,
        };
        let _ = taskbar.SetProgressState(hwnd, flag);
        if state != TaskbarPlaybackState::NoProgress && duration_sec > 0.5 {
            let permille = ((position_sec / duration_sec).clamp(0.0, 1.0) * 1000.0).round() as u64;
            let _ = taskbar.SetProgressValue(hwnd, permille, 1000);
        }
    }
}
