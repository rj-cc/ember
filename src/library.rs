use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use walkdir::WalkDir;

use crate::metadata::{is_supported_audio_file, TrackMetadata};

/// File fingerprint used to cache metadata and artwork without re-parsing unchanged files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub size: u64,
    pub modified_secs: u64,
}

impl FileStamp {
    pub fn from_path(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        let modified_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Some(Self {
            size: meta.len(),
            modified_secs,
        })
    }
}

/// A scanned track in the local library.
#[derive(Clone, Debug)]
pub struct LibraryTrack {
    pub metadata: TrackMetadata,
    pub stamp: Option<FileStamp>,
    /// `None` when the file sits directly in the main music directory root.
    /// `Some("Folder Name")` when the file lives inside a subfolder.
    pub folder_playlist: Option<String>,
    /// `false` when a previously known track is temporarily missing from disk.
    pub available: bool,
}

impl LibraryTrack {
    pub fn path(&self) -> &Path {
        &self.metadata.path
    }
}

/// A playlist automatically derived from a subfolder inside the main music directory.
#[derive(Clone, Debug)]
pub struct FolderPlaylist {
    pub name: String,
    pub folder_path: PathBuf,
    pub track_paths: Vec<PathBuf>,
}

/// Grouped album view derived from library tracks.
#[derive(Clone, Debug)]
pub struct AlbumGroup {
    pub title: String,
    pub artist: String,
    pub track_paths: Vec<PathBuf>,
    pub cover_art: Option<Vec<u8>>,
}

/// Grouped artist view derived from library tracks.
#[derive(Clone, Debug)]
pub struct ArtistGroup {
    pub name: String,
    pub album_titles: Vec<String>,
    pub track_paths: Vec<PathBuf>,
    pub cover_art: Option<Vec<u8>>,
}

/// In-memory metadata + artwork cache keyed by canonical path.
#[derive(Default)]
pub struct MetadataCache {
    entries: HashMap<PathBuf, (FileStamp, TrackMetadata)>,
}

impl MetadataCache {
    pub fn get_or_read(&mut self, path: &Path) -> Result<(TrackMetadata, Option<FileStamp>), String> {
        let stamp = FileStamp::from_path(path);
        if let Some(st) = stamp {
            if let Some((cached_stamp, cached_meta)) = self.entries.get(path) {
                if *cached_stamp == st {
                    return Ok((cached_meta.clone(), Some(st)));
                }
            }
        }

        let meta = TrackMetadata::from_path(path)?;
        if let Some(st) = stamp {
            self.entries.insert(path.to_path_buf(), (st, meta.clone()));
        }
        Ok((meta, stamp))
    }

    pub fn cached_count(&self) -> usize {
        self.entries.len()
    }
}

/// Holds the scanned local music library, folder playlists, albums, artists, and cache.
#[derive(Default)]
pub struct MusicLibrary {
    pub root_dir: Option<PathBuf>,
    /// Deduplicated map of canonical path -> track.
    pub tracks: HashMap<PathBuf, LibraryTrack>,
    /// Sorted list of track paths for stable UI ordering.
    pub ordered_paths: Vec<PathBuf>,
    /// Subfolder playlists; preserved even if files become temporarily unavailable.
    pub folder_playlists: Vec<FolderPlaylist>,
    pub albums: Vec<AlbumGroup>,
    pub artists: Vec<ArtistGroup>,
    pub cache: MetadataCache,
}

