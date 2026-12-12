use std::fs;
use std::path::Path;

use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};

use crate::artwork::ArtworkCache;

#[derive(Debug, Clone)]
pub struct ExtractedMetadata {
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub genre: Option<String>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<i32>,
    pub duration_ms: u64,
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u16>,
    pub channels: Option<u16>,
    pub bitrate_kbps: Option<u32>,
    pub artwork_path: Option<String>,
    pub artwork_thumb_path: Option<String>,
    pub replay_gain_track_db: Option<f32>,
    pub replay_gain_album_db: Option<f32>,
}

pub fn extract_metadata(path: &Path, artwork_cache: &ArtworkCache) -> ExtractedMetadata {
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();

    let Ok(probe) = Probe::open(path) else {
        return fallback_metadata(path, fallback_title);
    };
    let Ok(probe) = probe.guess_file_type() else {
        return fallback_metadata(path, fallback_title);
    };
    let Ok(tagged) = probe.read() else {
        return fallback_metadata(path, fallback_title);
    };

    let props = tagged.properties();
    let duration_ms = props.duration().as_millis() as u64;
    let sample_rate = props.sample_rate();
    let bit_depth = props.bit_depth().map(|b| b as u16);
    let channels = props.channels().map(|c| c as u16);
    let bitrate_kbps = props.audio_bitrate().or_else(|| props.overall_bitrate());
    let codec = format_file_type(tagged.file_type(), path);

    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    let title = tag
        .and_then(|t| t.title().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_title);

    let artist = tag
        .and_then(|t| t.artist().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let album_artist = tag
        .and_then(|t| t.get_string(ItemKey::AlbumArtist).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artist.clone());

    let album = tag
        .and_then(|t| t.album().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Album".to_string());

    let genre = tag
        .and_then(|t| t.genre().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty());

    let track_number = tag.and_then(|t| t.track());
    let disc_number = tag.and_then(|t| t.disk());
    let year = tag.and_then(|t| t.date().map(|d| d.year as i32));

    let replay_gain_track_db = tag
        .and_then(|t| t.get_string(ItemKey::ReplayGainTrackGain))
        .and_then(parse_replay_gain_db);
    let replay_gain_album_db = tag
        .and_then(|t| t.get_string(ItemKey::ReplayGainAlbumGain))
        .and_then(parse_replay_gain_db);

    let (artwork_path, artwork_thumb_path) = extract_artwork(path, tagged.tags(), artwork_cache);

    ExtractedMetadata {
        title,
        artist,
        album_artist,
        album,
        genre,
        track_number,
        disc_number,
        year,
        duration_ms,
        codec,
        sample_rate,
        bit_depth,
        channels,
        bitrate_kbps,
        artwork_path,
        artwork_thumb_path,
        replay_gain_track_db,
        replay_gain_album_db,
    }
}

fn extract_artwork(
    audio_path: &Path,
    tags: &[lofty::tag::Tag],
    cache: &ArtworkCache,
) -> (Option<String>, Option<String>) {
    // 1. Prefer CoverFront across any tag in the file
    for t in tags {
        if let Some(p) = t.get_picture_type(PictureType::CoverFront) {
            let ext = p.mime_type().and_then(|m| m.ext());
            if let Ok((full, thumb)) = cache.store(p.data(), ext) {
                return (Some(full), Some(thumb));
            }
        }
    }
    // 2. Fallback to any embedded picture in any tag
    for t in tags {
        if let Some(p) = t.pictures().first() {
            let ext = p.mime_type().and_then(|m| m.ext());
            if let Ok((full, thumb)) = cache.store(p.data(), ext) {
                return (Some(full), Some(thumb));
            }
        }
    }

    // 3. Folder cover fallback
    if let Some(parent) = audio_path.parent() {
        for name in [
            "cover.jpg",
            "cover.jpeg",
            "cover.png",
            "folder.jpg",
            "folder.jpeg",
            "folder.png",
            "front.jpg",
            "front.png",
            "album.jpg",
            "album.png",
            "artwork.jpg",
            "artwork.png",
        ] {
            let candidate = parent.join(name);
            if candidate.is_file() {
                if let Ok(bytes) = fs::read(&candidate) {
                    let ext = candidate.extension().and_then(|e| e.to_str());
                    if let Ok((full, thumb)) = cache.store(&bytes, ext) {
                        return (Some(full), Some(thumb));
                    }
                }
            }
        }
    }

    (None, None)
}

fn parse_replay_gain_db(raw: &str) -> Option<f32> {
    raw.split_whitespace().next()?.parse::<f32>().ok()
}

fn format_file_type(ft: FileType, path: &Path) -> String {
    match ft {
        FileType::Flac => "FLAC".into(),
        FileType::Mpeg => "MP3".into(),
        FileType::Mp4 => "AAC/ALAC".into(),
        FileType::Aac => "AAC".into(),
        FileType::Vorbis => "Vorbis".into(),
        FileType::Opus => "Opus".into(),
        FileType::Wav => "WAV".into(),
        FileType::Aiff => "AIFF".into(),
        FileType::Ape => "APE".into(),
        FileType::WavPack => "WavPack".into(),
        _ => path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("Audio")
            .to_uppercase(),
    }
}

fn fallback_metadata(path: &Path, title: String) -> ExtractedMetadata {
    let codec = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("Audio")
        .to_uppercase();
    ExtractedMetadata {
        title,
        artist: "Unknown Artist".into(),
        album_artist: "Unknown Artist".into(),
        album: "Unknown Album".into(),
        genre: None,
        track_number: None,
        disc_number: None,
        year: None,
        duration_ms: 0,
        codec,
        sample_rate: None,
        bit_depth: None,
        channels: None,
        bitrate_kbps: None,
        artwork_path: None,
        artwork_thumb_path: None,
        replay_gain_track_db: None,
        replay_gain_album_db: None,
    }
}
