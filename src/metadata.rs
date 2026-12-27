use std::path::{Path, PathBuf};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;

/// Supported local audio file extensions for Ember.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus"];

/// Metadata for a single loaded local audio track.
#[derive(Clone, Debug)]
pub struct TrackMetadata {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub format_label: String,
    pub cover_art: Option<Vec<u8>>,
}

impl TrackMetadata {
    /// Reads audio tags, duration, and embedded cover art from a local file via Lofty.
    /// Falls back cleanly to filename-derived metadata when tags are missing.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Err(format!("File does not exist: {}", path.display()));
        }

        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Track")
            .to_string();

        let format_label = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_uppercase())
            .unwrap_or_else(|| "AUDIO".to_string());

        let mut title = fallback_title;
        let mut artist = "Unknown Artist".to_string();
        let mut album = "Local File".to_string();
        let mut duration_secs = 0.0;
        let mut cover_art = None;

        if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
            duration_secs = tagged.properties().duration().as_secs_f64();

            if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
                if let Some(t) = tag.title() {
                    let trimmed = t.trim();
                    if !trimmed.is_empty() {
                        title = trimmed.to_string();
                    }
                }
                if let Some(a) = tag.artist() {
                    let trimmed = a.trim();
                    if !trimmed.is_empty() {
                        artist = trimmed.to_string();
                    }
                }
                if let Some(al) = tag.album() {
                    let trimmed = al.trim();
                    if !trimmed.is_empty() {
                        album = trimmed.to_string();
                    }
                }
                if let Some(pic) = tag.pictures().first() {
                    cover_art = Some(pic.data().to_vec());
                }
            }
        }

        Ok(Self {
            path: path.to_path_buf(),
            title,
            artist,
            album,
            duration_secs,
            format_label,
            cover_art,
        })
    }
}

pub fn is_supported_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.iter().any(|&s| s == lower)
        })
        .unwrap_or(false)
}
