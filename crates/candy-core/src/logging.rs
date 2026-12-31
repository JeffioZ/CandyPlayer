//! On-demand hot-reloadable debug logging (default OFF, zero silent disk I/O) + panic crash.log.

use anyhow::Result;
use parking_lot::Mutex;
use std::borrow::Cow;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt;

const MAX_LOG_FILE_BYTES: u64 = 10 * 1024 * 1024;
const RETENTION_DAYS: u64 = 7;

#[derive(Clone)]
pub struct LogController {
    log_dir: PathBuf,
    enabled: Arc<AtomicBool>,
    reload_handle: reload::Handle<LevelFilter, tracing_subscriber::Registry>,
}

struct CachedLogFile {
    day: i64,
    bytes_written: u64,
    file: File,
}

struct RedactingRollingWriter {
    log_dir: PathBuf,
    enabled: Arc<AtomicBool>,
    sink: Arc<Mutex<Option<CachedLogFile>>>,
}

impl Write for RedactingRollingWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(buf.len());
        }
        let text = String::from_utf8_lossy(buf);
        let sanitized = redact_credentials_cow(&text);
        let out_bytes = sanitized.as_bytes();
        let day = current_unix_day();

        let mut guard = self.sink.lock();
        let needs_reopen = match guard.as_ref() {
            Some(c) => c.day != day || c.bytes_written >= MAX_LOG_FILE_BYTES,
            None => true,
        };
        if needs_reopen {
            *guard = open_or_rotate_log(&self.log_dir, day);
        }
        if let Some(cached) = guard.as_mut()
            && cached.file.write_all(out_bytes).is_ok()
        {
            cached.bytes_written = cached.bytes_written.saturating_add(out_bytes.len() as u64);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if let Some(cached) = self.sink.lock().as_mut() {
            let _ = cached.file.flush();
        }
        Ok(())
    }
}

fn open_or_rotate_log(log_dir: &Path, day: i64) -> Option<CachedLogFile> {
    let _ = fs::create_dir_all(log_dir);
    let (y, m, d) = civil_from_unix_days(day);
    let path = log_dir.join(format!("CandyPlayer-{y:04}-{m:02}-{d:02}.log"));
    let mut existing_len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if existing_len >= MAX_LOG_FILE_BYTES {
        let rotated = log_dir.join(format!("CandyPlayer-{y:04}-{m:02}-{d:02}.log.old"));
        if fs::rename(&path, rotated).is_ok() {
            existing_len = 0;
        }
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok()?;
    Some(CachedLogFile {
        day,
        bytes_written: existing_len,
        file,
    })
}

impl LogController {
    /// Initialize global tracing subscriber with default OFF (`LevelFilter::OFF`) and install `crash.log` hook.
    pub fn init(data_root: &Path, initial_enabled: bool) -> Result<Self> {
        let log_dir = data_root.join("logs");
        prune_expired_logs(&log_dir);
        install_panic_crash_hook(log_dir.clone());

        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let filter = if initial_enabled {
            LevelFilter::DEBUG
        } else {
            LevelFilter::OFF
        };
        let (filter_layer, reload_handle) = reload::Layer::new(filter);

        let writer_dir = log_dir.clone();
        let writer_enabled = Arc::clone(&enabled);
        let writer_sink = Arc::new(Mutex::new(None));
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_target(true)
            .with_writer(move || RedactingRollingWriter {
                log_dir: writer_dir.clone(),
                enabled: Arc::clone(&writer_enabled),
                sink: Arc::clone(&writer_sink),
            });

        let _ = tracing_subscriber::registry()
            .with(filter_layer)
            .with(fmt_layer)
            .try_init();

        Ok(Self {
            log_dir,
            enabled,
            reload_handle,
        })
    }

    /// Runtime hot toggle without restarting the player.
    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
        let level = if on {
            let _ = fs::create_dir_all(&self.log_dir);
            LevelFilter::DEBUG
        } else {
            LevelFilter::OFF
        };
        let _ = self.reload_handle.modify(|f| *f = level);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }
}

const SECRET_KEYS: &[&[u8]] = &[
    b"password=",
    b"passwd=",
    b"token=",
    b"api_key=",
    b"secret=",
];

