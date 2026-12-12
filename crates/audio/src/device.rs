//! Sound card output and input through cpal.
//!
//! A container or a server often has no sound card. Every call here returns a `Result`, so the
//! app can show "no audio device" instead of failing to start. Live input is
//! captured into a bounded mono ring buffer ([`LiveBuffer`]); the render
//! path falls back to a generated tone when no live input is supplied.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// What the default output can do.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Look at the default output device without opening a stream.
pub fn probe() -> Result<DeviceInfo, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let name = device
        .name()
        .unwrap_or_else(|_| "unnamed device".to_string());
    let config = device
        .default_output_config()
        .map_err(|err| format!("no output config: {err}"))?;
    Ok(DeviceInfo {
        name,
        sample_rate: config.sample_rate().0,
        channels: config.channels(),
    })
}

/// A running output stream that plays silence. The handle keeps the stream alive.
pub struct Output {
    _stream: cpal::Stream,
    pub info: DeviceInfo,
}

impl Output {
    /// Open the default output and start a silent stream.
    pub fn open() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default output device".to_string())?;
        let name = device
            .name()
            .unwrap_or_else(|_| "unnamed device".to_string());
        let supported = device
            .default_output_config()
            .map_err(|err| format!("no output config: {err}"))?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| data.fill(0.0),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| data.fill(0),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| data.fill(u16::MAX / 2),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            other => return Err(format!("unsupported sample format: {other:?}")),
        }
        .map_err(|err| format!("cannot open the output stream: {err}"))?;
        stream
            .play()
            .map_err(|err| format!("cannot start the output stream: {err}"))?;
        Ok(Self {
            _stream: stream,
            info: DeviceInfo {
                name,
                sample_rate,
                channels,
            },
        })
    }
}

/// Look at the default input device without opening a stream.
pub fn probe_input() -> Result<DeviceInfo, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "no default input device".to_string())?;
    let name = device
        .name()
        .unwrap_or_else(|_| "unnamed device".to_string());
    let config = device
        .default_input_config()
        .map_err(|err| format!("no input config: {err}"))?;
    Ok(DeviceInfo {
        name,
        sample_rate: config.sample_rate().0,
        channels: config.channels(),
    })
}

/// A bounded mono sample buffer fed by the input callback and drained by
/// the render path. Overflow drops the oldest samples; pulling past the
/// available count zero-pads (silence) so consumers always get `n` samples.
#[derive(Debug)]
pub struct LiveBuffer {
    samples: VecDeque<f32>,
    capacity: usize,
}

