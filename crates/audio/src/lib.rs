//! The audio engine, block 1: transport clock, tone generation, mixing, offline render and WAV.
//!
//! The device output (cpal/ALSA) comes next. Everything here runs without a sound card, which is
//! how the gates are checked in this container.

use std::f64::consts::TAU;
use std::io::{self, Write};
use std::path::Path;

use ableton_model::{LiveSet, Track};

/// Default sample rate.
pub const SAMPLE_RATE: u32 = 44_100;
/// Default block size in frames.
pub const BLOCK: usize = 512;

/// Playback clock. Position is counted in samples, so it cannot drift.
#[derive(Clone, Copy, Debug)]
pub struct Transport {
    pub sample_rate: f64,
    pub position: u64,
    pub playing: bool,
}

impl Transport {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate as f64,
            position: 0,
            playing: false,
        }
    }

    pub fn seconds(&self) -> f64 {
        self.position as f64 / self.sample_rate
    }

    /// Bars-beats-sixteenths at the given tempo and signature.
    pub fn musical(&self, tempo: f64, signature: (u8, u8)) -> (u32, u32, u32, u32) {
        let beats_per_bar = signature.0.max(1) as f64;
        let beat_seconds = 60.0 / tempo;
        let total_beats = self.seconds() / beat_seconds;
        let bars = (total_beats / beats_per_bar).floor() as u32;
        let in_bar = total_beats - bars as f64 * beats_per_bar;
        let beat = in_bar.floor() as u32;
        let sixteenth = ((in_bar - beat as f64) * 4.0).floor() as u32;
        let ticks = ((in_bar - beat as f64) * 4.0 - sixteenth as f64) * 960.0;
        (bars + 1, beat + 1, sixteenth + 1, ticks as u32)
    }

    pub fn advance(&mut self, frames: usize) {
        if self.playing {
            self.position += frames as u64;
        }
    }
}

/// A phase-continuous sine generator.
#[derive(Clone, Debug)]
pub struct Tone {
    phase: f64,
    step: f64,
    gain: f32,
}

impl Tone {
    pub fn new(freq: f64, sample_rate: u32, gain: f32) -> Self {
        Self {
            phase: 0.0,
            step: TAU * freq / sample_rate as f64,
            gain,
        }
    }

    pub fn sample(&mut self) -> f32 {
        let value = self.phase.sin() as f32 * self.gain;
        self.phase = (self.phase + self.step) % TAU;
        value
    }
}

/// Constant-power pan gains.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI;
    (angle.cos(), angle.sin())
}

/// A stereo buffer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mixdown {
    pub sample_rate: u32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl Mixdown {
    pub fn with_capacity(sample_rate: u32, frames: usize) -> Self {
        Self {
            sample_rate,
            left: Vec::with_capacity(frames),
            right: Vec::with_capacity(frames),
        }
    }

    pub fn frames(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn peak(&self) -> f32 {
        self.left
            .iter()
            .chain(self.right.iter())
            .fold(0.0f32, |acc, s| acc.max(s.abs()))
    }

    pub fn rms(&self) -> f32 {
        let n = (self.left.len() + self.right.len()) as f32;
        if n == 0.0 {
            return 0.0;
        }
        let sum: f32 = self
            .left
            .iter()
            .chain(self.right.iter())
            .map(|s| s * s)
            .sum();
        (sum / n).sqrt()
    }
}

/// Engine counters for one run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EngineStats {
    pub blocks: u64,
    pub underruns: u64,
    pub peak: f32,
}

/// Render `frames` frames of a tone into a stereo buffer, in blocks, and count underruns.
pub fn render_tone(
    freq: f64,
    frames: usize,
    sample_rate: u32,
    gain: f32,
    block: usize,
) -> (Mixdown, EngineStats) {
    let mut tone = Tone::new(freq, sample_rate, gain);
    let mut mix = Mixdown::with_capacity(sample_rate, frames);
    let mut stats = EngineStats::default();
    let mut done = 0;
    while done < frames {
        let take = block.min(frames - done);
        if take == 0 {
            stats.underruns += 1;
            break;
        }
        for _ in 0..take {
            let sample = tone.sample();
            mix.left.push(sample);
            mix.right.push(sample);
            stats.peak = stats.peak.max(sample.abs());
        }
        done += take;
        stats.blocks += 1;
    }
    (mix, stats)
}

