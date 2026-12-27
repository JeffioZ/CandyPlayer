//! Mobile Display Matrix auto-orientation & CAMM / GPMF gyroscope metadata probe (Phase 2 stabilization hook).

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GyroTrackKind {
    None,
    GoProGpmf,
    CameraMotionCamm,
    AppleQuickTimeIMU,
}

/// Lightweight container header + tail scan for CAMM / GPMF / IMU fourcc markers (covers tail `moov` atoms).
pub fn probe_gyro_metadata(path: &Path) -> GyroTrackKind {
    let Ok(mut file) = File::open(path) else {
        return GyroTrackKind::None;
    };
    const CHUNK: usize = 256 * 1024;
    let mut buf = vec![0u8; CHUNK];
    let n = file.read(&mut buf).unwrap_or(0);
    if let Some(kind) = detect_gyro_in_slice(&buf[..n]) {
        return kind;
    }

    // Many GoPro / iPhone MP4/MOV recordings place the `moov` atom at EOF.
    if let Ok(len) = file.metadata().map(|m| m.len())
        && len > CHUNK as u64
        && file.seek(SeekFrom::End(-(CHUNK as i64))).is_ok()
    {
        let tail_n = file.read(&mut buf).unwrap_or(0);
        if let Some(kind) = detect_gyro_in_slice(&buf[..tail_n]) {
            return kind;
        }
    }
    GyroTrackKind::None
}

fn detect_gyro_in_slice(slice: &[u8]) -> Option<GyroTrackKind> {
    if contains_fourcc(slice, b"gpmf") || contains_fourcc(slice, b"GPMF") {
        Some(GyroTrackKind::GoProGpmf)
    } else if contains_fourcc(slice, b"camm") {
        Some(GyroTrackKind::CameraMotionCamm)
    } else if contains_fourcc(slice, b"imu ") {
        Some(GyroTrackKind::AppleQuickTimeIMU)
    } else {
        None
    }
}

fn contains_fourcc(haystack: &[u8], needle: &[u8; 4]) -> bool {
    haystack.windows(4).any(|w| w == needle)
}
