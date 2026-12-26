//! Mobile Display Matrix auto-orientation & CAMM / GPMF gyroscope metadata probe (Phase 2 stabilization hook).

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GyroTrackKind {
    None,
    GoProGpmf,
    CameraMotionCamm,
    AppleQuickTimeIMU,
}

/// Lightweight container header/tail scan for CAMM / GPMF fourcc markers without decoding full video stream.
pub fn probe_gyro_metadata(path: &Path) -> GyroTrackKind {
    let Ok(mut file) = File::open(path) else {
        return GyroTrackKind::None;
    };
    let mut buf = vec![0u8; 256 * 1024];
    let n = file.read(&mut buf).unwrap_or(0);
    let head = &buf[..n];
    if contains_fourcc(head, b"gpmf") || contains_fourcc(head, b"GPMF") {
        GyroTrackKind::GoProGpmf
    } else if contains_fourcc(head, b"camm") {
        GyroTrackKind::CameraMotionCamm
    } else if contains_fourcc(head, b"imu ") {
        GyroTrackKind::AppleQuickTimeIMU
    } else {
        GyroTrackKind::None
    }
}

fn contains_fourcc(haystack: &[u8], needle: &[u8; 4]) -> bool {
    haystack.windows(4).any(|w| w == needle)
}
