//! Pure-Rust DLNA / UPnP SSDP LAN discovery & ContentDirectory `Browse` XML parser.

use crate::webdav::{parse_http_response, parse_http_url};
use crate::{MediaSourceProvider, RemoteEntry};
use anyhow::{Context, Result, bail};
use candy_core::state::MediaOrigin;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

const MAX_DLNA_XML_BYTES: u64 = 8 * 1024 * 1024;
const SSDP_MULTICAST_ADDR: &str = "239.255.255.250:1900";
const SSDP_MSEARCH_CONTENT_DIRECTORY: &str = "M-SEARCH * HTTP/1.1\r\n\
HOST: 239.255.255.250:1900\r\n\
MAN: \"ssdp:discover\"\r\n\
MX: 2\r\n\
ST: urn:schemas-upnp-org:service:ContentDirectory:1\r\n\r\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DlnaDeviceHeader {
    pub location: String,
    pub usn: String,
    pub server: String,
    pub st: String,
}

#[derive(Default)]
pub struct DlnaProvider;

/// Broadcast a LAN SSDP M-SEARCH multicast probe and collect responding UPnP MediaServers.
pub fn discover_dlna_servers(timeout: Duration) -> Result<Vec<DlnaDeviceHeader>> {
    let socket = UdpSocket::bind("0.0.0.0:0").context("Failed to bind UDP socket for SSDP")?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    socket
        .send_to(SSDP_MSEARCH_CONTENT_DIRECTORY.as_bytes(), SSDP_MULTICAST_ADDR)
        .context("Failed to send SSDP M-SEARCH multicast packet")?;

    let deadline = Instant::now() + timeout;
    let mut seen = HashSet::new();
    let mut devices = Vec::new();
    let mut buf = [0u8; 4096];

    while Instant::now() < deadline {
        match socket.recv_from(&mut buf) {
            Ok((len, peer)) => {
                let text = String::from_utf8_lossy(&buf[..len]);
                if let Some(dev) = parse_ssdp_response(&text)
                    && is_safe_lan_ssdp_location(&dev.location, peer.ip())
                    && seen.insert(dev.location.clone())
                {
                    devices.push(dev);
                }
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }

    Ok(devices)
}

/// Pure-Rust parser for a single SSDP HTTP-over-UDP response packet.
pub fn parse_ssdp_response(raw: &str) -> Option<DlnaDeviceHeader> {
    let mut location = String::new();
    let mut usn = String::new();
    let mut server = String::new();
    let mut st = String::new();

    for line in raw.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "location" => location = val.to_string(),
            "usn" => usn = val.to_string(),
            "server" => server = val.to_string(),
            "st" | "nt" => st = val.to_string(),
            _ => {}
        }
    }

    if location.is_empty() {
        None
    } else {
        Some(DlnaDeviceHeader {
            location,
            usn,
            server,
            st,
        })
    }
}

