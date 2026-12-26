use crate::{MediaSourceProvider, RemoteEntry};
use anyhow::{Result, bail};

pub struct SmbProvider;

impl MediaSourceProvider for SmbProvider {
    fn scheme(&self) -> &'static str {
        "smb"
    }

    fn list_dir(&self, _uri: &str) -> Result<Vec<RemoteEntry>> {
        bail!("SMB v2/v3 directory browsing is scheduled for Phase 2")
    }

    fn resolve_stream_url(&self, uri: &str) -> Result<String> {
        Ok(uri.to_string())
    }

    fn list_sibling_companions(&self, _media_uri: &str) -> Result<Vec<RemoteEntry>> {
        Ok(Vec::new())
    }
}
