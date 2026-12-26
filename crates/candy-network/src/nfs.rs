use crate::{MediaSourceProvider, RemoteEntry};
use anyhow::{Result, bail};

pub struct NfsProvider;

impl MediaSourceProvider for NfsProvider {
    fn scheme(&self) -> &'static str {
        "nfs"
    }

    fn list_dir(&self, _uri: &str) -> Result<Vec<RemoteEntry>> {
        bail!("NFS v3/v4 directory browsing is scheduled for Phase 2")
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, _media_uri: &str) -> Result<Vec<RemoteEntry>> {
        Ok(Vec::new())
    }
}
