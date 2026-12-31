//! Type filter (including Audio-Only skip-video playback) and Origin filter (Local / NAS).

use crate::state::{MediaKind, MediaOrigin};
use crate::storage::playlist_repo::PlaylistItem;
use crate::util::contains_case_insensitive;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaylistWatchFilter {
    #[default]
    All,
    Unwatched,
    Watched,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistFilterSpec {
    pub media_type: PlaylistTypeFilter,
    pub origin: PlaylistOriginFilter,
    pub watch_status: PlaylistWatchFilter,
    pub query: String,
}

impl PlaylistFilterSpec {
    pub fn is_default(&self) -> bool {
        self.media_type == PlaylistTypeFilter::All
            && self.origin == PlaylistOriginFilter::All
            && self.watch_status == PlaylistWatchFilter::All
            && self.query.trim().is_empty()
    }

    pub fn matches(&self, item: &PlaylistItem) -> bool {
        self.matches_with_watched(item, None)
    }

    pub fn matches_with_watched(&self, item: &PlaylistItem, watched: Option<bool>) -> bool {
        let q_low = self.query.trim().to_lowercase();
        self.matches_prepared(item, watched, &q_low)
    }

    #[inline]
    fn matches_prepared(&self, item: &PlaylistItem, watched: Option<bool>, q_low: &str) -> bool {
        if let Some(is_watched) = watched {
            let watch_ok = match self.watch_status {
                PlaylistWatchFilter::All => true,
                PlaylistWatchFilter::Unwatched => !is_watched,
                PlaylistWatchFilter::Watched => is_watched,
            };
            if !watch_ok {
                return false;
            }
        }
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
        if q_low.is_empty() {
            return true;
        }
        contains_case_insensitive(&item.title, q_low)
            || contains_case_insensitive(&item.artist, q_low)
            || contains_case_insensitive(&item.album, q_low)
            || contains_case_insensitive(&item.folder_group, q_low)
            || contains_case_insensitive(&item.format_tags, q_low)
    }

    pub fn filter_items<'a>(&self, items: &'a [PlaylistItem]) -> Vec<&'a PlaylistItem> {
        let q_low = self.query.trim().to_lowercase();
        items
            .iter()
            .filter(|i| self.matches_prepared(i, None, &q_low))
            .collect()
    }

    pub fn filter_items_with_watched<'a>(
        &self,
        items: &'a [PlaylistItem],
        watched_paths: &std::collections::HashSet<String>,
    ) -> Vec<&'a PlaylistItem> {
        let q_low = self.query.trim().to_lowercase();
        let need_watch = self.watch_status != PlaylistWatchFilter::All;
        items
            .iter()
            .filter(|i| {
                let w = need_watch.then(|| watched_paths.contains(&i.path));
                self.matches_prepared(i, w, &q_low)
            })
            .collect()
    }
}
