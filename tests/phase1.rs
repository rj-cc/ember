use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use ember::audio::decoder::AudioDecoderStream;
use ember::audio::{AudioEngine, PlaybackSnapshot};
use ember::metadata::{is_supported_audio_file, TrackMetadata};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test_assets");

fn wait_for<F: Fn(&PlaybackSnapshot) -> bool>(engine: &AudioEngine, timeout_ms: u64, pred: F) -> PlaybackSnapshot {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let snap = engine.snapshot();
        if pred(&snap) || Instant::now() >= deadline {
            return snap;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn supported_extensions_match_spec() {
    for ext in ["mp3", "flac", "wav", "m4a", "aac", "ogg", "opus", "MP3", "FLAC"] {
        let p = format!("track.{ext}");
        assert!(is_supported_audio_file(Path::new(&p)), "expected {p} to be supported");
    }
    assert!(!is_supported_audio_file(Path::new("notes.txt")));
}

#[test]
fn lofty_reads_metadata_and_embedded_cover_art() {
    let mp3 = Path::new(ASSETS).join("ember_demo.mp3");
    let meta = TrackMetadata::from_path(&mp3).expect("read mp3 metadata");
    assert_eq!(meta.title, "Ember Midnight Signal");
    assert_eq!(meta.artist, "Ember Synth Lab");
    assert_eq!(meta.album, "Phase One Sessions");
    assert_eq!(meta.format_label, "MP3");
    assert!(meta.duration_secs > 3.5 && meta.duration_secs < 4.5, "duration={}", meta.duration_secs);
    assert!(meta.cover_art.as_ref().map(|b| !b.is_empty()).unwrap_or(false), "expected embedded cover art");
}

#[test]
fn symphonia_decodes_all_generated_formats() {
    for file in [
        "sample_tone.wav",
        "ember_demo.mp3",
        "sample_tone.flac",
        "sample_tone.ogg",
        "sample_tone.opus",
        "sample_tone.m4a",
    ] {
        let path = Path::new(ASSETS).join(file);
        let mut dec = AudioDecoderStream::open(&path, 48_000)
            .unwrap_or_else(|e| panic!("failed to open {file}: {e}"));

        let mut buf = vec![0.0f32; 16384];
        let frames = dec.read_stereo_frames(&mut buf);
        assert!(frames > 0, "expected decoded stereo frames for {file}");

        let peak = buf[..frames * 2]
            .iter()
            .fold(0.0f32, |acc, s| acc.max(s.abs()));
        assert!(peak > 0.01, "expected non-silent audio in {file}, peak={peak}");
    }
}

#[test]
fn decoder_seek_lands_near_target_time() {
    let path = Path::new(ASSETS).join("sample_tone.wav");
    let mut dec = AudioDecoderStream::open(&path, 48_000).expect("open wav");
    let actual = dec.seek(2.0).expect("seek to 2.0s");
    assert!((actual - 2.0).abs() < 0.15, "seek landed at {actual}s");

    let mut buf = vec![0.0f32; 1024];
    let frames = dec.read_stereo_frames(&mut buf);
    assert!(frames > 0);
}

#[test]
fn audio_engine_play_pause_seek_volume_and_restart() {
    let engine = AudioEngine::new_virtual();
    let mp3 = Path::new(ASSETS).join("ember_demo.mp3");

    let meta = engine.load_file(&mp3, true).expect("load mp3");
    assert_eq!(meta.title, "Ember Midnight Signal");

    let snap1 = wait_for(&engine, 1000, |s| s.is_playing && s.position_secs > 0.05);
    assert!(snap1.is_playing, "expected engine to be playing");
    assert!(snap1.position_secs > 0.05, "expected position to advance, got {}", snap1.position_secs);

    // Pause and verify position stops advancing
    engine.pause();
    let snap_paused = wait_for(&engine, 1000, |s| !s.is_playing);
    assert!(!snap_paused.is_playing);
    let pos_paused_1 = snap_paused.position_secs;
    thread::sleep(Duration::from_millis(120));
    assert!((engine.snapshot().position_secs - pos_paused_1).abs() < 0.01);

    // Seek to 2.0s
    engine.seek(2.0);
    let snap_seek = wait_for(&engine, 1000, |s| (s.position_secs - 2.0).abs() < 0.25);
    assert!((snap_seek.position_secs - 2.0).abs() < 0.25, "pos after seek: {}", snap_seek.position_secs);

    // Restart goes back to ~0.0s
    engine.restart();
    let snap_restart = wait_for(&engine, 1000, |s| s.position_secs < 0.2);
    assert!(snap_restart.position_secs < 0.2, "pos after restart: {}", snap_restart.position_secs);

    // Volume & mute
    engine.set_volume(0.45);
    engine.toggle_mute();
    let snap_vol = wait_for(&engine, 1000, |s| (s.volume - 0.45).abs() < 0.01 && s.muted);
    assert!((snap_vol.volume - 0.45).abs() < 0.01);
    assert!(snap_vol.muted);
}
