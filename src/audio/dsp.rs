use std::f32::consts::{FRAC_PI_2, PI};
use std::path::Path;

use crate::audio::decoder::AudioDecoderStream;

/// Equal-power crossfade gains `(outgoing_gain, incoming_gain)` for progress `t` in `[0.0, 1.0]`.
/// Preserves constant perceived energy: `out^2 + in^2 == 1.0`.
pub fn equal_power_gains(t: f32) -> (f32, f32) {
    let clamped = t.clamp(0.0, 1.0);
    let angle = clamped * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

/// Exponential frequency sweep between `start_hz` and `end_hz` for `t` in `[0.0, 1.0]`.
pub fn exp_sweep_hz(start_hz: f32, end_hz: f32, t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    start_hz * (end_hz / start_hz).powf(clamped)
}

/// Soft limiter to prevent harsh digital clipping when two decks overlap.
#[inline]
pub fn soft_limit(sample: f32) -> f32 {
    if sample.abs() <= 0.95 {
        sample
    } else {
        sample.signum() * (0.95 + 0.05 * ((sample.abs() - 0.95) / 0.05).tanh())
    }
}

/// Stereo 2nd-order Butterworth Biquad filter (Direct Form II Transposed).
/// Used by DJ Mode for smooth Low-Pass (outgoing) and High-Pass (incoming) sweeps.
#[derive(Clone, Debug)]
pub struct StereoBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl StereoBiquad {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    /// Configures coefficients as a 2nd-order Butterworth Low-Pass filter at `cutoff_hz`.
    pub fn set_lowpass(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let nyquist = (sample_rate * 0.45).max(100.0);
        let freq = cutoff_hz.clamp(25.0, nyquist);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / std::f32::consts::SQRT_2;

        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    /// Configures coefficients as a 2nd-order Butterworth High-Pass filter at `cutoff_hz`.
    pub fn set_highpass(&mut self, sample_rate: f32, cutoff_hz: f32) {
        let nyquist = (sample_rate * 0.45).max(100.0);
        let freq = cutoff_hz.clamp(20.0, nyquist);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / std::f32::consts::SQRT_2;

        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    pub fn process_frame(&mut self, l: f32, r: f32) -> (f32, f32) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * out_l + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * out_l;

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * out_r + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * out_r;

        (out_l, out_r)
    }
}

/// Target RMS loudness in dBFS for volume leveling.
pub const TARGET_LOUDNESS_DB: f32 = -14.0;

/// Converts measured track RMS loudness (in dBFS) into a linear gain multiplier,
/// clamped safely to `[-12 dB, +9 dB]`.
pub fn leveling_gain_from_db(measured_db: f32) -> f32 {
    if !measured_db.is_finite() || measured_db < -60.0 {
        return 1.0;
    }
    let delta_db = (TARGET_LOUDNESS_DB - measured_db).clamp(-12.0, 9.0);
    10.0_f32.powf(delta_db / 20.0)
}

/// Measures a track's RMS loudness in dBFS by sampling up to ~15 seconds of audio.
pub fn measure_track_loudness_db(path: &Path) -> Option<f32> {
    let mut dec = AudioDecoderStream::open(path, 22_050).ok()?;
    let mut buf = vec![0.0f32; 4096];
    let mut sum_sq: f64 = 0.0;
    let mut count: u64 = 0;
    let max_samples: u64 = 22_050 * 2 * 15; // up to 15 seconds stereo

    while count < max_samples {
        let frames = dec.read_stereo_frames(&mut buf);
        if frames == 0 {
            break;
        }
        for &s in &buf[..frames * 2] {
            sum_sq += (s as f64) * (s as f64);
        }
        count += (frames * 2) as u64;
    }

    if count == 0 || sum_sq <= 1e-12 {
        return None;
    }

    let rms = (sum_sq / count as f64).sqrt();
    let db = 20.0 * rms.log10();
    Some(db as f32)
}
