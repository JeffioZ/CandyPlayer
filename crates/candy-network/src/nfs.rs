//! NFS v3/v4 LAN media source provider via OS mount-point mapping.

use crate::{MediaSourceProvider, RemoteEntry, is_companion_for_media};
use anyhow::{Context, Result, bail};
use candy_core::state::MediaOrigin;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Maps `nfs://host/export` prefixes to OS-mounted directories (e.g. `Z:\` on Windows or `/Volumes/media` on macOS).
#[derive(Default)]
pub struct NfsProvider {
    mount_map: HashMap<String, PathBuf>,
}

impl NfsProvider {
    pub fn with_mount(mut self, nfs_prefix: impl Into<String>, local_mount: PathBuf) -> Self {
        let key = nfs_prefix.into().trim_end_matches('/').to_string();
        self.mount_map.insert(key, local_mount);
        self
    }

    pub fn resolve_local_path(&self, uri: &str) -> Result<PathBuf> {
        let trimmed = uri.trim().trim_end_matches('/');
        for (prefix, mount_root) in &self.mount_map {
            if trimmed == prefix {
                return Ok(mount_root.clone());
            }
            if let Some(rest) = trimmed.strip_prefix(&format!("{prefix}/")) {
                let mut resolved = mount_root.clone();
                for seg in rest.split('/').filter(|s| !s.is_empty()) {
                    if seg == "." || seg == ".." || seg.contains(['\\', '\0']) {
                        bail!("Unsafe NFS path segment: {seg:?}");
                    }
                    let mut comps = Path::new(seg).components();
                    match (comps.next(), comps.next()) {
                        (Some(Component::Normal(c)), None) => resolved.push(c),
                        _ => bail!("Unsafe NFS path segment: {seg:?}"),
                    }
                }
                return Ok(resolved);
            }
        }
        bail!("NFS URI is not mapped to a mounted directory: {uri}")
    }
}

impl MediaSourceProvider for NfsProvider {
    fn scheme(&self) -> &'static str {
        "nfs"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_dir = self.resolve_local_path(uri)?;
        let read = fs::read_dir(&local_dir)
            .with_context(|| format!("Failed to browse NFS directory {}", local_dir.display()))?;

        let parent = uri.trim_end_matches('/');
        let mut entries = Vec::new();
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let meta = item.metadata().ok();
            let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
            let size_bytes = if is_dir { None } else { meta.map(|m| m.len()) };
            entries.push(RemoteEntry {
                uri: format!("{parent}/{name}"),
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
        if let Ok(local) = self.resolve_local_path(uri) {
            return Ok(local.to_string_lossy().into_owned());
        }
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_file = self.resolve_local_path(media_uri)?;
        let Some(parent_dir) = local_file.parent() else {
            return Ok(Vec::new());
        };
        let Some(media_name) = local_file.file_name().and_then(|n| n.to_str()) else {
            return Ok(Vec::new());
        };
        let parent_uri = media_uri
            .trim_end_matches('/')
            .rsplit_once('/')
            .map(|(p, _)| p)
            .unwrap_or(media_uri);

        let Ok(read) = fs::read_dir(parent_dir) else {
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
                    uri: format!("{parent_uri}/{name}"),
                    name,
                    is_dir: false,
                    size_bytes: meta.map(|m| m.len()),
                    origin: MediaOrigin::Nas,
                });
            }
        }
        Ok(out)
    }
}
