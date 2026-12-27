use serde::{Deserialize, Serialize};

/// Honest multi-state silent updater model aligned with CandyKit family update dialog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UpdateStage {
    /// Initial state before any online check has completed.
    Idle { current_version: String },
    /// Asynchronous update check is currently in flight.
    Checking { current_version: String },
    UpToDate { current_version: String },
    Available {
        version: String,
        is_beta: bool,
        notes: String,
        size_bytes: u64,
    },
    Downloading {
        version: String,
        progress: f32,
    },
    ReadyToInstallOnExit {
        version: String,
        signature_verified: bool,
    },
    VerificationFailed {
        reason: String,
    },
}

impl Default for UpdateStage {
    fn default() -> Self {
        Self::Idle {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Parse a `major.minor.patch` SemVer string (ignoring optional leading `v` and pre-release suffix).
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Strict SemVer comparison enforcing downgrade protection (`candidate > current`).
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Evaluate configured update endpoint (`CANDY_UPDATE_MANIFEST_URL`, HTTPS-only).
/// Returns an honest failure reason when no remote update feed is configured yet.
pub fn check_updates_blocking(current_version: &str) -> UpdateStage {
    let manifest_url = std::env::var("CANDY_UPDATE_MANIFEST_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let Some(url) = manifest_url else {
        return UpdateStage::VerificationFailed {
            reason: "unconfigured".to_string(),
        };
    };

    if !url.to_ascii_lowercase().starts_with("https://") {
        return UpdateStage::VerificationFailed {
            reason: "insecure_url".to_string(),
        };
    }

    // Future HTTPS manifest fetch & Ed25519 signature verification hook.
    let _ = current_version;
    UpdateStage::VerificationFailed {
        reason: "unreachable".to_string(),
    }
}
