//! Network media source abstraction and Phase 2/3 protocol extension points.

pub mod dlna;
pub mod nfs;
pub mod preload;
pub mod smb;
pub mod updater;
pub mod webdav;

use anyhow::Result;
use candy_core::state::MediaOrigin;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteEntry {
    pub uri: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: Option<u64>,
    pub origin: MediaOrigin,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteBookmark {
    pub id: String,
    pub label: String,
    pub protocol: String,
    pub endpoint: String,
    pub username: Option<String>,
}

/// Unified remote/NAS/media-server source provider trait (SMB/NFS/WebDAV/DLNA/Emby/Jellyfin).
pub trait MediaSourceProvider: Send + Sync {
    fn scheme(&self) -> &'static str;
    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>>;
    fn resolve_stream_url(&self, uri: &str) -> Result<String>;
    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>>;
}
