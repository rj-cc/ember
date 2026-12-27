use std::fs;
use std::path::{Path, PathBuf};

use ember::db::{AppSettings, EmberDb, RepeatMode};
use ember::library::MusicLibrary;
use ember::queue::PlayQueue;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test_assets");

#[test]
fn sqlite_persists_tracks_playlists_likes_history_queue_and_settings() {
    let db_path = std::env::temp_dir().join(format!("ember_p3_test_{}.db", std::process::id()));
    let _ = fs::remove_file(&db_path);

    let root = std::env::temp_dir().join(format!("ember_p3_music_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("Focus")).unwrap();
    let f1 = root.join("root.mp3");
    let f2 = root.join("Focus").join("focus.flac");
    fs::copy(Path::new(ASSETS).join("ember_demo.mp3"), &f1).unwrap();
    fs::copy(Path::new(ASSETS).join("sample_tone.flac"), &f2).unwrap();

    let mut lib = MusicLibrary::new();
    lib.set_root_dir(root.clone()).unwrap();

    let f1_canon = fs::canonicalize(&f1).unwrap();
    let f2_canon = fs::canonicalize(&f2).unwrap();

    // Write everything to SQLite
    {
        let mut db = EmberDb::open(&db_path).expect("open db");
        db.upsert_tracks(lib.tracks.values()).expect("upsert tracks");

        // Create two user playlists referencing the same track without moving/copying files
        let p1 = db.create_playlist("Night Coding").unwrap();
        let p2 = db.create_playlist("Favorites").unwrap();
        db.add_track_to_playlist(p1, &f1_canon).unwrap();
        db.add_track_to_playlist(p1, &f2_canon).unwrap();
        db.add_track_to_playlist(p2, &f1_canon).unwrap();
        db.rename_playlist(p2, "Top Picks").unwrap();
        db.remove_track_from_playlist(p1, 0).unwrap();

        // Likes & history
        assert!(db.toggle_like(&f1_canon).unwrap());
        assert!(db.toggle_like(&f2_canon).unwrap());
        assert!(!db.toggle_like(&f2_canon).unwrap()); // toggle off
        db.record_history(&f1_canon).unwrap();
        db.record_history(&f2_canon).unwrap();

        // Queue & playback settings
        db.save_queue(&[f1_canon.clone(), f2_canon.clone()]).unwrap();
        let settings = AppSettings {
            music_dir: Some(root.clone()),
            volume: 0.65,
            muted: false,
            shuffle: true,
            repeat_mode: RepeatMode::All,
            crossfade_enabled: true,
            crossfade_secs: 5.0,
            dj_mode: true,
            volume_leveling: true,
            gapless: true,
            restart_threshold_secs: 3.0,
            queue_index: Some(1),
            playback_position_secs: 1.75,
        };
        db.save_settings(&settings).unwrap();
    }

    // Re-open SQLite from disk and verify everything survived
    {
        let db = EmberDb::open(&db_path).expect("reopen db");
        let cached = db.load_cached_tracks().unwrap();
        assert_eq!(cached.len(), 2);

        let playlists = db.load_playlists().unwrap();
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].name, "Night Coding");
        assert_eq!(playlists[0].track_paths, vec![f2_canon.clone()]);
        assert_eq!(playlists[1].name, "Top Picks");
        assert_eq!(playlists[1].track_paths, vec![f1_canon.clone()]);

        let likes = db.load_liked_songs().unwrap();
        assert!(likes.contains(&f1_canon));
        assert!(!likes.contains(&f2_canon));

        let hist = db.load_history(10).unwrap();
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].track_path, f2_canon);
        assert_eq!(hist[1].track_path, f1_canon);

        let q = db.load_queue().unwrap();
        assert_eq!(q, vec![f1_canon.clone(), f2_canon.clone()]);

        let s = db.load_settings();
        assert_eq!(s.music_dir, Some(root.clone()));
        assert!((s.volume - 0.65).abs() < 0.001);
        assert!(s.shuffle);
        assert_eq!(s.repeat_mode, RepeatMode::All);
        assert!(s.dj_mode);
        assert_eq!(s.queue_index, Some(1));
        assert!((s.playback_position_secs - 1.75).abs() < 0.001);

        // Original audio files untouched in place
        assert!(f1.exists());
        assert!(f2.exists());
    }

    let _ = fs::remove_file(&db_path);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn search_matches_tracks_albums_artists_and_folder_playlists() {
    let root = std::env::temp_dir().join(format!("ember_p3_search_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("Midnight Mix")).unwrap();
    fs::copy(
        Path::new(ASSETS).join("ember_demo.mp3"),
        root.join("Midnight Mix").join("signal.mp3"),
    )
    .unwrap();

    let mut lib = MusicLibrary::new();
    lib.set_root_dir(root.clone()).unwrap();

    let r1 = lib.search("midnight");
    assert_eq!(r1.track_paths.len(), 1);
    assert_eq!(r1.folder_playlist_names, vec!["Midnight Mix".to_string()]);

    let r2 = lib.search("synth lab");
    assert_eq!(r2.track_paths.len(), 1);
    assert_eq!(r2.artist_indices.len(), 1);

    let r3 = lib.search("nonexistent_xyz");
    assert!(r3.track_paths.is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn play_queue_navigation_reorder_repeat_and_shuffle() {
    let mut q = PlayQueue::new();
    let a = PathBuf::from("/music/a.mp3");
    let b = PathBuf::from("/music/b.mp3");
    let c = PathBuf::from("/music/c.mp3");

    q.set_queue(vec![a.clone(), b.clone(), c.clone()], Some(0));
    assert_eq!(q.current(), Some(&a));
    assert_eq!(q.peek_next(), Some(b.clone()));

    assert_eq!(q.advance_next(true), Some(b.clone()));
    assert_eq!(q.advance_next(true), Some(c.clone()));
    // Repeat Off at end returns None
    assert_eq!(q.advance_next(true), None);

    // Repeat All wraps around
    q.repeat_mode = RepeatMode::All;
    assert_eq!(q.advance_next(true), Some(a.clone()));
    assert_eq!(q.step_prev(), Some(c.clone()));

    // Move up / remove
    q.move_up(2);
    assert_eq!(q.items, vec![a.clone(), c.clone(), b.clone()]);
    assert_eq!(q.current_index, Some(1));
    q.remove(1);
    assert_eq!(q.items, vec![a.clone(), b.clone()]);
}
