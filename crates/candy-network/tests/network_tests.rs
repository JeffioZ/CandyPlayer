use candy_core::state::MediaOrigin;
use candy_network::dlna::{
    browse_content_directory, extract_soap_result_payload, parse_didl_lite_xml, parse_ssdp_response,
};
use candy_network::nfs::NfsProvider;
use candy_network::smb::{smb_uri_to_macos_volume, smb_uri_to_windows_unc};
use candy_network::webdav::{WebDavProvider, normalize_webdav_url, parse_propfind_xml};
use candy_network::{
    CredentialStore, InMemoryCredentialStore, MediaSourceProvider, MediaSourceRegistry,
    MediaSourceScheme, classify_uri, is_companion_for_media, is_remote_uri,
};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[test]
fn uri_classification_and_companion_matching() {
    assert_eq!(classify_uri(r"D:\Movies\demo.mkv"), MediaSourceScheme::Local);
    assert!(!is_remote_uri("/Users/demo/movie.mkv"));
    assert_eq!(classify_uri(r"\\nas\media\4k.mkv"), MediaSourceScheme::Smb);
    assert_eq!(classify_uri("smb://nas/media/4k.mkv"), MediaSourceScheme::Smb);
    assert_eq!(classify_uri("webdav://nas:5005/movies"), MediaSourceScheme::WebDav);
    assert_eq!(classify_uri("webdavs://nas/movies"), MediaSourceScheme::WebDav);
    assert_eq!(classify_uri("nfs://192.168.1.10/export/anime"), MediaSourceScheme::Nfs);
    assert_eq!(classify_uri("dlna://http://192.168.1.10:8200/ctl#0"), MediaSourceScheme::Dlna);
    assert!(is_remote_uri("https://example.com/demo.mp4"));

    assert!(is_companion_for_media("Dune.2021.4K.mkv", "Dune.2021.4K.zh.ass"));
    assert!(is_companion_for_media("Dune.2021.4K.mkv", "Dune.2021.4K.srt"));
    assert!(is_companion_for_media("Song.flac", "Song.lrc"));
    assert!(!is_companion_for_media("Dune.2021.4K.mkv", "OtherMovie.srt"));
    assert!(!is_companion_for_media("Dune.2021.4K.mkv", "Dune.2021.4K.nfo"));
}

#[test]
fn webdav_propfind_xml_parsing_and_normalization() {
    assert_eq!(
        normalize_webdav_url("webdav://nas.local:5005/Movies/"),
        "http://nas.local:5005/Movies/"
    );
    assert_eq!(
        normalize_webdav_url("webdavs://nas.local/Movies/"),
        "https://nas.local/Movies/"
    );

    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:href>/Movies/</D:href>
    <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat>
  </D:response>
  <D:response>
    <D:href>/Movies/4K%20HDR/</D:href>
    <D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat>
  </D:response>
  <D:response>
    <D:href>/Movies/%E6%B5%81%E6%B5%AA%E5%9C%B0%E7%90%83.mkv</D:href>
    <D:propstat><D:prop><D:resourcetype/><D:getcontentlength>123456789</D:getcontentlength></D:prop></D:propstat>
  </D:response>
</D:multistatus>"#;

    let entries = parse_propfind_xml("http://nas.local:5005/Movies/", xml).expect("parse xml");
    assert_eq!(entries.len(), 2);
    assert!(entries[0].is_dir);
    assert_eq!(entries[0].name, "4K HDR");
    assert!(!entries[1].is_dir);
    assert_eq!(entries[1].name, "流浪地球.mkv");
    assert_eq!(entries[1].size_bytes, Some(123_456_789));
    assert_eq!(entries[1].origin, MediaOrigin::Nas);
}

