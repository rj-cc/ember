use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use ember::library::{LibraryWatcher, MusicLibrary};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test_assets");

fn temp_music_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ember_phase2_{name}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp music dir");
    dir
}

#[test]
fn scans_root_songs_and_creates_folder_playlists_without_duplicates() {
    let root = temp_music_dir("scan_and_playlists");
    let chill = root.join("Chill");
    let nested = root.join("Electronic").join("Ambient");
    let empty_dir = root.join("EmptyFolder");
    fs::create_dir_all(&chill).unwrap();
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&empty_dir).unwrap();

    fs::copy(Path::new(ASSETS).join("ember_demo.mp3"), root.join("root_track.mp3")).unwrap();
    fs::copy(Path::new(ASSETS).join("sample_tone.flac"), chill.join("chill_01.flac")).unwrap();
    fs::copy(Path::new(ASSETS).join("sample_tone.ogg"), chill.join("chill_02.ogg")).unwrap();
    fs::copy(Path::new(ASSETS).join("sample_tone.opus"), nested.join("ambient_01.opus")).unwrap();

    let mut lib = MusicLibrary::new();
    let summary = lib.set_root_dir(root.clone()).expect("scan root");
    assert_eq!(summary.available_tracks, 4);
    assert_eq!(lib.root_tracks().len(), 1, "root song stays visible");
    assert_eq!(lib.folder_playlists.len(), 2, "two non-empty subfolder playlists");

    let pl_names: Vec<&str> = lib.folder_playlists.iter().map(|p| p.name.as_str()).collect();
    assert!(pl_names.contains(&"Chill"));
    assert!(pl_names.contains(&"Electronic / Ambient"));
    assert!(!pl_names.contains(&"EmptyFolder"));

    // Artists & Albums grouped cleanly
    assert!(!lib.artists.is_empty());
    assert!(!lib.albums.is_empty());

    // Metadata cache populated & rescan avoids duplicates
    assert_eq!(lib.cache.cached_count(), 4);
    let summary2 = lib.rescan().expect("second scan");
    assert_eq!(summary2.available_tracks, 4);
    assert_eq!(summary2.added, 0);
    assert_eq!(lib.tracks.len(), 4);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn detects_add_rename_move_delete_and_preserves_playlist_when_temporarily_unavailable() {
    let root = temp_music_dir("changes_and_unavailable");
    let synth = root.join("Synthwave");
    let archive = root.join("Archive");
    fs::create_dir_all(&synth).unwrap();
    fs::create_dir_all(&archive).unwrap();

    let orig = synth.join("track_a.mp3");
    fs::copy(Path::new(ASSETS).join("ember_demo.mp3"), &orig).unwrap();

    let mut lib = MusicLibrary::new();
    lib.set_root_dir(root.clone()).unwrap();
    assert_eq!(lib.available_tracks().len(), 1);
    assert_eq!(lib.folder_playlists.len(), 1);
    assert_eq!(lib.folder_playlists[0].name, "Synthwave");

    // Temporarily remove file -> playlist is preserved and track marked unavailable
    let backup = root.join("_temp_backup.bin");
    fs::rename(&orig, &backup).unwrap();
    let s_missing = lib.rescan().unwrap();
    assert_eq!(s_missing.available_tracks, 0);
    assert_eq!(s_missing.unavailable, 1);
    assert_eq!(lib.folder_playlists.len(), 1, "folder playlist preserved while unavailable");

    // Restore file -> track becomes available again
    fs::rename(&backup, &orig).unwrap();
    let s_restored = lib.rescan().unwrap();
    assert_eq!(s_restored.available_tracks, 1);
    assert_eq!(s_restored.unavailable, 0);

    // Rename & move into Archive subfolder
    let moved = archive.join("renamed_track.mp3");
    fs::rename(&orig, &moved).unwrap();
    let s_moved = lib.rescan().unwrap();
    assert_eq!(s_moved.available_tracks, 1);
    assert!(lib.folder_playlists.iter().any(|p| p.name == "Archive"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn filesystem_watcher_detects_newly_added_file() {
    let root = temp_music_dir("watcher");
    let mut watcher = LibraryWatcher::watch(&root).expect("start watcher");
    let mut lib = MusicLibrary::new();
    lib.set_root_dir(root.clone()).unwrap();
    assert_eq!(lib.available_tracks().len(), 0);

    // Drop a new audio file into the watched folder
    fs::copy(Path::new(ASSETS).join("sample_tone.wav"), root.join("live_drop.wav")).unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut triggered = false;
    while Instant::now() < deadline {
        if watcher.poll_needs_rescan(Duration::from_millis(120)) {
            triggered = true;
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    assert!(triggered, "expected notify watcher to detect newly added file");

    lib.rescan().unwrap();
    assert_eq!(lib.available_tracks().len(), 1);

    let _ = fs::remove_dir_all(&root);
}
