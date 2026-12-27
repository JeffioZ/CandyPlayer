//! On-demand hot-reloadable debug logging (default OFF, zero silent disk I/O) + panic crash.log.

use anyhow::Result;
use parking_lot::Mutex;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::Arc;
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
    enabled: Arc<Mutex<bool>>,
    reload_handle: reload::Handle<LevelFilter, tracing_subscriber::Registry>,
}

struct RedactingRollingWriter {
    log_dir: PathBuf,
    enabled: Arc<Mutex<bool>>,
    io_lock: Arc<Mutex<()>>,
}

impl Write for RedactingRollingWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !*self.enabled.lock() {
            return Ok(buf.len());
        }
        let _guard = self.io_lock.lock();
        let _ = fs::create_dir_all(&self.log_dir);
        let text = String::from_utf8_lossy(buf);
        let sanitized = redact_credentials(&text);
        let path = current_daily_log_path(&self.log_dir);

        if let Ok(meta) = fs::metadata(&path)
            && meta.len() >= MAX_LOG_FILE_BYTES
        {
            let rotated = self.log_dir.join(format!(
                "{}.old",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            let _ = fs::rename(&path, rotated);
        }

        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = file.write_all(sanitized.as_bytes());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl LogController {
    /// Initialize global tracing subscriber with default OFF (`LevelFilter::OFF`) and install `crash.log` hook.
    pub fn init(data_root: &Path, initial_enabled: bool) -> Result<Self> {
        let log_dir = data_root.join("logs");
        prune_expired_logs(&log_dir);
        install_panic_crash_hook(log_dir.clone());

        let enabled = Arc::new(Mutex::new(initial_enabled));
        let filter = if initial_enabled {
            LevelFilter::DEBUG
        } else {
            LevelFilter::OFF
        };
        let (filter_layer, reload_handle) = reload::Layer::new(filter);

        let writer_dir = log_dir.clone();
        let writer_enabled = Arc::clone(&enabled);
        let writer_lock = Arc::new(Mutex::new(()));
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_target(true)
            .with_writer(move || RedactingRollingWriter {
                log_dir: writer_dir.clone(),
                enabled: Arc::clone(&writer_enabled),
                io_lock: Arc::clone(&writer_lock),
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
        *self.enabled.lock() = on;
        let level = if on {
            let _ = fs::create_dir_all(&self.log_dir);
            LevelFilter::DEBUG
        } else {
            LevelFilter::OFF
        };
        let _ = self.reload_handle.modify(|f| *f = level);
    }

    pub fn is_enabled(&self) -> bool {
        *self.enabled.lock()
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }
}

/// Strip embedded `user:password@` in URLs and `token=` / `password=` query values.
pub fn redact_credentials(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(scheme_pos) = rest.find("://") {
        out.push_str(&rest[..scheme_pos + 3]);
        rest = &rest[scheme_pos + 3..];
        let authority_end = rest
            .find(|c: char| ['/', '?', '#', ' ', '\n', '\r', '"', '\''].contains(&c))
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

    for secret_key in ["password=", "passwd=", "token=", "api_key=", "secret="] {
        let mut search_from = 0;
        while search_from < out.len() {
            let lower_tail = out[search_from..].to_ascii_lowercase();
            let Some(rel_idx) = lower_tail.find(secret_key) else {
                break;
            };
            let val_start = search_from + rel_idx + secret_key.len();
            let val_end = out[val_start..]
                .find(|c: char| ['&', ' ', '\n', '\r', '"', '\''].contains(&c))
                .map(|off| val_start + off)
                .unwrap_or(out.len());
            out.replace_range(val_start..val_end, "***");
            search_from = val_start + 3;
        }
    }
    out
}

fn current_daily_log_path(log_dir: &Path) -> PathBuf {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (y, m, d) = civil_from_unix_days((secs / 86_400) as i64);
    log_dir.join(format!("CandyPlayer-{y:04}-{m:02}-{d:02}.log"))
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
    let prev = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = fs::create_dir_all(&log_dir);
        let crash_path = log_dir.join("crash.log");
        if let Ok(mut f) = File::create(crash_path) {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let msg = redact_credentials(&info.to_string());
            let bt = std::backtrace::Backtrace::force_capture();
            let _ = writeln!(f, "CandyPlayer fatal panic at unix={ts}\n{msg}\n\nBacktrace:\n{bt}");
        }
        prev(info);
    }));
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
