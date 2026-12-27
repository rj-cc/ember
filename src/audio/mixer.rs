use std::path::Path;

use crate::audio::decoder::AudioDecoderStream;
use crate::audio::dsp::{
    equal_power_gains, exp_sweep_hz, leveling_gain_from_db, measure_track_loudness_db, soft_limit,
    StereoBiquad,
};
use crate::metadata::TrackMetadata;

/// One independent playback deck (Deck A or Deck B).
pub struct Deck {
    pub decoder: AudioDecoderStream,
    pub track: TrackMetadata,
    pub position_frames: u64,
    pub duration_secs: f64,
    pub leveling_gain: f32,
}

impl Deck {
    pub fn open(
        path: &Path,
        mut metadata: TrackMetadata,
        sample_rate: u32,
        cached_loudness_db: Option<f32>,
    ) -> Result<Self, String> {
        let decoder = AudioDecoderStream::open(path, sample_rate)?;
        let dec_dur = decoder.duration_secs();
        if dec_dur > 0.0 {
            metadata.duration_secs = dec_dur;
        }
        let duration_secs = metadata.duration_secs;
        let loudness_db = cached_loudness_db.or_else(|| measure_track_loudness_db(path));
        let leveling_gain = loudness_db.map(leveling_gain_from_db).unwrap_or(1.0);

        Ok(Self {
            decoder,
            track: metadata,
            position_frames: 0,
            duration_secs,
            leveling_gain,
        })
    }

    pub fn position_secs(&self, sample_rate: u32) -> f64 {
        if sample_rate == 0 {
            0.0
        } else {
            self.position_frames as f64 / sample_rate as f64
        }
    }

    pub fn remaining_secs(&self, sample_rate: u32) -> f64 {
        (self.duration_secs - self.position_secs(sample_rate)).max(0.0)
    }

    pub fn seek(&mut self, secs: f64, sample_rate: u32) -> Result<f64, String> {
        let actual = self.decoder.seek(secs)?;
        self.position_frames = (actual.max(0.0) * sample_rate as f64) as u64;
        Ok(actual)
    }
}

/// Active overlapping crossfade state between outgoing and incoming decks.
pub struct CrossfadeState {
    pub elapsed_frames: u64,
    pub total_frames: u64,
    pub dj_mode: bool,
    pub out_lpf: StereoBiquad,
    pub in_hpf: StereoBiquad,
}

impl CrossfadeState {
    pub fn new(duration_secs: f32, sample_rate: u32, dj_mode: bool) -> Self {
        let total_frames = ((duration_secs.clamp(0.1, 15.0)) * sample_rate as f32).round() as u64;
        Self {
            elapsed_frames: 0,
            total_frames: total_frames.max(1),
            dj_mode,
            out_lpf: StereoBiquad::identity(),
            in_hpf: StereoBiquad::identity(),
        }
    }

    pub fn progress(&self) -> f32 {
        (self.elapsed_frames as f32 / self.total_frames as f32).clamp(0.0, 1.0)
    }

    pub fn is_complete(&self) -> bool {
        self.elapsed_frames >= self.total_frames
    }
}

/// Events emitted by the dual-deck mixer back to the coordinator/UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MixerEvent {
    /// Standby deck automatically became the primary deck (gapless or auto-crossfade).
    AutoAdvancedToStandby,
    /// Primary deck reached EOF with no standby deck loaded.
    TrackEnded,
}

/// Dual-deck real-time audio mixer supporting:
/// - Simultaneous Deck A + Deck B decoding and overlapping equal-power crossfade
/// - DJ Mode Biquad filter sweeps (outgoing LPF + incoming HPF) in the same engine
/// - True 0-sample gapless playback via preloaded standby deck when crossfade is off
/// - Per-track RMS volume leveling + soft limiting
pub struct DualDeckMixer {
    pub sample_rate: u32,
    pub primary: Option<Deck>,
    pub outgoing: Option<Deck>,
    pub standby: Option<Deck>,
    pub crossfade: Option<CrossfadeState>,
    pub is_playing: bool,
    pub volume: f32,
    pub muted: bool,
    pub crossfade_enabled: bool,
    pub crossfade_secs: f32,
    pub dj_mode: bool,
    pub volume_leveling: bool,
    pub gapless: bool,
    pub last_error: Option<String>,
    buf_primary: Vec<f32>,
    buf_outgoing: Vec<f32>,
}