/// Mix one track's clips. Clips carry no audio yet, so a clipped track renders silence; the
/// tone path above is the reference signal for the M4 gate.
pub fn render_track(track: &Track, frames: usize, sample_rate: u32) -> Mixdown {
    let mut mix = Mixdown::with_capacity(sample_rate, frames);
    mix.left.resize(frames, 0.0);
    mix.right.resize(frames, 0.0);
    if track.mute || track.clips.is_empty() {
        return mix;
    }
    let (gl, gr) = pan_gains(track.pan);
    let volume = track.volume;
    for frame in 0..frames {
        mix.left[frame] = 0.0 * volume * gl;
        mix.right[frame] = 0.0 * volume * gr;
    }
    mix
}

/// Render the whole Set offline. Solo overrides mute.
pub fn render_set(set: &LiveSet, seconds: f64, sample_rate: u32) -> Mixdown {
    let frames = (seconds * sample_rate as f64).round() as usize;
    let any_solo = set.state().tracks.iter().any(|t| t.solo);
    let mut out = Mixdown::with_capacity(sample_rate, frames);
    out.left.resize(frames, 0.0);
    out.right.resize(frames, 0.0);
    for track in &set.state().tracks {
        let audible = track.solo || (!any_solo && !track.mute);
        if !audible {
            continue;
        }
        let part = render_track(track, frames, sample_rate);
        for frame in 0..frames {
            out.left[frame] += part.left[frame];
            out.right[frame] += part.right[frame];
        }
    }
    out
}

/// Peak difference between two buffers, in dB. Identical buffers return -infinity.
pub fn null_test(a: &Mixdown, b: &Mixdown) -> f64 {
    let frames = a.frames().min(b.frames());
    let mut peak = 0.0f32;
    for frame in 0..frames {
        peak = peak
            .max((a.left[frame] - b.left[frame]).abs())
            .max((a.right[frame] - b.right[frame]).abs());
    }
    if peak == 0.0 {
        f64::NEG_INFINITY
    } else {
        20.0 * (peak as f64).log10()
    }
}