#[test]
fn webdav_loopback_propfind_with_basic_auth_and_companions() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let addr = listener.local_addr().unwrap();

    let server = thread::spawn(move || {
        // Handle two requests: list_dir + list_sibling_companions
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                assert!(req.starts_with("PROPFIND /media/ HTTP/1.1"));
                // Basic base64("alice:secret") = "YWxpY2U6c2VjcmV0"
                assert!(
                    req.contains("Authorization: Basic YWxpY2U6c2VjcmV0"),
                    "missing auth header in request: {req}"
                );

                let body = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:">
  <d:response><d:href>/media/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
  <d:response><d:href>/media/BladeRunner.mkv</d:href><d:propstat><d:prop><d:getcontentlength>4096</d:getcontentlength></d:prop></d:propstat></d:response>
  <d:response><d:href>/media/BladeRunner.zh.ass</d:href><d:propstat><d:prop><d:getcontentlength>512</d:getcontentlength></d:prop></d:propstat></d:response>
  <d:response><d:href>/media/Other.srt</d:href><d:propstat><d:prop><d:getcontentlength>128</d:getcontentlength></d:prop></d:propstat></d:response>
</d:multistatus>"#;
                let resp = format!(
                    "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });

    let creds = Arc::new(InMemoryCredentialStore::default());
    creds
        .store_credential(
            &format!("candyplayer:webdav:http:127.0.0.1:{}", addr.port()),
            "alice",
            "secret",
        )
        .unwrap();

    let registry = MediaSourceRegistry::with_default_providers(Some(creds.clone()));
    let dir_uri = format!("webdav://127.0.0.1:{}/media/", addr.port());
    let entries = registry.list_dir(&dir_uri).expect("list_dir");
    assert_eq!(entries.len(), 3);

    let media_uri = format!("webdav://127.0.0.1:{}/media/BladeRunner.mkv", addr.port());
    let companions = registry
        .list_sibling_companions(&media_uri)
        .expect("companions");
    assert_eq!(companions.len(), 1);
    assert_eq!(companions[0].name, "BladeRunner.zh.ass");

    let stream = registry.resolve_stream(&media_uri).expect("resolve stream");
    assert_eq!(
        stream.url,
        format!("http://127.0.0.1:{}/media/BladeRunner.mkv", addr.port())
    );
    assert_eq!(
        stream.headers,
        vec![(
            "Authorization".to_string(),
            "Basic YWxpY2U6c2VjcmV0".to_string()
        )]
    );
    assert_eq!(stream.preload.demuxer_max_bytes, 256 * 1024 * 1024);

    let _ = WebDavProvider::new(Some(creds));
    server.join().unwrap();
}

#[test]
fn smb_uri_conversions() {
    assert_eq!(
        smb_uri_to_windows_unc("smb://192.168.1.50/Movies/4K/Demo.mkv").unwrap(),
        r"\\192.168.1.50\Movies\4K\Demo.mkv"
    );
    assert_eq!(
        smb_uri_to_windows_unc("smb://user@nas.local/Share/Ep01.mkv").unwrap(),
        r"\\nas.local\Share\Ep01.mkv"
    );
    assert_eq!(
        smb_uri_to_macos_volume("smb://nas.local/Movies/4K/Demo.mkv").unwrap(),
        PathBuf::from("/Volumes/Movies/4K/Demo.mkv")
    );
}

#[test]
fn dlna_ssdp_and_didl_lite_loopback_browse() {
    let ssdp = "HTTP/1.1 200 OK\r\n\
CACHE-CONTROL: max-age=1800\r\n\
LOCATION: http://192.168.1.8:8200/rootDesc.xml\r\n\
SERVER: Linux/5.15 UPnP/1.0 MiniDLNA/1.3.3\r\n\
ST: urn:schemas-upnp-org:service:ContentDirectory:1\r\n\
USN: uuid:4d696e69-444c-164e-9d41-123456789abc::urn:schemas-upnp-org:service:ContentDirectory:1\r\n\r\n";

    let dev = parse_ssdp_response(ssdp).expect("parse ssdp");
    assert_eq!(dev.location, "http://192.168.1.8:8200/rootDesc.xml");
    assert!(dev.server.contains("MiniDLNA"));

    let soap = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <u:BrowseResponse xmlns:u="urn:schemas-upnp-org:service:ContentDirectory:1">
      <Result>&lt;DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/"&gt;&lt;container id="1"&gt;&lt;dc:title&gt;Movies&lt;/dc:title&gt;&lt;/container&gt;&lt;item id="2"&gt;&lt;dc:title&gt;Demo 4K&lt;/dc:title&gt;&lt;res size="999999"&gt;http://192.168.1.8:8200/MediaItems/2.mkv&lt;/res&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</Result>
    </u:BrowseResponse>
  </s:Body>
</s:Envelope>"#;

    let didl = extract_soap_result_payload(soap).expect("extract didl");
    let parsed = parse_didl_lite_xml(&didl, "http://192.168.1.8:8200/ctl/ContentDir").unwrap();
    assert_eq!(parsed.len(), 2);
    assert!(parsed[0].is_dir);
    assert_eq!(parsed[0].name, "Movies");
    assert!(!parsed[1].is_dir);
    assert_eq!(parsed[1].name, "Demo 4K");
    assert_eq!(parsed[1].size_bytes, Some(999_999));

    // Loopback SOAP Browse test
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let soap_copy = soap.to_string();
    let server = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                soap_copy.len(),
                soap_copy
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = stream.read(&mut buf);
        }
    });

    let ctl = format!("http://127.0.0.1:{}/ctl/ContentDir", addr.port());
    let entries = browse_content_directory(&ctl, "0", Duration::from_secs(3)).unwrap();
    assert_eq!(entries.len(), 2);
    server.join().unwrap();
}

