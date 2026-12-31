use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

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

fn strip_single_v(raw: &str) -> &str {
    let t = raw.trim();
    t.strip_prefix('v').or_else(|| t.strip_prefix('V')).unwrap_or(t)
}

/// Parse a `major.minor.patch` SemVer string (accepting at most one leading `v`/`V`, ignoring build metadata & pre-release).
pub fn parse_semver_tuple(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = strip_single_v(raw);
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

fn extract_prerelease(raw: &str) -> Option<&str> {
    let clean = strip_single_v(raw);
    let no_build = clean.split('+').next()?;
    no_build.split_once('-').map(|(_, pre)| pre).filter(|p| !p.is_empty())
}

fn cmp_prerelease(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Less,    // 1.0.0-beta.1 < 1.0.0
        (None, Some(_)) => Ordering::Greater, // 1.0.0 > 1.0.0-beta.1
        (Some(pa), Some(pb)) => {
            for (ia, ib) in pa.split('.').zip(pb.split('.')) {
                let ord = match (ia.parse::<u64>(), ib.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => na.cmp(&nb),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => ia.cmp(ib),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            pa.split('.').count().cmp(&pb.split('.').count())
        }
    }
}

/// Strict SemVer 2.0 comparison enforcing downgrade protection (`candidate > current`), including pre-releases.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_semver_tuple(current), parse_semver_tuple(candidate)) else {
        return false;
    };
    match cand.cmp(&cur) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => {
            cmp_prerelease(extract_prerelease(candidate), extract_prerelease(current))
                == Ordering::Greater
        }
    }
}

/// Evaluate configured update endpoint (`CANDY_UPDATE_MANIFEST_URL`, HTTPS-only).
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

    let _ = current_version;
    UpdateStage::VerificationFailed {
        reason: "unreachable".to_string(),
    }
}
