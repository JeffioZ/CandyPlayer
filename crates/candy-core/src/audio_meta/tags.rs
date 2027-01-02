//! Pure-Rust `lofty` header-only audio metadata, ReplayGain, embedded lyrics & pseudo-Latin1 repair.

use crate::subtitle::encoding::repair_pseudo_latin1;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub duration_sec: f64,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u8>,
    pub channels: Option<u8>,
    pub bitrate_kbps: Option<u32>,
    pub replaygain_track_db: Option<f32>,
    pub replaygain_album_db: Option<f32>,
    pub embedded_lyrics: Option<String>,
    pub has_embedded_cover: bool,
}

impl AudioMetadata {
    pub fn is_hires(&self) -> bool {
        self.bit_depth.unwrap_or(16) > 16 || self.sample_rate_hz.unwrap_or(44_100) > 48_000
    }

    pub fn short_spec_badge(&self, ext: &str) -> String {
        let fmt = ext.to_ascii_uppercase();
        match (self.bit_depth, self.sample_rate_hz) {
            (Some(bits), Some(hz)) => format!("{fmt} {bits}-bit / {}kHz", hz as f32 / 1000.0),
            (None, Some(hz)) => format!("{fmt} {}kHz", hz as f32 / 1000.0),
            _ => fmt,
        }
    }
}

pub fn read_audio_metadata(path: &Path) -> Option<AudioMetadata> {
    read_audio_metadata_inner(path, true, false).map(|(m, _)| m)
}

/// Read audio tags + properties WITHOUT decoding embedded cover art bytes (saves multi-MB I/O for MediaInfo).
pub fn read_audio_metadata_fast(path: &Path) -> Option<AudioMetadata> {
    read_audio_metadata_inner(path, false, false).map(|(m, _)| m)
}

/// Single-pass read returning both `AudioMetadata` and preferred embedded cover bytes (avoids opening/parsing twice).
pub fn read_audio_metadata_with_cover(path: &Path) -> Option<(AudioMetadata, Option<Vec<u8>>)> {
    read_audio_metadata_inner(path, true, true)
}

fn read_audio_metadata_inner(
    path: &Path,
    read_cover_art: bool,
    extract_cover_bytes: bool,
) -> Option<(AudioMetadata, Option<Vec<u8>>)> {
    let tagged = Probe::open(path)
        .ok()?
        .options(ParseOptions::new().read_cover_art(read_cover_art))
        .read()
        .ok()?;

    let props = tagged.properties();
    let mut meta = AudioMetadata {
        duration_sec: props.duration().as_secs_f64(),
        sample_rate_hz: props.sample_rate(),
        bit_depth: props.bit_depth(),
        channels: props.channels(),
        bitrate_kbps: props.audio_bitrate(),
        ..Default::default()
    };
    let mut cover_bytes: Option<Vec<u8>> = None;

    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        meta.title = tag.title().map(|s| repair_pseudo_latin1(&s));
        meta.artist = tag.artist().map(|s| repair_pseudo_latin1(&s));
        meta.album = tag.album().map(|s| repair_pseudo_latin1(&s));
        meta.genre = tag.genre().map(|s| repair_pseudo_latin1(&s));
        meta.track_number = tag.track();
        meta.disc_number = tag.disk();
        meta.year = tag
            .date()
            .map(|d| u32::from(d.year))
            .or_else(|| {
                tag.get_string(ItemKey::Year)
                    .and_then(|s| s.trim().get(..4).or(Some(s.trim())))
                    .and_then(|s| s.parse().ok())
            });
        meta.album_artist = tag
            .get_string(ItemKey::AlbumArtist)
            .map(repair_pseudo_latin1);
        meta.embedded_lyrics = tag.get_string(ItemKey::Lyrics).map(repair_pseudo_latin1);
        meta.replaygain_track_db = tag
            .get_string(ItemKey::ReplayGainTrackGain)
            .and_then(parse_db_value);
        meta.replaygain_album_db = tag
            .get_string(ItemKey::ReplayGainAlbumGain)
            .and_then(parse_db_value);
        let pics = tag.pictures();
        meta.has_embedded_cover = !pics.is_empty();
        if extract_cover_bytes
            && let Some(pic) = pics
                .iter()
                .find(|p| p.pic_type() == lofty::picture::PictureType::CoverFront)
                .or_else(|| pics.first())
        {
            cover_bytes = Some(pic.data().to_vec());
        }
    }

    Some((meta, cover_bytes))
}

fn parse_db_value(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim_end_matches("DB")
        .trim();
    cleaned.parse::<f32>().ok()
}
