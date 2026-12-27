use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::library::{FileStamp, LibraryTrack};
use crate::metadata::TrackMetadata;

/// Repeat modes persisted in SQLite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            RepeatMode::Off => "off",
            RepeatMode::All => "all",
            RepeatMode::One => "one",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "all" => RepeatMode::All,
            "one" => RepeatMode::One,
            _ => RepeatMode::Off,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }
}

/// User-created in-app playlist referencing tracks by path (never moves/copies audio files).
#[derive(Clone, Debug)]
pub struct UserPlaylist {
    pub id: i64,
    pub name: String,
    pub track_paths: Vec<PathBuf>,
}

/// A single listening history entry.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub track_path: PathBuf,
    pub played_at: u64,
}

/// Persisted application & playback settings.
#[derive(Clone, Debug)]
pub struct AppSettings {
    pub music_dir: Option<PathBuf>,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
    pub crossfade_enabled: bool,
    pub crossfade_secs: f32,
    pub dj_mode: bool,
    pub volume_leveling: bool,
    pub gapless: bool,
    pub restart_threshold_secs: f64,
    pub queue_index: Option<usize>,
    pub playback_position_secs: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            music_dir: None,
            volume: 0.8,
            muted: false,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            crossfade_enabled: true,
            crossfade_secs: 4.0,
            dj_mode: false,
            volume_leveling: true,
            gapless: true,
            restart_threshold_secs: 3.0,
            queue_index: None,
            playback_position_secs: 0.0,
        }
    }
}

/// SQLite database wrapper for Ember's persistent state.
pub struct EmberDb {
    conn: Connection,
}

