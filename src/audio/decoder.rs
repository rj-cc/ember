use std::collections::VecDeque;
use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration as SymDuration, Time, TimeBase};
use symphonia_opus::OpusDecoder;

/// Streaming audio decoder built on Symphonia 0.6 + pure-Rust symphonia-opus.
///
/// Decodes packets incrementally into stereo f32 PCM resampled to `output_sample_rate`.
pub struct AudioDecoderStream {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    source_sample_rate: u32,
    output_sample_rate: u32,
    channels: usize,
    time_base: Option<TimeBase>,
    duration_secs: f64,
    /// Interleaved stereo f32 frames at `output_sample_rate`.
    pcm_queue: VecDeque<f32>,
    /// Reusable scratch buffer for decoded source samples.
    scratch: Vec<f32>,
    eof: bool,
}

impl AudioDecoderStream {
    pub fn open(path: &Path, output_sample_rate: u32) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("Failed to open '{}': {e}", path.display()))?;

        let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let format_opts = FormatOptions::default();

        let format = symphonia::default::get_probe()
            .probe(&hint, mss, format_opts, MetadataOptions::default())
            .map_err(|e| format!("Unsupported or unreadable audio file '{}': {e}", path.display()))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| format!("No playable audio track found in '{}'", path.display()))?;

        let track_id = track.id;
        let time_base = track.time_base;

        let audio_params = match track.codec_params.as_ref() {
            Some(CodecParameters::Audio(params)) => params.clone(),
            _ => return Err("Audio track has no audio codec parameters".to_string()),
        };

        let source_sample_rate = audio_params.sample_rate.unwrap_or(44_100);
        let channels = audio_params
            .channels
            .as_ref()
            .map(|c| c.count())
            .unwrap_or(2)
            .max(1);

        let duration_secs = compute_duration_secs(
            track.num_frames,
            track.duration,
            time_base,
            source_sample_rate,
        );

        let mut registry = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut registry);
        registry.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);

        let decoder = registry
            .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
            .map_err(|e| format!("Failed to initialize audio decoder: {e}"))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            source_sample_rate,
            output_sample_rate: output_sample_rate.max(8_000),
            channels,
            time_base,
            duration_secs,
            pcm_queue: VecDeque::with_capacity(output_sample_rate as usize * 2),
            scratch: Vec::new(),
            eof: false,
        })
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration_secs
    }

    pub fn source_sample_rate(&self) -> u32 {
        self.source_sample_rate
    }

    pub fn output_sample_rate(&self) -> u32 {
        self.output_sample_rate
    }

    pub fn is_eof(&self) -> bool {
        self.eof && self.pcm_queue.is_empty()
    }

    /// Seeks to `target_secs` and returns the actual landed timestamp in seconds.
    pub fn seek(&mut self, target_secs: f64) -> Result<f64, String> {
        let clamped = if self.duration_secs > 0.0 {
            target_secs.clamp(0.0, self.duration_secs)
        } else {
            target_secs.max(0.0)
        };

        let time = Time::from_nanos((clamped * 1_000_000_000.0) as i64);
        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| format!("Seek failed: {e}"))?;

        self.decoder.reset();
        self.pcm_queue.clear();
        self.eof = false;

        let actual_secs = self
            .time_base
            .and_then(|tb| tb.calc_time(seeked.actual_ts))
            .map(|t| t.as_secs_f64())
            .unwrap_or(clamped);

        Ok(actual_secs)
    }

    /// Fills `out` with interleaved stereo f32 samples at `output_sample_rate`.
    /// Returns the number of stereo frames written (each frame = 2 samples: L, R).
    pub fn read_stereo_frames(&mut self, out: &mut [f32]) -> usize {
        let max_samples = (out.len() / 2) * 2;
        if max_samples == 0 {
            return 0;
        }

        while self.pcm_queue.len() < max_samples && !self.eof {
            if !self.decode_next_packet() {
                break;
            }
        }

        let to_copy = self.pcm_queue.len().min(max_samples);
        let aligned = (to_copy / 2) * 2;
        for sample in out.iter_mut().take(aligned) {
            *sample = self.pcm_queue.pop_front().unwrap_or(0.0);
        }

        aligned / 2
    }

    fn decode_next_packet(&mut self) -> bool {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(pkt)) => pkt,
                Ok(None) => {
                    self.eof = true;
                    return false;
                }
                Err(SymphoniaError::IoError(ref err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    self.eof = true;
                    return false;
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(_) => {
                    self.eof = true;
                    return false;
                }
            };

            if packet.track_id != self.track_id {
                continue;
            }

            let decoded = match self.decoder.decode(&packet) {
                Ok(buf) => buf,
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(_) => {
                    self.eof = true;
                    return false;
                }
            };

            let frames = decoded.frames();
            if frames == 0 {
                continue;
            }

            let spec = decoded.spec();
            let ch = spec.channels().count().max(1);
            let src_rate = spec.rate();
            self.channels = ch;
            if src_rate > 0 {
                self.source_sample_rate = src_rate;
            }

            let needed = frames * ch;
            if self.scratch.len() < needed {
                self.scratch.resize(needed, 0.0);
            }
            decoded.copy_to_slice_interleaved::<f32, _>(&mut self.scratch[..needed]);

            // Downmix/upmix to stereo interleaved f32.
            let mut stereo = Vec::with_capacity(frames * 2);
            for f in 0..frames {
                let base = f * ch;
                let (l, r) = match ch {
                    1 => {
                        let m = self.scratch[base];
                        (m, m)
                    }
                    _ => (self.scratch[base], self.scratch[base + 1]),
                };
                stereo.push(l);
                stereo.push(r);
            }

            // Linear resample if source sample rate differs from output sample rate.
            if self.source_sample_rate == self.output_sample_rate {
                self.pcm_queue.extend(stereo);
            } else {
                resample_stereo_linear(
                    &stereo,
                    self.source_sample_rate,
                    self.output_sample_rate,
                    &mut self.pcm_queue,
                );
            }

            return true;
        }
    }
}

fn compute_duration_secs(
    num_frames: Option<u64>,
    duration: Option<SymDuration>,
    time_base: Option<TimeBase>,
    sample_rate: u32,
) -> f64 {
    if let (Some(dur), Some(tb)) = (duration, time_base) {
        if let Some(t) = tb.calc_duration(dur) {
            return t.as_secs_f64();
        }
    }
    if let (Some(frames), true) = (num_frames, sample_rate > 0) {
        return frames as f64 / sample_rate as f64;
    }
    0.0
}

fn resample_stereo_linear(
    src: &[f32],
    src_rate: u32,
    dst_rate: u32,
    dst: &mut VecDeque<f32>,
) {
    let src_frames = src.len() / 2;
    if src_frames == 0 {
        return;
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let dst_frames = ((src_frames as f64) / ratio).round().max(1.0) as usize;

    for i in 0..dst_frames {
        let pos = i as f64 * ratio;
        let idx = (pos.floor() as usize).min(src_frames - 1);
        let next_idx = (idx + 1).min(src_frames - 1);
        let frac = (pos - idx as f64) as f32;

        let l0 = src[idx * 2];
        let r0 = src[idx * 2 + 1];
        let l1 = src[next_idx * 2];
        let r1 = src[next_idx * 2 + 1];

        dst.push_back(l0 + (l1 - l0) * frac);
        dst.push_back(r0 + (r1 - r0) * frac);
    }
}
