//! Pure-Rust WebDAV (`PROPFIND` Depth: 1) client & Basic Auth stream resolver.

use crate::preload::PreloadPolicy;
use crate::{
    CredentialStore, MediaSourceProvider, RemoteEntry, ResolvedMediaStream, base64_encode,
    http_request, is_companion_for_media, starts_with_ignore_ascii_case,
};
use anyhow::{Result, bail};
use candy_core::playlist::sort::natural_cmp;
use candy_core::state::MediaOrigin;
use candy_core::util::{percent_decode, resolve_xml_general_ref};
use quick_xml::Reader;
use quick_xml::events::Event;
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
                if parsed.is_https {
                    store.load_credential(&legacy_key).ok().flatten()
                } else {
                    None
                }
            })
            .or_else(|| store.load_credential(normalized_http_url).ok().flatten())?;
        let token = base64_encode(format!("{user}:{pass}").as_bytes());
        Some(format!("Basic {token}"))
    }
}

/// Normalize `webdav://` -> `http://` and `webdavs://` -> `https://` for HTTP & `libmpv` (case-insensitive).
pub fn normalize_webdav_url(uri: &str) -> String {
    let trimmed = uri.trim();
    for (prefix, replacement) in [
        ("webdav://", "http://"),
        ("webdavs://", "https://"),
        ("dav://", "http://"),
        ("davs://", "https://"),
        ("http://", "http://"),
        ("https://", "https://"),
    ] {
        if starts_with_ignore_ascii_case(trimmed, prefix) {
            return format!("{replacement}{}", &trimmed[prefix.len()..]);
        }
    }
    trimmed.to_string()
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

    pub fn canonical_url(&self) -> String {
        format!("{}{}", self.base_origin(), self.path)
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

    // Split authority from path/query/fragment cleanly even when `/` is absent (`http://host?q=1`).
    let (authority_raw, path_raw) = match rest.find(['/', '?', '#']) {
        Some(idx) => {
            let tail = &rest[idx..];
            let no_frag = tail.split('#').next().unwrap_or(tail);
            if no_frag.starts_with('/') {
                (&rest[..idx], no_frag)
            } else {
                (&rest[..idx], "")
            }
        }
        None => (rest, "/"),
    };

    let host_port = authority_raw
        .rsplit_once('@')
        .map_or(authority_raw, |(_, hp)| hp);

    let default_port = if is_https { 443 } else { 80 };
    let (host, port) = if host_port.starts_with('[') {
        let Some(bracket_end) = host_port.find(']') else {
            bail!("Unclosed IPv6 bracket in URL: {url}");
        };
        let h = &host_port[..=bracket_end];
        let after = &host_port[bracket_end + 1..];
        let p = if after.is_empty() {
            default_port
        } else if let Some(p_str) = after.strip_prefix(':') {
            p_str
                .parse::<u16>()
                .map_err(|_| anyhow::anyhow!("Invalid port {p_str:?} in URL: {url}"))?
        } else {
            bail!("Invalid IPv6 host/port syntax in URL: {url}");
        };
        (h.to_string(), p)
    } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
        let p = p_str
            .parse::<u16>()
            .map_err(|_| anyhow::anyhow!("Invalid port {p_str:?} in URL: {url}"))?;
        (h.to_string(), p)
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
        let mut headers = vec![
            ("Depth", "1"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ];
        if let Some(ref a) = auth {
            headers.push(("Authorization", a.as_str()));
        }
        let (status, body) = http_request(
            &parsed,
            "PROPFIND",
            &headers,
            Some(PROPFIND_BODY),
            timeout,
            MAX_WEBDAV_XML_BYTES,
            "WebDAV",
        )?;
        if !(200..300).contains(&status) {
            bail!("WebDAV PROPFIND failed with HTTP status {status}");
        }
        let xml = String::from_utf8_lossy(&body);
        parse_propfind_xml(&http_url, &xml)
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(normalize_webdav_url(uri))
    }

    fn resolve_stream(&self, uri: &str) -> Result<ResolvedMediaStream> {
        let normalized = normalize_webdav_url(uri);
        let mut headers = Vec::new();
        let mut clean_url = normalized.clone();
        if let Some(auth) = self.auth_header_for(&normalized) {
            headers.push(("Authorization".to_string(), auth));
            if let Ok(parsed) = parse_http_url(&normalized) {
                clean_url = parsed.canonical_url();
            }
        }
        Ok(ResolvedMediaStream {
            url: clean_url,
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
    let scheme_end = url.find("://")? + 3;
    let trimmed = url.trim_end_matches('/');
    let slash = trimmed.rfind('/')?;
    if slash <= scheme_end {
        return None;
    }
    let parent = format!("{}/", &trimmed[..slash]);
    let name = trimmed[slash + 1..].split(['?', '#']).next().unwrap_or("").to_string();
    (!name.is_empty()).then_some((parent, name))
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
            Ok(Event::CData(e)) if in_href => cur_href.push_str(e.as_ref().trim()),
            Ok(Event::GeneralRef(e)) if in_href => {
                if let Some(s) = resolve_xml_general_ref(&e) {
                    cur_href.push_str(&s);
                }
            }
            Ok(Event::End(ref e)) => {
                let name = e.local_name().as_ref().to_ascii_lowercase();
                match name.as_str() {
                    "href" => in_href = false,
                    "resourcetype" => in_resourcetype = false,
                    "getcontentlength" => in_content_length = false,
                    "response" => {
                        in_response = false;
                        if !cur_href.is_empty() {
                            let full_uri = if starts_with_ignore_ascii_case(&cur_href, "http://")
                                || starts_with_ignore_ascii_case(&cur_href, "https://")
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
                            let href_path_clean = href_path.split(['?', '#']).next().unwrap_or(&href_path);
                            let href_path_norm = percent_decode(href_path_clean.trim_end_matches('/'));

                            if href_path_norm != base_path_norm {
                                let raw_name = href_path_clean
                                    .trim_end_matches('/')
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or("");
                                let decoded_name = percent_decode(raw_name);
                                if !decoded_name.is_empty() {
                                    let is_dir = cur_is_dir || href_path_clean.ends_with('/');
                                    entries.push(RemoteEntry {
                                        uri: full_uri,
                                        name: decoded_name,
                                        is_dir,
                                        size_bytes: if is_dir { None } else { cur_size },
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

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| natural_cmp(&a.name, &b.name)));
    Ok(entries)
}
