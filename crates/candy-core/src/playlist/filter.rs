//! Type filter (including Audio-Only skip-video playback) and Origin filter (Local / NAS).

use crate::state::{MediaKind, MediaOrigin};
use crate::storage::playlist_repo::PlaylistItem;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaylistTypeFilter {
    #[default]
    All,
    VideoOnly,
    AudioOnlySkipVideo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaylistOriginFilter {
    #[default]
    All,
    LocalOnly,
    NasOnly,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistFilterSpec {
    pub media_type: PlaylistTypeFilter,
    pub origin: PlaylistOriginFilter,
    pub query: String,
}

impl PlaylistFilterSpec {
    pub fn is_default(&self) -> bool {
        self.media_type == PlaylistTypeFilter::All
            && self.origin == PlaylistOriginFilter::All
            && self.query.trim().is_empty()
    }

    pub fn matches(&self, item: &PlaylistItem) -> bool {
        let type_ok = match self.media_type {
            PlaylistTypeFilter::All => true,
            PlaylistTypeFilter::VideoOnly => {
                matches!(item.media_kind, MediaKind::Video | MediaKind::Disc)
            }
            PlaylistTypeFilter::AudioOnlySkipVideo => item.media_kind == MediaKind::Audio,
        };
        if !type_ok {
            return false;
        }

        let origin_ok = match self.origin {
            PlaylistOriginFilter::All => true,
            PlaylistOriginFilter::LocalOnly => item.origin == MediaOrigin::Local,
            PlaylistOriginFilter::NasOnly => {
                matches!(item.origin, MediaOrigin::Nas | MediaOrigin::Stream)
            }
        };
        if !origin_ok {
            return false;
        }

        let q = self.query.trim();
        if q.is_empty() {
            return true;
        }
        let q_low = q.to_lowercase();
        item.title.to_lowercase().contains(&q_low)
            || item.artist.to_lowercase().contains(&q_low)
            || item.album.to_lowercase().contains(&q_low)
            || item.folder_group.to_lowercase().contains(&q_low)
            || item.format_tags.to_lowercase().contains(&q_low)
    }

    pub fn filter_items<'a>(&self, items: &'a [PlaylistItem]) -> Vec<&'a PlaylistItem> {
        items.iter().filter(|i| self.matches(i)).collect()
    }
}
