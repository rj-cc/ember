pub mod decoder;
pub mod dsp;
pub mod mixer;
pub mod output;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crossbeam_channel::{unbounded, Receiver, Sender};

use crate::audio::mixer::{DualDeckMixer, MixerEvent};
use crate::audio::output::{start_audio_output, start_virtual_output, AudioOutput, OutputBackend};
use crate::metadata::TrackMetadata;

#[derive(Debug)]
enum AudioCommand {
    LoadTrack {
        path: PathBuf,
        metadata: TrackMetadata,
        auto_play: bool,
        allow_crossfade: bool,
        cached_loudness_db: Option<f32>,
    },
    PreloadStandby {
        path: PathBuf,
        metadata: TrackMetadata,
        cached_loudness_db: Option<f32>,
    },
    ClearStandby,
    Play,
    Pause,
    TogglePlayPause,
    Seek(f64),
    Restart,
    SetVolume(f32),
    SetMuted(bool),
    ToggleMute,
    Configure {
        crossfade_enabled: bool,
        crossfade_secs: f32,
        dj_mode: bool,
        volume_leveling: bool,
        gapless: bool,
    },
}

/// Snapshot of dual-deck playback state read by the UI each frame.
#[derive(Clone, Debug)]
pub struct PlaybackSnapshot {
    pub track: Option<TrackMetadata>,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f32,
    pub muted: bool,
    pub is_crossfading: bool,
    pub crossfade_progress: Option<f32>,
    pub dj_mode: bool,
    pub last_error: Option<String>,
    pub backend: OutputBackend,
}

