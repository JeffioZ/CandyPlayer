use crate::{MediaSourceProvider, RemoteEntry};
use anyhow::{Result, bail};

pub struct WebDavProvider;

impl MediaSourceProvider for WebDavProvider {
    fn scheme(&self) -> &'static str {
        "webdav"
    }

    fn list_dir(&self, _uri: &str) -> Result<Vec<RemoteEntry>> {
        bail!("WebDAV browsing is scheduled for Phase 2")
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, _media_uri: &str) -> Result<Vec<RemoteEntry>> {
        Ok(Vec::new())
    }
}