impl MusicLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the main music directory and performs a full recursive scan.
    pub fn set_root_dir(&mut self, dir: PathBuf) -> Result<ScanSummary, String> {
        if !dir.exists() || !dir.is_dir() {
            return Err(format!("Directory does not exist: {}", dir.display()));
        }
        let canonical = fs::canonicalize(&dir).unwrap_or(dir);
        let changed_root = self.root_dir.as_ref() != Some(&canonical);
        if changed_root {
            self.tracks.clear();
            self.ordered_paths.clear();
            self.folder_playlists.clear();
        }
        self.root_dir = Some(canonical);
        self.rescan()
    }

    /// Recursively scans `root_dir`, detecting added, modified, moved, renamed, and
    /// temporarily unavailable files while avoiding duplicates and preserving folder playlists.
    pub fn rescan(&mut self) -> Result<ScanSummary, String> {
        let Some(root) = self.root_dir.clone() else {
            return Ok(ScanSummary::default());
        };

        if !root.exists() {
            // Root directory temporarily disconnected (e.g. external drive):
            // mark all tracks unavailable while preserving playlists!
            for track in self.tracks.values_mut() {
                track.available = false;
            }
            self.rebuild_views();
            return Ok(ScanSummary {
                total_tracks: self.tracks.len(),
                available_tracks: 0,
                folder_playlists: self.folder_playlists.len(),
                ..Default::default()
            });
        }

        let mut seen_paths: HashSet<PathBuf> = HashSet::new();
        let mut added = 0usize;
        let mut updated = 0usize;

        for entry in WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let raw_path = entry.path();
            if !is_supported_audio_file(raw_path) {
                continue;
            }

            let canonical = fs::canonicalize(raw_path).unwrap_or_else(|_| raw_path.to_path_buf());
            // Deduplicate by canonical path
            if !seen_paths.insert(canonical.clone()) {
                continue;
            }

            let folder_playlist = derive_folder_playlist_name(&root, &canonical);

            let needs_update = match self.tracks.get(&canonical) {
                None => true,
                Some(existing) => {
                    let current_stamp = FileStamp::from_path(&canonical);
                    !existing.available
                        || existing.stamp != current_stamp
                        || existing.folder_playlist != folder_playlist
                }
            };

            if needs_update {
                match self.cache.get_or_read(&canonical) {
                    Ok((metadata, stamp)) => {
                        let is_new = !self.tracks.contains_key(&canonical);
                        self.tracks.insert(
                            canonical.clone(),
                            LibraryTrack {
                                metadata,
                                stamp,
                                folder_playlist,
                                available: true,
                            },
                        );
                        if is_new {
                            added += 1;
                        } else {
                            updated += 1;
                        }
                    }
                    Err(_) => {
                        // Skip unreadable/corrupt file without aborting scan
                    }
                }
            }
        }

        let mut unavailable = 0usize;
        for (path, track) in self.tracks.iter_mut() {
            if !seen_paths.contains(path) {
                track.available = false;
                unavailable += 1;
            } else {
                track.available = true;
            }
        }

        self.rebuild_views();

        let available_tracks = self.tracks.values().filter(|t| t.available).count();
        Ok(ScanSummary {
            total_tracks: self.tracks.len(),
            available_tracks,
            added,
            updated,
            unavailable,
            folder_playlists: self.folder_playlists.len(),
        })
    }

    /// Rebuilds sorted track list, folder playlists, albums, and artists from `self.tracks`.
    pub fn rebuild_views(&mut self) {
        let mut all: Vec<PathBuf> = self.tracks.keys().cloned().collect();
        all.sort_by(|a, b| {
            let ta = &self.tracks[a].metadata;
            let tb = &self.tracks[b].metadata;
            ta.title
                .to_lowercase()
                .cmp(&tb.title.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        self.ordered_paths = all;

        // Build folder playlists (preserving existing playlist entries even if temporarily unavailable)
        let mut playlists_map: BTreeMap<String, (PathBuf, Vec<PathBuf>)> = BTreeMap::new();
        for existing in &self.folder_playlists {
            playlists_map.entry(existing.name.clone()).or_insert_with(|| {
                (existing.folder_path.clone(), Vec::new())
            });
        }

        for path in &self.ordered_paths {
            let track = &self.tracks[path];
            if let Some(pl_name) = &track.folder_playlist {
                let folder_path = path
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| path.clone());
                let entry = playlists_map
                    .entry(pl_name.clone())
                    .or_insert_with(|| (folder_path, Vec::new()));
                entry.1.push(path.clone());
            }
        }

        self.folder_playlists = playlists_map
            .into_iter()
            .filter(|(_, (_, tracks))| !tracks.is_empty())
            .map(|(name, (folder_path, track_paths))| FolderPlaylist {
                name,
                folder_path,
                track_paths,
            })
            .collect();

        // Build Albums (from available tracks)
        let mut album_map: BTreeMap<(String, String), AlbumGroup> = BTreeMap::new();
        for path in &self.ordered_paths {
            let track = &self.tracks[path];
            if !track.available {
                continue;
            }
            let key = (
                track.metadata.album.to_lowercase(),
                track.metadata.artist.to_lowercase(),
            );
            let group = album_map.entry(key).or_insert_with(|| AlbumGroup {
                title: track.metadata.album.clone(),
                artist: track.metadata.artist.clone(),
                track_paths: Vec::new(),
                cover_art: track.metadata.cover_art.clone(),
            });
            if group.cover_art.is_none() && track.metadata.cover_art.is_some() {
                group.cover_art = track.metadata.cover_art.clone();
            }
            group.track_paths.push(path.clone());
        }
        self.albums = album_map.into_values().collect();

        // Build Artists (from available tracks)
        let mut artist_map: BTreeMap<String, ArtistGroup> = BTreeMap::new();
        for path in &self.ordered_paths {
            let track = &self.tracks[path];
            if !track.available {
                continue;
            }
            let key = track.metadata.artist.to_lowercase();
            let group = artist_map.entry(key).or_insert_with(|| ArtistGroup {
                name: track.metadata.artist.clone(),
                album_titles: Vec::new(),
                track_paths: Vec::new(),
                cover_art: track.metadata.cover_art.clone(),
            });
            if !group.album_titles.iter().any(|a| a.eq_ignore_ascii_case(&track.metadata.album)) {
                group.album_titles.push(track.metadata.album.clone());
            }
            if group.cover_art.is_none() && track.metadata.cover_art.is_some() {
                group.cover_art = track.metadata.cover_art.clone();
            }
            group.track_paths.push(path.clone());
        }
        self.artists = artist_map.into_values().collect();
    }

    pub fn root_tracks(&self) -> Vec<&LibraryTrack> {
        self.ordered_paths
            .iter()
            .filter_map(|p| self.tracks.get(p))
            .filter(|t| t.folder_playlist.is_none() && t.available)
            .collect()
    }

    pub fn available_tracks(&self) -> Vec<&LibraryTrack> {
        self.ordered_paths
            .iter()
            .filter_map(|p| self.tracks.get(p))
            .filter(|t| t.available)
            .collect()
    }

    pub fn get_track(&self, path: &Path) -> Option<&LibraryTrack> {
        self.tracks.get(path)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScanSummary {
    pub total_tracks: usize,
    pub available_tracks: usize,
    pub added: usize,
    pub updated: usize,
    pub unavailable: usize,
    pub folder_playlists: usize,
}

/// Computes the folder playlist name for a file relative to `root`.
/// Returns `None` if the file sits directly inside `root`.
/// For nested subfolders (e.g. `root/Chill/Late Night/song.mp3`), returns `Some("Chill / Late Night")`.
pub fn derive_folder_playlist_name(root: &Path, file_path: &Path) -> Option<String> {
    let rel = file_path.strip_prefix(root).ok()?;
    let parent = rel.parent()?;
    let parts: Vec<String> = parent
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(|s| s.to_string()))
        .filter(|s| !s.is_empty() && s != ".")
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" / "))
    }
}