/// Public thread-safe handle to Ember's dual-deck audio playback engine.
pub struct AudioEngine {
    cmd_tx: Sender<AudioCommand>,
    event_rx: Receiver<MixerEvent>,
    snapshot: Arc<Mutex<PlaybackSnapshot>>,
    _output: AudioOutput,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self::new_with_virtual(std::env::var("EMBER_VIRTUAL_AUDIO").is_ok())
    }

    pub fn new_virtual() -> Self {
        Self::new_with_virtual(true)
    }

    fn new_with_virtual(force_virtual: bool) -> Self {
        let (cmd_tx, cmd_rx): (Sender<AudioCommand>, Receiver<AudioCommand>) = unbounded();
        let (event_tx, event_rx): (Sender<MixerEvent>, Receiver<MixerEvent>) = unbounded();

        let snapshot = Arc::new(Mutex::new(PlaybackSnapshot {
            track: None,
            is_playing: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 0.8,
            muted: false,
            is_crossfading: false,
            crossfade_progress: None,
            dj_mode: false,
            last_error: None,
            backend: OutputBackend::VirtualSink,
        }));

        let snap_for_audio = Arc::clone(&snapshot);

        let make_render = move |sample_rate| {
            let cmd_rx = cmd_rx.clone();
            let event_tx = event_tx.clone();
            let snap_for_audio = Arc::clone(&snap_for_audio);
            let mut mixer = DualDeckMixer::new(sample_rate);

            move |out: &mut [f32]| {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        AudioCommand::LoadTrack {
                            path,
                            metadata,
                            auto_play,
                            allow_crossfade,
                            cached_loudness_db,
                        } => {
                            mixer.load_track(
                                &path,
                                metadata,
                                auto_play,
                                allow_crossfade,
                                cached_loudness_db,
                            );
                        }
                        AudioCommand::PreloadStandby {
                            path,
                            metadata,
                            cached_loudness_db,
                        } => {
                            mixer.preload_standby(&path, metadata, cached_loudness_db);
                        }
                        AudioCommand::ClearStandby => {
                            mixer.clear_standby();
                        }
                        AudioCommand::Play => {
                            if let Some(p) = &mut mixer.primary {
                                if p.decoder.is_eof() {
                                    let _ = p.seek(0.0, mixer.sample_rate);
                                }
                                mixer.is_playing = true;
                            }
                        }
                        AudioCommand::Pause => {
                            mixer.is_playing = false;
                        }
                        AudioCommand::TogglePlayPause => {
                            if mixer.is_playing {
                                mixer.is_playing = false;
                            } else if let Some(p) = &mut mixer.primary {
                                if p.decoder.is_eof() {
                                    let _ = p.seek(0.0, mixer.sample_rate);
                                }
                                mixer.is_playing = true;
                            }
                        }
                        AudioCommand::Seek(secs) => {
                            if let Some(p) = &mut mixer.primary {
                                if let Err(err) = p.seek(secs, mixer.sample_rate) {
                                    mixer.last_error = Some(err);
                                }
                            }
                        }
                        AudioCommand::Restart => {
                            if let Some(p) = &mut mixer.primary {
                                let _ = p.seek(0.0, mixer.sample_rate);
                            }
                        }
                        AudioCommand::SetVolume(v) => {
                            mixer.volume = v.clamp(0.0, 1.0);
                            if mixer.volume > 0.0 && mixer.muted {
                                mixer.muted = false;
                            }
                        }
                        AudioCommand::SetMuted(m) => {
                            mixer.muted = m;
                        }
                        AudioCommand::ToggleMute => {
                            mixer.muted = !mixer.muted;
                        }
                        AudioCommand::Configure {
                            crossfade_enabled,
                            crossfade_secs,
                            dj_mode,
                            volume_leveling,
                            gapless,
                        } => {
                            mixer.crossfade_enabled = crossfade_enabled;
                            mixer.crossfade_secs = crossfade_secs;
                            mixer.dj_mode = dj_mode;
                            mixer.volume_leveling = volume_leveling;
                            mixer.gapless = gapless;
                        }
                    }
                }

                if let Some(ev) = mixer.render_stereo(out) {
                    let _ = event_tx.send(ev);
                }

                if let Ok(mut s) = snap_for_audio.try_lock() {
                    s.track = mixer.primary.as_ref().map(|d| d.track.clone());
                    s.is_playing = mixer.is_playing;
                    s.position_secs = mixer.position_secs();
                    s.duration_secs = mixer.duration_secs();
                    s.volume = mixer.volume;
                    s.muted = mixer.muted;
                    s.is_crossfading = mixer.is_crossfading();
                    s.crossfade_progress = mixer.crossfade_progress();
                    s.dj_mode = mixer.dj_mode;
                    s.last_error = mixer.last_error.clone();
                }
            }
        };

        let output = if force_virtual {
            start_virtual_output(make_render)
        } else {
            start_audio_output(make_render)
        };

        if let Ok(mut s) = snapshot.lock() {
            s.backend = output.backend().clone();
        }

        Self {
            cmd_tx,
            event_rx,
            snapshot,
            _output: output,
        }
    }

    pub fn load_file(&self, path: &Path, auto_play: bool) -> Result<TrackMetadata, String> {
        self.load_file_with_options(path, auto_play, false, None)
    }

    pub fn transition_to(
        &self,
        path: &Path,
        auto_play: bool,
        allow_crossfade: bool,
        cached_loudness_db: Option<f32>,
    ) -> Result<TrackMetadata, String> {
        self.load_file_with_options(path, auto_play, allow_crossfade, cached_loudness_db)
    }

    fn load_file_with_options(
        &self,
        path: &Path,
        auto_play: bool,
        allow_crossfade: bool,
        cached_loudness_db: Option<f32>,
    ) -> Result<TrackMetadata, String> {
        let metadata = TrackMetadata::from_path(path)?;
        let _ = self.cmd_tx.send(AudioCommand::LoadTrack {
            path: path.to_path_buf(),
            metadata: metadata.clone(),
            auto_play,
            allow_crossfade,
            cached_loudness_db,
        });
        Ok(metadata)
    }

    pub fn preload_standby(
        &self,
        path: &Path,
        cached_loudness_db: Option<f32>,
    ) -> Result<(), String> {
        let metadata = TrackMetadata::from_path(path)?;
        let _ = self.cmd_tx.send(AudioCommand::PreloadStandby {
            path: path.to_path_buf(),
            metadata,
            cached_loudness_db,
        });
        Ok(())
    }

    pub fn clear_standby(&self) {
        let _ = self.cmd_tx.send(AudioCommand::ClearStandby);
    }

    pub fn configure(
        &self,
        crossfade_enabled: bool,
        crossfade_secs: f32,
        dj_mode: bool,
        volume_leveling: bool,
        gapless: bool,
    ) {
        let _ = self.cmd_tx.send(AudioCommand::Configure {
            crossfade_enabled,
            crossfade_secs,
            dj_mode,
            volume_leveling,
            gapless,
        });
    }

    pub fn poll_event(&self) -> Option<MixerEvent> {
        self.event_rx.try_recv().ok()
    }

    pub fn play(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Play);
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Pause);
    }

    pub fn toggle_play_pause(&self) {
        let _ = self.cmd_tx.send(AudioCommand::TogglePlayPause);
    }

    pub fn seek(&self, secs: f64) {
        let _ = self.cmd_tx.send(AudioCommand::Seek(secs));
    }

    pub fn restart(&self) {
        let _ = self.cmd_tx.send(AudioCommand::Restart);
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.cmd_tx.send(AudioCommand::SetVolume(volume));
    }

    pub fn set_muted(&self, muted: bool) {
        let _ = self.cmd_tx.send(AudioCommand::SetMuted(muted));
    }

    pub fn toggle_mute(&self) {
        let _ = self.cmd_tx.send(AudioCommand::ToggleMute);
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| PlaybackSnapshot {
                track: None,
                is_playing: false,
                position_secs: 0.0,
                duration_secs: 0.0,
                volume: 0.8,
                muted: false,
                is_crossfading: false,
                crossfade_progress: None,
                dj_mode: false,
                last_error: Some("Audio state lock poisoned".to_string()),
                backend: OutputBackend::VirtualSink,
            })
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}
