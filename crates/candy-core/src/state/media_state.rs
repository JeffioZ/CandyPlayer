//! Per-file playback memory (`>= 96%` completion auto-resets resume point to 0.0).

use crate::util::{Fnv1a64, fnv1a_64};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const COMPLETION_RESET_RATIO: f64 = 0.96;
const HEAD_FINGERPRINT_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaState {
    pub path: String,
    pub file_size: u64,
    pub head_hash: u64,
    pub resume_position_sec: f64,
    pub duration_sec: f64,
    pub completed: bool,
    pub audio_track_id: Option<i64>,
    pub primary_sub_id: Option<i64>,
    pub secondary_sub_id: Option<i64>,
    pub intro_skip_sec: Option<f64>,
    pub outro_skip_sec: Option<f64>,
    pub play_count: u32,
    pub last_played_unix: i64,
}

impl MediaState {
    /// Normalize a playback position: once `position / duration >= 0.96`, mark finished and reset resume to `0.0`.
    pub fn normalize_resume(position_sec: f64, duration_sec: f64) -> (f64, bool) {
        if !position_sec.is_finite()
            || !duration_sec.is_finite()
            || duration_sec <= 0.5
            || position_sec <= 0.0
        {
            return (0.0, false);
        }
        let ratio = (position_sec / duration_sec).clamp(0.0, 1.0);
        if ratio >= COMPLETION_RESET_RATIO {
            (0.0, true)
        } else {
            (position_sec, false)
        }
    }
}

/// Fast 64KB head FNV-1a fingerprint + file size so moved/renamed files or modified cuts are distinguished.
/// Loops with an 8 KiB chunk buffer to handle short reads on SMB/NFS/FUSE and avoid 64 KiB stack frames.
pub fn compute_head_fingerprint(path: &Path) -> (u64, u64) {
    let Ok(mut file) = File::open(path) else {
        return (0, 0);
    };
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = [0u8; 8_192];
    let mut remaining = HEAD_FINGERPRINT_BYTES;
    let mut hasher = Fnv1a64::default();
    while remaining > 0 {
        let want = remaining.min(buf.len());
        match file.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => {
                hasher.update(&buf[..n]);
                remaining -= n;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    (size, hasher.finish())
}

/// Deterministic FNV-1a fingerprint for remote/NAS media URIs where local 64KB disk reads are unavailable.
pub fn compute_remote_fingerprint(uri: &str, size_bytes: Option<u64>) -> (u64, u64) {
    (size_bytes.unwrap_or(0), fnv1a_64(uri.trim().as_bytes()))
}
