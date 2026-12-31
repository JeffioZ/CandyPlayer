//! Network media source abstraction, unified URI routing, shared HTTP/1.1 & mount helpers, and LAN/NAS providers.

pub mod dlna;
pub mod nfs;
pub mod preload;
pub mod smb;
pub mod updater;
pub mod webdav;

use crate::preload::PreloadPolicy;
use crate::webdav::ParsedHttpUrl;
use anyhow::{Context, Result, bail};
use candy_core::associations::{LYRICS_EXTENSIONS, SUBTITLE_EXTENSIONS};
use candy_core::playlist::sort::natural_cmp;
use candy_core::state::MediaOrigin;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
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
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(
            target.to_string(),
            (username.to_string(), secret.to_string()),
        );
        Ok(())
    }

    fn load_credential(&self, target: &str) -> Result<Option<(String, String)>> {
        let guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard.get(target).cloned())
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

#[inline]
fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

pub fn classify_uri(uri: &str) -> MediaSourceScheme {
    let t = uri.trim();
    if t.starts_with(r"\\") || starts_with_ignore_ascii_case(t, "smb://") {
        MediaSourceScheme::Smb
    } else if starts_with_ignore_ascii_case(t, "webdav://")
        || starts_with_ignore_ascii_case(t, "webdavs://")
        || starts_with_ignore_ascii_case(t, "dav://")
        || starts_with_ignore_ascii_case(t, "davs://")
    {
        MediaSourceScheme::WebDav
    } else if starts_with_ignore_ascii_case(t, "nfs://") {
        MediaSourceScheme::Nfs
    } else if starts_with_ignore_ascii_case(t, "dlna://")
        || starts_with_ignore_ascii_case(t, "upnp://")
    {
        MediaSourceScheme::Dlna
    } else if starts_with_ignore_ascii_case(t, "http://")
        || starts_with_ignore_ascii_case(t, "https://")
    {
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

/// Zero-allocation companion-file matcher for remote directories (subtitle & lyrics files sharing the media stem).
pub fn is_companion_for_media(media_filename: &str, candidate_filename: &str) -> bool {
    let Some((cand_stem, cand_ext)) = split_stem_ext(candidate_filename) else {
        return false;
    };
    if !SUBTITLE_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(cand_ext))
        && !LYRICS_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(cand_ext))
    {
        return false;
    }

    let media_stem = split_stem_ext(media_filename)
        .map(|(s, _)| s)
        .unwrap_or(media_filename);

    if cand_stem.eq_ignore_ascii_case(media_stem) {
        return true;
    }
    cand_stem.len() > media_stem.len()
        && cand_stem
            .get(..media_stem.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(media_stem))
        && matches!(cand_stem.as_bytes()[media_stem.len()], b'.' | b'_' | b'-')
}

fn split_stem_ext(name: &str) -> Option<(&str, &str)> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 >= name.len() {
        return None;
    }
    Some((&name[..dot], &name[dot + 1..]))
}

/// Shared directory listing helper for OS-mounted network shares (SMB & NFS).
pub(crate) fn list_mounted_dir(
    local_dir: &Path,
    label: &str,
    mut make_child_uri: impl FnMut(&str) -> String,
) -> Result<Vec<RemoteEntry>> {
    let read = fs::read_dir(local_dir)
        .with_context(|| format!("Failed to browse {label} directory {}", local_dir.display()))?;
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
            uri: make_child_uri(&name),
            name,
            is_dir,
            size_bytes,
            origin: MediaOrigin::Nas,
        });
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural_cmp(&a.name, &b.name)));
    Ok(entries)
}

/// Shared companion-file discovery for OS-mounted network shares (SMB & NFS).
pub(crate) fn list_mounted_companions(
    dir: &Path,
    media_name: &str,
    mut make_child_uri: impl FnMut(&str) -> String,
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
                uri: make_child_uri(&name),
                name,
                is_dir: false,
                size_bytes: meta.map(|m| m.len()),
                origin: MediaOrigin::Nas,
            });
        }
    }
    out.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(out)
}

/// Shared dual-stack HTTP/1.1 client with `Accept-Encoding: identity`, `100 Continue` skip,
/// `Content-Length` fast completion (no keep-alive timeout hang), strict chunked decoding, and redirects.
pub(crate) fn http_request(
    initial: &ParsedHttpUrl,
    method: &str,
    extra_headers: &[(&str, &str)],
    body: Option<&str>,
    timeout: Duration,
    max_bytes: u64,
    label: &str,
) -> Result<(u16, Vec<u8>)> {
    let mut target = initial.clone();
    let initial_origin = (
        initial.host.to_ascii_lowercase(),
        initial.port,
        initial.is_https,
    );
    for hop in 0..=4 {
        if target.is_https {
            bail!("{label} requires plain HTTP on LAN (HTTPS transport not supported directly)");
        }
        let lookup_host = target
            .host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(&target.host);
        let addrs: Vec<_> = (lookup_host, target.port)
            .to_socket_addrs()
            .with_context(|| {
                format!(
                    "Failed to resolve {label} host {}:{}",
                    target.host, target.port
                )
            })?
            .collect();
        if addrs.is_empty() {
            bail!(
                "No socket addresses resolved for {label} host {}:{}",
                target.host,
                target.port
            );
        }

        let mut stream = None;
        let mut last_err = None;
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, timeout) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let mut stream = stream.ok_or_else(|| {
            anyhow::anyhow!(
                "Failed to connect to {label} server {}:{}: {}",
                target.host,
                target.port,
                last_err.map_or_else(|| "unknown error".into(), |e| e.to_string())
            )
        })?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let same_origin = target.host.eq_ignore_ascii_case(&initial_origin.0)
            && target.port == initial_origin.1
            && target.is_https == initial_origin.2;

        let body_bytes = body.map(str::as_bytes).unwrap_or(&[]);
        let mut req = format!(
            "{method} {} HTTP/1.1\r\nHost: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
            target.path,
            target.authority()
        );
        for (k, v) in extra_headers {
            if !same_origin && k.eq_ignore_ascii_case("authorization") {
                continue;
            }
            req.push_str(k);
            req.push_str(": ");
            req.push_str(v);
            req.push_str("\r\n");
        }
        if !body_bytes.is_empty() {
            req.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
        }
        req.push_str("\r\n");
        let mut payload = Vec::with_capacity(req.len() + body_bytes.len());
        payload.extend_from_slice(req.as_bytes());
        payload.extend_from_slice(body_bytes);
        stream.write_all(&payload)?;
        stream.flush()?;

        let raw = read_http_message(&mut stream, max_bytes, label)?;
        let (status, location, resp_body) = parse_http_response_full(&raw)?;

        if matches!(status, 301 | 302 | 307 | 308) && hop < 4
            && let Some(loc) = location
        {
            let next_url = if starts_with_ignore_ascii_case(&loc, "http://")
                || starts_with_ignore_ascii_case(&loc, "https://")
            {
                loc
            } else if loc.starts_with('/') {
                format!("{}{loc}", target.base_origin())
            } else {
                format!("{}/{loc}", target.base_origin())
            };
            target = webdav::parse_http_url(&next_url)?;
            continue;
        }

        return Ok((status, resp_body));
    }
    bail!("{label} exceeded maximum HTTP redirects")
}

