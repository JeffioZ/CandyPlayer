use serde::{Deserialize, Serialize};

/// Remote 4K UHD stream buffer policy (150-300 MB memory read-ahead for NAS playback).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreloadPolicy {
    pub demuxer_max_bytes: usize,
    pub demuxer_max_back_bytes: usize,
    pub cache_secs: u32,
}

impl Default for PreloadPolicy {
    fn default() -> Self {
        Self {
            demuxer_max_bytes: 256 * 1024 * 1024,
            demuxer_max_back_bytes: 64 * 1024 * 1024,
            cache_secs: 30,
        }
    }
}
