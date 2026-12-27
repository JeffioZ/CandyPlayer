//! Audio render endpoint hot-plug & Bluetooth/wired headphone unplug auto-pause detector.

use parking_lot::Mutex;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};

struct CachedEnumerator {
    enumerator: Option<IMMDeviceEnumerator>,
    com_initialized: bool,
}

impl CachedEnumerator {
    fn init() -> Self {
        unsafe {
            let com_initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let enumerator = CoCreateInstance::<_, IMMDeviceEnumerator>(
                &MMDeviceEnumerator,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok();
            Self {
                enumerator,
                com_initialized,
            }
        }
    }
}

impl Drop for CachedEnumerator {
    fn drop(&mut self) {
        self.enumerator = None;
        if self.com_initialized {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

thread_local! {
    static AUDIO_ENUM_CACHE: RefCell<Option<CachedEnumerator>> = const { RefCell::new(None) };
}

pub struct AudioEndpointWatchdog {
    seeded: AtomicBool,
    last_endpoint_id: Mutex<Option<String>>,
    last_active_count: Mutex<u32>,
}

impl Default for AudioEndpointWatchdog {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEndpointWatchdog {
    /// Zero-cost constructor so `IMMDeviceEnumerator` never blocks Frame 1 window startup; seeded lazily on first tick.
    pub fn new() -> Self {
        Self {
            seeded: AtomicBool::new(false),
            last_endpoint_id: Mutex::new(None),
            last_active_count: Mutex::new(0),
        }
    }

    /// Poll for audio endpoint disconnection (`true` when previous active headphone/DAC vanished, triggering auto-pause).
    pub fn check_headphone_unplugged(&self) -> bool {
        let (cur_id, cur_count) = query_default_audio_endpoint();
        let mut prev_id = self.last_endpoint_id.lock();
        let mut prev_count = self.last_active_count.lock();

        if !self.seeded.swap(true, Ordering::AcqRel) {
            *prev_id = cur_id;
            *prev_count = cur_count;
            return false;
        }

        let unplugged = prev_id.is_some()
            && prev_id.as_ref() != cur_id.as_ref()
            && (cur_count < *prev_count || cur_id.is_none());

        *prev_id = cur_id;
        *prev_count = cur_count;
        unplugged
    }
}

pub fn query_default_audio_endpoint() -> (Option<String>, u32) {
    AUDIO_ENUM_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let cached = slot.get_or_insert_with(CachedEnumerator::init);
        let Some(enumerator) = cached.enumerator.as_ref() else {
            return (None, 0);
        };

        unsafe {
            let count = enumerator
                .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                .and_then(|c| c.GetCount())
                .unwrap_or(0);

            let default_id = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()
                .and_then(|dev| {
                    let raw_pwstr = dev.GetId().ok()?;
                    let s = raw_pwstr.to_string().ok();
                    CoTaskMemFree(Some(raw_pwstr.0.cast()));
                    s
                });

            (default_id, count)
        }
    })
}
