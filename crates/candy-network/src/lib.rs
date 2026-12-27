//! Network media source abstraction, unified URI routing, and LAN/NAS protocol implementations.

pub mod dlna;
pub mod nfs;
pub mod preload;
pub mod smb;
pub mod updater;
pub mod webdav;

use crate::preload::PreloadPolicy;
use anyhow::{Result, bail};
use candy_core::associations::{LYRICS_EXTENSIONS, SUBTITLE_EXTENSIONS};
use candy_core::state::MediaOrigin;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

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

/// Resolved playback target ready for `libmpv` (URL/UNC path + optional HTTP headers + buffer policy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMediaStream {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub preload: PreloadPolicy,
}

/// Decoupled credential storage trait (bridged to OS Keychain / Windows Credential Manager by the app layer).
pub trait CredentialStore: Send + Sync {
    fn store_credential(&self, target: &str, username: &str, secret: &str) -> Result<()>;
    fn load_credential(&self, target: &str) -> Result<Option<(String, String)>>;
}

/// In-memory credential store for tests and ephemeral sessions.
#[derive(Default)]
pub struct InMemoryCredentialStore {
    entries: Mutex<HashMap<String, (String, String)>>,
}

impl CredentialStore for InMemoryCredentialStore {
    fn store_credential(&self, target: &str, username: &str, secret: &str) -> Result<()> {
        if let Ok(mut guard) = self.entries.lock() {
            guard.insert(
                target.to_string(),
                (username.to_string(), secret.to_string()),
            );
        }
        Ok(())
    }

    fn load_credential(&self, target: &str) -> Result<Option<(String, String)>> {
        Ok(self
            .entries
            .lock()
            .ok()
            .and_then(|g| g.get(target).cloned()))
    }
}

/// Normalized URI scheme classification for routing between local disk and remote providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSourceScheme {
    Local,
    Smb,
    WebDav,
    Nfs,
    Dlna,
    Http,
}

pub fn classify_uri(uri: &str) -> MediaSourceScheme {
    let trimmed = uri.trim();
    if trimmed.starts_with(r"\\") {
        return MediaSourceScheme::Smb;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("smb://") {
        MediaSourceScheme::Smb
    } else if lower.starts_with("webdav://")
        || lower.starts_with("webdavs://")
        || lower.starts_with("dav://")
        || lower.starts_with("davs://")
    {
        MediaSourceScheme::WebDav
    } else if lower.starts_with("nfs://") {
        MediaSourceScheme::Nfs
    } else if lower.starts_with("dlna://") || lower.starts_with("upnp://") {
        MediaSourceScheme::Dlna
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        MediaSourceScheme::Http
    } else {
        MediaSourceScheme::Local
    }
}

pub fn is_remote_uri(uri: &str) -> bool {
    !matches!(classify_uri(uri), MediaSourceScheme::Local)
}

/// Unified remote/NAS/media-server source provider trait (SMB/NFS/WebDAV/DLNA).
pub trait MediaSourceProvider: Send + Sync {
    fn scheme(&self) -> &'static str;
    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>>;
    fn resolve_stream_url(&self, uri: &str) -> Result<String>;
    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>>;

    fn resolve_stream(&self, uri: &str) -> Result<ResolvedMediaStream> {
        Ok(ResolvedMediaStream {
            url: self.resolve_stream_url(uri)?,
            headers: Vec::new(),
            preload: PreloadPolicy::default(),
        })
    }
}

/// Central router dispatching remote URI operations to the matching protocol provider.
pub struct MediaSourceRegistry {
    providers: Vec<Arc<dyn MediaSourceProvider>>,
}

impl Default for MediaSourceRegistry {
    fn default() -> Self {
        Self::with_default_providers(None)
    }
}

impl MediaSourceRegistry {
    pub fn with_default_providers(creds: Option<Arc<dyn CredentialStore>>) -> Self {
        let providers: Vec<Arc<dyn MediaSourceProvider>> = vec![
            Arc::new(webdav::WebDavProvider::new(creds)),
            Arc::new(smb::SmbProvider),
            Arc::new(dlna::DlnaProvider),
            Arc::new(nfs::NfsProvider::default()),
        ];
        Self { providers }
    }

    pub fn register(&mut self, provider: Arc<dyn MediaSourceProvider>) {
        self.providers.push(provider);
    }

    pub fn provider_for_uri(&self, uri: &str) -> Option<&Arc<dyn MediaSourceProvider>> {
        let target_scheme = match classify_uri(uri) {
            MediaSourceScheme::Smb => "smb",
            MediaSourceScheme::WebDav | MediaSourceScheme::Http => "webdav",
            MediaSourceScheme::Nfs => "nfs",
            MediaSourceScheme::Dlna => "dlna",
            MediaSourceScheme::Local => return None,
        };
        self.providers.iter().find(|p| p.scheme() == target_scheme)
    }

    pub fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let Some(provider) = self.provider_for_uri(uri) else {
            bail!("No remote provider registered for URI: {uri}");
        };
        provider.list_dir(uri)
    }

    pub fn resolve_stream(&self, uri: &str) -> Result<ResolvedMediaStream> {
        let Some(provider) = self.provider_for_uri(uri) else {
            bail!("No remote provider registered for URI: {uri}");
        };
        provider.resolve_stream(uri)
    }

    pub fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>> {
        let Some(provider) = self.provider_for_uri(media_uri) else {
            return Ok(Vec::new());
        };
        provider.list_sibling_companions(media_uri)
    }
}

/// Shared companion-file matcher for remote directories (matches subtitle & lyrics files sharing the media stem).
pub fn is_companion_for_media(media_filename: &str, candidate_filename: &str) -> bool {
    let Some((cand_stem, cand_ext)) = split_stem_ext(candidate_filename) else {
        return false;
    };
    let ext_lower = cand_ext.to_ascii_lowercase();
    if !SUBTITLE_EXTENSIONS.contains(&ext_lower.as_str())
        && !LYRICS_EXTENSIONS.contains(&ext_lower.as_str())
    {
        return false;
    }

    let media_stem = split_stem_ext(media_filename)
        .map(|(s, _)| s)
        .unwrap_or(media_filename)
        .to_ascii_lowercase();
    let cand_lower = cand_stem.to_ascii_lowercase();

    cand_lower == media_stem
        || cand_lower.starts_with(&format!("{media_stem}."))
        || cand_lower.starts_with(&format!("{media_stem}_"))
        || cand_lower.starts_with(&format!("{media_stem}-"))
}

fn split_stem_ext(name: &str) -> Option<(&str, &str)> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 >= name.len() {
        return None;
    }
    Some((&name[..dot], &name[dot + 1..]))
}

/// Minimal standard Base64 encoder (RFC 4648) for HTTP Basic Auth headers without extra dependencies.
pub(crate) fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Percent-decode a URL path component into UTF-8.
pub(crate) fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
