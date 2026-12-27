use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use ember::audio::dsp::{
    equal_power_gains, leveling_gain_from_db, measure_track_loudness_db, StereoBiquad,
};
use ember::audio::mixer::{DualDeckMixer, MixerEvent};
use ember::audio::{AudioEngine, PlaybackSnapshot};
use ember::metadata::TrackMetadata;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/test_assets");

fn wait_for<F: Fn(&PlaybackSnapshot) -> bool>(
    engine: &AudioEngine,
    timeout_ms: u64,
    pred: F,
) -> PlaybackSnapshot {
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
fn equal_power_curve_preserves_constant_energy() {
    for step in 0..=20 {
        let t = step as f32 / 20.0;
        let (g_out, g_in) = equal_power_gains(t);
        let energy = g_out * g_out + g_in * g_in;
        assert!(
            (energy - 1.0).abs() < 1e-5,
            "t={t}: g_out={g_out}, g_in={g_in}, energy={energy}"
        );
    }
}

#[test]
fn dj_biquad_lpf_attenuates_highs_and_hpf_attenuates_lows() {
    let sr = 48_000.0_f32;
    let mut lpf = StereoBiquad::identity();
    lpf.set_lowpass(sr, 300.0);

    let mut hpf = StereoBiquad::identity();
    hpf.set_highpass(sr, 2500.0);

    let mut high_in_rms = 0.0f32;
    let mut high_lpf_rms = 0.0f32;
    let mut low_in_rms = 0.0f32;
    let mut low_hpf_rms = 0.0f32;

    for i in 0..4800 {
        let t = i as f32 / sr;
        let high_sig = (2.0 * std::f32::consts::PI * 6000.0 * t).sin();
        let low_sig = (2.0 * std::f32::consts::PI * 100.0 * t).sin();

        let (hl, _) = lpf.process_frame(high_sig, high_sig);
        let (ll, _) = hpf.process_frame(low_sig, low_sig);

        if i >= 480 {
            high_in_rms += high_sig * high_sig;
            high_lpf_rms += hl * hl;
            low_in_rms += low_sig * low_sig;
            low_hpf_rms += ll * ll;
        }
    }

    assert!(
        high_lpf_rms < high_in_rms * 0.02,
        "LPF should strongly attenuate 6kHz (out={high_lpf_rms}, in={high_in_rms})"
    );
    assert!(
        low_hpf_rms < low_in_rms * 0.02,
        "HPF should strongly attenuate 100Hz (out={low_hpf_rms}, in={low_in_rms})"
    );
}

#[test]
fn dual_deck_mixer_produces_true_overlapping_crossfade_and_dj_mode() {
    let sr = 48_000;
    let mut mixer = DualDeckMixer::new(sr);
    mixer.crossfade_enabled = true;
    mixer.crossfade_secs = 1.0;
    mixer.dj_mode = true;
    mixer.volume = 1.0;
    mixer.volume_leveling = false;

    let track_a = Path::new(ASSETS).join("ember_demo.mp3");
    let track_b = Path::new(ASSETS).join("sample_tone.flac");
    let meta_a = TrackMetadata::from_path(&track_a).unwrap();
    let meta_b = TrackMetadata::from_path(&track_b).unwrap();

    mixer.load_track(&track_a, meta_a, true, true, None);
    let mut buf = vec![0.0f32; 4096];
    mixer.render_stereo(&mut buf);
    assert!(!mixer.is_crossfading());

    // Manual transition (simulates manual Next or Previous press)
    mixer.load_track(&track_b, meta_b, true, true, None);
    assert!(mixer.is_crossfading(), "expected active overlapping crossfade");
    assert!(mixer.primary.is_some() && mixer.outgoing.is_some(), "both decks active simultaneously");

    let mut total_energy = 0.0f32;
    let mut saw_mid_progress = false;
    // Render ~1.2 seconds so crossfade runs through completion
    for _ in 0..30 {
        mixer.render_stereo(&mut buf);
        if let Some(p) = mixer.crossfade_progress() {
            if p > 0.2 && p < 0.8 {
                saw_mid_progress = true;
            }
        }
        total_energy += buf.iter().map(|s| s * s).sum::<f32>();
    }

    assert!(saw_mid_progress, "expected smooth crossfade progression");
    assert!(total_energy > 10.0, "expected continuous overlapping audio energy");
    assert!(!mixer.is_crossfading(), "crossfade should complete cleanly");
    assert!(mixer.outgoing.is_none(), "outgoing deck should be released after crossfade");
}

#[test]
fn gapless_playback_switches_to_standby_with_zero_silent_gap() {
    let sr = 48_000;
    let mut mixer = DualDeckMixer::new(sr);
    mixer.crossfade_enabled = false;
    mixer.gapless = true;
    mixer.volume = 1.0;
    mixer.volume_leveling = false;

    let track_a = Path::new(ASSETS).join("sample_tone.wav");
    let track_b = Path::new(ASSETS).join("sample_tone.flac");
    let meta_a = TrackMetadata::from_path(&track_a).unwrap();
    let meta_b = TrackMetadata::from_path(&track_b).unwrap();

    mixer.load_track(&track_a, meta_a, true, false, None);
    // Seek near end of 4s WAV track (3.95s)
    mixer.primary.as_mut().unwrap().seek(3.95, sr).unwrap();
    mixer.preload_standby(&track_b, meta_b, None);

    let mut buf = vec![0.0f32; 4800 * 2]; // 100 ms stereo block straddling the 4.0s boundary
    let ev = mixer.render_stereo(&mut buf);
    assert_eq!(ev, Some(MixerEvent::AutoAdvancedToStandby));
    assert_eq!(
        mixer.primary.as_ref().unwrap().track.path,
        track_b,
        "standby deck became primary seamlessly"
    );

    // Verify no silent dropout window at the handoff boundary
    let max_zero_run = buf
        .chunks_exact(2)
        .fold((0usize, 0usize), |(best, cur), frame| {
            if frame[0].abs() < 1e-5 && frame[1].abs() < 1e-5 {
                let next = cur + 1;
                (best.max(next), next)
            } else {
                (best, 0)
            }
        })
        .0;
    assert!(
        max_zero_run < 64,
        "expected gapless transition without silent gap, got {max_zero_run} zero frames"
    );
}

#[test]
fn volume_leveling_measures_and_normalizes_loudness() {
    let wav = Path::new(ASSETS).join("sample_tone.wav");
    let db = measure_track_loudness_db(&wav).expect("measure wav loudness");
    assert!(db < -5.0 && db > -40.0, "expected reasonable dBFS, got {db}");

    let quiet_gain = leveling_gain_from_db(-26.0);
    let loud_gain = leveling_gain_from_db(-6.0);
    assert!(quiet_gain > 1.5, "quiet track should be boosted, gain={quiet_gain}");
    assert!(loud_gain < 0.6, "loud track should be attenuated, gain={loud_gain}");
}

#[test]
fn audio_engine_manual_crossfade_and_dj_mode_integration() {
    let engine = AudioEngine::new_virtual();
    engine.configure(true, 1.5, true, true, true);

    let a = Path::new(ASSETS).join("ember_demo.mp3");
    let b = Path::new(ASSETS).join("sample_tone.flac");

    engine.transition_to(&a, true, true, None).unwrap();
    let s1 = wait_for(&engine, 1000, |s| s.is_playing && s.position_secs > 0.05);
    assert!(s1.is_playing);

    // Trigger manual crossfade to Track B
    engine.transition_to(&b, true, true, None).unwrap();
    let s_cf = wait_for(&engine, 1000, |s| s.is_crossfading && s.dj_mode);
    assert!(s_cf.is_crossfading, "expected engine to report active crossfade");
    assert!(s_cf.dj_mode, "expected DJ mode active");
    assert_eq!(s_cf.track.as_ref().unwrap().title, "Ember FLAC Test");
}