impl EmberDb {
    /// Opens or creates Ember's SQLite database at the default platform app data path
    /// (or `EMBER_DB_PATH` if set).
    pub fn open_default() -> Result<Self, String> {
        let path = if let Ok(custom) = std::env::var("EMBER_DB_PATH") {
            PathBuf::from(custom)
        } else {
            let base = dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Ember");
            fs::create_dir_all(&base)
                .map_err(|e| format!("Failed to create data dir '{}': {e}", base.display()))?;
            base.join("ember.db")
        };
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Failed to open SQLite DB '{}': {e}", path.display()))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Failed to open in-memory SQLite DB: {e}"))?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA foreign_keys = ON;

                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS tracks (
                    path TEXT PRIMARY KEY,
                    title TEXT NOT NULL,
                    artist TEXT NOT NULL,
                    album TEXT NOT NULL,
                    duration_secs REAL NOT NULL,
                    format_label TEXT NOT NULL,
                    folder_playlist TEXT,
                    file_size INTEGER,
                    modified_secs INTEGER,
                    available INTEGER NOT NULL DEFAULT 1,
                    loudness_db REAL,
                    cover_art BLOB
                );

                CREATE TABLE IF NOT EXISTS user_playlists (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS user_playlist_tracks (
                    playlist_id INTEGER NOT NULL,
                    position INTEGER NOT NULL,
                    track_path TEXT NOT NULL,
                    PRIMARY KEY (playlist_id, position),
                    FOREIGN KEY (playlist_id) REFERENCES user_playlists(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS liked_songs (
                    track_path TEXT PRIMARY KEY,
                    liked_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS listening_history (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    track_path TEXT NOT NULL,
                    played_at INTEGER NOT NULL
                );

                CREATE TABLE IF NOT EXISTS playback_queue (
                    position INTEGER PRIMARY KEY,
                    track_path TEXT NOT NULL
                );
                ",
            )
            .map_err(|e| format!("Failed to initialize SQLite schema: {e}"))
    }

    // ---- Settings ----

    fn set_kv(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| format!("Failed to save setting {key}: {e}"))?;
        Ok(())
    }

    fn get_kv(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<(), String> {
        self.set_kv(
            "music_dir",
            s.music_dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
                .as_str(),
        )?;
        self.set_kv("volume", &s.volume.to_string())?;
        self.set_kv("muted", if s.muted { "1" } else { "0" })?;
        self.set_kv("shuffle", if s.shuffle { "1" } else { "0" })?;
        self.set_kv("repeat_mode", s.repeat_mode.as_str())?;
        self.set_kv("crossfade_enabled", if s.crossfade_enabled { "1" } else { "0" })?;
        self.set_kv("crossfade_secs", &s.crossfade_secs.to_string())?;
        self.set_kv("dj_mode", if s.dj_mode { "1" } else { "0" })?;
        self.set_kv("volume_leveling", if s.volume_leveling { "1" } else { "0" })?;
        self.set_kv("gapless", if s.gapless { "1" } else { "0" })?;
        self.set_kv("restart_threshold_secs", &s.restart_threshold_secs.to_string())?;
        self.set_kv(
            "queue_index",
            &s.queue_index.map(|i| i.to_string()).unwrap_or_default(),
        )?;
        self.set_kv("playback_position_secs", &s.playback_position_secs.to_string())?;
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let mut s = AppSettings::default();
        if let Some(dir) = self.get_kv("music_dir") {
            if !dir.is_empty() {
                s.music_dir = Some(PathBuf::from(dir));
            }
        }
        if let Some(v) = self.get_kv("volume").and_then(|v| v.parse().ok()) {
            s.volume = v;
        }
        if let Some(v) = self.get_kv("muted") {
            s.muted = v == "1";
        }
        if let Some(v) = self.get_kv("shuffle") {
            s.shuffle = v == "1";
        }
        if let Some(v) = self.get_kv("repeat_mode") {
            s.repeat_mode = RepeatMode::from_str(&v);
        }
        if let Some(v) = self.get_kv("crossfade_enabled") {
            s.crossfade_enabled = v == "1";
        }
        if let Some(v) = self.get_kv("crossfade_secs").and_then(|v| v.parse().ok()) {
            s.crossfade_secs = v;
        }
        if let Some(v) = self.get_kv("dj_mode") {
            s.dj_mode = v == "1";
        }
        if let Some(v) = self.get_kv("volume_leveling") {
            s.volume_leveling = v == "1";
        }
        if let Some(v) = self.get_kv("gapless") {
            s.gapless = v == "1";
        }
        if let Some(v) = self.get_kv("restart_threshold_secs").and_then(|v| v.parse().ok()) {
            s.restart_threshold_secs = v;
        }
        if let Some(v) = self.get_kv("queue_index") {
            s.queue_index = v.parse().ok();
        }
        if let Some(v) = self.get_kv("playback_position_secs").and_then(|v| v.parse().ok()) {
            s.playback_position_secs = v;
        }
        s
    }

    // ---- Track Metadata Cache ----

    pub fn upsert_tracks<'a, I>(&mut self, tracks: I) -> Result<(), String>
    where
        I: IntoIterator<Item = &'a LibraryTrack>,
    {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("SQLite transaction error: {e}"))?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO tracks (
                        path, title, artist, album, duration_secs, format_label,
                        folder_playlist, file_size, modified_secs, available, cover_art
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                    ON CONFLICT(path) DO UPDATE SET
                        title = excluded.title,
                        artist = excluded.artist,
                        album = excluded.album,
                        duration_secs = excluded.duration_secs,
                        format_label = excluded.format_label,
                        folder_playlist = excluded.folder_playlist,
                        file_size = excluded.file_size,
                        modified_secs = excluded.modified_secs,
                        available = excluded.available,
                        cover_art = COALESCE(excluded.cover_art, tracks.cover_art)",
                )
                .map_err(|e| format!("Prepare upsert track failed: {e}"))?;

            for t in tracks {
                let path_str = t.metadata.path.to_string_lossy();
                let size = t.stamp.map(|s| s.size as i64);
                let mtime = t.stamp.map(|s| s.modified_secs as i64);
                stmt.execute(params![
                    path_str.as_ref(),
                    t.metadata.title,
                    t.metadata.artist,
                    t.metadata.album,
                    t.metadata.duration_secs,
                    t.metadata.format_label,
                    t.folder_playlist,
                    size,
                    mtime,
                    if t.available { 1i64 } else { 0i64 },
                    t.metadata.cover_art.as_deref(),
                ])
                .map_err(|e| format!("Upsert track failed: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("Commit tracks failed: {e}"))
    }

    pub fn load_cached_tracks(&self) -> Result<Vec<LibraryTrack>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT path, title, artist, album, duration_secs, format_label,
                        folder_playlist, file_size, modified_secs, available, cover_art
                 FROM tracks",
            )
            .map_err(|e| format!("Prepare load tracks failed: {e}"))?;

        let rows = stmt
            .query_map([], |row| {
                let path = PathBuf::from(row.get::<_, String>(0)?);
                let size: Option<i64> = row.get(7)?;
                let mtime: Option<i64> = row.get(8)?;
                let stamp = match (size, mtime) {
                    (Some(s), Some(m)) => Some(FileStamp {
                        size: s as u64,
                        modified_secs: m as u64,
                    }),
                    _ => None,
                };
                Ok(LibraryTrack {
                    metadata: TrackMetadata {
                        path,
                        title: row.get(1)?,
                        artist: row.get(2)?,
                        album: row.get(3)?,
                        duration_secs: row.get(4)?,
                        format_label: row.get(5)?,
                        cover_art: row.get(10)?,
                    },
                    stamp,
                    folder_playlist: row.get(6)?,
                    available: row.get::<_, i64>(9)? != 0,
                })
            })
            .map_err(|e| format!("Query tracks failed: {e}"))?;

        let mut out = Vec::new();
        for r in rows {
            if let Ok(t) = r {
                out.push(t);
            }
        }
        Ok(out)
    }

    pub fn set_track_loudness(&self, path: &Path, loudness_db: f32) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tracks SET loudness_db = ?1 WHERE path = ?2",
                params![loudness_db as f64, path.to_string_lossy().as_ref()],
            )
            .map_err(|e| format!("Update loudness failed: {e}"))?;
        Ok(())
    }

    pub fn get_track_loudness(&self, path: &Path) -> Option<f32> {
        self.conn
            .query_row(
                "SELECT loudness_db FROM tracks WHERE path = ?1",
                params![path.to_string_lossy().as_ref()],
                |row| row.get::<_, Option<f64>>(0),
            )
            .optional()
            .ok()
            .flatten()
            .flatten()
            .map(|v| v as f32)
    }

    // ---- User Playlists ----

    pub fn create_playlist(&self, name: &str) -> Result<i64, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        self.conn
            .execute(
                "INSERT INTO user_playlists (name, created_at) VALUES (?1, ?2)",
                params![trimmed, now_unix() as i64],
            )
            .map_err(|e| format!("Create playlist failed: {e}"))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, new_name: &str) -> Result<(), String> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err("Playlist name cannot be empty".to_string());
        }
        self.conn
            .execute(
                "UPDATE user_playlists SET name = ?1 WHERE id = ?2",
                params![trimmed, id],
            )
            .map_err(|e| format!("Rename playlist failed: {e}"))?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM user_playlists WHERE id = ?1", params![id])
            .map_err(|e| format!("Delete playlist failed: {e}"))?;
        Ok(())
    }

    pub fn add_track_to_playlist(&self, playlist_id: i64, track_path: &Path) -> Result<(), String> {
        let next_pos: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(position) + 1, 0) FROM user_playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |row| row.get(0),
            )
            .unwrap_or(0);

        self.conn
            .execute(
                "INSERT INTO user_playlist_tracks (playlist_id, position, track_path) VALUES (?1, ?2, ?3)",
                params![playlist_id, next_pos, track_path.to_string_lossy().as_ref()],
            )
            .map_err(|e| format!("Add track to playlist failed: {e}"))?;
        Ok(())
    }

    pub fn remove_track_from_playlist(&self, playlist_id: i64, position: usize) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM user_playlist_tracks WHERE playlist_id = ?1 AND position = ?2",
                params![playlist_id, position as i64],
            )
            .map_err(|e| format!("Remove track from playlist failed: {e}"))?;

        // Re-pack positions contiguously
        let mut stmt = self
            .conn
            .prepare("SELECT track_path FROM user_playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC")
            .map_err(|e| format!("Re-index playlist query failed: {e}"))?;
        let paths: Vec<String> = stmt
            .query_map(params![playlist_id], |r| r.get(0))
            .map_err(|e| format!("Re-index playlist read failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        self.conn
            .execute(
                "DELETE FROM user_playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
            )
            .map_err(|e| format!("Clear playlist tracks failed: {e}"))?;
        for (idx, p) in paths.iter().enumerate() {
            self.conn
                .execute(
                    "INSERT INTO user_playlist_tracks (playlist_id, position, track_path) VALUES (?1, ?2, ?3)",
                    params![playlist_id, idx as i64, p],
                )
                .map_err(|e| format!("Re-insert playlist track failed: {e}"))?;
        }
        Ok(())
    }

    pub fn load_playlists(&self) -> Result<Vec<UserPlaylist>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM user_playlists ORDER BY created_at ASC, id ASC")
            .map_err(|e| format!("Load playlists failed: {e}"))?;

        let lists: Vec<(i64, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| format!("Query playlists failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        let mut out = Vec::with_capacity(lists.len());
        for (id, name) in lists {
            let mut tstmt = self
                .conn
                .prepare("SELECT track_path FROM user_playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC")
                .map_err(|e| format!("Load playlist tracks failed: {e}"))?;
            let track_paths: Vec<PathBuf> = tstmt
                .query_map(params![id], |row| Ok(PathBuf::from(row.get::<_, String>(0)?)))
                .map_err(|e| format!("Query playlist tracks failed: {e}"))?
                .filter_map(|r| r.ok())
                .collect();
            out.push(UserPlaylist {
                id,
                name,
                track_paths,
            });
        }
        Ok(out)
    }

    // ---- Liked Songs ----

    pub fn toggle_like(&self, track_path: &Path) -> Result<bool, String> {
        let key = track_path.to_string_lossy();
        let exists: bool = self
            .conn
            .query_row(
                "SELECT 1 FROM liked_songs WHERE track_path = ?1",
                params![key.as_ref()],
                |_| Ok(true),
            )
            .optional()
            .unwrap_or(None)
            .unwrap_or(false);

        if exists {
            self.conn
                .execute(
                    "DELETE FROM liked_songs WHERE track_path = ?1",
                    params![key.as_ref()],
                )
                .map_err(|e| format!("Unlike failed: {e}"))?;
            Ok(false)
        } else {
            self.conn
                .execute(
                    "INSERT INTO liked_songs (track_path, liked_at) VALUES (?1, ?2)",
                    params![key.as_ref(), now_unix() as i64],
                )
                .map_err(|e| format!("Like failed: {e}"))?;
            Ok(true)
        }
    }

    pub fn load_liked_songs(&self) -> Result<HashSet<PathBuf>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_path FROM liked_songs ORDER BY liked_at DESC")
            .map_err(|e| format!("Load liked songs failed: {e}"))?;
        let set = stmt
            .query_map([], |row| Ok(PathBuf::from(row.get::<_, String>(0)?)))
            .map_err(|e| format!("Query liked songs failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(set)
    }

    // ---- Listening History ----

    pub fn record_history(&self, track_path: &Path) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO listening_history (track_path, played_at) VALUES (?1, ?2)",
                params![track_path.to_string_lossy().as_ref(), now_unix() as i64],
            )
            .map_err(|e| format!("Record history failed: {e}"))?;
        Ok(())
    }

    pub fn load_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT track_path, played_at FROM listening_history ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| format!("Load history failed: {e}"))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(HistoryEntry {
                    track_path: PathBuf::from(row.get::<_, String>(0)?),
                    played_at: row.get::<_, i64>(1)? as u64,
                })
            })
            .map_err(|e| format!("Query history failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    // ---- Playback Queue ----

    pub fn save_queue(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("Queue tx error: {e}"))?;
        tx.execute("DELETE FROM playback_queue", [])
            .map_err(|e| format!("Clear queue failed: {e}"))?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO playback_queue (position, track_path) VALUES (?1, ?2)")
                .map_err(|e| format!("Prepare queue insert failed: {e}"))?;
            for (idx, p) in paths.iter().enumerate() {
                stmt.execute(params![idx as i64, p.to_string_lossy().as_ref()])
                    .map_err(|e| format!("Insert queue item failed: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("Commit queue failed: {e}"))
    }

    pub fn load_queue(&self) -> Result<Vec<PathBuf>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_path FROM playback_queue ORDER BY position ASC")
            .map_err(|e| format!("Load queue failed: {e}"))?;
        let paths = stmt
            .query_map([], |row| Ok(PathBuf::from(row.get::<_, String>(0)?)))
            .map_err(|e| format!("Query queue failed: {e}"))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(paths)
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
