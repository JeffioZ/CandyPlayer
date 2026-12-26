use crate::{MediaSourceProvider, RemoteEntry};
use anyhow::{Result, bail};

pub struct DlnaProvider;

impl MediaSourceProvider for DlnaProvider {
    fn scheme(&self) -> &'static str {
        "dlna"
    }

    fn list_dir(&self, _uri: &str) -> Result<Vec<RemoteEntry>> {
        bail!("DLNA discovery is scheduled for Phase 2")
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, _media_uri: &str) -> Result<Vec<RemoteEntry>> {
        Ok(Vec::new())
    }
}
