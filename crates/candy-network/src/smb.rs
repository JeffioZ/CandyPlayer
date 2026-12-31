//! SMB v2/v3 LAN media source provider (native UNC on Windows, `/Volumes` mount bridge on macOS).

use crate::{
    MediaSourceProvider, RemoteEntry, list_mounted_companions, list_mounted_dir,
    starts_with_ignore_ascii_case,
};
use anyhow::{Context, Result, bail};
use candy_core::util::{is_safe_single_segment, percent_decode, percent_encode_segment};
use std::path::PathBuf;

#[derive(Default)]
pub struct SmbProvider;

fn strip_smb_scheme(trimmed: &str) -> Option<&str> {
    starts_with_ignore_ascii_case(trimmed, "smb://").then(|| &trimmed[6..])
}

fn validate_segments<'a>(
    segments: impl Iterator<Item = &'a str>,
    decode_percent: bool,
) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for seg in segments {
        if seg.is_empty() {
            continue;
        }
        let val = if decode_percent {
            percent_decode(seg)
        } else {
            seg.to_string()
        };
        if !is_safe_single_segment(&val) {
            bail!("Invalid SMB path segment: {seg:?}");
        }
        out.push(val);
    }
    Ok(out)
}

fn extract_smb_host(raw_auth: &str, uri: &str) -> Result<String> {
    let host_port = raw_auth.rsplit_once('@').map_or(raw_auth, |(_, h)| h);
    let host = if host_port.starts_with('[') {
        host_port.split(']').next().map_or(host_port, |h| h).trim_start_matches('[')
    } else if let Some((h, p)) = host_port.rsplit_once(':')
        && p.chars().all(|c| c.is_ascii_digit())
    {
        h
    } else {
        host_port
    };
    if host.is_empty() || host == "." || host == ".." || host.contains(['\\', '\0']) {
        bail!("SMB URI missing valid host: {uri}");
    }
    Ok(host.to_string())
}

fn strip_smb_userinfo(uri: &str) -> String {
    let trimmed = uri.trim();
    let Some(rest) = strip_smb_scheme(trimmed) else {
        return trimmed.to_string();
    };
    let host_and_path = match rest.find('/') {
        Some(slash) => {
            let auth = &rest[..slash];
            let host = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
            format!("{host}{}", &rest[slash..])
        }
        None => rest.rsplit_once('@').map_or(rest, |(_, h)| h).to_string(),
    };
    format!("smb://{host_and_path}")
}

/// Convert `smb://host[:445]/share/path/file.mkv` into a Windows UNC path `\\host\share\path\file.mkv`.
pub fn smb_uri_to_windows_unc(uri: &str) -> Result<String> {
    let trimmed = uri.trim();
    if let Some(unc_rest) = trimmed.strip_prefix(r"\\") {
        if unc_rest.starts_with("?\\") || unc_rest.starts_with(".\\") {
            bail!("Win32 device namespace paths are not allowed in SMB URI: {uri}");
        }
        let parts: Vec<&str> = unc_rest.split('\\').filter(|s| !s.is_empty()).collect();
        if parts.len() < 2 {
            bail!("SMB UNC path missing host or share: {uri}");
        }
        // Raw Windows UNC filenames are literal filesystem names — do NOT percent-decode `%`.
        let validated = validate_segments(parts.into_iter(), false)?;
        return Ok(format!(r"\\{}", validated.join(r"\")));
    }
    let Some(rest) = strip_smb_scheme(trimmed) else {
        bail!("Invalid SMB URI: {uri}");
    };
    let mut split = rest.split('/');
    let host = extract_smb_host(split.next().unwrap_or(""), uri)?;
    let segments = validate_segments(split, true)?;
    if segments.is_empty() {
        bail!("SMB URI missing share name: {uri}");
    }
    Ok(format!(r"\\{host}\{}", segments.join(r"\")))
}

/// Convert `smb://host/share/dir/file` into a macOS `/Volumes/share/dir/file` mount path.
pub fn smb_uri_to_macos_volume(uri: &str) -> Result<PathBuf> {
    let trimmed = uri.trim();
    let Some(rest) = strip_smb_scheme(trimmed) else {
        bail!("Invalid SMB URI: {uri}");
    };
    let mut split = rest.split('/');
    let raw_auth = split.next().filter(|s| !s.is_empty()).context("SMB URI missing host")?;
    let _ = extract_smb_host(raw_auth, uri)?;
    let segments = validate_segments(split, true)?;
    if segments.is_empty() {
        bail!("SMB URI missing share name: {uri}");
    }
    let mut path = PathBuf::from("/Volumes");
    for seg in segments {
        path.push(seg);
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

fn join_clean_smb_uri(clean_parent: &str, child_name: &str) -> String {
    if clean_parent.starts_with(r"\\") {
        format!(r"{}\{child_name}", clean_parent.trim_end_matches('\\'))
    } else {
        format!(
            "{}/{}",
            clean_parent.trim_end_matches('/'),
            percent_encode_segment(child_name)
        )
    }
}

impl MediaSourceProvider for SmbProvider {
    fn scheme(&self) -> &'static str {
        "smb"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let local_dir = resolve_smb_local_path(uri)?;
        let clean_parent = strip_smb_userinfo(uri);
        list_mounted_dir(&local_dir, "SMB", |name| join_clean_smb_uri(&clean_parent, name))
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
        let (Some(parent_dir), Some(media_name)) = (
            local_file.parent(),
            local_file.file_name().and_then(|n| n.to_str()),
        ) else {
            return Ok(Vec::new());
        };
        let parent_uri = parent_smb_uri(media_uri)
            .unwrap_or_else(|| parent_dir.to_string_lossy().into_owned());
        let clean_parent = strip_smb_userinfo(&parent_uri);
        list_mounted_companions(parent_dir, media_name, |name| {
            join_clean_smb_uri(&clean_parent, name)
        })
    }
}

fn parent_smb_uri(uri: &str) -> Option<String> {
    if uri.starts_with(r"\\") {
        let trimmed = uri.trim_end_matches('\\');
        trimmed.rfind('\\').map(|idx| trimmed[..idx].to_string())
    } else {
        let trimmed = uri.trim_end_matches('/');
        trimmed.rfind('/').map(|idx| trimmed[..idx].to_string())
    }
}
