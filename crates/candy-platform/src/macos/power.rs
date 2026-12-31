//! macOS power management (`caffeinate` keep-awake, `pmset` battery telemetry, and single-instance lock).

use crate::BatteryStatus;
use parking_lot::Mutex;
use std::ffi::{c_char, c_void};
use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::process::{Child, Command};
use std::sync::OnceLock;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(
        alloc: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> *const c_void;
    fn CFDictionaryGetValue(the_dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFBooleanGetTypeID() -> usize;
    fn CFGetTypeID(cf: *const c_void) -> usize;
    fn CFBooleanGetValue(boolean: *const c_void) -> u8;
    fn CFRelease(cf: *const c_void);
}

const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

/// Query macOS CoreGraphics session dictionary for `CGSSessionScreenIsLocked`.
pub fn is_session_locked() -> bool {
    unsafe {
        let dict = CGSessionCopyCurrentDictionary();
        if dict.is_null() {
            return false;
        }
        let key = CFStringCreateWithCString(
            std::ptr::null(),
            c"CGSSessionScreenIsLocked".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        );
        let mut locked = false;
        if !key.is_null() {
            let val = CFDictionaryGetValue(dict, key);
            if !val.is_null() && CFGetTypeID(val) == CFBooleanGetTypeID() {
                locked = CFBooleanGetValue(val) != 0;
            }
            CFRelease(key);
        }
        CFRelease(dict);
        locked
    }
}

static CAFFEINATE_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
static SINGLE_INSTANCE_LOCK: OnceLock<Mutex<Option<File>>> = OnceLock::new();

// POSIX `flock` constants on macOS/BSD.
const LOCK_EX: i32 = 2;
const LOCK_NB: i32 = 4;

unsafe extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

/// Acquire an exclusive non-blocking advisory lock in `$TMPDIR/candyplayer.instance.lock`.
/// Returns `false` if another CandyPlayer process already holds the lock.
pub fn try_acquire_single_instance_lock() -> bool {
    let slot = SINGLE_INSTANCE_LOCK.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock();
    if guard.is_some() {
        return true;
    }
    let lock_path = std::env::temp_dir().join("candyplayer.instance.lock");
    let Ok(file) = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
    else {
        return true;
    };

    let rc = unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) };
    if rc != 0 {
        return false;
    }

    *guard = Some(file);
    true
}

/// Toggle macOS display & idle sleep prevention using the built-in `/usr/bin/caffeinate` daemon
/// bound to the current PID (`-w <pid>`), so sleep prevention is guaranteed to release on crash.
pub fn set_keep_screen_awake(prevent_display_sleep: bool) {
    let slot = CAFFEINATE_CHILD.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock();

    if prevent_display_sleep {
        if let Some(child) = guard.as_mut()
            && matches!(child.try_wait(), Ok(None))
        {
            return;
        }
        let pid = std::process::id().to_string();
        if let Ok(child) = Command::new("/usr/bin/caffeinate")
            .args(["-d", "-i", "-w", &pid])
            .spawn()
        {
            *guard = Some(child);
        }
    } else if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub fn read_battery_status() -> BatteryStatus {
    let Ok(out) = Command::new("/usr/bin/pmset").args(["-g", "batt"]).output() else {
        return BatteryStatus::default();
    };
    if !out.status.success() {
        return BatteryStatus::default();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_pmset_batt(&text)
}

/// Pure-Rust parser for `pmset -g batt` output.
pub fn parse_pmset_batt(text: &str) -> BatteryStatus {
    let mut status = BatteryStatus::default();
    let header_ac_power = text
        .lines()
        .next()
        .is_some_and(|first| first.to_ascii_lowercase().contains("ac power"));
    for line in text.lines() {
        if !line.contains("InternalBattery") {
            continue;
        }
        status.has_battery = true;
        let lower = line.to_ascii_lowercase();
        let tokens: Vec<&str> = lower.split(';').map(str::trim).collect();
        let is_discharging = tokens
            .iter()
            .any(|t| *t == "discharging" || t.starts_with("discharging "));
        status.is_charging = !is_discharging
            && (header_ac_power
                || tokens.iter().any(|t| {
                    *t == "charging"
                        || *t == "charged"
                        || *t == "finishing charge"
                        || t.starts_with("charging ")
                        || t.starts_with("finishing charge")
                })
                || lower.contains("ac power"));

        if let Some(pct_pos) = line.find('%') {
            let before = &line[..pct_pos];
            let digits: String = before
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if let Ok(p) = digits.parse::<u8>() {
                status.percent = p.min(100);
                status.is_low_20_percent = !status.is_charging && status.percent <= 20;
            }
        }

        if let Some(rem_idx) = lower.find(" remaining") {
            let prefix = &line[..rem_idx];
            if let Some(token) = prefix.split_whitespace().last()
                && let Some((h_s, m_s)) = token.split_once(':')
                && let (Ok(h), Ok(m)) = (h_s.parse::<u32>(), m_s.parse::<u32>())
            {
                status.remaining_minutes = Some(h.saturating_mul(60).saturating_add(m));
            }
        }
        break;
    }
    status
}

pub fn local_clock_hhmm() -> String {
    crate::posix_local_clock_hhmm()
}