/// Send a UPnP `ContentDirectory:1#Browse` SOAP request to a control URL and parse the DIDL-Lite result.
pub fn browse_content_directory(
    control_url: &str,
    object_id: &str,
    timeout: Duration,
) -> Result<Vec<RemoteEntry>> {
    let parsed = parse_http_url(control_url)?;
    if parsed.is_https {
        bail!("DLNA ContentDirectory Browse expects a LAN HTTP control URL");
    }

    let escaped_object_id = xml_escape_text(object_id);
    let soap_body = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
  <s:Body>
    <u:Browse xmlns:u="urn:schemas-upnp-org:service:ContentDirectory:1">
      <ObjectID>{escaped_object_id}</ObjectID>
      <BrowseFlag>BrowseDirectChildren</BrowseFlag>
      <Filter>*</Filter>
      <StartingIndex>0</StartingIndex>
      <RequestedCount>500</RequestedCount>
      <SortCriteria></SortCriteria>
    </u:Browse>
  </s:Body>
</s:Envelope>"#
    );

    let addr_str = format!("{}:{}", parsed.host, parsed.port);
    let addr = addr_str
        .to_socket_addrs()
        .with_context(|| format!("Failed to resolve DLNA host {addr_str}"))?
        .next()
        .context("No socket addresses resolved for DLNA host")?;

    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let req = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"urn:schemas-upnp-org:service:ContentDirectory:1#Browse\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        parsed.path,
        parsed.authority(),
        soap_body.len(),
        soap_body
    );
    stream.write_all(req.as_bytes())?;
    stream.flush()?;

    let mut raw = Vec::new();
    stream
        .take(MAX_DLNA_XML_BYTES + 1)
        .read_to_end(&mut raw)?;
    if (raw.len() as u64) > MAX_DLNA_XML_BYTES {
        bail!("DLNA SOAP response exceeds {} MiB limit", MAX_DLNA_XML_BYTES / (1024 * 1024));
    }
    let (status, body) = parse_http_response(&raw)?;
    if !(200..300).contains(&status) {
        bail!("DLNA ContentDirectory Browse failed with HTTP status {status}");
    }
    let soap_xml = String::from_utf8_lossy(&body);
    let didl = extract_soap_result_payload(&soap_xml)?;
    parse_didl_lite_xml(&didl, control_url)
}