impl DualDeckMixer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8_000),
            primary: None,
            outgoing: None,
            standby: None,
            crossfade: None,
            is_playing: false,
            volume: 0.8,
            muted: false,
            crossfade_enabled: true,
            crossfade_secs: 4.0,
            dj_mode: false,
            volume_leveling: true,
            gapless: true,
            last_error: None,
            buf_primary: Vec::new(),
            buf_outgoing: Vec::new(),
        }
    }

    pub fn is_crossfading(&self) -> bool {
        self.crossfade.is_some() && self.outgoing.is_some()
    }

    pub fn crossfade_progress(&self) -> Option<f32> {
        self.crossfade.as_ref().map(|c| c.progress())
    }

    /// Loads a track immediately onto the primary deck.
    /// When `allow_crossfade` is true, `self.crossfade_enabled` is true, and a track is
    /// currently playing on `primary`, moves `primary` -> `outgoing` and begins an
    /// overlapping crossfade (+ DJ filter sweep if enabled) immediately!
    pub fn load_track(
        &mut self,
        path: &Path,
        metadata: TrackMetadata,
        auto_play: bool,
        allow_crossfade: bool,
        cached_loudness_db: Option<f32>,
    ) {
        let new_deck = match Deck::open(path, metadata, self.sample_rate, cached_loudness_db) {
            Ok(d) => d,
            Err(err) => {
                self.last_error = Some(err);
                return;
            }
        };

        let should_fade = allow_crossfade
            && self.crossfade_enabled
            && self.is_playing
            && self.primary.is_some()
            && self.crossfade_secs > 0.05;

        if should_fade {
            // Move current primary to outgoing (replacing any previous outgoing deck on rapid skips)
            self.outgoing = self.primary.take();
            self.primary = Some(new_deck);
            self.crossfade = Some(CrossfadeState::new(
                self.crossfade_secs,
                self.sample_rate,
                self.dj_mode,
            ));
        } else {
            self.outgoing = None;
            self.crossfade = None;
            self.primary = Some(new_deck);
        }

        // Clear stale standby whenever primary changes explicitly
        self.standby = None;
        self.is_playing = auto_play;
        self.last_error = None;
    }

    /// Preloads the next queued track onto the standby deck for gapless or auto-crossfade transition.
    pub fn preload_standby(
        &mut self,
        path: &Path,
        metadata: TrackMetadata,
        cached_loudness_db: Option<f32>,
    ) {
        if let Some(existing) = &self.standby {
            if existing.track.path == path {
                return;
            }
        }
        if let Ok(deck) = Deck::open(path, metadata, self.sample_rate, cached_loudness_db) {
            self.standby = Some(deck);
        }
    }

    pub fn clear_standby(&mut self) {
        self.standby = None;
    }

    pub fn position_secs(&self) -> f64 {
        self.primary
            .as_ref()
            .map(|d| d.position_secs(self.sample_rate))
            .unwrap_or(0.0)
    }

    pub fn duration_secs(&self) -> f64 {
        self.primary.as_ref().map(|d| d.duration_secs).unwrap_or(0.0)
    }

    /// Renders `out` (interleaved stereo f32) and returns any transition event that occurred.
    pub fn render_stereo(&mut self, out: &mut [f32]) -> Option<MixerEvent> {
        out.fill(0.0);
        if !self.is_playing {
            return None;
        }
        if self.primary.is_none() {
            return None;
        }

        let mut event = None;

        // Auto-crossfade trigger near end of primary track when standby is preloaded
        if self.crossfade_enabled && self.crossfade.is_none() && self.standby.is_some() {
            if let Some(primary) = &self.primary {
                let rem = primary.remaining_secs(self.sample_rate);
                if primary.duration_secs > 0.0 && rem <= self.crossfade_secs as f64 {
                    let next_deck = self.standby.take();
                    self.outgoing = self.primary.take();
                    self.primary = next_deck;
                    let fade_dur = (rem as f32).clamp(0.2, self.crossfade_secs);
                    self.crossfade = Some(CrossfadeState::new(
                        fade_dur,
                        self.sample_rate,
                        self.dj_mode,
                    ));
                    event = Some(MixerEvent::AutoAdvancedToStandby);
                }
            }
        }

        let total_frames = out.len() / 2;
        if total_frames == 0 {
            return event;
        }

        let master_gain = if self.muted { 0.0 } else { self.volume };

        // Case 1: Active overlapping crossfade (Deck A outgoing + Deck B incoming simultaneously)
        if self.crossfade.is_some() && self.outgoing.is_some() {
            if self.buf_primary.len() < total_frames * 2 {
                self.buf_primary.resize(total_frames * 2, 0.0);
            }
            if self.buf_outgoing.len() < total_frames * 2 {
                self.buf_outgoing.resize(total_frames * 2, 0.0);
            }
            self.buf_primary[..total_frames * 2].fill(0.0);
            self.buf_outgoing[..total_frames * 2].fill(0.0);

            let p_lvl = if self.volume_leveling {
                self.primary.as_ref().map(|d| d.leveling_gain).unwrap_or(1.0)
            } else {
                1.0
            };
            let o_lvl = if self.volume_leveling {
                self.outgoing.as_ref().map(|d| d.leveling_gain).unwrap_or(1.0)
            } else {
                1.0
            };

            let p_read = self
                .primary
                .as_mut()
                .map(|d| {
                    let r = d.decoder.read_stereo_frames(&mut self.buf_primary[..total_frames * 2]);
                    d.position_frames += r as u64;
                    r
                })
                .unwrap_or(0);

            let o_read = self
                .outgoing
                .as_mut()
                .map(|d| {
                    let r = d.decoder.read_stereo_frames(&mut self.buf_outgoing[..total_frames * 2]);
                    d.position_frames += r as u64;
                    r
                })
                .unwrap_or(0);

            let sr = self.sample_rate as f32;
            let mut fade_done = false;

            if let Some(cf) = &mut self.crossfade {
                if cf.dj_mode {
                    let t_block = cf.progress();
                    let lpf_hz = exp_sweep_hz(18_000.0, 250.0, t_block);
                    let hpf_hz = exp_sweep_hz(3_000.0, 30.0, t_block);
                    cf.out_lpf.set_lowpass(sr, lpf_hz);
                    cf.in_hpf.set_highpass(sr, hpf_hz);
                }

                for f in 0..total_frames {
                    let t = cf.progress();
                    let (g_out, g_in) = equal_power_gains(t);

                    let mut in_l = if f < p_read { self.buf_primary[f * 2] * p_lvl } else { 0.0 };
                    let mut in_r = if f < p_read { self.buf_primary[f * 2 + 1] * p_lvl } else { 0.0 };

                    let mut out_l = if f < o_read { self.buf_outgoing[f * 2] * o_lvl } else { 0.0 };
                    let mut out_r = if f < o_read { self.buf_outgoing[f * 2 + 1] * o_lvl } else { 0.0 };

                    if cf.dj_mode {
                        let (fl, fr) = cf.out_lpf.process_frame(out_l, out_r);
                        out_l = fl;
                        out_r = fr;
                        let (il, ir) = cf.in_hpf.process_frame(in_l, in_r);
                        in_l = il;
                        in_r = ir;
                    }

                    let mix_l = soft_limit((out_l * g_out + in_l * g_in) * master_gain);
                    let mix_r = soft_limit((out_r * g_out + in_r * g_in) * master_gain);
                    out[f * 2] = mix_l;
                    out[f * 2 + 1] = mix_r;

                    cf.elapsed_frames += 1;
                }

                let outgoing_eof = self
                    .outgoing
                    .as_ref()
                    .map(|d| d.decoder.is_eof())
                    .unwrap_or(true);
                if cf.is_complete() || outgoing_eof {
                    fade_done = true;
                }
            }

            if fade_done {
                self.outgoing = None;
                self.crossfade = None;
            }

            return event;
        }

        // Case 2: Normal single-deck playback with true 0-sample gapless handoff
        let mut frames_written = 0usize;
        while frames_written < total_frames {
            let remaining_slice = &mut out[frames_written * 2..];
            let Some(primary) = &mut self.primary else {
                break;
            };
            let lvl = if self.volume_leveling {
                primary.leveling_gain
            } else {
                1.0
            };
            let read = primary.decoder.read_stereo_frames(remaining_slice);
            for s in remaining_slice.iter_mut().take(read * 2) {
                *s = soft_limit(*s * lvl * master_gain);
            }
            primary.position_frames += read as u64;
            frames_written += read;

            if primary.decoder.is_eof() {
                if self.gapless && !self.crossfade_enabled && self.standby.is_some() {
                    // Seamless 0-sample gapless switch to standby deck!
                    self.primary = self.standby.take();
                    event = Some(MixerEvent::AutoAdvancedToStandby);
                    continue;
                } else {
                    self.is_playing = false;
                    event = Some(MixerEvent::TrackEnded);
                    break;
                }
            } else if read == 0 {
                break;
            }
        }

        event
    }
}
