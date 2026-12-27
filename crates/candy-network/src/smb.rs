//! SMB v2/v3 LAN media source provider (native UNC on Windows, `/Volumes` mount bridge on macOS).

use crate::{MediaSourceProvider, RemoteEntry, is_companion_for_media};
use anyhow::{Context, Result, bail};
use candy_core::state::MediaOrigin;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct SmbProvider;

/// Convert `smb://host/share/path/file.mkv` into a Windows UNC path `\\host\share\path\file.mkv`.
pub fn smb_uri_to_windows_unc(uri: &str) -> Result<String> {
    let trimmed = uri.trim();
    if trimmed.starts_with(r"\\") {
        return Ok(trimmed.to_string());
    }
    let Some(rest) = trimmed
        .strip_prefix("smb://")
        .or_else(|| trimmed.strip_prefix("SMB://"))
    else {
        bail!("Invalid SMB URI: {uri}");
    };
    // Strip optional userinfo@ before host
    let host_and_path = match rest.find('/') {
        Some(slash) => {
            let auth = &rest[..slash];
            let host = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
            format!("{host}{}", &rest[slash..])
        }
        None => rest.rsplit_once('@').map_or(rest, |(_, h)| h).to_string(),
    };
    let clean = host_and_path.trim_matches('/').replace('/', r"\");
    if clean.is_empty() {
        bail!("SMB URI missing host/share: {uri}");
    }
    Ok(format!(r"\\{clean}"))
}

/// Convert `smb://host/share/dir/file` into a macOS `/Volumes/share/dir/file` mount path.
pub fn smb_uri_to_macos_volume(uri: &str) -> Result<PathBuf> {
    let trimmed = uri.trim();
    let Some(rest) = trimmed
        .strip_prefix("smb://")
        .or_else(|| trimmed.strip_prefix("SMB://"))
    else {
        bail!("Invalid SMB URI: {uri}");
    };
    let mut parts = rest.splitn(3, '/');
    let _host = parts.next().filter(|s| !s.is_empty()).context("SMB URI missing host")?;
    let share = parts.next().filter(|s| !s.is_empty()).context("SMB URI missing share name")?;
    let sub = parts.next().unwrap_or("");
    let mut path = PathBuf::from("/Volumes").join(share);
    if !sub.is_empty() {
        path.push(sub);
    }
    Ok(path)
}

/// Resolve an SMB URI into a local filesystem path suitable for OS directory browsing & direct `libmpv` I/O.
pub fn resolve_smb_local_path(uri: &str) -> Result<PathBuf> {
    if cfg!(target_os = "windows") {
        Ok(PathBuf::from(smb_uri_to_windows_unc(uri)?))
    } else if cfg!(target_os = "macos") {
        smb_uri_to_macos_volume(uri)
    } else {
        let p = PathBuf::from(uri);
        if p.exists() {
            Ok(p)
        } else {
            bail!("SMB URI requires an OS mount point on this platform: {uri}")
        }
    }
}

/// Build a canonical `smb://host/share/...` child URI from a parent URI and child filename.
fn join_smb_uri(parent_uri: &str, child_name: &str) -> String {
    if parent_uri.starts_with(r"\\") {
        let trimmed = parent_uri.trim_end_matches('\\');
        format!(r"{trimmed}\{child_name}")
    } else {
        let trimmed = parent_uri.trim_end_matches('/');
        format!("{trimmed}/{child_name}")
    }
}

impl MediaSourceProvider for SmbProvider {
    fn scheme(&self) -> &'static str {
        "smb"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_dir = resolve_smb_local_path(uri)?;
        let read = fs::read_dir(&local_dir)
            .with_context(|| format!("Failed to browse SMB directory {}", local_dir.display()))?;

        let mut entries = Vec::new();
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let meta = item.metadata().ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let size_bytes = if is_dir {
                None
            } else {
                meta.map(|m| m.len())
            };
            entries.push(RemoteEntry {
                uri: join_smb_uri(uri, &name),
                name,
                is_dir,
                size_bytes,
                origin: MediaOrigin::Nas,
            });
        }

        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        Ok(entries)
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        if cfg!(target_os = "windows") {
            smb_uri_to_windows_unc(uri)
        } else if cfg!(target_os = "macos") {
            let mounted = smb_uri_to_macos_volume(uri)?;
            if mounted.exists() {
                Ok(mounted.to_string_lossy().into_owned())
            } else {
                Ok(uri.to_string())
            }
        } else {
            Ok(uri.to_string())
        }
    }

    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_file = resolve_smb_local_path(media_uri)?;
        let Some(parent_dir) = local_file.parent() else {
            return Ok(Vec::new());
        };
        let Some(media_name) = local_file.file_name().and_then(|n| n.to_str()) else {
            return Ok(Vec::new());
        };
        let parent_uri = parent_smb_uri(media_uri).unwrap_or_else(|| {
            parent_dir.to_string_lossy().into_owned()
        });
        list_companions_in_dir(parent_dir, &parent_uri, media_name)
    }
}

fn parent_smb_uri(uri: &str) -> Option<String> {
    if uri.starts_with(r"\\") {
        let trimmed = uri.trim_end_matches('\\');
        let idx = trimmed.rfind('\\')?;
        Some(trimmed[..idx].to_string())
    } else {
        let trimmed = uri.trim_end_matches('/');
        let idx = trimmed.rfind('/')?;
        Some(trimmed[..idx].to_string())
    }
}

fn list_companions_in_dir(
    dir: &Path,
    parent_uri: &str,
    media_name: &str,
) -> Result<Vec<RemoteEntry>> {
    let Ok(read) = fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let meta = item.metadata().ok();
        if meta.as_ref().is_some_and(|m| m.is_dir()) {
            continue;
        }
        if is_companion_for_media(media_name, &name) {
            out.push(RemoteEntry {
                uri: join_smb_uri(parent_uri, &name),
                name,
                is_dir: false,
                size_bytes: meta.map(|m| m.len()),
                origin: MediaOrigin::Nas,
            });
        }
    }
    Ok(out)
}
