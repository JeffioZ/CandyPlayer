//! Pure-Rust WebDAV (`PROPFIND` Depth: 1) client & Basic Auth stream resolver.

use crate::preload::PreloadPolicy;
use crate::{
    CredentialStore, MediaSourceProvider, RemoteEntry, ResolvedMediaStream, base64_encode,
    is_companion_for_media, percent_decode,
};
use anyhow::{Context, Result, bail};
use candy_core::state::MediaOrigin;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

const MAX_WEBDAV_XML_BYTES: u64 = 8 * 1024 * 1024;

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<D:propfind xmlns:D="DAV:">
  <D:prop>
    <D:resourcetype/>
    <D:getcontentlength/>
  </D:prop>
</D:propfind>"#;

#[derive(Default)]
pub struct WebDavProvider {
    creds: Option<Arc<dyn CredentialStore>>,
    timeout: Option<Duration>,
}

impl WebDavProvider {
    pub fn new(creds: Option<Arc<dyn CredentialStore>>) -> Self {
        Self {
            creds,
            timeout: Some(Duration::from_secs(10)),
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    fn auth_header_for(&self, normalized_http_url: &str) -> Option<String> {
        let store = self.creds.as_ref()?;
        let parsed = parse_http_url(normalized_http_url).ok()?;
        let scheme = if parsed.is_https { "https" } else { "http" };
        let scoped_key = format!("candyplayer:webdav:{scheme}:{}", parsed.authority());
        let legacy_key = format!("candyplayer:webdav:{}", parsed.authority());
        let (user, pass) = store
            .load_credential(&scoped_key)
            .ok()
            .flatten()
            .or_else(|| {
                // Only fall back to legacy scheme-less key when already on HTTPS or explicitly stored for this exact URL
                if parsed.is_https {
                    store.load_credential(&legacy_key).ok().flatten()
                } else {
                    None
                }
            })
            .or_else(|| {
                store
                    .load_credential(normalized_http_url)
                    .ok()
                    .flatten()
            })?;
        let token = base64_encode(format!("{user}:{pass}").as_bytes());
        Some(format!("Basic {token}"))
    }
}

/// Normalize `webdav://` -> `http://` and `webdavs://` -> `https://` for HTTP & `libmpv` (case-insensitive).
pub fn normalize_webdav_url(uri: &str) -> String {
    let trimmed = uri.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("webdav://") {
        format!("http://{}", &trimmed["webdav://".len()..])
    } else if lower.starts_with("webdavs://") {
        format!("https://{}", &trimmed["webdavs://".len()..])
    } else if lower.starts_with("dav://") {
        format!("http://{}", &trimmed["dav://".len()..])
    } else if lower.starts_with("davs://") {
        format!("https://{}", &trimmed["davs://".len()..])
    } else if lower.starts_with("http://") {
        format!("http://{}", &trimmed["http://".len()..])
    } else if lower.starts_with("https://") {
        format!("https://{}", &trimmed["https://".len()..])
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpUrl {
    pub is_https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl ParsedHttpUrl {
    pub fn authority(&self) -> String {
        let default_port = if self.is_https { 443 } else { 80 };
        if self.port == default_port {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn base_origin(&self) -> String {
        let scheme = if self.is_https { "https" } else { "http" };
        format!("{scheme}://{}", self.authority())
    }
}

pub fn parse_http_url(url: &str) -> Result<ParsedHttpUrl> {
    let normalized = normalize_webdav_url(url);
    let (is_https, rest) = if let Some(r) = normalized.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = normalized.strip_prefix("http://") {
        (false, r)
    } else {
        bail!("Unsupported WebDAV URL scheme: {url}");
    };

    let (authority_raw, path_raw) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    // Strip optional userinfo@ if present
    let host_port = authority_raw
        .rsplit_once('@')
        .map_or(authority_raw, |(_, hp)| hp);

    let default_port = if is_https { 443 } else { 80 };
    let (host, port) = if let Some(bracket_end) = host_port.find(']') {
        let h = &host_port[..=bracket_end];
        let p = host_port[bracket_end + 1..]
            .strip_prefix(':')
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(default_port);
        (h.to_string(), p)
    } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
        (h.to_string(), p_str.parse::<u16>().unwrap_or(default_port))
    } else {
        (host_port.to_string(), default_port)
    };

    if host.is_empty()
        || host
            .bytes()
            .any(|b| b <= 0x20 || b == 0x7F || b == b'/' || b == b'\\')
    {
        bail!("WebDAV URL has invalid host: {url}");
    }
    if path_raw.bytes().any(|b| b <= 0x20 || b == 0x7F) {
        bail!("WebDAV URL path contains invalid control/whitespace characters: {url}");
    }

    Ok(ParsedHttpUrl {
        is_https,
        host,
        port,
        path: if path_raw.is_empty() {
            "/".to_string()
        } else {
            path_raw.to_string()
        },
    })
}

impl MediaSourceProvider for WebDavProvider {
    fn scheme(&self) -> &'static str {
        "webdav"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let http_url = normalize_webdav_url(uri);
        let parsed = parse_http_url(&http_url)?;
        if parsed.is_https {
            bail!(
                "Direct TLS WebDAV PROPFIND requires an HTTPS transport; use HTTP on LAN or pass a direct stream URL to libmpv"
            );
        }

        let auth = self.auth_header_for(&http_url);
        let timeout = self.timeout.unwrap_or(Duration::from_secs(10));
        let xml = send_http_propfind(&parsed, auth.as_deref(), timeout)?;
        parse_propfind_xml(&http_url, &xml)
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(normalize_webdav_url(uri))
    }

    fn resolve_stream(&self, uri: &str) -> Result<ResolvedMediaStream> {
        let url = normalize_webdav_url(uri);
        let mut headers = Vec::new();
        if let Some(auth) = self.auth_header_for(&url) {
            headers.push(("Authorization".to_string(), auth));
        }
        Ok(ResolvedMediaStream {
            url,
            headers,
            preload: PreloadPolicy::default(),
        })
    }

    fn list_sibling_companions(&self, media_uri: &str) -> Result<Vec<RemoteEntry>> {
        let http_url = normalize_webdav_url(media_uri);
        let Some((parent_dir, file_name)) = split_parent_url(&http_url) else {
            return Ok(Vec::new());
        };
        let entries = self.list_dir(&parent_dir)?;
        let decoded_media = percent_decode(&file_name);
        Ok(entries
            .into_iter()
            .filter(|e| !e.is_dir && is_companion_for_media(&decoded_media, &e.name))
            .collect())
    }
}

fn split_parent_url(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim_end_matches('/');
    let slash = trimmed.rfind('/')?;
    if slash <= "https://".len() {
        return None;
    }
    let parent = format!("{}/", &trimmed[..slash]);
    let name = trimmed[slash + 1..].to_string();
    if name.is_empty() {
        None
    } else {
        Some((parent, name))
    }
}

fn send_http_propfind(
    parsed: &ParsedHttpUrl,
    auth_header: Option<&str>,
    timeout: Duration,
) -> Result<String> {
    let addr_str = format!("{}:{}", parsed.host, parsed.port);
    let addr = addr_str
        .to_socket_addrs()
        .with_context(|| format!("Failed to resolve WebDAV host {addr_str}"))?
        .next()
        .context("No socket addresses resolved for WebDAV host")?;

    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .with_context(|| format!("Failed to connect to WebDAV server {addr_str}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let mut req = format!(
        "PROPFIND {} HTTP/1.1\r\nHost: {}\r\nDepth: 1\r\nContent-Type: application/xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n",
        parsed.path,
        parsed.authority(),
        PROPFIND_BODY.len()
    );
    if let Some(auth) = auth_header {
        req.push_str(&format!("Authorization: {auth}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(PROPFIND_BODY);

    stream.write_all(req.as_bytes())?;
    stream.flush()?;

    let mut raw = Vec::new();
    stream
        .take(MAX_WEBDAV_XML_BYTES + 1)
        .read_to_end(&mut raw)?;
    if (raw.len() as u64) > MAX_WEBDAV_XML_BYTES {
        bail!("WebDAV PROPFIND response exceeds {} MiB limit", MAX_WEBDAV_XML_BYTES / (1024 * 1024));
    }
    let (status_code, body) = parse_http_response(&raw)?;
    if !(200..300).contains(&status_code) {
        bail!("WebDAV PROPFIND failed with HTTP status {status_code}");
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

pub(crate) fn parse_http_response(raw: &[u8]) -> Result<(u16, Vec<u8>)> {
    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .context("Malformed HTTP response: missing header terminator")?;
    let head = String::from_utf8_lossy(&raw[..header_end]);
    let status_line = head.lines().next().context("Empty HTTP status line")?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .context("Invalid HTTP status code")?;

    let is_chunked = head.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.starts_with("transfer-encoding:") && lower.contains("chunked")
    });

    let body_slice = &raw[header_end + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_slice)
    } else {
        body_slice.to_vec()
    };
    Ok((status_code, body))
}

fn decode_chunked_body(mut input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(pos) = input.windows(2).position(|w| w == b"\r\n") {
        let size_line = String::from_utf8_lossy(&input[..pos]);
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(size) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        if size == 0 {
            break;
        }
        input = &input[pos + 2..];
        let take = size.min(input.len());
        out.extend_from_slice(&input[..take]);
        input = &input[take..];
        if input.starts_with(b"\r\n") {
            input = &input[2..];
        }
    }
    out
}

/// Pure-Rust WebDAV `207 Multi-Status` XML parser (namespace-agnostic).
pub fn parse_propfind_xml(base_url: &str, xml: &str) -> Result<Vec<RemoteEntry>> {
    let parsed_base = parse_http_url(base_url)?;
    let base_path_norm = percent_decode(parsed_base.path.trim_end_matches('/'));
    let base_dir_path = if parsed_base.path.ends_with('/') {
        parsed_base.path.as_str()
    } else {
        match parsed_base.path.rfind('/') {
            Some(idx) => &parsed_base.path[..=idx],
            None => "/",
        }
    };
    let origin = parsed_base.base_origin();

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut entries = Vec::new();
    let mut in_response = false;
    let mut in_href = false;
    let mut in_resourcetype = false;
    let mut in_content_length = false;

    let mut cur_href = String::new();
    let mut cur_is_dir = false;
    let mut cur_size: Option<u64> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let name = e.local_name().as_ref().to_ascii_lowercase();
                match name.as_str() {
                    "response" => {
                        in_response = true;
                        cur_href.clear();
                        cur_is_dir = false;
                        cur_size = None;
                    }
                    "href" if in_response => in_href = true,
                    "resourcetype" if in_response => in_resourcetype = true,
                    "collection" if in_resourcetype => cur_is_dir = true,
                    "getcontentlength" if in_response => in_content_length = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case("collection") && in_resourcetype {
                    cur_is_dir = true;
                }
            }
            Ok(Event::Text(e)) => {
                let s = e.as_ref().trim();
                if in_href {
                    cur_href.push_str(s);
                } else if in_content_length
                    && let Ok(n) = s.parse::<u64>()
                {
                    cur_size = Some(n);
                }
            }
            Ok(Event::GeneralRef(e)) if in_href => match e.as_ref() {
                "amp" => cur_href.push('&'),
                "lt" => cur_href.push('<'),
                "gt" => cur_href.push('>'),
                "quot" => cur_href.push('"'),
                "apos" => cur_href.push('\''),
                other => {
                    if let Ok(Some(ch)) = e.resolve_char_ref() {
                        cur_href.push(ch);
                    } else {
                        cur_href.push('&');
                        cur_href.push_str(other);
                        cur_href.push(';');
                    }
                }
            },
            Ok(Event::End(ref e)) => {
                let name = e.local_name().as_ref().to_ascii_lowercase();
                match name.as_str() {
                    "href" => in_href = false,
                    "resourcetype" => in_resourcetype = false,
                    "getcontentlength" => in_content_length = false,
                    "response" => {
                        in_response = false;
                        if !cur_href.is_empty() {
                            let full_uri = if cur_href.starts_with("http://")
                                || cur_href.starts_with("https://")
                            {
                                cur_href.clone()
                            } else if cur_href.starts_with('/') {
                                format!("{origin}{cur_href}")
                            } else {
                                format!("{origin}{base_dir_path}{cur_href}")
                            };

                            let href_path = parse_http_url(&full_uri)
                                .map(|u| u.path)
                                .unwrap_or_else(|_| cur_href.clone());
                            let href_path_norm = percent_decode(href_path.trim_end_matches('/'));

                            // Skip the queried directory itself
                            if href_path_norm != base_path_norm {
                                let raw_name = href_path
                                    .trim_end_matches('/')
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or("");
                                let decoded_name = percent_decode(raw_name);
                                if !decoded_name.is_empty() {
                                    entries.push(RemoteEntry {
                                        uri: full_uri,
                                        name: decoded_name,
                                        is_dir: cur_is_dir || cur_href.ends_with('/'),
                                        size_bytes: if cur_is_dir { None } else { cur_size },
                                        origin: MediaOrigin::Nas,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => bail!("WebDAV PROPFIND XML parse error: {err}"),
            _ => {}
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    Ok(entries)
}
