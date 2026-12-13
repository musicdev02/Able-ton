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

/// What the output stream plays: a rendered stereo buffer and a read head.
/// The output callback pulls from it; the UI loads, seeks and stops it.
#[derive(Debug, Default)]
pub struct Player {
    left: Vec<f32>,
    right: Vec<f32>,
    position: usize,
    playing: bool,
    /// The Arrangement loop brace in frames, `[start, end)`: the read head wraps there.
    loop_range: Option<(usize, usize)>,
}

impl Player {
    /// Follow the loop brace: when the read head reaches `end` it returns to `start`.
    /// `None`, or an empty range, plays straight through.
    pub fn set_loop(&mut self, range: Option<(usize, usize)>) {
        self.loop_range = range.filter(|(start, end)| end > start);
    }

    /// Replace the buffer and start playing from `position` frames.
    pub fn load(&mut self, left: Vec<f32>, right: Vec<f32>, position: usize) {
        self.left = left;
        self.right = right;
        self.position = position;
        self.playing = true;
    }

    pub fn stop(&mut self) {
        self.playing = false;
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn position(&self) -> usize {
        self.position
    }

    /// Fill interleaved `out` with `channels` channels. Channel 0 gets left,
    /// channel 1 right, further channels the mono mix. Past the end of the
    /// buffer, or when stopped, the output is silence.
    pub fn fill(&mut self, out: &mut [f32], channels: usize) {
        if channels == 0 {
            return;
        }
        let len = self.left.len().min(self.right.len());
        for frame in out.chunks_mut(channels) {
            let (l, r) = if self.playing && self.position < len {
                let pair = (self.left[self.position], self.right[self.position]);
                self.position += 1;
                if let Some((start, end)) = self.loop_range {
                    if self.position >= end && start < len {
                        self.position = start;
                    }
                }
                pair
            } else {
                (0.0, 0.0)
            };
            for (ch, sample) in frame.iter_mut().enumerate() {
                *sample = match ch {
                    0 => l,
                    1 => r,
                    _ => 0.5 * (l + r),
                };
            }
        }
        if self.position >= len {
            self.playing = false;
        }
    }
}

/// What the output callback does with one block. Returns false when the
/// block could not be served from the player (lock busy: silence instead).
pub fn fill_shared(player: &Mutex<Player>, out: &mut [f32], channels: usize) -> bool {
    match player.try_lock() {
        Ok(mut guard) => {
            guard.fill(out, channels);
            true
        }
        // The UI holds the lock for a moment while loading: play silence for this block.
        Err(_) => {
            out.fill(0.0);
            false
        }
    }
}

/// Result of [`stream_check`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreamReport {
    pub blocks: u64,
    /// Blocks served late (after their deadline) or not served from the player.
    pub underruns: u64,
    /// Worst lateness past a block's own deadline, buffered or not.
    pub worst_late_ms: f64,
}

/// Play `left`/`right` through a [`Player`] in real time, `block` frames per
/// callback at `sample_rate`, the way the output stream does, while another
/// thread locks the player every 16 ms like the UI. A device buffer of
/// `buffer_blocks` blocks is modelled: a block is an underrun when it is not
/// served from the player, or served later than its deadline plus that
/// buffer. This paces against the wall clock; it needs no sound card.
pub fn stream_check(
    left: Vec<f32>,
    right: Vec<f32>,
    sample_rate: u32,
    block: usize,
    buffer_blocks: u32,
) -> StreamReport {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};
    let player = Arc::new(Mutex::new(Player::default()));
    if let Ok(mut guard) = player.lock() {
        guard.load(left, right, 0);
    }
    let done = Arc::new(AtomicBool::new(false));
    let ui = {
        let (player, done) = (player.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Ok(guard) = player.lock() {
                    let _ = guard.position();
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        })
    };
    let block = block.max(1);
    let period = Duration::from_secs_f64(block as f64 / sample_rate.max(1) as f64);
    let mut out = vec![0.0f32; block * 2];
    let mut report = StreamReport::default();
    let start = Instant::now();
    loop {
        let playing = player.lock().map(|g| g.is_playing()).unwrap_or(false);
        if !playing {
            break;
        }
        let deadline = start + period * (report.blocks as u32 + 1);
        let served = fill_shared(&player, &mut out, 2);
        let now = Instant::now();
        let late = now.saturating_duration_since(deadline);
        report.blocks += 1;
        report.worst_late_ms = report.worst_late_ms.max(late.as_secs_f64() * 1000.0);
        if !served || late > period * buffer_blocks {
            report.underruns += 1;
        }
        if let Some(wait) = deadline.checked_duration_since(now) {
            // Wake a little early, as a device callback would be ahead of its deadline.
            std::thread::sleep(wait.saturating_sub(period / 2));
        }
    }
    done.store(true, Ordering::Relaxed);
    let _ = ui.join();
    report
}

