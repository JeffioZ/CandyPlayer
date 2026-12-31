//! NFS v3/v4 LAN media source provider via OS mount-point mapping.

use crate::{MediaSourceProvider, RemoteEntry, list_mounted_companions, list_mounted_dir};
use anyhow::{Result, bail};
use candy_core::util::{is_safe_single_segment, percent_decode, percent_encode_segment};
use std::collections::HashMap;
use std::path::PathBuf;

/// Maps `nfs://host/export` prefixes to OS-mounted directories (e.g. `Z:\` on Windows or `/Volumes/media` on macOS).
#[derive(Default)]
pub struct NfsProvider {
    mount_map: HashMap<String, PathBuf>,
}

impl NfsProvider {
    pub fn with_mount(mut self, nfs_prefix: impl Into<String>, local_mount: PathBuf) -> Self {
        let key = nfs_prefix.into().trim().trim_end_matches('/').to_ascii_lowercase();
        self.mount_map.insert(key, local_mount);
        self
    }

    pub fn resolve_local_path(&self, uri: &str) -> Result<PathBuf> {
        let trimmed = uri.trim().trim_end_matches('/');
        let trimmed_lower = trimmed.to_ascii_lowercase();

        // Always choose the longest matching mount prefix deterministically for nested mounts.
        let best_match = self
            .mount_map
            .iter()
            .filter(|(prefix, _)| {
                trimmed_lower == **prefix
                    || (trimmed_lower.starts_with(prefix.as_str())
                        && trimmed_lower.as_bytes().get(prefix.len()) == Some(&b'/'))
            })
            .max_by_key(|(prefix, _)| prefix.len());

        let Some((prefix, mount_root)) = best_match else {
            bail!("NFS URI is not mapped to a mounted directory: {uri}");
        };
        if trimmed.len() == prefix.len() {
            return Ok(mount_root.clone());
        }

        let rest = &trimmed[prefix.len() + 1..];
        let mut resolved = mount_root.clone();
        for seg in rest.split('/').filter(|s| !s.is_empty()) {
            let decoded = percent_decode(seg);
            if !is_safe_single_segment(&decoded) {
                bail!("Unsafe NFS path segment: {seg:?}");
            }
            resolved.push(decoded);
        }
        Ok(resolved)
    }
}

impl MediaSourceProvider for NfsProvider {
    fn scheme(&self) -> &'static str {
        "nfs"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_dir = self.resolve_local_path(uri)?;
        let parent = uri.trim().trim_end_matches('/');
        list_mounted_dir(&local_dir, "NFS", |name| {
            format!("{parent}/{}", percent_encode_segment(name))
        })
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        match self.resolve_local_path(uri) {
            Ok(local) => Ok(local.to_string_lossy().into_owned()),
            Err(err) => {
                // Propagate path traversal errors instead of silently returning the raw URI.
                if err.to_string().contains("Unsafe NFS path segment") {
                    return Err(err);
                }
                Ok(uri.to_string())
            }
        }
    }

    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_file = self.resolve_local_path(media_uri)?;
        let (Some(parent_dir), Some(media_name)) = (
            local_file.parent(),
            local_file.file_name().and_then(|n| n.to_str()),
        ) else {
            return Ok(Vec::new());
        };
        let parent_uri = media_uri
            .trim()
            .trim_end_matches('/')
            .rsplit_once('/')
            .map(|(p, _)| p)
            .unwrap_or(media_uri);
        list_mounted_companions(parent_dir, media_name, |name| {
            format!("{parent_uri}/{}", percent_encode_segment(name))
        })
    }
}
