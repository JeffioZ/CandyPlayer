use serde::{Deserialize, Serialize};

/// 4-state silent updater model aligned with CandyKit family update dialog.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UpdateStage {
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
        Self::UpToDate {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}
