//! 3-tier state memory router: Global persistent / Per-file / Ephemeral session auto-reset.

use crate::config::settings::Settings;
use crate::state::{AfterPlayAction, EphemeralVideoTuning, MediaKind, PlaybackSnapshot};

/// Clamp volume for global persistence: `>100%` software boost is strictly ephemeral and never persisted.
pub fn clamp_persistent_volume(volume_percent: u16) -> u8 {
    volume_percent.min(100) as u8
}

/// Reset all ephemeral session parameters when switching media items, enforcing audio-always-1.0x and `<=100%` volume.
pub fn apply_media_switch_reset(
    snapshot: &mut PlaybackSnapshot,
    next_kind: MediaKind,
    settings: &Settings,
) {
    if snapshot.volume_percent > 100 {
        snapshot.volume_percent = 100;
    }
    snapshot.hold_speed = None;
    snapshot.speed = match next_kind {
        MediaKind::Audio => 1.0,
        _ if settings.playback.keep_speed_across_episodes => snapshot.speed,
        _ => 1.0,
    };
    snapshot.ab_loop = None;
    snapshot.audio_delay_ms = 0;
    snapshot.sub_delay_ms = 0;
    snapshot.video_tuning = EphemeralVideoTuning::default();
    snapshot.active_error = None;
}

/// Sanitize settings before process exit: reset one-shot `after_play_action` and clamp persistent volume to `<=100%`.
pub fn prepare_exit_persistence(
    snapshot: &PlaybackSnapshot,
    settings: &mut Settings,
    after_play_action: &mut AfterPlayAction,
) {
    settings.playback.volume_percent = clamp_persistent_volume(snapshot.volume_percent);
    *after_play_action = AfterPlayAction::None;
}
