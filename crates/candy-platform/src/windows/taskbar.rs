//! Windows Super Taskbar (`ITaskbarList3`) progress indicator (Normal playing vs Paused amber).

use crate::TaskbarPlaybackState;
use std::cell::RefCell;
use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::{
    ITaskbarList3, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, TaskbarList,
};

struct CachedTaskbar {
    taskbar: Option<ITaskbarList3>,
    com_initialized: bool,
}

impl CachedTaskbar {
    fn init() -> Self {
        unsafe {
            let com_initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let taskbar = CoCreateInstance::<_, ITaskbarList3>(
                &TaskbarList,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()
            .inspect(|tb| {
                let _ = tb.HrInit();
            });
            Self {
                taskbar,
                com_initialized,
            }
        }
    }
}

impl Drop for CachedTaskbar {
    fn drop(&mut self) {
        self.taskbar = None;
        if self.com_initialized {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

thread_local! {
    static TASKBAR_CACHE: RefCell<Option<CachedTaskbar>> = const { RefCell::new(None) };
}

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
    TASKBAR_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let cached = slot.get_or_insert_with(CachedTaskbar::init);
        let Some(taskbar) = cached.taskbar.as_ref() else {
            return;
        };
        let flag = match state {
            TaskbarPlaybackState::NoProgress => TBPF_NOPROGRESS,
            TaskbarPlaybackState::NormalPlaying => TBPF_NORMAL,
            TaskbarPlaybackState::PausedAmber => TBPF_PAUSED,
        };
        unsafe {
            let _ = taskbar.SetProgressState(hwnd, flag);
            if state != TaskbarPlaybackState::NoProgress && duration_sec > 0.5 {
                let permille =
                    ((position_sec / duration_sec).clamp(0.0, 1.0) * 1000.0).round() as u64;
                let _ = taskbar.SetProgressValue(hwnd, permille, 1000);
            }
        }
    });
}