/// Zero-allocation fast-path credential redactor for URLs and query secrets.
fn redact_credentials_cow<'a>(input: &'a str) -> Cow<'a, str> {
    let has_url_at = input.contains("://") && input.as_bytes().contains(&b'@');
    let has_eq = input.as_bytes().contains(&b'=');
    if !has_url_at && (!has_eq || !contains_any_secret_key(input.as_bytes())) {
        return Cow::Borrowed(input);
    }
    Cow::Owned(redact_credentials(input))
}

#[inline]
fn contains_any_secret_key(bytes: &[u8]) -> bool {
    // Scan for '=' and check preceding key backwards (zero allocations, O(N) single pass).
    for (idx, &b) in bytes.iter().enumerate() {
        if b != b'=' {
            continue;
        }
        for key in SECRET_KEYS {
            let klen = key.len();
            if idx + 1 >= klen
                && bytes[idx + 1 - klen..=idx].eq_ignore_ascii_case(key)
            {
                return true;
            }
        }
    }
    false
}

/// Strip embedded `user:password@` in URLs and `token=` / `password=` query values.
pub fn redact_credentials(input: &str) -> String {
    let has_url_at = input.contains("://") && input.as_bytes().contains(&b'@');
    let has_secret_key = input.as_bytes().contains(&b'=') && contains_any_secret_key(input.as_bytes());
    if !has_url_at && !has_secret_key {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    if has_url_at {
        let mut rest = input;
        while let Some(scheme_pos) = rest.find("://") {
            out.push_str(&rest[..scheme_pos + 3]);
            rest = &rest[scheme_pos + 3..];
            let authority_end = rest
                .find(['/', '?', '#', ' ', '\n', '\r', '"', '\''])
                .unwrap_or(rest.len());
            let authority = &rest[..authority_end];
            if let Some(at_pos) = authority.rfind('@') {
                let userinfo = &authority[..at_pos];
                if let Some(colon) = userinfo.find(':') {
                    out.push_str(&userinfo[..colon]);
                    out.push_str(":***@");
                } else {
                    out.push_str("***@");
                }
                out.push_str(&authority[at_pos + 1..]);
            } else {
                out.push_str(authority);
            }
            rest = &rest[authority_end..];
        }
        out.push_str(rest);
    } else {
        out.push_str(input);
    }

    if has_secret_key {
        // Single pass scanning `=` positions and writing redacted copy once.
        let bytes = out.as_bytes();
        let mut redacted = String::with_capacity(out.len());
        let mut cursor = 0usize;
        let mut i = 0usize;
        while i < bytes.len() {
            if bytes[i] == b'=' {
                let matched = SECRET_KEYS.iter().any(|key| {
                    let klen = key.len();
                    i + 1 >= klen && bytes[i + 1 - klen..=i].eq_ignore_ascii_case(key)
                });
                if matched {
                    let val_start = i + 1;
                    let val_end = out[val_start..]
                        .find(['&', ' ', '\n', '\r', '"', '\''])
                        .map(|off| val_start + off)
                        .unwrap_or(out.len());
                    redacted.push_str(&out[cursor..val_start]);
                    redacted.push_str("***");
                    cursor = val_end;
                    i = val_end;
                    continue;
                }
            }
            i += 1;
        }
        redacted.push_str(&out[cursor..]);
        return redacted;
    }

    out
}

fn current_unix_day() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    (secs / 86_400) as i64
}

fn prune_expired_logs(log_dir: &Path) {
    let Ok(entries) = fs::read_dir(log_dir) else {
        return;
    };
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(RETENTION_DAYS * 86_400))
        .unwrap_or(UNIX_EPOCH);
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if (name.starts_with("CandyPlayer-") || name.starts_with("candyplayer-"))
            && let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
            && modified < cutoff
        {
            let _ = fs::remove_file(path);
        }
    }
}

fn install_panic_crash_hook(log_dir: PathBuf) {
    static HOOK_ONCE: Once = Once::new();
    HOOK_ONCE.call_once(|| {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _ = fs::create_dir_all(&log_dir);
            let crash_path = log_dir.join("crash.log");
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(crash_path)
            {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let msg = redact_credentials(&info.to_string());
                let bt = std::backtrace::Backtrace::force_capture();
                let _ = writeln!(
                    f,
                    "--- CandyPlayer fatal panic at unix={ts} ---\n{msg}\n\nBacktrace:\n{bt}\n"
                );
            }
            prev(info);
        }));
    });
}

/// Howard Hinnant's civil-from-days algorithm (zero chrono dependency).
pub(crate) fn civil_from_unix_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}