/// Watches the main music directory recursively using `notify` and sets a dirty flag
/// whenever files are added, modified, moved, renamed, or deleted.
pub struct LibraryWatcher {
    _watcher: RecommendedWatcher,
    dirty: Arc<AtomicBool>,
    last_trigger: Option<Instant>,
}

impl LibraryWatcher {
    pub fn watch(dir: &Path) -> Result<Self, String> {
        let dirty = Arc::new(AtomicBool::new(false));
        let dirty_cb = Arc::clone(&dirty);

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if res.is_ok() {
                    dirty_cb.store(true, Ordering::Release);
                }
            },
            Config::default(),
        )
        .map_err(|e| format!("Failed to create filesystem watcher: {e}"))?;

        watcher
            .watch(dir, RecursiveMode::Recursive)
            .map_err(|e| format!("Failed to watch '{}': {e}", dir.display()))?;

        Ok(Self {
            _watcher: watcher,
            dirty,
            last_trigger: None,
        })
    }

    /// Returns `true` when filesystem events have occurred and debounce window has elapsed.
    pub fn poll_needs_rescan(&mut self, debounce: Duration) -> bool {
        if self.dirty.load(Ordering::Acquire) {
            match self.last_trigger {
                None => {
                    self.last_trigger = Some(Instant::now());
                    false
                }
                Some(t) if t.elapsed() >= debounce => {
                    self.dirty.store(false, Ordering::Release);
                    self.last_trigger = None;
                    true
                }
                Some(_) => false,
            }
        } else {
            false
        }
    }
}

/// Search results across the local library.
#[derive(Clone, Debug, Default)]
pub struct SearchResults {
    pub track_paths: Vec<PathBuf>,
    pub album_indices: Vec<usize>,
    pub artist_indices: Vec<usize>,
    pub folder_playlist_names: Vec<String>,
}

impl MusicLibrary {
    /// Seeds the library from SQLite-cached tracks before the live disk scan runs.
    pub fn seed_from_cached(&mut self, cached: Vec<LibraryTrack>) {
        for t in cached {
            if let Some(st) = t.stamp {
                self.cache
                    .entries
                    .insert(t.metadata.path.clone(), (st, t.metadata.clone()));
            }
            self.tracks.insert(t.metadata.path.clone(), t);
        }
        self.rebuild_views();
    }

    /// Case-insensitive search across tracks, albums, artists, and folder playlists.
    pub fn search(&self, query: &str) -> SearchResults {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return SearchResults::default();
        }
        let mut res = SearchResults::default();

        for path in &self.ordered_paths {
            let t = &self.tracks[path];
            if !t.available {
                continue;
            }
            let hit = t.metadata.title.to_lowercase().contains(&q)
                || t.metadata.artist.to_lowercase().contains(&q)
                || t.metadata.album.to_lowercase().contains(&q)
                || t.folder_playlist
                    .as_deref()
                    .map(|f| f.to_lowercase().contains(&q))
                    .unwrap_or(false);
            if hit {
                res.track_paths.push(path.clone());
            }
        }

        for (idx, album) in self.albums.iter().enumerate() {
            if album.title.to_lowercase().contains(&q) || album.artist.to_lowercase().contains(&q) {
                res.album_indices.push(idx);
            }
        }

        for (idx, artist) in self.artists.iter().enumerate() {
            if artist.name.to_lowercase().contains(&q) {
                res.artist_indices.push(idx);
            }
        }

        for pl in &self.folder_playlists {
            if pl.name.to_lowercase().contains(&q) {
                res.folder_playlist_names.push(pl.name.clone());
            }
        }

        res
    }
}