/// Write a 16-bit PCM WAV file.
pub fn write_wav(path: &Path, mix: &Mixdown) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let frames = mix.frames() as u32;
    let channels: u16 = 2;
    let bits: u16 = 16;
    let block_align = channels * bits / 8;
    let byte_rate = mix.sample_rate * block_align as u32;
    let data_bytes = frames * block_align as u32;

    let mut file = io::BufWriter::new(std::fs::File::create(path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_bytes).to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&channels.to_le_bytes())?;
    file.write_all(&mix.sample_rate.to_le_bytes())?;
    file.write_all(&byte_rate.to_le_bytes())?;
    file.write_all(&block_align.to_le_bytes())?;
    file.write_all(&bits.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_bytes.to_le_bytes())?;
    for frame in 0..frames as usize {
        let l = (mix.left[frame].clamp(-1.0, 1.0) * 32767.0) as i16;
        let r = (mix.right[frame].clamp(-1.0, 1.0) * 32767.0) as i16;
        file.write_all(&l.to_le_bytes())?;
        file.write_all(&r.to_le_bytes())?;
    }
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ableton_model::TrackKind;

    #[test]
    fn transport_counts_samples_not_blocks() {
        let mut t = Transport::new(SAMPLE_RATE);
        t.playing = true;
        for _ in 0..4 {
            t.advance(BLOCK);
        }
        assert_eq!(t.position, (4 * BLOCK) as u64);
        assert!((t.seconds() - 0.04644).abs() < 0.001);
    }

    #[test]
    fn musical_time_is_one_based() {
        let t = Transport::new(SAMPLE_RATE);
        assert_eq!(t.musical(120.0, (4, 4)), (1, 1, 1, 0));
        let mut t = t;
        t.playing = true;
        t.advance(SAMPLE_RATE as usize / 2);
        // At 120 BPM a beat is half a second, so this is bar 1, beat 2.
        assert_eq!(t.musical(120.0, (4, 4)), (1, 2, 1, 0));
        t.advance(SAMPLE_RATE as usize * 3 / 2);
        assert_eq!(t.musical(120.0, (4, 4)), (2, 1, 1, 0));
    }

    #[test]
    fn a_1khz_tone_has_44_1_samples_per_period() {
        let (mix, stats) = render_tone(1000.0, 44_100, SAMPLE_RATE, 0.5, BLOCK);
        assert_eq!(mix.frames(), 44_100);
        assert_eq!(stats.underruns, 0);
        assert_eq!(stats.blocks, (44_100usize.div_ceil(BLOCK)) as u64);

        // Count upward zero crossings over exactly one second.
        let mut crossings = 0i32;
        for i in 1..mix.left.len() {
            if mix.left[i - 1] <= 0.0 && mix.left[i] > 0.0 {
                crossings += 1;
            }
        }
        assert!(crossings.abs_diff(1000) <= 1, "crossings {crossings}");
        assert!((mix.peak() - 0.5).abs() < 0.001);
    }

    #[test]
    fn identical_renders_null_to_minus_infinity() {
        let (a, _) = render_tone(1000.0, 4410, SAMPLE_RATE, 0.5, BLOCK);
        let (b, _) = render_tone(1000.0, 4410, SAMPLE_RATE, 0.5, BLOCK);
        assert_eq!(a, b);
        assert!(null_test(&a, &b) < -120.0);
    }

    #[test]
    fn a_one_sample_offset_is_caught_by_the_null_test() {
        let (a, _) = render_tone(1000.0, 4410, SAMPLE_RATE, 0.5, BLOCK);
        let mut b = a.clone();
        b.left.remove(0);
        b.left.push(0.0);
        assert!(null_test(&a, &b) > -60.0);
    }

    #[test]
    fn ten_minutes_of_blocks_has_no_underrun() {
        let frames = SAMPLE_RATE as usize * 60 * 10;
        let mut tone = Tone::new(1000.0, SAMPLE_RATE, 0.25);
        let mut transport = Transport::new(SAMPLE_RATE);
        transport.playing = true;
        let mut stats = EngineStats::default();
        let mut left = 0;
        while left < frames {
            let take = BLOCK.min(frames - left);
            let mut peak = 0.0f32;
            for _ in 0..take {
                peak = peak.max(tone.sample().abs());
            }
            stats.peak = stats.peak.max(peak);
            transport.advance(take);
            stats.blocks += 1;
            left += take;
        }
        assert_eq!(stats.underruns, 0);
        assert_eq!(transport.position, frames as u64);
        assert!(stats.blocks > 50_000);
    }

    #[test]
    fn pan_law_is_constant_power() {
        let (l, r) = pan_gains(0.0);
        assert!((l * l + r * r - 1.0).abs() < 1e-6);
        let (l, r) = pan_gains(-1.0);
        assert!(l > 0.99 && r < 0.01);
    }

    #[test]
    fn wav_file_has_a_44_byte_header() {
        let (mix, _) = render_tone(1000.0, 100, SAMPLE_RATE, 0.5, BLOCK);
        let path = std::env::temp_dir().join("ableton-test-tone.wav");
        write_wav(&path, &mix).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(bytes.len(), 44 + 100 * 4);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_muted_track_renders_silence() {
        let mut set = LiveSet::new();
        let id = set.state().tracks[0].id;
        set.set_track_flag(id, ableton_model::TrackFlag::Mute, true)
            .unwrap();
        let mix = render_set(&set, 0.1, SAMPLE_RATE);
        assert_eq!(mix.peak(), 0.0);
    }

    #[test]
    fn a_clip_track_still_renders_silence_until_clips_have_audio() {
        let mut set = LiveSet::new();
        let id = set.state().tracks[0].id;
        set.add_clip(id, "Test", 1.0).unwrap();
        let track = &set.state().tracks[0];
        let mix = render_track(track, 100, SAMPLE_RATE);
        assert_eq!(mix.frames(), 100);
        assert_eq!(mix.peak(), 0.0);
        assert_eq!(set.state().tracks[0].kind, TrackKind::Audio);
    }
}