impl LiveBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity.max(1)),
            capacity: capacity.max(1),
        }
    }

    pub fn push_mono(&mut self, values: &[f32]) {
        for value in values {
            if self.samples.len() >= self.capacity {
                self.samples.pop_front();
            }
            self.samples.push_back(*value);
        }
    }

    /// Downmix interleaved device samples to mono by averaging channels.
    pub fn push_interleaved(&mut self, data: &[f32], channels: usize) {
        if channels == 0 {
            return;
        }
        let mut mono = Vec::with_capacity(data.len() / channels);
        for frame in data.chunks_exact(channels) {
            mono.push(frame.iter().sum::<f32>() / channels as f32);
        }
        self.push_mono(&mono);
    }

    pub fn pull(&mut self, n: usize) -> Vec<f32> {
        let mut out: Vec<f32> = self.samples.drain(..n.min(self.samples.len())).collect();
        out.resize(n, 0.0);
        out
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

/// A running input stream feeding a shared [`LiveBuffer`].
pub struct InputMonitor {
    _stream: cpal::Stream,
    buffer: Arc<Mutex<LiveBuffer>>,
    pub info: DeviceInfo,
}

impl InputMonitor {
    /// Open the default input device and start capturing into a bounded
    /// buffer (about two seconds at the device rate).
    pub fn open() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| "no default input device".to_string())?;
        let name = device
            .name()
            .unwrap_or_else(|_| "unnamed device".to_string());
        let supported = device
            .default_input_config()
            .map_err(|err| format!("no input config: {err}"))?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let capacity = (sample_rate as usize * 2).max(1024);
        let buffer = Arc::new(Mutex::new(LiveBuffer::new(capacity)));
        let err = |e: cpal::StreamError| eprintln!("audio: input stream error: {e}");
        let stream = match format {
            cpal::SampleFormat::F32 => {
                let buffer = buffer.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        if let Ok(mut guard) = buffer.lock() {
                            guard.push_interleaved(data, channels);
                        }
                    },
                    err,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let buffer = buffer.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        let mono: Vec<f32> = data.iter().map(|s| *s as f32 / 32768.0).collect();
                        if let Ok(mut guard) = buffer.lock() {
                            guard.push_interleaved(&mono, channels);
                        }
                    },
                    err,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let buffer = buffer.clone();
                device.build_input_stream(
                    &config,
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        let mono: Vec<f32> = data
                            .iter()
                            .map(|s| (*s as f32 - 32768.0) / 32768.0)
                            .collect();
                        if let Ok(mut guard) = buffer.lock() {
                            guard.push_interleaved(&mono, channels);
                        }
                    },
                    err,
                    None,
                )
            }
            other => return Err(format!("unsupported input sample format: {other:?}")),
        }
        .map_err(|e| format!("cannot open the input stream: {e}"))?;
        stream
            .play()
            .map_err(|e| format!("cannot start the input stream: {e}"))?;
        Ok(Self {
            _stream: stream,
            buffer,
            info: DeviceInfo {
                name,
                sample_rate,
                channels: channels as u16,
            },
        })
    }

    /// Drain up to `n` mono samples, zero-padded past what has arrived.
    pub fn pull(&self, n: usize) -> Vec<f32> {
        match self.buffer.lock() {
            Ok(mut guard) => guard.pull(n),
            Err(poisoned) => poisoned.into_inner().pull(n),
        }
    }

    pub fn buffered(&self) -> usize {
        match self.buffer.lock() {
            Ok(guard) => guard.len(),
            Err(poisoned) => poisoned.into_inner().len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_buffer_bounds_downmixes_and_pads() {
        let mut buf = LiveBuffer::new(4);
        buf.push_mono(&[1.0, 2.0, 3.0]);
        buf.push_interleaved(&[1.0, 3.0, 5.0, 7.0], 2);
        // Capacity 4 drops the oldest: mono downmix of pairs is [2, 6].
        assert_eq!(buf.len(), 4);
        assert_eq!(buf.pull(3), vec![2.0, 3.0, 2.0]);
        assert_eq!(buf.pull(3), vec![6.0, 0.0, 0.0]);
        assert!(buf.is_empty());
        buf.push_mono(&[9.0]);
        buf.clear();
        assert!(buf.is_empty());
    }

    #[test]
    fn probe_input_reports_a_device_or_a_reason() {
        match probe_input() {
            Ok(info) => {
                assert!(!info.name.is_empty());
                assert!(info.channels > 0);
                assert!(info.sample_rate >= 8_000);
            }
            Err(reason) => assert!(!reason.is_empty()),
        }
    }

    #[test]
    fn input_monitor_opens_or_explains_and_pulls() {
        match InputMonitor::open() {
            Ok(monitor) => {
                assert!(monitor.info.sample_rate >= 8_000);
                assert_eq!(monitor.pull(16).len(), 16);
            }
            Err(reason) => assert!(!reason.is_empty()),
        }
    }

    #[test]
    fn probe_reports_a_device_or_a_reason() {
        match probe() {
            Ok(info) => {
                assert!(!info.name.is_empty());
                assert!(info.channels > 0);
                assert!(info.sample_rate >= 8_000);
            }
            Err(reason) => assert!(!reason.is_empty()),
        }
    }
}