#[test]
fn nfs_mount_mapping_browse_and_companions() {
    let tmp = std::env::temp_dir().join(format!("candy_nfs_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(tmp.join("Episode01.mkv"), b"video").unwrap();
    fs::write(tmp.join("Episode01.sc.ass"), b"sub").unwrap();
    fs::write(tmp.join("readme.txt"), b"note").unwrap();

    let nfs = NfsProvider::default().with_mount("nfs://10.0.0.5/export/anime", tmp.clone());
    let entries = nfs.list_dir("nfs://10.0.0.5/export/anime").unwrap();
    assert_eq!(entries.len(), 3);

    let companions = nfs
        .list_sibling_companions("nfs://10.0.0.5/export/anime/Episode01.mkv")
        .unwrap();
    assert_eq!(companions.len(), 1);
    assert_eq!(companions[0].name, "Episode01.sc.ass");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn regression_security_path_traversal_crlf_and_dlna_xml_entities() {
    use candy_network::dlna::parse_content_directory_control_url;
    use candy_network::webdav::{normalize_webdav_url, parse_http_url, parse_propfind_xml};

    // 1. SMB & NFS reject path traversal and Win32 device namespace
    assert!(smb_uri_to_macos_volume("smb://nas.local/../../etc/passwd").is_err());
    assert!(smb_uri_to_windows_unc(r"\\?\C:\Windows\System32").is_err());
    assert!(smb_uri_to_windows_unc("smb://nas.local/share/../secret").is_err());
    let nfs = NfsProvider::default().with_mount("nfs://10.0.0.5/export", PathBuf::from("/mnt/nfs"));
    assert!(nfs.resolve_local_path("nfs://10.0.0.5/export/../../etc/passwd").is_err());

    // 2. WebDAV rejects CRLF injection, supports case-insensitive scheme & GeneralRef `&amp;`
    assert!(parse_http_url("http://127.0.0.1/a\r\nX-Injected: 1").is_err());
    assert_eq!(
        normalize_webdav_url("WEBDAV://nas.local/Movies"),
        "http://nas.local/Movies"
    );
    let prop_xml = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:">
      <D:response><D:href>/Movies/</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop></D:propstat></D:response>
      <D:response><D:href>/Movies/Tom%20&amp;%20Jerry.mkv</D:href><D:propstat><D:prop><D:resourcetype/><D:getcontentlength>1234</D:getcontentlength></D:prop></D:propstat></D:response>
    </D:multistatus>"#;
    let dav_entries = parse_propfind_xml("http://nas.local/Movies/", prop_xml).unwrap();
    assert_eq!(dav_entries.len(), 1);
    assert_eq!(dav_entries[0].name, "Tom & Jerry.mkv");

    // 3. DLNA resolves ContentDirectory controlURL and preserves `&amp;` in `<res>` URLs
    let desc_xml = r#"<?xml version="1.0"?><root><device><serviceList><service>
      <serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType>
      <controlURL>/ctl/ContentDir</controlURL>
    </service></serviceList></device></root>"#;
    let ctl = parse_content_directory_control_url(desc_xml, "http://192.168.1.8:8200/rootDesc.xml")
        .unwrap();
    assert_eq!(ctl, "http://192.168.1.8:8200/ctl/ContentDir");

    let didl = r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/">
      <item id="9"><dc:title>A &amp; B</dc:title><res size="500">http://192.168.1.8:8200/stream?id=9&amp;fmt=mkv</res></item>
    </DIDL-Lite>"#;
    let items = parse_didl_lite_xml(didl, &ctl).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].name, "A & B");
    assert_eq!(items[0].uri, "http://192.168.1.8:8200/stream?id=9&fmt=mkv");

    // 4. Updater strict SemVer downgrade protection
    use candy_network::updater::{is_newer_version, parse_semver_tuple};
    assert_eq!(parse_semver_tuple("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(parse_semver_tuple("0.2.0-beta.1"), Some((0, 2, 0)));
    assert!(is_newer_version("0.1.0", "0.2.0"));
    assert!(!is_newer_version("0.2.0", "0.1.9"));
    assert!(!is_newer_version("0.1.0", "0.1.0"));
}

#[test]
fn regression_overhaul_network_edge_cases() {
    use candy_network::updater::{is_newer_version, parse_semver_tuple};
    use candy_network::webdav::parse_http_url;

    // 1. DLNA prefers video/audio <res> over JPEG thumbnail <res> even when thumbnail comes first
    let didl = r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/">
      <item id="42">
        <dc:title>Concert 4K</dc:title>
        <res protocolInfo="http-get:*:image/jpeg:DLNA.ORG_PN=JPEG_TN" size="8192">http://192.168.1.8:8200/thumb/42.jpg</res>
        <res protocolInfo="http-get:*:video/x-matroska:*" size="4000000000">http://192.168.1.8:8200/video/42.mkv</res>
      </item>
    </DIDL-Lite>"#;
    let items = parse_didl_lite_xml(didl, "http://192.168.1.8:8200/ctl").unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].uri, "http://192.168.1.8:8200/video/42.mkv");
    assert_eq!(items[0].size_bytes, Some(4_000_000_000));

    // 2. SMB preserves literal %20 in raw Windows UNC and strips :port from smb://host:445
    assert_eq!(
        smb_uri_to_windows_unc(r"\\nas\Media\100%20Pure.mkv").unwrap(),
        r"\\nas\Media\100%20Pure.mkv"
    );
    assert_eq!(
        smb_uri_to_windows_unc("smb://nas.local:445/Media/Demo%201.mkv").unwrap(),
        r"\\nas.local\Media\Demo 1.mkv"
    );

    // 3. NFS longest-prefix deterministic matching + traversal rejection in resolve_stream_url
    let nfs = NfsProvider::default()
        .with_mount("nfs://10.0.0.5/export", PathBuf::from("/mnt/root"))
        .with_mount("nfs://10.0.0.5/export/anime", PathBuf::from("/mnt/anime"));
    let resolved = nfs
        .resolve_local_path("nfs://10.0.0.5/export/anime/ep01.mkv")
        .unwrap();
    assert_eq!(resolved, PathBuf::from("/mnt/anime/ep01.mkv"));
    assert!(
        nfs.resolve_stream_url("nfs://10.0.0.5/export/../../etc/shadow")
            .is_err()
    );

    // 4. SemVer 2.0 pre-release comparison & strict single leading 'v'
    assert!(is_newer_version("1.0.0-beta.1", "1.0.0-beta.2"));
    assert!(is_newer_version("1.0.0-beta.2", "1.0.0-beta.10"));
    assert!(is_newer_version("1.0.0-rc.1", "1.0.0"));
    assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
    assert_eq!(parse_semver_tuple("vv1.2.3"), None);

    // 5. HTTP URL parser handles query strings & rejects invalid ports
    let parsed = parse_http_url("https://example.com:8443/stream?id=1&lang=zh#frag").unwrap();
    assert_eq!(parsed.host, "example.com");
    assert_eq!(parsed.port, 8443);
    assert_eq!(parsed.path, "/stream?id=1&lang=zh");
    assert!(parse_http_url("http://example.com:99999/bad").is_err());

    // 6. Cross-origin HTTP redirect must NOT forward Authorization header to foreign origin
    let foreign = TcpListener::bind("127.0.0.1:0").unwrap();
    let foreign_port = foreign.local_addr().unwrap().port();
    let origin = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin_port = origin.local_addr().unwrap().port();

    let foreign_saw_auth = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag_clone = Arc::clone(&foreign_saw_auth);
    let foreign_srv = thread::spawn(move || {
        if let Ok((mut stream, _)) = foreign.accept() {
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            if req.to_ascii_lowercase().contains("authorization:") {
                flag_clone.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            let body = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"></D:multistatus>"#;
            let resp = format!(
                "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = stream.read(&mut buf);
        }
    });
    let origin_srv = thread::spawn(move || {
        if let Ok((mut stream, _)) = origin.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{foreign_port}/moved/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = stream.read(&mut buf);
        }
    });
    let creds = Arc::new(InMemoryCredentialStore::default());
    creds
        .store_credential(
            &format!("candyplayer:webdav:http:127.0.0.1:{origin_port}"),
            "alice",
            "topsecret",
        )
        .unwrap();
    let dav = WebDavProvider::new(Some(creds));
    let _ = dav.list_dir(&format!("webdav://127.0.0.1:{origin_port}/start/"));
    origin_srv.join().unwrap();
    foreign_srv.join().unwrap();
    assert!(
        !foreign_saw_auth.load(std::sync::atomic::Ordering::SeqCst),
        "Authorization header must be stripped on cross-origin redirect"
    );

    // 7. IPv6 loopback literal (`[::1]`) resolves cleanly through http_request
    if let Ok(v6_listener) = TcpListener::bind("[::1]:0") {
        let v6_port = v6_listener.local_addr().unwrap().port();
        let v6_srv = thread::spawn(move || {
            if let Ok((mut stream, _)) = v6_listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let body = r#"<?xml version="1.0"?><D:multistatus xmlns:D="DAV:"></D:multistatus>"#;
                let resp = format!(
                    "HTTP/1.1 207 Multi-Status\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Write);
                let _ = stream.read(&mut buf);
            }
        });
        let v6_dav = WebDavProvider::new(None);
        let entries = v6_dav
            .list_dir(&format!("webdav://[::1]:{v6_port}/media/"))
            .expect("IPv6 WebDAV PROPFIND must succeed");
        assert!(entries.is_empty());
        v6_srv.join().unwrap();
    }
}