/// A running output stream that plays whatever its [`Player`] holds
/// (silence until something is loaded). The handle keeps the stream alive.
pub struct Output {
    _stream: cpal::Stream,
    pub player: Arc<Mutex<Player>>,
    pub info: DeviceInfo,
}

impl Output {
    /// Open the default output and start the stream.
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
        let ch = channels as usize;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let player = Arc::new(Mutex::new(Player::default()));
        let err = |err: cpal::StreamError| eprintln!("audio: stream error: {err}");
        let stream = match format {
            cpal::SampleFormat::F32 => {
                let player = player.clone();
                device.build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        fill_shared(&player, data, ch);
                    },
                    err,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let player = player.clone();
                let mut scratch = Vec::new();
                device.build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        scratch.resize(data.len(), 0.0);
                        fill_shared(&player, &mut scratch, ch);
                        for (d, s) in data.iter_mut().zip(&scratch) {
                            *d = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                        }
                    },
                    err,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let player = player.clone();
                let mut scratch = Vec::new();
                device.build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        scratch.resize(data.len(), 0.0);
                        fill_shared(&player, &mut scratch, ch);
                        for (d, s) in data.iter_mut().zip(&scratch) {
                            *d = ((s.clamp(-1.0, 1.0) + 1.0) * 32767.5) as u16;
                        }
                    },
                    err,
                    None,
                )
            }
            other => return Err(format!("unsupported sample format: {other:?}")),
        }
        .map_err(|err| format!("cannot open the output stream: {err}"))?;
        stream
            .play()
            .map_err(|err| format!("cannot start the output stream: {err}"))?;
        Ok(Self {
            _stream: stream,
            player,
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
    fn player_wraps_at_the_loop_brace() {
        let mut player = Player::default();
        let ramp: Vec<f32> = (0..10).map(|i| i as f32).collect();
        player.load(ramp.clone(), ramp, 0);
        player.set_loop(Some((2, 5)));
        let mut out = vec![0.0f32; 16];
        player.fill(&mut out, 2);
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        assert_eq!(left, [0.0, 1.0, 2.0, 3.0, 4.0, 2.0, 3.0, 4.0]);
        assert!(player.is_playing());
        player.set_loop(None);
        let mut out = vec![0.0f32; 16];
        player.fill(&mut out, 2);
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        assert_eq!(left, [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
    }

    #[test]
    fn player_plays_the_buffer_then_falls_silent() {
        let mut player = Player::default();
        let mut out = [1.0f32; 6];
        player.fill(&mut out, 3);
        assert!(out.iter().all(|s| *s == 0.0), "stopped player is silent");
        player.load(vec![0.1, 0.2, 0.3], vec![-0.1, -0.2, -0.3], 1);
        let mut out = [0.0f32; 9];
        player.fill(&mut out, 3);
        // Starts at the seek position; third channel is the mono mix; past the end is silence.
        assert_eq!(&out[..3], &[0.2, -0.2, 0.0]);
        assert_eq!(&out[3..6], &[0.3, -0.3, 0.0]);
        assert!(out[6..].iter().all(|s| *s == 0.0));
        assert!(!player.is_playing());
    }

    #[test]
    fn stream_check_plays_a_short_buffer_without_underruns() {
        let tone: Vec<f32> = (0..4410).map(|i| (i as f32 * 0.06).sin() * 0.5).collect();
        let report = stream_check(tone.clone(), tone, 44_100, 512, 2);
        // 0.1 s in 512-frame blocks: every block served.
        assert!(report.blocks >= 8);
        assert_eq!(report.underruns, 0, "{report:?}");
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