/// Extract the unescaped DIDL-Lite XML string inside `<Result>...</Result>` of a SOAP Browse response.
pub fn extract_soap_result_payload(soap_xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(soap_xml);
    let mut in_result = false;
    let mut out = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case("result") {
                    in_result = true;
                }
            }
            Ok(Event::Text(e)) if in_result => {
                out.push_str(e.as_ref());
            }
            Ok(Event::GeneralRef(e)) if in_result => match e.as_ref() {
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "amp" => out.push('&'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                other => {
                    if let Ok(Some(ch)) = e.resolve_char_ref() {
                        out.push(ch);
                    } else {
                        out.push('&');
                        out.push_str(other);
                        out.push(';');
                    }
                }
            },
            Ok(Event::CData(e)) if in_result => {
                out.push_str(e.as_ref());
            }
            Ok(Event::End(ref e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case("result") {
                    break;
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => bail!("DLNA SOAP XML parse error: {err}"),
            _ => {}
        }
    }
    Ok(out)
}

/// Parse a DIDL-Lite XML document into `RemoteEntry` containers and playable items.
pub fn parse_didl_lite_xml(didl_xml: &str, control_url: &str) -> Result<Vec<RemoteEntry>> {
    let mut reader = Reader::from_str(didl_xml);

    let mut entries = Vec::new();
    let mut in_container = false;
    let mut in_item = false;
    let mut in_title = false;
    let mut in_res = false;
    let mut res_captured = false;

    let mut cur_id = String::new();
    let mut cur_title = String::new();
    let mut cur_res_url = String::new();
    let mut cur_size: Option<u64> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let tag = e.local_name().as_ref().to_ascii_lowercase();
                match tag.as_str() {
                    "container" => {
                        in_container = true;
                        cur_id = attr_value(e, "id").unwrap_or_default();
                        cur_title.clear();
                    }
                    "item" => {
                        in_item = true;
                        cur_id = attr_value(e, "id").unwrap_or_default();
                        cur_title.clear();
                        cur_res_url.clear();
                        cur_size = None;
                        res_captured = false;
                    }
                    "title" if in_container || in_item => in_title = true,
                    "res" if in_item && !res_captured => {
                        in_res = true;
                        if cur_size.is_none() {
                            cur_size = attr_value(e, "size").and_then(|s| s.parse::<u64>().ok());
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                let s = e.as_ref();
                if in_title {
                    cur_title.push_str(s);
                } else if in_res {
                    cur_res_url.push_str(s);
                }
            }
            Ok(Event::GeneralRef(e)) if in_title || in_res => {
                let resolved = match e.as_ref() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    other => e
                        .resolve_char_ref()
                        .ok()
                        .flatten()
                        .map(|c| c.to_string())
                        .or_else(|| Some(format!("&{other};"))),
                };
                if let Some(s) = resolved {
                    if in_title {
                        cur_title.push_str(&s);
                    } else if in_res {
                        cur_res_url.push_str(&s);
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = e.local_name().as_ref().to_ascii_lowercase();
                match tag.as_str() {
                    "title" => {
                        cur_title = cur_title.trim().to_string();
                        in_title = false;
                    }
                    "res" => {
                        cur_res_url = cur_res_url.trim().to_string();
                        if in_res && !cur_res_url.is_empty() {
                            res_captured = true;
                        }
                        in_res = false;
                    }
                    "container" => {
                        in_container = false;
                        if !cur_title.is_empty() {
                            entries.push(RemoteEntry {
                                uri: format!("dlna://{control_url}#{cur_id}"),
                                name: cur_title.clone(),
                                is_dir: true,
                                size_bytes: None,
                                origin: MediaOrigin::Stream,
                            });
                        }
                    }
                    "item" => {
                        in_item = false;
                        if !cur_res_url.is_empty() {
                            let name = if cur_title.is_empty() {
                                cur_id.clone()
                            } else {
                                cur_title.clone()
                            };
                            entries.push(RemoteEntry {
                                uri: cur_res_url.clone(),
                                name,
                                is_dir: false,
                                size_bytes: cur_size,
                                origin: MediaOrigin::Stream,
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => bail!("DLNA DIDL-Lite XML parse error: {err}"),
            _ => {}
        }
    }

    Ok(entries)
}

impl MediaSourceProvider for DlnaProvider {
    fn scheme(&self) -> &'static str {
        "dlna"
    }

    fn list_dir(&self, uri: &str) -> Result<Vec<RemoteEntry>> {
        let trimmed = uri
            .trim()
            .strip_prefix("dlna://")
            .or_else(|| uri.trim().strip_prefix("upnp://"))
            .unwrap_or(uri.trim());

        if trimmed.is_empty() || trimmed == "discover" {
            let devices = discover_dlna_servers(Duration::from_secs(2))?;
            return Ok(devices
                .into_iter()
                .map(|d| {
                    let control_url = resolve_content_directory_control_url(
                        &d.location,
                        Duration::from_secs(3),
                    )
                    .unwrap_or_else(|_| d.location.clone());
                    RemoteEntry {
                        uri: format!("dlna://{control_url}#0"),
                        name: if d.server.is_empty() {
                            d.location.clone()
                        } else {
                            d.server
                        },
                        is_dir: true,
                        size_bytes: None,
                        origin: MediaOrigin::Stream,
                    }
                })
                .collect());
        }

        let (control_url, object_id) = trimmed
            .rsplit_once('#')
            .unwrap_or((trimmed, "0"));
        browse_content_directory(control_url, object_id, Duration::from_secs(8))
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, _media_uri: &str) -> Result<Vec<RemoteEntry>> {
        Ok(Vec::new())
    }
}

/// Fetch a UPnP device description XML and resolve the `ContentDirectory:1` SOAP `<controlURL>`.
pub fn resolve_content_directory_control_url(
    device_desc_url: &str,
    timeout: Duration,
) -> Result<String> {
    let parsed = parse_http_url(device_desc_url)?;
    if parsed.is_https {
        bail!("UPnP device description expects HTTP LAN URL");
    }
    let addr_str = format!("{}:{}", parsed.host, parsed.port);
    let addr = addr_str
        .to_socket_addrs()?
        .next()
        .context("No socket addresses resolved for UPnP device")?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        parsed.path,
        parsed.authority()
    );
    stream.write_all(req.as_bytes())?;
    stream.flush()?;
    let mut raw = Vec::new();
    stream
        .take(MAX_DLNA_XML_BYTES + 1)
        .read_to_end(&mut raw)?;
    if (raw.len() as u64) > MAX_DLNA_XML_BYTES {
        bail!("UPnP device description exceeds limit");
    }
    let (status, body) = parse_http_response(&raw)?;
    if !(200..300).contains(&status) {
        bail!("UPnP device description GET failed with HTTP {status}");
    }
    let xml = String::from_utf8_lossy(&body);
    parse_content_directory_control_url(&xml, device_desc_url)
}

/// Pure-Rust parser extracting `ContentDirectory:1` `<controlURL>` from a UPnP device description XML.
pub fn parse_content_directory_control_url(desc_xml: &str, base_url: &str) -> Result<String> {
    let parsed_base = parse_http_url(base_url)?;
    let mut reader = Reader::from_str(desc_xml);
    reader.config_mut().trim_text(true);

    let mut in_service = false;
    let mut in_service_type = false;
    let mut in_control_url = false;
    let mut cur_service_type = String::new();
    let mut cur_control_url = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let tag = e.local_name().as_ref().to_ascii_lowercase();
                match tag.as_str() {
                    "service" => {
                        in_service = true;
                        cur_service_type.clear();
                        cur_control_url.clear();
                    }
                    "servicetype" if in_service => in_service_type = true,
                    "controlurl" if in_service => in_control_url = true,
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                let s = e.as_ref().trim();
                if in_service_type {
                    cur_service_type.push_str(s);
                } else if in_control_url {
                    cur_control_url.push_str(s);
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = e.local_name().as_ref().to_ascii_lowercase();
                match tag.as_str() {
                    "servicetype" => in_service_type = false,
                    "controlurl" => in_control_url = false,
                    "service" => {
                        in_service = false;
                        if cur_service_type
                            .to_ascii_lowercase()
                            .contains("service:contentdirectory:")
                            && !cur_control_url.is_empty()
                        {
                            let lower_ctl = cur_control_url.to_ascii_lowercase();
                            let resolved = if lower_ctl.starts_with("http://")
                                || lower_ctl.starts_with("https://")
                            {
                                let parsed_ctl = parse_http_url(&cur_control_url)?;
                                if parsed_ctl.is_https
                                    || parsed_ctl.authority() != parsed_base.authority()
                                {
                                    bail!(
                                        "UPnP ContentDirectory controlURL must match device origin"
                                    );
                                }
                                cur_control_url
                            } else if cur_control_url.starts_with('/') {
                                format!("{}{}", parsed_base.base_origin(), cur_control_url)
                            } else {
                                let base_dir = match parsed_base.path.rfind('/') {
                                    Some(idx) => &parsed_base.path[..=idx],
                                    None => "/",
                                };
                                format!(
                                    "{}{}{}",
                                    parsed_base.base_origin(),
                                    base_dir,
                                    cur_control_url
                                )
                            };
                            return Ok(resolved);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => bail!("UPnP device description XML parse error: {err}"),
            _ => {}
        }
    }
    bail!("UPnP device description does not expose ContentDirectory controlURL")
}

fn is_safe_lan_ssdp_location(location: &str, peer_ip: IpAddr) -> bool {
    let Ok(parsed) = parse_http_url(location) else {
        return false;
    };
    if parsed.is_https {
        return false;
    }
    let host_unbracketed = parsed.host.trim_start_matches('[').trim_end_matches(']');
    let Ok(ip) = host_unbracketed.parse::<IpAddr>() else {
        return false;
    };
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    if let IpAddr::V4(v4) = ip {
        let oct = v4.octets();
        // Reject cloud metadata link-local (169.254.169.254)
        if oct[0] == 169 && oct[1] == 254 {
            return false;
        }
        if !v4.is_private() {
            return false;
        }
    }
    ip == peer_ip || matches!(ip, IpAddr::V4(v4) if v4.is_private())
}

fn xml_escape_text(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn attr_value(e: &quick_xml::events::BytesStart<'_>, key: &str) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.local_name().as_ref().eq_ignore_ascii_case(key) {
            return Some(attr.value.into_owned());
        }
    }
    None
}