/// Read HTTP response headers, then read exact `Content-Length` if provided (avoiding keep-alive hangs),
/// or until EOF / `0\r\n\r\n` chunked terminator.
fn read_http_message(stream: &mut TcpStream, max_bytes: u64, label: &str) -> Result<Vec<u8>> {
    let mut raw = Vec::with_capacity(4096);
    let mut buf = [0u8; 8192];
    let mut header_end: Option<usize> = None;
    let mut expected_total: Option<usize> = None;

    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if (raw.len() + n) as u64 > max_bytes {
                    bail!("{label} HTTP response exceeds {} MiB limit", max_bytes / (1024 * 1024));
                }
                raw.extend_from_slice(&buf[..n]);
                if header_end.is_none()
                    && let Some(pos) = find_final_header_end(&raw)
                {
                    header_end = Some(pos);
                    let head = String::from_utf8_lossy(&raw[..pos]);
                    let chunked = head.lines().any(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.starts_with("transfer-encoding:") && lo.contains("chunked")
                    });
                    if !chunked {
                        for line in head.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.trim().eq_ignore_ascii_case("content-length")
                                && let Ok(cl) = v.trim().parse::<usize>()
                            {
                                expected_total = Some(pos + 4 + cl);
                                break;
                            }
                        }
                    }
                }
                if let Some(total) = expected_total
                    && raw.len() >= total
                {
                    raw.truncate(total);
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(raw)
}

/// Skip any leading `HTTP/1.1 100 Continue\r\n...\r\n\r\n` interim responses and return final header end offset.
fn find_final_header_end(raw: &[u8]) -> Option<usize> {
    let mut offset = 0usize;
    loop {
        let rel = raw[offset..].windows(4).position(|w| w == b"\r\n\r\n")?;
        let end = offset + rel;
        let first_line = raw[offset..end].split(|&b| b == b'\n').next().unwrap_or(&[]);
        let is_1xx = first_line
            .split(|&b| b == b' ')
            .nth(1)
            .is_some_and(|code| code.len() == 3 && code[0] == b'1');
        if is_1xx {
            offset = end + 4;
            continue;
        }
        return Some(end);
    }
}

fn parse_http_response_full(raw: &[u8]) -> Result<(u16, Option<String>, Vec<u8>)> {
    let mut offset = 0usize;
    let header_end = loop {
        let rel = raw[offset..]
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .context("Malformed HTTP response: missing header terminator")?;
        let end = offset + rel;
        let head = String::from_utf8_lossy(&raw[offset..end]);
        let status_code: u16 = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
            .context("Invalid HTTP status code")?;
        if (100..200).contains(&status_code) {
            offset = end + 4;
            continue;
        }
        break end;
    };

    let head = String::from_utf8_lossy(&raw[offset..header_end]);
    let status_line = head.lines().next().context("Empty HTTP status line")?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .context("Invalid HTTP status code")?;

    let mut is_chunked = false;
    let mut location = None;
    for line in head.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            } else if k.trim().eq_ignore_ascii_case("location") {
                location = Some(v.trim().to_string());
            }
        }
    }

    let body_slice = &raw[header_end + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_slice)?
    } else {
        body_slice.to_vec()
    };
    Ok((status_code, location, body))
}

fn decode_chunked_body(mut input: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let Some(pos) = input.windows(2).position(|w| w == b"\r\n") else {
            bail!("Malformed chunked HTTP body: missing chunk size terminator");
        };
        let size_line = String::from_utf8_lossy(&input[..pos]);
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16)
            .context("Malformed chunked HTTP body: invalid hex chunk size")?;
        input = &input[pos + 2..];
        if size == 0 {
            return Ok(out);
        }
        if input.len() < size {
            bail!("Malformed chunked HTTP body: truncated chunk payload");
        }
        out.extend_from_slice(&input[..size]);
        input = &input[size..];
        if let Some(rest) = input.strip_prefix(b"\r\n") {
            input = rest;
        } else {
            bail!("Malformed chunked HTTP body: missing trailing CRLF after chunk");
        }
    }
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
        out.push(if chunk.len() > 1 { TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(triple & 0x3F) as usize] as char } else { '=' });
    }
    out
}
