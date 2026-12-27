use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputBackend {
    Cpal(String),
    VirtualSink,
}

/// Manages real-time stereo f32 audio output via `cpal`, with an automatic
/// software virtual-sink fallback for headless environments without a sound card.
pub struct AudioOutput {
    sample_rate: u32,
    backend: OutputBackend,
    _cpal_stream: Option<Stream>,
    virtual_stop: Option<Arc<AtomicBool>>,
    virtual_thread: Option<JoinHandle<()>>,
}

impl AudioOutput {
    fn start_virtual<F>(mut render_stereo: F) -> Self
    where
        F: FnMut(&mut [f32]) + Send + 'static,
    {
        // Headless fallback: run a steady 48 kHz software sink so decoding, timing,
        // seeking, and playback state work identically even with no audio hardware.
        let sample_rate = 48_000;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);

        let handle = thread::Builder::new()
            .name("ember-virtual-audio".to_string())
            .spawn(move || {
                // 20 ms stereo frames (960 frames * 2 channels = 1920 samples)
                let frames_per_tick = (sample_rate / 50) as usize;
                let mut buf = vec![0.0f32; frames_per_tick * 2];
                while !stop_flag.load(Ordering::Relaxed) {
                    buf.fill(0.0);
                    render_stereo(&mut buf);
                    thread::sleep(Duration::from_millis(20));
                }
            })
            .ok();

        Self {
            sample_rate,
            backend: OutputBackend::VirtualSink,
            _cpal_stream: None,
            virtual_stop: Some(stop),
            virtual_thread: handle,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn backend(&self) -> &OutputBackend {
        &self.backend
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        if let Some(stop) = &self.virtual_stop {
            stop.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.virtual_thread.take() {
            let _ = handle.join();
        }
    }
}

/// Starts cpal if a working audio output device exists, otherwise falls back to VirtualSink.
pub fn start_virtual_output<Factory, F>(mut factory: Factory) -> AudioOutput
where
    Factory: FnMut(u32) -> F,
    F: FnMut(&mut [f32]) + Send + 'static,
{
    let sample_rate = 48_000;
    let mut render = factory(sample_rate);
    AudioOutput::start_virtual(move |buf| render(buf))
}

pub fn start_audio_output<Factory, F>(mut factory: Factory) -> AudioOutput
where
    Factory: FnMut(u32) -> F,
    F: FnMut(&mut [f32]) + Send + 'static,
{
    let host = cpal::default_host();
    if let Some(device) = host.default_output_device() {
        let device_name = device
            .name()
            .unwrap_or_else(|_| "Default Audio Output".to_string());

        if let Ok(supported) = device.default_output_config() {
            let sample_rate = supported.sample_rate().0;
            let channels = supported.channels() as usize;
            let sample_format = supported.sample_format();
            let config: StreamConfig = supported.into();

            let mut render = factory(sample_rate);
            let err_fn = |err| {
                eprintln!("Ember audio stream error: {err}");
            };

            let stream_res = match sample_format {
                SampleFormat::F32 => device.build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        fill_output_f32(data, channels, &mut render);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => device.build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        let frames = data.len() / channels.max(1);
                        let mut stereo = vec![0.0f32; frames * 2];
                        render(&mut stereo);
                        for f in 0..frames {
                            let l = (stereo[f * 2].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            let r = (stereo[f * 2 + 1].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            for c in 0..channels {
                                data[f * channels + c] = if c == 0 { l } else { r };
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => device.build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        let frames = data.len() / channels.max(1);
                        let mut stereo = vec![0.0f32; frames * 2];
                        render(&mut stereo);
                        for f in 0..frames {
                            let l = ((stereo[f * 2].clamp(-1.0, 1.0) * 0.5 + 0.5)
                                * u16::MAX as f32) as u16;
                            let r = ((stereo[f * 2 + 1].clamp(-1.0, 1.0) * 0.5 + 0.5)
                                * u16::MAX as f32) as u16;
                            for c in 0..channels {
                                data[f * channels + c] = if c == 0 { l } else { r };
                            }
                        }
                    },
                    err_fn,
                    None,
                ),
                _ => Err(cpal::BuildStreamError::StreamConfigNotSupported),
            };

            if let Ok(stream) = stream_res {
                if stream.play().is_ok() {
                    return AudioOutput {
                        sample_rate,
                        backend: OutputBackend::Cpal(device_name),
                        _cpal_stream: Some(stream),
                        virtual_stop: None,
                        virtual_thread: None,
                    };
                }
            }
        }
    }

    let sample_rate = 48_000;
    let mut render = factory(sample_rate);
    AudioOutput::start_virtual(move |buf| render(buf))
}

fn fill_output_f32<F: FnMut(&mut [f32])>(data: &mut [f32], channels: usize, render: &mut F) {
    if channels == 2 {
        render(data);
        return;
    }
    let ch = channels.max(1);
    let frames = data.len() / ch;
    let mut stereo = vec![0.0f32; frames * 2];
    render(&mut stereo);
    for f in 0..frames {
        let l = stereo[f * 2];
        let r = stereo[f * 2 + 1];
        if ch == 1 {
            data[f] = (l + r) * 0.5;
        } else {
            data[f * ch] = l;
            data[f * ch + 1] = r;
            for c in 2..ch {
                data[f * ch + c] = 0.0;
            }
        }
    }
}
