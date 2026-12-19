//! The audio engine, block 1: transport clock, tone generation, mixing, offline render and WAV.
//!
//! The device output (cpal/ALSA) comes next. Everything here runs without a sound card, which is
//! how the gates are checked in this container.

use std::f64::consts::TAU;
use std::io::{self, Write};
use std::path::Path;

pub mod device;

use ableton_devices::Processor;
use ableton_model::{Clip, ClipKind, LiveSet, Track, TrackKind};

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

/// Keep only the punch range [punch_in, punch_out) in seconds; zero everything outside it.
pub fn apply_punch(mix: &mut Mixdown, punch_in: f64, punch_out: f64, sample_rate: u32) {
    if punch_out <= punch_in {
        return;
    }
    let sr = sample_rate as f64;
    let start = ((punch_in.max(0.0)) * sr).round() as usize;
    let end = ((punch_out.max(0.0)) * sr).round() as usize;
    for frame in 0..mix.frames() {
        if frame < start || frame >= end {
            mix.left[frame] = 0.0;
            mix.right[frame] = 0.0;
        }
    }
}

/// Loop-record helper: tile the source segment starting at `loop_start` seconds, `loop_length`
/// seconds long, `repeats` times. Recording stops at the end of the source segment.
pub fn loop_record(
    source: &Mixdown,
    loop_start: f64,
    loop_length: f64,
    repeats: usize,
    sample_rate: u32,
) -> Mixdown {
    let sr = sample_rate as f64;
    let start = ((loop_start.max(0.0)) * sr).round() as usize;
    let seg_len = ((loop_length.max(0.0)) * sr).round() as usize;
    let mut out = Mixdown::with_capacity(sample_rate, seg_len.saturating_mul(repeats));
    if seg_len == 0 || start >= source.frames() {
        return out;
    }
    for _ in 0..repeats {
        for i in 0..seg_len {
            let src = start + i;
            if src >= source.frames() {
                return out;
            }
            out.left.push(source.left[src]);
            out.right.push(source.right[src]);
        }
    }
    out
}

/// Read a WAV file. Supports 16-bit PCM and 32-bit float, mono or stereo.
pub fn read_wav(path: &Path) -> io::Result<Mixdown> {
    let bytes = std::fs::read(path)?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a WAV file"));
    }
    let mut fmt = (1u16, 1u16, 44_100u32, 16u16);
    let mut data: Option<&[u8]> = None;
    let mut i = 12;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let size =
            u32::from_le_bytes([bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]]) as usize;
        let body = bytes.get(i + 8..i + 8 + size).unwrap_or(&[]);
        match id {
            b"fmt " if body.len() >= 16 => {
                let format = u16::from_le_bytes([body[0], body[1]]);
                let channels = u16::from_le_bytes([body[2], body[3]]);
                let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                let bits = u16::from_le_bytes([body[14], body[15]]);
                fmt = (format, channels, rate, bits);
            }
            b"data" => data = Some(body),
            _ => {}
        }
        i += 8 + size + (size & 1);
    }
    let data = data.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no data chunk"))?;
    let (format, channels, rate, bits) = fmt;
    if channels == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "zero channels"));
    }
    let channels = channels as usize;
    let mut mix = Mixdown::with_capacity(rate, data.len() / (bits as usize / 8) / channels);
    let frame_bytes = (bits as usize / 8) * channels;
    if frame_bytes == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad bit depth"));
    }
    for frame in data.chunks_exact(frame_bytes) {
        let mut pair = [0.0f32; 2];
        for (channel, slot) in pair.iter_mut().enumerate().take(channels.min(2)) {
            let start = channel * (bits as usize / 8);
            *slot = match (format, bits) {
                (3, 32) => f32::from_le_bytes([
                    frame[start],
                    frame[start + 1],
                    frame[start + 2],
                    frame[start + 3],
                ]),
                (1, 16) => i16::from_le_bytes([frame[start], frame[start + 1]]) as f32 / 32768.0,
                _ => 0.0,
            };
        }
        mix.left.push(pair[0]);
        mix.right.push(if channels > 1 { pair[1] } else { pair[0] });
    }
    Ok(mix)
}

/// Map an output frame to a fractional source frame for a warped clip. Markers win over the
/// tempo ratio.
fn warped_source_position(frame: usize, sample_rate: u32, tempo: f64, clip: &Clip) -> f64 {
    let beat = frame as f64 / sample_rate as f64 * tempo / 60.0;
    let markers = &clip.warp_markers;
    if markers.is_empty() {
        let ratio = if clip.original_bpm > 0.0 {
            tempo / clip.original_bpm
        } else {
            1.0
        };
        return frame as f64 * ratio;
    }
    if markers.len() == 1 || beat <= markers[0].beat {
        return markers[0].sample.max(0.0);
    }
    for pair in markers.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if beat <= b.beat {
            let span = b.beat - a.beat;
            let t = if span > 0.0 {
                (beat - a.beat) / span
            } else {
                0.0
            };
            return (a.sample + (b.sample - a.sample) * t).max(0.0);
        }
    }
    let last = markers.last().expect("markers are not empty");
    let previous = &markers[markers.len() - 2];
    let span = last.beat - previous.beat;
    let slope = if span > 0.0 {
        (last.sample - previous.sample) / span
    } else {
        0.0
    };
    (last.sample + (beat - last.beat) * slope).max(0.0)
}

/// Map an output frame to a source frame for a warped clip. Markers win over the tempo ratio.
fn warped_source_frame(frame: usize, sample_rate: u32, tempo: f64, clip: &Clip) -> usize {
    warped_source_position(frame, sample_rate, tempo, clip).round() as usize
}

/// Linear-interpolated stereo sample at a fractional source frame.
fn sample_at(mix: &Mixdown, position: f64) -> (f32, f32) {
    let frames = mix.frames();
    if frames == 0 || position < 0.0 {
        return (0.0, 0.0);
    }
    let base = position.floor() as usize;
    if base >= frames {
        return (0.0, 0.0);
    }
    let frac = (position - base as f64) as f32;
    let next = (base + 1).min(frames - 1);
    (
        mix.left[base] * (1.0 - frac) + mix.left[next] * frac,
        mix.right[base] * (1.0 - frac) + mix.right[next] * frac,
    )
}

fn tempo_at(base: f64, points: &[ableton_model::TempoPoint], beat: f64) -> f64 {
    let mut tempo = base;
    for point in points {
        if point.beat <= beat {
            tempo = point.bpm;
        }
    }
    tempo
}

/// Lay the clips of a track on the timeline with track gain. No pan, automation or devices.
fn render_clips_map(
    track: &Track,
    frames: usize,
    sample_rate: u32,
    tempo: f64,
    tempo_points: &[ableton_model::TempoPoint],
) -> Mixdown {
    let mut mix = Mixdown::with_capacity(sample_rate, frames);
    mix.left.resize(frames, 0.0);
    mix.right.resize(frames, 0.0);
    let voice = voice_for(track);
    let robin = robin_voices(track);
    let sample = instrument_sample(track);
    let pads = drum_pads(track);
    let rack = rack_layers(track);
    let zone_robin = if rack.is_none() {
        sampler_robin(track)
    } else {
        0
    };
    let layers = rack.or_else(|| sampler_zones(track));
    let single = [(voice, None, sample, [0.0, 0.0, 1.0, 0.0, 0.0, 1.0])];
    for clip in &track.clips {
        if clip.kind == ClipKind::Step {
            render_steps(
                clip,
                &mut mix,
                &StepRender {
                    frames,
                    sample_rate,
                    base_tempo: tempo,
                    tempo_points,
                    gain: track.volume,
                    voice,
                    robin: robin.as_deref(),
                },
            );
            continue;
        }
        if clip.kind == ClipKind::Midi {
            // Notes a Drum Rack pad receives play that pad's sample
            // (unpitched, at C3); the rest play the track voice.
            let mut rest = clip.clone();
            rest.notes
                .retain(|n| !pads.iter().any(|p| p.note == n.pitch));
            // An Instrument Rack plays its chains in parallel, each on the
            // notes inside its zone; otherwise the track voice plays all.
            let layers = layers.as_deref().unwrap_or(&single);
            // Sampler Round Robin: each note, in time order, goes to one
            // of the zones holding it instead of all of them.
            let picks = (zone_robin > 0).then(|| {
                let mut order: Vec<usize> = (0..rest.notes.len()).collect();
                order.sort_by(|&a, &b| rest.notes[a].start.total_cmp(&rest.notes[b].start));
                let mut picks = vec![usize::MAX; rest.notes.len()];
                let mut count = 0usize;
                for k in order {
                    let n = &rest.notes[k];
                    let held: Vec<usize> = (0..layers.len())
                        .filter(|&i| layers[i].1.is_none_or(|z| z.contains(n.pitch, n.velocity)))
                        .collect();
                    if held.is_empty() {
                        continue;
                    }
                    let m = held.len();
                    let j = match zone_robin {
                        2 => m - 1 - count % m,
                        3 => (count.wrapping_mul(2_654_435_761) >> 7) % m,
                        _ => count % m,
                    };
                    picks[k] = held[j];
                    count += 1;
                }
                picks
            });
            for (
                layer,
                (voice, zone, sample, [fade_low, fade_high, curve, vel_low, vel_high, select]),
            ) in layers.iter().enumerate()
            {
                let mut notes = rest.clone();
                if let Some(picks) = &picks {
                    let mut k = 0;
                    notes.notes.retain(|_| {
                        k += 1;
                        picks[k - 1] == layer
                    });
                }
                if let Some(zone) = zone {
                    notes.notes.retain(|n| zone.contains(n.pitch, n.velocity));
                    // Fades run inward from each edge: 1 at the edge's far
                    // side of the fade, down to 1/(width+1) at the edge.
                    let edge = |x: f32, [lo, hi]: [u8; 2], [below, above]: [f32; 2]| {
                        ((x - lo as f32 + 1.0) / (below + 1.0))
                            .min((hi as f32 - x + 1.0) / (above + 1.0))
                            .min(1.0)
                    };
                    for n in &mut notes.notes {
                        let key = edge(n.pitch as f32, zone.keys, [*fade_low, *fade_high]);
                        let vel = edge(n.velocity as f32, zone.velocities, [*vel_low, *vel_high]);
                        let scale = (key * vel * select).powf(*curve);
                        n.velocity = ((n.velocity as f32 * scale).round() as u8).max(1);
                    }
                }
                render_notes(
                    &notes,
                    &mut mix,
                    frames,
                    sample_rate,
                    tempo,
                    [track.volume, track.volume],
                    *voice,
                    robin.as_deref(),
                    sample.as_ref(),
                );
            }
            for pad in &pads {
                let mut hits = clip.clone();
                hits.notes = clip
                    .notes
                    .iter()
                    .filter(|n| n.pitch == pad.note)
                    .map(|n| {
                        // A later hit on another pad of the same choke
                        // group cuts this one (manual §26.7).
                        let cut = clip
                            .notes
                            .iter()
                            .filter(|m| m.start > n.start && m.pitch != pad.note)
                            .filter(|m| {
                                pad.choke.is_some()
                                    && pads
                                        .iter()
                                        .any(|q| q.note == m.pitch && q.choke == pad.choke)
                            })
                            .map(|m| m.start - n.start)
                            .fold(n.duration, f64::min);
                        ableton_model::Note {
                            pitch: 60,
                            start: n.start,
                            duration: cut,
                            velocity: n.velocity,
                        }
                    })
                    .collect();
                if hits.notes.is_empty() {
                    continue;
                }
                let g = track.volume * pad.rack_gain;
                render_notes(
                    &hits,
                    &mut mix,
                    frames,
                    sample_rate,
                    tempo,
                    [g, g],
                    pad.voice,
                    None,
                    Some(&pad.sample),
                );
            }
            continue;
        }
        let Some(source) = &clip.source else { continue };
        let Ok(clip_audio) = read_wav(Path::new(source)) else {
            continue;
        };
        let offset = (clip.start.max(0.0) * sample_rate as f64).round() as usize;
        let limit = (clip.length.max(0.0) * sample_rate as f64).round() as usize;
        for frame in 0..limit {
            let out = offset + frame;
            if out >= frames {
                break;
            }
            let (l, r) = if clip.warp {
                match clip.warp_mode {
                    // Beats and Re-Pitch read whole source frames; the other modes
                    // interpolate, which keeps pitched material smoother.
                    ableton_model::WarpMode::Beats | ableton_model::WarpMode::RePitch => {
                        let src = warped_source_frame(frame, sample_rate, tempo, clip);
                        if src >= clip_audio.frames() {
                            break;
                        }
                        (clip_audio.left[src], clip_audio.right[src])
                    }
                    _ => {
                        let pos = warped_source_position(frame, sample_rate, tempo, clip);
                        if pos >= clip_audio.frames() as f64 {
                            break;
                        }
                        sample_at(&clip_audio, pos)
                    }
                }
            } else {
                if frame >= clip_audio.frames() {
                    break;
                }
                (clip_audio.left[frame], clip_audio.right[frame])
            };
            mix.left[out] += l * track.volume;
            mix.right[out] += r * track.volume;
        }
    }
    mix
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let nibble = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        out.push(nibble(pair[0])? * 16 + nibble(pair[1])?);
    }
    Some(out)
}

/// Run one hosted CLAP device over the mix. A library that will not load, or
/// malformed saved state, leaves the mix dry (the same fallback as an unknown
/// built-in device). Automation lanes do not target hosted plugins yet.
fn process_clap_device(device: &ableton_model::DeviceState, plugin_id: &str, mix: &mut Mixdown) {
    if device.bypass {
        return;
    }
    let Some(source) = &device.source else {
        return;
    };
    let Ok(mut plugin) = ableton_clap_host::HostedPlugin::open(Path::new(source), plugin_id) else {
        return;
    };
    if let Some(hex) = &device.state_hex {
        if let Some(bytes) = decode_hex(hex) {
            let _ = plugin.load_state(&bytes);
        }
    }
    let _ = plugin.process(&mut mix.left, &mut mix.right);
}

/// Apply pan, volume automation and the device chain to a stereo mix.
pub fn process_track(track: &Track, mix: &mut Mixdown, sample_rate: u32) {
    process_track_corr(track, mix, sample_rate, None, 120.0, &[]);
}

fn process_track_corr(
    track: &Track,
    mix: &mut Mixdown,
    sample_rate: u32,
    correction: Option<&[(f64, f64, f64, f64)]>,
    tempo: f64,
    tempo_points: &[ableton_model::TempoPoint],
) {
    let frames = mix.frames();
    let volume_lane = track.automation.iter().find(|l| l.target == "volume");
    let pan_lane = track.automation.iter().find(|l| l.target == "pan");
    match pan_lane {
        Some(lane) => apply_pan_automation(mix, lane, sample_rate),
        None => {
            let (gl, gr) = pan_gains(track.pan);
            for (l, r) in mix.left.iter_mut().zip(mix.right.iter_mut()) {
                *l *= gl;
                *r *= gr;
            }
        }
    }
    if let Some(lane) = volume_lane {
        apply_volume_automation(mix, lane, sample_rate);
    }
    for (index, device) in track.devices.iter().enumerate() {
        if let Some(plugin_id) = device.id.strip_prefix("clap:") {
            process_clap_device(device, plugin_id, mix);
            continue;
        }
        let Some(mut processor) = Processor::new(device) else {
            continue;
        };
        processor.set_tempo(tempo as f32);
        if device.id == "rack"
            && device.values.get(1).copied().unwrap_or(0.0) > 0.5
            && device.values.get(3).copied().unwrap_or(0.0) > 0.5
        {
            // Note-triggered audio-rack RR: segment boundaries are
            // this track's note onsets — MIDI clip notes plus audible
            // step-clip events (tempo-map aware, repeats counted,
            // chance-muted steps excluded) via the shared step_events.
            let mut onsets: Vec<f64> = track
                .clips
                .iter()
                .filter(|c| c.kind == ableton_model::ClipKind::Midi)
                .flat_map(|c| c.notes.iter().map(move |n| (c.start + n.start).max(0.0)))
                .collect();
            for c in track
                .clips
                .iter()
                .filter(|c| c.kind == ableton_model::ClipKind::Step)
            {
                for e in step_events(c, tempo, tempo_points) {
                    let chunk = e.gate_sec / e.repeats.max(1) as f64;
                    for r in 0..e.repeats {
                        onsets.push(e.start_sec + r as f64 * chunk);
                    }
                }
            }
            onsets.sort_by(|a, b| a.total_cmp(b));
            onsets.dedup_by(|a, b| (*a - *b).abs() < 0.001);
            processor.set_note_times(onsets);
        }
        if device.id == "autoshift" {
            if let Some(notes) = correction {
                processor.set_correction(notes.to_vec());
            }
        }
        let lanes: Vec<(usize, &ableton_model::AutomationLane)> = track
            .automation
            .iter()
            .filter_map(|lane| {
                let rest = lane.target.strip_prefix(&format!("device:{index}:"))?;
                rest.parse::<usize>().ok().map(|param| (param, lane))
            })
            .collect();
        let modulation: Vec<(usize, &ableton_model::Modulation)> = track
            .modulation
            .iter()
            .filter_map(|modulation| {
                let rest = modulation
                    .target
                    .strip_prefix(&format!("device:{index}:"))?;
                rest.parse::<usize>().ok().map(|param| (param, modulation))
            })
            .collect();
        // Macros as modulators: a modulation targeted at `macro:<index>`
        // drives every parameter mapped to that macro, through its curve.
        let macro_modulation: Vec<(usize, &ableton_model::Modulation)> = track
            .modulation
            .iter()
            .filter_map(|modulation| {
                let rest = modulation.target.strip_prefix("macro:")?;
                rest.parse::<usize>().ok().map(|mac| (mac, modulation))
            })
            .collect();
        if lanes.is_empty() && modulation.is_empty() && macro_modulation.is_empty() {
            processor.process(&mut mix.left, &mut mix.right, sample_rate);
            continue;
        }
        let mut start = 0usize;
        while start < frames {
            let end = (start + BLOCK).min(frames);
            let t = start as f64 / sample_rate as f64;
            for (param, lane) in &lanes {
                processor.set_value(*param, value_at(lane, t));
            }
            for (param, modulation) in &modulation {
                let wave = (TAU * modulation.rate_hz * t).sin() as f32;
                let amount = (0.5 + 0.5 * wave * modulation.depth).clamp(0.0, 1.0);
                processor.set_value(
                    *param,
                    modulation.min + (modulation.max - modulation.min) * amount,
                );
            }
            for (mac, modulation) in &macro_modulation {
                let wave = (TAU * modulation.rate_hz * t).sin() as f32;
                let amount = (0.5 + 0.5 * wave * modulation.depth).clamp(0.0, 1.0);
                let macro_value =
                    (modulation.min + (modulation.max - modulation.min) * amount).clamp(0.0, 1.0);
                for mapping in track
                    .macro_mappings
                    .iter()
                    .filter(|m| m.macro_index == *mac && m.device == index)
                {
                    let shaped = macro_value.powf(mapping.curve as f32);
                    processor.set_value(
                        mapping.param,
                        mapping.min + (mapping.max - mapping.min) * shaped,
                    );
                }
            }
            processor.process(
                &mut mix.left[start..end],
                &mut mix.right[start..end],
                sample_rate,
            );
            start = end;
        }
    }
}

/// Render one track: lay its clips, then apply pan, automation and the device chain.
pub fn render_track(track: &Track, frames: usize, sample_rate: u32, tempo: f64) -> Mixdown {
    render_track_map(track, frames, sample_rate, tempo, &[], None, None)
}

fn render_track_map(
    track: &Track,
    frames: usize,
    sample_rate: u32,
    tempo: f64,
    tempo_points: &[ableton_model::TempoPoint],
    monitor_input: Option<&[f32]>,
    correction: Option<&[(f64, f64, f64, f64)]>,
) -> Mixdown {
    let mut mix = Mixdown::with_capacity(sample_rate, frames);
    mix.left.resize(frames, 0.0);
    mix.right.resize(frames, 0.0);
    if track.mute {
        return mix;
    }
    if track.clips.is_empty() {
        // Input monitoring: an armed audio track with a routed input passes
        // its input through pan and the device chain. With live samples
        // (`monitor_input`) those are used directly; without them (headless)
        // a generated tone stands in for the device input.
        if track.arm && track.kind == TrackKind::Audio && track.input != "None" {
            match monitor_input {
                Some(samples) => {
                    for frame in 0..frames {
                        let sample = samples.get(frame).copied().unwrap_or(0.0) * track.volume;
                        mix.left[frame] = sample;
                        mix.right[frame] = sample;
                    }
                }
                None => {
                    let mut tone = Tone::new(440.0, sample_rate, track.volume);
                    for frame in 0..frames {
                        let sample = tone.sample();
                        mix.left[frame] = sample;
                        mix.right[frame] = sample;
                    }
                }
            }
            process_track_corr(
                track,
                &mut mix,
                sample_rate,
                correction,
                tempo,
                tempo_points,
            );
        }
        return mix;
    }
    mix = render_clips_map(track, frames, sample_rate, tempo, tempo_points);
    process_track_corr(
        track,
        &mut mix,
        sample_rate,
        correction,
        tempo,
        tempo_points,
    );
    mix
}

/// Move the stereo image by a pan lane, linearly between points.
fn apply_pan_automation(mix: &mut Mixdown, lane: &ableton_model::AutomationLane, sample_rate: u32) {
    if lane.points.is_empty() {
        return;
    }
    let sr = sample_rate as f64;
    for (frame, (l, r)) in mix.left.iter_mut().zip(mix.right.iter_mut()).enumerate() {
        let (gl, gr) = pan_gains(value_at(lane, frame as f64 / sr));
        *l *= gl;
        *r *= gr;
    }
}

/// Scale the track by a volume lane in dB, linearly between points.
fn apply_volume_automation(
    mix: &mut Mixdown,
    lane: &ableton_model::AutomationLane,
    sample_rate: u32,
) {
    if lane.points.is_empty() {
        return;
    }
    let sr = sample_rate as f64;
    for (frame, (l, r)) in mix.left.iter_mut().zip(mix.right.iter_mut()).enumerate() {
        let t = frame as f64 / sr;
        let db = value_at(lane, t);
        let gain = 10f32.powf(db / 20.0);
        *l *= gain;
        *r *= gain;
    }
}

fn value_at(lane: &ableton_model::AutomationLane, time: f64) -> f32 {
    let points = &lane.points;
    if time <= points[0].time {
        return points[0].value;
    }
    for pair in points.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if time <= b.time {
            let span = (b.time - a.time).max(1e-9);
            let t = ((time - a.time) / span) as f32;
            return a.value + (b.value - a.value) * t;
        }
    }
    points[points.len() - 1].value
}

/// The voice a MIDI track plays through. Instruments are chosen by the first instrument device
/// on the track; a track with no instrument plays the plain test sine.
#[derive(Clone, Copy, Debug)]
#[allow(clippy::large_enum_variant)]
enum Voice {
    Sine,
    Simpler {
        start: f32,
        end: f32,
        gain: f32,
    },
    Drum {
        gain: f32,
    },
    DrumSynth {
        decay: f32,
        tone: f32,
        gain: f32,
        engine: u8,
    },
    Sampler {
        start: f32,
        end: f32,
        loop_start: f32,
        gain: f32,
        root: f32,
        detune: f32,
        reverse: bool,
        /// 0 no sustain loop, 1 loop, 2 back-and-forth (§32.10.6.1).
        sustain: u8,
        /// 0 off, 1 low-pass, 2 high-pass, 3 band-pass, 4 notch (§32.10.8.1).
        filter: u8,
        cutoff: f32,
        res: f32,
        /// 24 dB slope instead of 12.
        steep: bool,
        /// Volume envelope: attack, decay, release in seconds; sustain 0..1.
        adsr: [f32; 7],
        /// LFO: rate in Hz, amp depth 0..1, filter depth 0..1, pitch cents.
        lfo: [f32; 4],
        /// Filter envelope: attack and decay in seconds, amount in octaves.
        fenv: [f32; 3],
        /// Loop End (% of window), Release Mode (0-3), Release Loop (%),
        /// loop Crossfade (% of the loop).
        release: [f32; 4],
    },
    Looplet {
        heads: usize,
        spread: f32,
        gain: f32,
        start: f32,
        end: f32,
    },
    Operator {
        ratio: f32,
        index: f32,
        gain: f32,
        /// Modulator self-feedback, 0..1.
        feedback: f32,
        /// Semitones.
        transpose: f32,
        /// 0..1; 1 leaves the output unfiltered.
        tone: f32,
        /// Carrier wave: 0 sine, 1 saw, 2 square, 3 triangle.
        wave: u8,
        /// Amp envelope: attack, decay, release in seconds; sustain 0..1.
        adsr: [f32; 7],
        /// Our routing of oscillators A-D (0 is B->A).
        algorithm: u8,
        /// Oscillators C and D: ratio and level 0..1 each.
        osc_cd: [f32; 4],
        /// Decay times (s) of B, C and D; 0 holds the level.
        op_decay: [f32; 3],
        /// Attack times (s) and sustain levels (0..1) of B, C and D.
        op_attack: [f32; 3],
        op_sustain: [f32; 3],
        /// Release times (s) of B, C and D after note-off.
        op_release: [f32; 3],
        /// LFO: rate in Hz, amp depth 0..1, filter depth 0..1, pitch cents.
        lfo: [f32; 4],
    },
    Wavetable {
        position: f32,
        gain: f32,
        /// Semitones.
        transpose: f32,
        /// Sub sine level, 0..1.
        sub: f32,
        /// Sub octaves down, 1 or 2.
        sub_octave: u8,
        /// Classic unison: voice count and detune amount 0..1.
        unison: u8,
        spread: f32,
        /// Amp envelope: attack, decay, release in seconds; sustain 0..1.
        adsr: [f32; 7],
        /// LFO: rate in Hz, amp depth 0..1, filter depth 0..1, pitch cents.
        lfo: [f32; 4],
    },
    Analog {
        wave: f32,
        detune: f32,
        gain: f32,
        /// Rectangle width, 0.01..1 (1 is a square).
        width: f32,
        /// Sub one octave down, 0..1.
        sub: f32,
        /// Low-pass cutoff in Hz; 18 kHz and up is bypassed.
        cutoff: f32,
        /// 0..1.
        reso: f32,
        /// Osc 2: level 0..1, shape (sine/saw/rect/noise), semitones, cents.
        osc2: [f32; 4],
        /// White noise level, 0..1.
        noise: f32,
        /// Amp envelope: attack, decay, release in seconds; sustain 0..1.
        adsr: [f32; 7],
        /// LFO: rate in Hz, amp depth 0..1, filter depth 0..1, pitch cents.
        lfo: [f32; 4],
        /// Filter envelope: attack and decay in seconds, amount in octaves.
        fenv: [f32; 3],
        /// Filter 2: type (0 off, LP, HP, BP, notch), cutoff Hz, reso 0..1,
        /// routing (0 series, 1 parallel).
        filter2: [f32; 4],
        /// Noise color 0..1 (1 white) and sync ratio 0..1.
        color_sync: [f32; 2],
        /// Filter 1 type (0 LP .. 4 formant) and F1/F2 balance 0..1.
        type_balance: [f32; 2],
    },
    Pluck {
        feedback: f32,
        gain: f32,
        /// 0 bow, 1 hammer, 2 bouncing hammer, 3 plectrum.
        exciter: u8,
        /// Loop low-pass blend 0..0.5 (0.5 is the darkest).
        damping: f32,
        semi: f32,
    },
    Electric {
        gain: f32,
        /// Overtone level scale; 1 at the default 50%.
        stiffness: f32,
        /// Fundamental decay in seconds; None rings on (older Sets).
        decay: Option<f32>,
        /// -1..1; 0 is symmetric (no even harmonics).
        asym: f32,
        /// Semitones including Detune.
        tune: f32,
    },
    /// Collision v2: a modal resonator struck by a mallet.
    Collision {
        gain: f32,
        /// Strike point 0..1 (0 centre).
        hit: f32,
        kind: u8,
        decay: f32,
        /// 0..1: low damps highs fast (wood), high keeps them (metal).
        material: f32,
        /// -1..1 partial stretch.
        inharm: f32,
        /// 0..1 mallet hardness.
        stiffness: f32,
        /// Semitones including Fine.
        tune: f32,
    },
    Drift {
        cutoff: f32,
        gain: f32,
        /// 0 sine, 1 triangle, 2 shark tooth, 3 saturated, 4 saw, 5 pulse,
        /// 6 rectangle.
        wave: u8,
        /// White noise level, 0..1.
        noise: f32,
        /// Per-note random detune and cutoff offset amount, 0..1.
        drift: f32,
        /// Semitones.
        transpose: f32,
        /// Amp envelope: attack, decay, release in seconds; sustain 0..1.
        adsr: [f32; 7],
        /// LFO: rate in Hz, amp depth 0..1, filter depth 0..1, pitch cents.
        lfo: [f32; 4],
    },
    Meld {
        a_type: u8,
        a_m1: f32,
        a_m2: f32,
        a_detune: f32,
        a_gain: f32,
        b_type: u8,
        b_m1: f32,
        b_m2: f32,
        b_detune: f32,
        b_gain: f32,
        a_cutoff: f32,
        b_cutoff: f32,
        drive_db: f32,
        gain: f32,
        glide_ms: f32,
        key_track: f32,
        a_atk: f32,
        a_dec: f32,
        a_sus: f32,
        a_rel: f32,
        b_atk: f32,
        b_dec: f32,
        b_sus: f32,
        b_rel: f32,
        link_env: bool,
        a_lfo_rate: f32,
        a_lfo_level: f32,
        a_lfo_detune: f32,
        b_lfo_rate: f32,
        b_lfo_level: f32,
        b_lfo_detune: f32,
        matrix_ab: f32,
        matrix_ba: f32,
        a_ftype: u8,
        b_ftype: u8,
        a_morph: f32,
        b_morph: f32,
        a_fdrive: f32,
        b_fdrive: f32,
        a_mode: u8,
        b_mode: u8,
        a_lfo2_rate: f32,
        a_lfo2_level: f32,
        a_lfo2_detune: f32,
        b_lfo2_rate: f32,
        b_lfo2_level: f32,
        b_lfo2_detune: f32,
        a_scale_amt: f32,
        b_scale_amt: f32,
        scale_root: i32,
        filter_scale_amt: f32,
        stack_n: u8,
        stack_spread: f32,
        a_lfo_wave: u8,
        b_lfo_wave: u8,
        a_lfo2_wave: u8,
        b_lfo2_wave: u8,
        matrix_ab_dest: u8,
        matrix_ba_dest: u8,
        a_mod_atk: f32,
        a_mod_dec: f32,
        a_mod_final: f32,
        a_mod_rel: f32,
        a_mod_init: f32,
        a_mod_peak: f32,
        b_mod_atk: f32,
        b_mod_dec: f32,
        b_mod_final: f32,
        b_mod_rel: f32,
        b_mod_init: f32,
        b_mod_peak: f32,
        mod_ab_amt: f32,
        mod_ba_amt: f32,
        vel_ab_amt: f32,
        vel_ba_amt: f32,
        pitch_ab_amt: f32,
        pitch_ba_amt: f32,
        rand_ab_amt: f32,
        rand_ba_amt: f32,
        voice_mono: bool,
        poly_voices: usize,
        legato: bool,
        stack_phase: f32,
        a_mod_mode: u8,
        b_mod_mode: u8,
        a_slope: f32,
        b_slope: f32,
        a_mod_slope: f32,
        b_mod_slope: f32,
        mod_own_a_amt: f32,
        mod_own_a_dest: u8,
        mod_own_b_amt: f32,
        mod_own_b_dest: u8,
        a_fx1_type: u8,
        a_fx1_amt: f32,
        b_fx1_type: u8,
        b_fx1_amt: f32,
        a_fx2_type: u8,
        a_fx2_amt: f32,
        b_fx2_type: u8,
        b_fx2_amt: f32,
        a_fmacro2: f32,
        b_fmacro2: f32,
    },
}

/// Round Robin voices (Live 13 delta row 11, v1): when the track's
/// Instrument Rack has Round Robin on, collect one voice per chain
/// instrument so successive notes (in chronological order) cycle
/// through them. `None` when off or fewer than two instruments.
fn robin_voices(track: &Track) -> Option<Vec<Voice>> {
    let rack = track
        .devices
        .iter()
        .find(|d| d.id == "instrrack" && d.values.get(1).copied().unwrap_or(0.0) > 0.5)?;
    let voices: Vec<Voice> = rack.chain.iter().filter_map(voice_from_device).collect();
    if voices.len() >= 2 {
        Some(voices)
    } else {
        None
    }
}

fn voice_for(track: &Track) -> Voice {
    track
        .devices
        .iter()
        .find_map(voice_from_device)
        .unwrap_or(Voice::Sine)
}

fn voice_from_device(device: &ableton_model::DeviceState) -> Option<Voice> {
    let value = |i: usize| device.values.get(i).copied().unwrap_or(0.0);
    match device.id.as_str() {
        "simpler" => Some(Voice::Simpler {
            start: value(0).clamp(0.0, 100.0),
            end: value(1).clamp(0.0, 100.0),
            gain: db_gain(value(2)),
        }),
        "drumrack" => Some(Voice::Drum {
            gain: db_gain(value(0)),
        }),
        "drumsynth" => Some(Voice::DrumSynth {
            decay: value(0).clamp(0.01, 2.0),
            tone: value(1).clamp(40.0, 1000.0),
            gain: db_gain(value(2)),
            engine: value(3).round().clamp(0.0, 20.0) as u8,
        }),
        "sampler" => Some(Voice::Sampler {
            start: value(0).clamp(0.0, 100.0),
            end: value(1).clamp(0.0, 100.0),
            loop_start: value(2).clamp(0.0, 100.0),
            gain: db_gain(value(3)),
            // Appended v2 params; absent in older Sets (old behaviour).
            root: device
                .values
                .get(4)
                .copied()
                .unwrap_or(60.0)
                .clamp(0.0, 127.0),
            detune: value(5).clamp(-50.0, 50.0),
            reverse: value(6) > 0.5,
            sustain: device
                .values
                .get(7)
                .copied()
                .unwrap_or(1.0)
                .round()
                .clamp(0.0, 2.0) as u8,
            filter: value(8).round().clamp(0.0, 4.0) as u8,
            cutoff: device
                .values
                .get(9)
                .copied()
                .unwrap_or(20_000.0)
                .clamp(20.0, 20_000.0),
            res: value(10).clamp(0.0, 100.0) / 100.0,
            steep: value(11) > 0.5,
            adsr: adsr_at(device, 12, 25, Some(26)),
            lfo: lfo_at(device, 16, 22),
            fenv: fenv_at(device, 19),
            release: [
                device
                    .values
                    .get(29)
                    .copied()
                    .unwrap_or(100.0)
                    .clamp(0.0, 100.0),
                value(30).round().clamp(0.0, 3.0),
                value(31).clamp(0.0, 100.0),
                value(32).clamp(0.0, 100.0),
            ],
        }),
        "looplet" => Some(Voice::Looplet {
            heads: (value(0).round() as usize).clamp(1, 4),
            spread: value(1).clamp(0.0, 100.0),
            gain: db_gain(value(2)),
            start: value(3).clamp(0.0, 100.0),
            end: value(4).clamp(0.0, 100.0),
        }),
        "operator" => Some(Voice::Operator {
            ratio: value(0).clamp(0.1, 10.0),
            index: value(1).clamp(0.0, 10.0),
            gain: db_gain(value(2)),
            feedback: value(3).clamp(0.0, 100.0) / 100.0,
            transpose: value(4).clamp(-48.0, 48.0),
            // Sets saved before Tone existed play open.
            tone: device
                .values
                .get(5)
                .copied()
                .unwrap_or(100.0)
                .clamp(0.0, 100.0)
                / 100.0,
            wave: value(6).round().clamp(0.0, 3.0) as u8,
            adsr: adsr_at(device, 7, 31, Some(32)),
            algorithm: value(11).round().clamp(0.0, 4.0) as u8,
            osc_cd: [
                device
                    .values
                    .get(12)
                    .copied()
                    .unwrap_or(2.0)
                    .clamp(0.1, 10.0),
                value(13).clamp(0.0, 100.0) / 100.0,
                device
                    .values
                    .get(14)
                    .copied()
                    .unwrap_or(3.0)
                    .clamp(0.1, 10.0),
                value(15).clamp(0.0, 100.0) / 100.0,
            ],
            lfo: lfo_at(device, 16, 18),
            op_decay: [19, 20, 21].map(|k| value(k).clamp(0.0, 20_000.0) / 1000.0),
            op_attack: [22, 23, 24].map(|k| value(k).clamp(0.0, 20_000.0) / 1000.0),
            op_sustain: [25, 26, 27].map(|k| value(k).clamp(0.0, 100.0) / 100.0),
            op_release: [28, 29, 30].map(|k| value(k).clamp(0.0, 20_000.0) / 1000.0),
        }),
        "wavetable" => Some(Voice::Wavetable {
            position: value(0).clamp(0.0, 100.0) / 100.0,
            gain: db_gain(value(1)),
            transpose: value(2).clamp(-48.0, 48.0),
            sub: value(3).clamp(0.0, 100.0) / 100.0,
            sub_octave: value(4).round().clamp(1.0, 2.0) as u8,
            unison: value(5).round().clamp(1.0, 8.0) as u8,
            spread: value(6).clamp(0.0, 100.0) / 100.0,
            adsr: adsr_at(device, 7, 14, None),
            lfo: lfo_at(device, 11, 13),
        }),
        "analog" => Some(Voice::Analog {
            wave: value(0).round().clamp(0.0, 2.0),
            detune: value(1).clamp(-100.0, 100.0),
            gain: db_gain(value(2)),
            // Absent values (older Sets) keep the square and the open filter.
            width: device
                .values
                .get(3)
                .copied()
                .unwrap_or(100.0)
                .clamp(1.0, 100.0)
                / 100.0,
            sub: value(4).clamp(0.0, 100.0) / 100.0,
            cutoff: device
                .values
                .get(5)
                .copied()
                .unwrap_or(18_000.0)
                .clamp(30.0, 18_000.0),
            reso: value(6).clamp(0.0, 100.0) / 100.0,
            osc2: [
                value(7).clamp(0.0, 100.0) / 100.0,
                device
                    .values
                    .get(8)
                    .copied()
                    .unwrap_or(1.0)
                    .round()
                    .clamp(0.0, 3.0),
                value(9).round().clamp(-24.0, 24.0),
                value(10).clamp(-300.0, 300.0),
            ],
            noise: value(11).clamp(0.0, 100.0) / 100.0,
            adsr: adsr_at(device, 12, 29, None),
            lfo: lfo_at(device, 16, 22),
            fenv: fenv_at(device, 19),
            filter2: [
                value(23).round().clamp(0.0, 4.0),
                device
                    .values
                    .get(24)
                    .copied()
                    .unwrap_or(1000.0)
                    .clamp(30.0, 18_000.0),
                value(25).clamp(0.0, 100.0) / 100.0,
                value(26).round().clamp(0.0, 1.0),
            ],
            color_sync: [
                device
                    .values
                    .get(27)
                    .copied()
                    .unwrap_or(100.0)
                    .clamp(0.0, 100.0)
                    / 100.0,
                value(28).clamp(0.0, 100.0) / 100.0,
            ],
            type_balance: [
                value(30).round().clamp(0.0, 4.0),
                device
                    .values
                    .get(31)
                    .copied()
                    .unwrap_or(50.0)
                    .clamp(0.0, 100.0)
                    / 100.0,
            ],
        }),
        // Karplus-Strong plucked string (Tension) and struck beam (Collision):
        // both are delay-loop voices; they differ in their default feedback.
        // Sets saved before Collision v2 (two values) keep the pluck.
        "collision" if device.values.len() > 2 => Some(Voice::Collision {
            gain: db_gain(value(1)),
            hit: value(0).clamp(0.0, 100.0) / 100.0,
            kind: value(2).round().clamp(0.0, 6.0) as u8,
            decay: value(3).clamp(0.05, 10.0),
            material: value(4).clamp(0.0, 100.0) / 100.0,
            inharm: value(5).clamp(-100.0, 100.0) / 100.0,
            stiffness: value(6).clamp(0.0, 100.0) / 100.0,
            tune: value(7).clamp(-48.0, 48.0) + value(8).clamp(-50.0, 50.0) / 100.0,
        }),
        "tension" | "collision" => Some(Voice::Pluck {
            feedback: 0.99 - (value(0).clamp(0.0, 100.0) / 100.0) * 0.05,
            gain: db_gain(value(1)),
            // Absent values (older Sets, legacy Collision) keep the
            // plectrum through the full-damping loop filter.
            exciter: device
                .values
                .get(2)
                .copied()
                .unwrap_or(3.0)
                .round()
                .clamp(0.0, 3.0) as u8,
            damping: device
                .values
                .get(3)
                .copied()
                .unwrap_or(100.0)
                .clamp(0.0, 100.0)
                / 200.0,
            semi: value(4).clamp(-48.0, 48.0),
        }),
        "electric" => Some(Voice::Electric {
            gain: db_gain(value(0)),
            stiffness: device
                .values
                .get(1)
                .copied()
                .unwrap_or(50.0)
                .clamp(0.0, 100.0)
                / 50.0,
            decay: device.values.get(2).map(|d| d.clamp(0.2, 20.0)),
            asym: (device
                .values
                .get(3)
                .copied()
                .unwrap_or(50.0)
                .clamp(0.0, 100.0)
                - 50.0)
                / 50.0,
            tune: value(4).clamp(-48.0, 48.0) + value(5).clamp(-50.0, 50.0) / 100.0,
        }),
        "drift" => Some(Voice::Drift {
            cutoff: value(0).clamp(100.0, 12000.0),
            gain: db_gain(value(1)),
            // Sets saved before Osc 1 Wave existed keep the saw.
            wave: device
                .values
                .get(2)
                .copied()
                .unwrap_or(4.0)
                .round()
                .clamp(0.0, 6.0) as u8,
            noise: value(3).clamp(0.0, 100.0) / 100.0,
            drift: value(4).clamp(0.0, 100.0) / 100.0,
            transpose: value(5).clamp(-48.0, 48.0),
            adsr: adsr_at(device, 6, 13, None),
            lfo: lfo_at(device, 10, 12),
        }),
        "meld" => Some(Voice::Meld {
            a_type: value(0).round().clamp(0.0, 21.0) as u8,
            a_m1: value(1).clamp(0.0, 100.0),
            a_m2: value(2).clamp(0.0, 100.0),
            a_detune: value(3).clamp(-100.0, 100.0),
            a_gain: db_gain(value(4)),
            b_type: value(5).round().clamp(0.0, 21.0) as u8,
            b_m1: value(6).clamp(0.0, 100.0),
            b_m2: value(7).clamp(0.0, 100.0),
            b_detune: value(8).clamp(-100.0, 100.0),
            b_gain: db_gain(value(9)),
            a_cutoff: value(10).clamp(100.0, 18000.0),
            b_cutoff: value(11).clamp(100.0, 18000.0),
            drive_db: value(12).clamp(0.0, 24.0),
            gain: db_gain(value(13)),
            glide_ms: value(14).clamp(0.0, 1000.0),
            key_track: value(15).clamp(0.0, 100.0),
            a_atk: value(16).clamp(0.0, 2000.0),
            a_dec: value(17).clamp(0.0, 4000.0),
            a_sus: value(18).clamp(0.0, 100.0) / 100.0,
            a_rel: value(19).clamp(0.0, 4000.0),
            b_atk: value(20).clamp(0.0, 2000.0),
            b_dec: value(21).clamp(0.0, 4000.0),
            b_sus: value(22).clamp(0.0, 100.0) / 100.0,
            b_rel: value(23).clamp(0.0, 4000.0),
            link_env: value(24).round() > 0.5,
            a_lfo_rate: value(25).clamp(0.01, 20.0),
            a_lfo_level: value(26).clamp(0.0, 100.0) / 100.0,
            a_lfo_detune: value(27).clamp(0.0, 100.0) / 100.0,
            b_lfo_rate: value(28).clamp(0.01, 20.0),
            b_lfo_level: value(29).clamp(0.0, 100.0) / 100.0,
            b_lfo_detune: value(30).clamp(0.0, 100.0) / 100.0,
            matrix_ab: value(31).clamp(0.0, 100.0) / 100.0,
            matrix_ba: value(32).clamp(0.0, 100.0) / 100.0,
            a_ftype: value(33).round().clamp(0.0, 16.0) as u8,
            b_ftype: value(34).round().clamp(0.0, 16.0) as u8,
            a_morph: value(35).clamp(0.0, 100.0) / 100.0,
            b_morph: value(36).clamp(0.0, 100.0) / 100.0,
            a_fdrive: value(37).clamp(0.0, 24.0),
            b_fdrive: value(38).clamp(0.0, 24.0),
            a_mode: value(39).round().clamp(0.0, 3.0) as u8,
            b_mode: value(40).round().clamp(0.0, 3.0) as u8,
            a_lfo2_rate: value(41).clamp(0.01, 20.0),
            a_lfo2_level: value(42).clamp(0.0, 100.0) / 100.0,
            a_lfo2_detune: value(43).clamp(0.0, 100.0) / 100.0,
            b_lfo2_rate: value(44).clamp(0.01, 20.0),
            b_lfo2_level: value(45).clamp(0.0, 100.0) / 100.0,
            b_lfo2_detune: value(46).clamp(0.0, 100.0) / 100.0,
            a_scale_amt: value(47).clamp(0.0, 100.0) / 100.0,
            b_scale_amt: value(48).clamp(0.0, 100.0) / 100.0,
            scale_root: value(49).round().clamp(0.0, 11.0) as i32,
            filter_scale_amt: value(50).clamp(0.0, 100.0) / 100.0,
            stack_n: value(51).round().clamp(0.0, 3.0) as u8 + 1,
            stack_spread: value(52).clamp(0.0, 100.0) / 100.0,
            a_lfo_wave: value(53).round().clamp(0.0, 9.0) as u8,
            b_lfo_wave: value(54).round().clamp(0.0, 9.0) as u8,
            a_lfo2_wave: value(55).round().clamp(0.0, 5.0) as u8,
            b_lfo2_wave: value(56).round().clamp(0.0, 5.0) as u8,
            matrix_ab_dest: value(57).round().clamp(0.0, 3.0) as u8,
            matrix_ba_dest: value(58).round().clamp(0.0, 3.0) as u8,
            a_mod_atk: value(59).clamp(0.0, 2000.0),
            a_mod_dec: value(60).clamp(0.0, 4000.0),
            a_mod_final: value(61).clamp(-100.0, 100.0) / 100.0,
            a_mod_rel: value(62).clamp(0.0, 4000.0),
            a_mod_init: value(63).clamp(-100.0, 100.0) / 100.0,
            a_mod_peak: value(64).clamp(-100.0, 100.0) / 100.0,
            b_mod_atk: value(65).clamp(0.0, 2000.0),
            b_mod_dec: value(66).clamp(0.0, 4000.0),
            b_mod_final: value(67).clamp(-100.0, 100.0) / 100.0,
            b_mod_rel: value(68).clamp(0.0, 4000.0),
            b_mod_init: value(69).clamp(-100.0, 100.0) / 100.0,
            b_mod_peak: value(70).clamp(-100.0, 100.0) / 100.0,
            mod_ab_amt: value(71).clamp(0.0, 100.0) / 100.0,
            mod_ba_amt: value(72).clamp(0.0, 100.0) / 100.0,
            vel_ab_amt: value(73).clamp(0.0, 100.0) / 100.0,
            vel_ba_amt: value(74).clamp(0.0, 100.0) / 100.0,
            pitch_ab_amt: value(75).clamp(0.0, 100.0) / 100.0,
            pitch_ba_amt: value(76).clamp(0.0, 100.0) / 100.0,
            rand_ab_amt: value(77).clamp(0.0, 100.0) / 100.0,
            rand_ba_amt: value(78).clamp(0.0, 100.0) / 100.0,
            voice_mono: value(79).round() > 0.5,
            poly_voices: value(80).round().clamp(0.0, 10.0) as usize + 2,
            legato: value(81).round() > 0.5,
            stack_phase: value(82).clamp(0.0, 100.0) / 100.0,
            a_mod_mode: value(83).round().clamp(0.0, 3.0) as u8,
            b_mod_mode: value(84).round().clamp(0.0, 3.0) as u8,
            a_slope: value(85).clamp(0.25, 4.0),
            b_slope: value(86).clamp(0.25, 4.0),
            a_mod_slope: value(87).clamp(0.25, 4.0),
            b_mod_slope: value(88).clamp(0.25, 4.0),
            mod_own_a_amt: value(89).clamp(0.0, 100.0) / 100.0,
            mod_own_a_dest: value(90).round().clamp(0.0, 3.0) as u8,
            mod_own_b_amt: value(91).clamp(0.0, 100.0) / 100.0,
            mod_own_b_dest: value(92).round().clamp(0.0, 3.0) as u8,
            a_fx1_type: value(93).round().clamp(0.0, 2.0) as u8,
            a_fx1_amt: value(94).clamp(0.0, 100.0) / 100.0,
            b_fx1_type: value(95).round().clamp(0.0, 2.0) as u8,
            b_fx1_amt: value(96).clamp(0.0, 100.0) / 100.0,
            a_fx2_type: value(97).round().clamp(0.0, 3.0) as u8,
            a_fx2_amt: value(98).clamp(0.0, 100.0) / 100.0,
            b_fx2_type: value(99).round().clamp(0.0, 3.0) as u8,
            b_fx2_amt: value(100).clamp(0.0, 100.0) / 100.0,
            a_fmacro2: value(101).clamp(0.0, 100.0) / 100.0,
            b_fmacro2: value(102).clamp(0.0, 100.0) / 100.0,
        }),
        // Impulse: a one-shot slice, played like Simpler over Start..Start+Length.
        "impulse" => {
            let start = value(0).clamp(0.0, 100.0);
            let end = (start + value(1).clamp(1.0, 100.0)).clamp(start + 1.0, 100.0);
            Some(Voice::Simpler {
                start,
                end,
                gain: db_gain(value(2)),
            })
        }
        // Instrument Rack: descend into its chain for the first instrument.
        "instrrack" => device.chain.iter().find_map(voice_from_device),
        _ => None,
    }
}

/// The four envelope params (ms, ms, %, ms) appended at `base`, in
/// seconds and 0..1; absent values give the open envelope.
fn adsr_at(
    device: &ableton_model::DeviceState,
    base: usize,
    looping: usize,
    repeat: Option<usize>,
) -> [f32; 7] {
    let ms = |i: usize| {
        device
            .values
            .get(base + i)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 20_000.0)
            / 1000.0
    };
    let sustain = device.values.get(base + 2).copied().unwrap_or(100.0);
    let looping = device.values.get(looping).copied().unwrap_or(0.0);
    // Devices without Beat/Sync/Trigger keep Loop on/off only.
    let modes = if repeat.is_some() { 4.0 } else { 1.0 };
    let mode = if looping > 0.5 {
        looping.round().clamp(1.0, modes)
    } else {
        0.0
    };
    let beats = repeat
        .and_then(|i| device.values.get(i).copied())
        .unwrap_or(1.0)
        .clamp(0.25, 16.0);
    // Loop Time follows Repeat.
    let loop_time = repeat
        .and_then(|i| device.values.get(i + 1).copied())
        .unwrap_or(0.0)
        .clamp(0.0, 20_000.0)
        / 1000.0;
    [
        ms(0),
        ms(1),
        sustain.clamp(0.0, 100.0) / 100.0,
        ms(3),
        mode,
        beats,
        loop_time,
    ]
}

/// Amp envelope level with its loop mode: Loop repeats Attack+Decay
/// while held, Trigger keeps looping after note-off, Beat restarts every
/// Repeat beats while held and Sync does so on the song beat grid.
/// `beat` is seconds per beat, `start` the note's song time in seconds.
fn env_level(adsr: [f32; 7], t: f64, held: f64, beat: f64, start: f64) -> f32 {
    let [a, d, s, r, mode, beats, back] = adsr;
    let cycle = (a + d + back) as f64;
    let period = beats as f64 * beat;
    // Loop Time: the last `back` seconds of a Loop/Trigger cycle fall
    // linearly from Sustain to zero before the next Attack.
    let looped = |t: f64| {
        let u = t % cycle;
        let fall = u - (a + d) as f64;
        (fall > 0.0).then(|| s * (1.0 - fall / back as f64) as f32)
    };
    let (t, held) = match mode as u8 {
        1 | 4 if cycle > 0.0 && (mode as u8 == 4 || t < held) => {
            if let Some(level) = looped(t) {
                return level;
            }
            (
                t % cycle,
                if mode as u8 == 4 { f64::INFINITY } else { held },
            )
        }
        2 if period > 0.0 && t < held => (t % period, held),
        3 if period > 0.0 && t < held => {
            let first = (start / period).ceil() * period - start;
            (if t < first { t } else { (start + t) % period }, held)
        }
        _ => (t, held),
    };
    amp_adsr([a, d, s, r], t, held)
}

/// LFO Rate (Hz), Amount (%) and, for devices with a filter, LFO to
/// Filter (%), appended at `base`; absent is off.
fn lfo_at(device: &ableton_model::DeviceState, base: usize, pitch: usize) -> [f32; 4] {
    let rate = device
        .values
        .get(base)
        .copied()
        .unwrap_or(5.0)
        .clamp(0.01, 30.0);
    let amount = |i: usize| {
        device
            .values
            .get(base + i)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
            / 100.0
    };
    let cents = device
        .values
        .get(pitch)
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    [rate, amount(1), amount(2), cents]
}

/// Filter envelope params (ms, ms, octaves) appended at `base`; absent
/// is a zero amount.
fn fenv_at(device: &ableton_model::DeviceState, base: usize) -> [f32; 3] {
    let v = |i: usize, d: f32| device.values.get(base + i).copied().unwrap_or(d);
    [
        v(0, 0.0).clamp(0.0, 20_000.0) / 1000.0,
        v(1, 300.0).clamp(0.0, 20_000.0) / 1000.0,
        v(2, 0.0).clamp(-8.0, 8.0),
    ]
}

/// Cutoff swept by the LFO (±4 octaves at full filter depth) and the
/// filter envelope (attack to Amount octaves, then decay back).
fn mod_cutoff(cutoff: f32, lfo: [f32; 4], fenv: [f32; 3], t: f64) -> f64 {
    let lfo_oct = 4.0 * lfo[2] as f64 * (TAU * lfo[0] as f64 * t).sin();
    let env_oct = if fenv[2] == 0.0 {
        0.0
    } else {
        fenv[2] as f64 * amp_adsr([fenv[0], fenv[1], 0.0, 0.0], t, f64::INFINITY) as f64
    };
    (cutoff as f64 * (lfo_oct + env_oct).exp2()).max(20.0)
}

/// Vibrato of a voice with LFO to Pitch: (rate Hz, peak delay seconds)
/// for a delay swing whose slope gives the cents deviation.
fn voice_vibrato(voice: &Voice) -> Option<(f64, f64)> {
    match *voice {
        Voice::Sampler { lfo, .. }
        | Voice::Operator { lfo, .. }
        | Voice::Wavetable { lfo, .. }
        | Voice::Analog { lfo, .. }
        | Voice::Drift { lfo, .. }
            if lfo[3] > 0.0 =>
        {
            let rate = lfo[0] as f64;
            let ratio = (lfo[3] as f64 / 1200.0).exp2() - 1.0;
            Some((rate, ratio / (TAU * rate)))
        }
        _ => None,
    }
}

/// Tremolo gain at `t` seconds: starts at full level and dips by `depth`.
fn voice_tremolo(voice: &Voice, t: f64) -> f32 {
    match *voice {
        Voice::Sampler { lfo, .. }
        | Voice::Operator { lfo, .. }
        | Voice::Wavetable { lfo, .. }
        | Voice::Analog { lfo, .. }
        | Voice::Drift { lfo, .. }
            if lfo[1] > 0.0 =>
        {
            let swing = 0.5 - 0.5 * (TAU * lfo[0] as f64 * t).cos();
            (1.0 - lfo[1] as f64 * swing) as f32
        }
        _ => 1.0,
    }
}

/// The amp envelope of a voice that has one.
fn voice_adsr(voice: &Voice) -> Option<[f32; 7]> {
    match *voice {
        Voice::Sampler { adsr, .. }
        | Voice::Operator { adsr, .. }
        | Voice::Wavetable { adsr, .. }
        | Voice::Analog { adsr, .. }
        | Voice::Drift { adsr, .. } => Some(adsr),
        _ => None,
    }
}

/// Amp envelope level at `t` seconds into a note held for
/// `held` seconds: linear attack, decay to sustain, release to zero.
fn amp_adsr([a, d, s, r]: [f32; 4], t: f64, held: f64) -> f32 {
    let level = |t: f64| -> f64 {
        let (a, d, s) = (a as f64, d as f64, s as f64);
        if t < a {
            t / a
        } else if t < a + d {
            1.0 - (1.0 - s) * (t - a) / d
        } else {
            s
        }
    };
    if t < held {
        level(t) as f32
    } else if r > 0.0 {
        (level(held) * (1.0 - (t - held) / r as f64)).max(0.0) as f32
    } else {
        level(held) as f32
    }
}

/// One sample of a 12 dB/oct TPT state-variable filter: returns
/// [low-pass, band-pass, high-pass]. `res` 0..1 maps Q 0.5 to ~25.
fn svf_tick(state: &mut [f64; 2], v: f64, cutoff: f64, res: f64, sr: f64) -> [f64; 3] {
    let g = (std::f64::consts::PI * cutoff.min(0.45 * sr) / sr).tan();
    let k = 2.0 - 1.96 * res;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let v3 = v - state[1];
    let v1 = a1 * state[0] + a2 * v3;
    let v2 = state[1] + a2 * state[0] + a3 * v3;
    state[0] = 2.0 * v1 - state[0];
    state[1] = 2.0 * v2 - state[1];
    [v2, v1, v - k * v1 - v2]
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Nearest major-scale midi note to `midi` in the scale rooted at `root`.
fn snap_midi(midi: f64, root: i32) -> f64 {
    let mut best = midi.round();
    let mut best_dist = f64::INFINITY;
    for off in -6..=6 {
        let cand = midi.round() + off as f64;
        let pc = ((cand as i32 - root).rem_euclid(12)) as f64;
        if [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0].contains(&pc) && (cand - midi).abs() < best_dist {
            best_dist = (cand - midi).abs();
            best = cand;
        }
    }
    best
}

/// Blend a frequency toward its snapped scale tone by `amount` (0..1).
fn snap_freq(freq: f64, root: i32, amount: f64) -> f64 {
    if amount <= 0.0 || freq <= 0.0 {
        return freq;
    }
    let midi = 69.0 + 12.0 * (freq / 440.0).log2();
    let target = snap_midi(midi, root);
    let snapped = midi + (target - midi) * amount.clamp(0.0, 1.0);
    440.0 * 2f64.powf((snapped - 69.0) / 12.0)
}

fn hash01(seed: u64) -> f64 {
    (splitmix64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

/// Meld LFO waveform (manual §31.8.5): 0 Sine (default, bit-identical to
/// the v2 sine LFOs), 1 Triangle, 2 Square, 3 Ramp Up, 4 Ramp Down,
/// 5 Random sample-and-hold (deterministic hash per cycle, per seed),
/// plus the LFO1 named types 6 Wander (smooth interpolated hash walk),
/// 7 Alternate (sign alternates per cycle), 8 Euclid (E(3,8) pulse
/// pattern, 8 steps per cycle), 9 Pulsate (25% duty pulse train).
/// Kinds 6–9 are LFO1 types; LFO2 selectors clamp to 0–5.
/// Output in -1..=1; `t` is seconds into the note, `rate` in Hz.
fn meld_lfo(kind: u8, rate: f64, t: f64, seed: u64) -> f64 {
    match kind {
        1 => {
            // Triangle starting at 0 rising (like the sine): peak at 1/4.
            let p = (rate * t).rem_euclid(1.0);
            (TAU * p).sin().asin() * (2.0 / std::f64::consts::PI)
        }
        2 => {
            if (rate * t).rem_euclid(1.0) < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        3 => 2.0 * (rate * t).rem_euclid(1.0) - 1.0,
        4 => 1.0 - 2.0 * (rate * t).rem_euclid(1.0),
        5 => {
            let cycle = (rate * t).floor() as u64;
            hash01(seed ^ cycle.wrapping_mul(0x9E37_79B9_7F4A_7C15)) * 2.0 - 1.0
        }
        6 => {
            // Wander: smoothstep interpolation between hashed values
            // at successive cycle boundaries (continuous, bounded).
            let x = rate * t;
            let i = x.floor();
            let f = x - i;
            let s = f * f * (3.0 - 2.0 * f);
            let a = hash01(seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) * 2.0 - 1.0;
            let b = hash01(seed ^ ((i as u64).wrapping_add(1)).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                * 2.0
                - 1.0;
            a + (b - a) * s
        }
        7 => {
            // Alternate: constant sign per cycle, flipping each cycle.
            let cycle = (rate * t).floor() as i64;
            if cycle.rem_euclid(2) == 0 {
                1.0
            } else {
                -1.0
            }
        }
        8 => {
            // Euclid: E(3, 8) pulse pattern over 8 steps per cycle.
            let step = ((rate * t * 8.0).floor() as i64).rem_euclid(8);
            [1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0][step as usize]
        }
        9 => {
            // Pulsate: +1 for the first quarter of each cycle, -1 after.
            if (rate * t).rem_euclid(1.0) < 0.25 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (TAU * rate * t).sin(),
    }
}

/// Meld LFO1 serial FX slot 2 waveshaper (§31.8.5 v1): 0 Off, 1 Soft
/// Clip (tanh, normalized to ±1 peaks), 2 Foldback (triangle fold of
/// 2× input), 3 Rectify. `amt` (0..1) blends raw→shaped, so amt 0 and
/// type 0 are both the identity.
fn meld_lfo_fx_shape(kind: u8, w: f64, amt: f64) -> f64 {
    let a = amt.clamp(0.0, 1.0);
    if kind == 0 || a <= 0.0 {
        return w;
    }
    let shaped = match kind {
        1 => {
            let k = 5.0f64;
            (k * w).tanh() / k.tanh()
        }
        2 => {
            let x = (2.0 * w + 1.0).rem_euclid(4.0);
            if x < 2.0 {
                x - 1.0
            } else {
                3.0 - x
            }
        }
        _ => w.abs(),
    };
    w * (1.0 - a) + shaped * a
}

/// Meld LFO1 serial FX slot 1 slew limiter (§31.8.5 v1): move the
/// previous output toward `w` by at most `max_delta`.
fn meld_lfo_slew(prev: f64, w: f64, max_delta: f64) -> f64 {
    prev + (w - prev).clamp(-max_delta.max(0.0), max_delta.max(0.0))
}

/// Harmonic FM modulator ratio (manual §31.8.3 Ratio macro, v1
/// quantization): the knob sweeps log-scale 0.5x..8x and snaps to the
/// nearest simple ratio (0.5, 1, 1.5, 2, 3, 4, 5, 6, 7, 8 by log
/// distance), so musical ratios land exactly and neighboring knob
/// positions in the same snap zone render identically.
fn meld_fm_ratio(m2: f32) -> f64 {
    let raw = 0.5 * 16f64.powf((m2.clamp(0.0, 100.0) / 100.0) as f64);
    snap_ratio(raw, &[0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])
}

/// Simple Fm ratio (v1 quantization, consistent with Harmonic Fm):
/// log sweep 0.5x..2x snapped to {0.5, 1, 1.5, 2}. Anchors at
/// m2 = 0/50/100 land on 0.5/1/2 exactly (default m2=50 is ratio 1,
/// replacing the previous continuous 1.25 — inaudible at default
/// Amount 0).
fn meld_simple_fm_ratio(m2: f32) -> f64 {
    let raw = 0.5 * 4f64.powf((m2.clamp(0.0, 100.0) / 100.0) as f64);
    snap_ratio(raw, &[0.5, 1.0, 1.5, 2.0])
}

/// Square Sync frequency multiplier (v1 quantization, consistent with
/// the FM ratios): log sweep 0.5x..4x snapped to simple ratios
/// {0.5, 1, 1.5, 2, 3, 4}. Endpoints land on 0.5/4 exactly (previously
/// a linear 0.5..3.5 map); knob 50 snaps to 1.5 (was continuous 2.0).
fn meld_sync_mult(m: f32) -> f64 {
    let raw = 0.5 * 8f64.powf((m.clamp(0.0, 100.0) / 100.0) as f64);
    snap_ratio(raw, &[0.5, 1.0, 1.5, 2.0, 3.0, 4.0])
}

/// Nearest candidate to `raw` by log distance.
fn snap_ratio(raw: f64, candidates: &[f64]) -> f64 {
    candidates
        .iter()
        .copied()
        .min_by(|a, b| {
            (a.ln() - raw.ln())
                .abs()
                .total_cmp(&(b.ln() - raw.ln()).abs())
        })
        .unwrap_or(1.0)
}

/// One Meld macro-oscillator engine type (v3: 0 Basic Shapes morph,
/// 1 Harmonic FM, 2 Sub, 3 Swarm, 4 Noise Loop, 5 Chip, 6 Square Sync,
/// 7 Square 5th, 8 Shepard's Pi, 9 Bitgrunge, 10 Crackle, 11 Rain,
/// 12 Bubble, 13 Dual Basic Shapes, 14 Noisy Shapes, 15 Fold Fm,
/// 16 Squelch, 17 Simple Fm, 18 Tarp, 19 Extratone, 20 Filtered Noise,
/// 21 Chord — every type named in manual §31.8.3; Swarm covers its four
/// waveform variants with sine copies).
#[allow(clippy::too_many_arguments)]
fn meld_osc(
    kind: u8,
    m1: f32,
    m2: f32,
    freq: f64,
    t: f64,
    pitch: u8,
    sr: f64,
    lfo_value: f64,
    fb_state: &mut f64,
) -> f64 {
    let phase = TAU * freq * t;
    let frac = (freq * t).fract();
    // Basic Shapes morph (sine -> triangle -> saw -> square by pos),
    // evaluated at an arbitrary phase (used by Fold Fm's shaped carrier).
    let basic_wave = |morph: f64, pulse: f64, ph: f64, fr: f64| -> f64 {
        let tri = 2.0 * (2.0 * fr - 1.0).abs() - 1.0;
        let saw = 2.0 * fr - 1.0;
        let square = if fr < pulse.clamp(0.01, 0.99) {
            1.0
        } else {
            -1.0
        };
        let waves = [ph.sin(), tri, saw, square];
        // Shape uses a square curve for finer low-end morph control
        // (triangle now centered near knob 58 instead of 33). Clamp
        // the segment index (not the position) so both morph
        // endpoints are exact: pos 0 is pure sine and pos 3 blends
        // fully into the square waveform.
        let shaped = morph.clamp(0.0, 1.0);
        let pos = (shaped * shaped * 3.0).min(3.0);
        let idx = (pos.floor() as usize).min(2);
        let f = pos - idx as f64;
        waves[idx] * (1.0 - f) + waves[idx + 1] * f
    };
    let noise_at = |sample: i64| -> f64 {
        hash01(((pitch as u64) << 32) | (sample as u64 ^ 0x9e37_u64)) * 2.0 - 1.0
    };
    match kind {
        1 => {
            // Harmonic Fm: Amount (m1) = modulation index, Ratio (m2)
            // log-swept 0.5x..8x snapped to simple ratios (see
            // meld_fm_ratio). Default m2=50 lands exactly on 2.0,
            // replacing the previous continuous 2.05. Amount uses a
            // square curve (index = 10*amt^2) for finer low-end
            // control: Amt 0 and 100 keep index 0 and 10, while
            // Amt 50 now sits at index 2.5 instead of 5.
            let ratio = meld_fm_ratio(m2);
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let index = 10.0 * amt * amt;
            (phase + index * (TAU * freq * ratio * t).sin()).sin()
        }
        2 => {
            // Sub: main osc morphs sine->square (m1); sub-osc sine one
            // octave down mixed by m2, normalized by (1 + sub level)
            // so the peak stays bounded at full sub level. The morph
            // crossfade uses a square curve for finer low-end control
            // (endpoints 0/1 unchanged, midpoint at effective morph
            // 0.25). The square pulse width derives from the effective
            // morph position (0.5 - 0.3*morph^2: 50% duty at sine, 20%
            // at full square) since Sub has no free macro for Tone;
            // at morph 0 the square term vanishes so the width has no
            // effect there.
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let morph = amt * amt;
            let sub = m2 as f64 / 100.0;
            let width = (0.5 - 0.3 * morph * morph).clamp(0.05, 0.95);
            let square = if frac < width { 1.0 } else { -1.0 };
            (phase.sin() * (1.0 - morph) + square * morph + (phase * 0.5).sin() * sub) / (1.0 + sub)
        }
        3 => {
            // Swarm: seven detuned copies (spacing from Rate/m2) with a
            // shared slow wobble (Amount/m1), edge voices weighted down.
            // Spacing uses a square curve in cents for finer low-end
            // detune control: endpoints 0/50c unchanged, midpoint now
            // 12.5c instead of 25c.
            let spacing_raw = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let spacing = 50.0 * spacing_raw * spacing_raw;
            // Wobble tracks the engine's post-FX LFO1 value (rate and
            // waveform), replacing the previous fixed 0.5 Hz sine. Its
            // depth couples to spacing: 12.5c base vibrato at spacing 0
            // rising to the previous fixed 25c at spacing 50, so wider
            // swarms wobble proportionally deeper. The coupling growth
            // is quadratic in spacing (midpoint ~15.6c instead of
            // linear 18.75c). Amount uses a square curve for finer
            // low-end control: endpoints 0/100 unchanged, Amt 50 now
            // quarter depth.
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let depth = 12.5 + 12.5 * (spacing / 50.0) * (spacing / 50.0);
            let wobble = lfo_value * amt * amt * depth;
            let mut sum = 0.0;
            let mut norm = 0.0;
            // Voice weights taper Gaussianly with detune distance in
            // cents (sigma widens with spacing), replacing the fixed
            // linear taper: at wide spacing the edge voices sit
            // further down the bell, at narrow spacing they're near
            // unity. Sigma growth uses a square spacing curve
            // (60 + 100*(spacing/50)^2): endpoints 60/160c unchanged,
            // midpoint now 85c instead of 110c. At spacing 0 all
            // weights are 1 (unison identity).
            let sigma = 60.0 + 100.0 * (spacing / 50.0) * (spacing / 50.0);
            for k in -3i32..=3 {
                let wgt = (-0.5 * ((k as f64 * spacing) / sigma).powi(2)).exp();
                let f = freq * 2f64.powf((k as f64 * spacing + wobble) / 1200.0);
                sum += wgt * (TAU * f * t).sin();
                norm += wgt;
            }
            sum / norm.max(1e-6)
        }
        4 => {
            // Noise Loop: short hashed-noise grains loop under the note
            // (Rate/m2 = grains/sec), each grain advancing at the pitch
            // ratio freq/440 so the loop tracks pitch; Amount/m1 fades
            // between the grain loop and raw per-sample noise. Grain
            // content is 4-sample-averaged hash noise (linearly
            // interpolated), and grains overlap-add crossfade over the
            // last 25% of each grain instead of hard-switching hash
            // values at fragment boundaries (which clicked). Rate is
            // a log sweep 2..50 grains/s (10/s at m2=50), matching
            // Meld's other rate/frequency sweeps instead of a linear
            // midpoint of 26/s.
            let frag_hz = 2.0 * 25f64.powf((m2 as f64 / 100.0).clamp(0.0, 1.0));
            let ratio = freq / 440.0;
            let grain_len = (sr / frag_hz * ratio).max(2.0);
            let fade_len = (grain_len * 0.25).max(1.0);
            let hop = (grain_len - fade_len).max(1.0);
            let grain_val = |g: f64, xx: f64| -> f64 {
                let base = g as i64 * 1_000_003;
                let i = xx.floor() as i64;
                let f = xx - xx.floor();
                let avg = |start: i64| -> f64 {
                    (noise_at(start)
                        + noise_at(start + 1)
                        + noise_at(start + 2)
                        + noise_at(start + 3))
                        * 0.25
                };
                avg(base + i) * (1.0 - f) + avg(base + i + 1) * f
            };
            let u = t * sr * ratio;
            let g = (u / hop).floor();
            let x = u - g * hop;
            let stepped = if x < hop {
                grain_val(g, x)
            } else {
                let w = ((x - hop) / fade_len).clamp(0.0, 1.0);
                grain_val(g, x) * (1.0 - w) + grain_val(g + 1.0, x - hop) * w
            };
            let per_sample = noise_at((t * sr).round() as i64);
            // Amount uses a square fade curve for finer low-end
            // control: endpoints 0/1 unchanged, Amt 50 now mixes
            // 25% raw noise instead of 50%.
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let fade = amt * amt;
            stepped * (1.0 - fade) + per_sample * fade
        }
        5 => {
            // Chip (manual §31.8.3 Tone + Rate): pulse-width square
            // (Tone/m1) sample-and-held at a crushed Rate (m2):
            // 100 Hz at 0 to ~204.8 kHz at 100 (above sr = transparent).
            // Tone quantizes the duty to 1/16 timer steps (1/16..15/16),
            // like a hardware pulse divider; m1=50 stays exactly 50%.
            // Tone first passes the same piecewise quadratic ease as
            // Basic Shapes (finer low-width control; anchors preserved).
            let tone = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped_tone = if tone < 0.5 {
                2.0 * tone * tone
            } else {
                1.0 - 2.0 * (1.0 - tone) * (1.0 - tone)
            };
            let width_raw = 0.05 + shaped_tone * 0.9;
            let width = (width_raw * 16.0).round().clamp(1.0, 15.0) / 16.0;
            let rate_hz = 100.0 * 2f64.powf((m2 as f64 / 100.0) * 11.0);
            let qt = (t * rate_hz).floor() / rate_hz;
            if (freq * qt).fract() < width {
                1.0
            } else {
                -1.0
            }
        }
        6 => {
            // Square Sync: osc2 hard-syncs to osc1 — its phase resets
            // every osc1 cycle. Macros are the two frequency
            // multipliers, log-swept 0.5x..4x snapped to simple ratios
            // (see meld_sync_mult). Osc1 pulse duty derives from its
            // own multiplier (0.5 - 0.06*(mult1 - 0.5), clamped
            // 5%..95%): the 0.5x endpoint keeps the previous 50%
            // duty and higher master multipliers narrow the master
            // pulse. Osc2 pulse duty derives from the multiplier
            // ratio (width = 0.5*f1/f2, clamped 5%..95%): equal
            // multipliers keep the previous 50% osc2 duty, higher
            // sync ratios narrow the synced pulse.
            let mult1 = meld_sync_mult(m1);
            let f1 = freq * mult1;
            let f2 = freq * meld_sync_mult(m2);
            let width1 = (0.5 - 0.06 * (mult1 - 0.5)).clamp(0.05, 0.95);
            let sq1 = if (f1 * t).fract() < width1 { 1.0 } else { -1.0 };
            let cycle_start = (f1 * t).floor() / f1;
            let lt = t - cycle_start;
            let width2 = if f2 > 0.0 {
                (0.5 * f1 / f2).clamp(0.05, 0.95)
            } else {
                0.5
            };
            let sq2 = if (f2 * lt).fract() < width2 {
                1.0
            } else {
                -1.0
            };
            (sq1 + sq2) * 0.5
        }
        7 => {
            // Square 5th: a single pulse-width square whose pitch morphs
            // from the root to a perfect fifth above by 5th Amt (m1),
            // rather than two free-running squares crossfaded (which
            // beat against each other at intermediate amounts). The
            // morph is geometric (log pitch): Amt 50 sits halfway in
            // pitch at sqrt(1.5)x, not at the linear-frequency
            // midpoint 1.25x. P Width (m2) derives an endpoint-safe
            // 5%..95% duty through the same piecewise quadratic ease
            // as Basic Shapes Tone (50% at P Width 50, as before;
            // P Width 25 now ~16.3% instead of linear ~27.5%). At Amt
            // 0 this is the plain pulse square; at Amt 100 the pure
            // fifth above.
            let p_width = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped_width = if p_width < 0.5 {
                2.0 * p_width * p_width
            } else {
                1.0 - 2.0 * (1.0 - p_width) * (1.0 - p_width)
            };
            let width = 0.05 + 0.9 * shaped_width;
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let f = freq * 1.5f64.powf(amt);
            if (f * t).fract() < width {
                1.0
            } else {
                -1.0
            }
        }
        8 => {
            // Shepard's Pi: octave-spaced components under a moving bell.
            // Rate 50 is static; below falls, above rises (manual §31.8.3).
            // Octaves (m2) sets the bell travel range, the voice span
            // (half-span = 1 + ceil(octaves)), and the bell width
            // (sigma = octaves/2, replacing the fixed sigma=1): narrow
            // ranges get a tight bell, wide ranges a broad one.
            // Octaves uses a square curve for finer low-end control:
            // endpoints 1/5 octaves unchanged, midpoint now 2 octaves
            // instead of 3.
            // Rate uses a signed-square curve for finer near-static
            // control: endpoints -2/0/+2 unchanged, Rate 75 now rises
            // at +0.5 instead of +1.
            let rate_norm = ((m1 as f64 - 50.0) / 50.0).clamp(-1.0, 1.0);
            let speed = 2.0 * rate_norm.signum() * rate_norm * rate_norm;
            let oct_raw = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let octaves = 1.0 + oct_raw * oct_raw * 4.0;
            // Bell travel = time term (Rate direction/speed) plus an
            // LFO-driven offset. The LFO coupling factor follows the
            // same signed-square Rate curve shifted to 0..2
            // (1 + sign(x)*x^2): anchors Rate 0/50/100 unchanged at
            // 0/1/2, Rate 75 now 1.25 instead of linear 1.5. At Rate
            // 50 the bell is static only when the LFO value is 0, and
            // otherwise follows the engine LFO; at Rate 0 the LFO
            // term vanishes and the bell simply falls.
            let lfo_rate_factor = 1.0 + rate_norm.signum() * rate_norm * rate_norm;
            let travel = t * speed + lfo_value * lfo_rate_factor;
            let center = travel.rem_euclid(2.0 * octaves) - octaves;
            let half_span = 1 + octaves.ceil() as i32;
            let mut sum = 0.0;
            let mut norm = 0.0;
            // Bell width also breathes with |LFO| by the same factor:
            // sigma *= (1 + 0.5*|lfo|*factor), identity at LFO 0 and
            // at Rate 0.
            let sigma = octaves * 0.5 * (1.0 + 0.5 * lfo_value.abs() * lfo_rate_factor);
            for k in -half_span..=half_span {
                let gain = (-0.5 * ((k as f64 - center) / sigma).powi(2)).exp();
                sum += gain * (TAU * freq * 2f64.powi(k) * t).sin();
                norm += gain;
            }
            sum / norm.max(1e-6)
        }
        9 => {
            // Bitgrunge: square at Freq (multiplier from m1) plus
            // sub-octaves counted by Mult (m2): 0 = fundamental only,
            // 100 = +4 sub-octaves (direction fixed from v1's inverted
            // mapping; the default m2=50 still yields 2 subs). Freq
            // is a log sweep over -2..+2 octaves (0.25x..4x, 1x at
            // m1=50), matching Meld's other pitch multipliers
            // instead of a linear frequency midpoint. Freq and Mult
            // occupy both macros, so each voice's pulse derives from
            // its depth: the fundamental stays at 50% and deeper subs
            // narrow progressively to 20% at k=4 (0.5 - 0.3*k/4).
            let f0 = freq * 2f64.powf(-2.0 + 4.0 * (m1 as f64 / 100.0).clamp(0.0, 1.0));
            // Mult blends fractionally between integer sub counts:
            // full voices up to floor(mult), plus the next sub at
            // fractional amplitude. Integer anchors render exactly
            // as before.
            let mult = ((m2 as f64 / 100.0) * 4.0).clamp(0.0, 4.0);
            let full_subs = mult.floor() as usize;
            let blend = mult - full_subs as f64;
            let mut sum = 0.0;
            let mut norm = 0.0;
            let add_voice = |k: usize, amp: f64, sum: &mut f64, norm: &mut f64| {
                let f = f0 / 2f64.powi(k as i32);
                let pulse = 0.5 - 0.3 * (k as f64 / 4.0);
                *sum += amp * if (f * t).fract() < pulse { 1.0 } else { -1.0 };
                *norm += amp;
            };
            for k in 0..=full_subs {
                add_voice(k, 1.0 / (k as f64 + 1.0), &mut sum, &mut norm);
            }
            if blend > 0.0 && full_subs < 4 {
                let k = full_subs + 1;
                add_voice(k, blend / (k as f64 + 1.0), &mut sum, &mut norm);
            }
            // Bit-crush quantization tied to the full sub count: steps
            // halve per sub (16 at Mult 0 — the identity for a plain
            // ±1 square — down to 1 at Mult 100, a ternary output).
            let v = sum / norm.max(1e-6);
            let steps = (16usize >> full_subs).max(1) as f64;
            (v * steps).round() / steps
        }
        10 => {
            // Crackle: sparse decaying pops; Density sets pops/sec,
            // Intensity level. Pop decay follows event spacing at
            // dense settings: tau = min(8 ms, 0.2/density), clamped
            // to at least 3 ms. Low/mid densities retain the fixed
            // 8 ms decay; dense pops shorten toward one fifth of
            // their spacing instead of overlapping into a wash.
            // Pops overlap analytically (sum over the last 4 pops,
            // scaled by 0.5). Density is a log sweep 1..50 pops/s
            // (50^Density; ~7.1/s at midpoint instead of linear 25.5/s),
            // matching Meld's other rate sweeps.
            let density = 50f64.powf((m1 as f64 / 100.0).clamp(0.0, 1.0));
            let tau = (0.2 / density).clamp(0.003, 0.008);
            let cur = (t * density).floor() as i64;
            let mut sum = 0.0;
            for e in (cur - 3)..=cur {
                if e < 0 {
                    continue;
                }
                let age = t - e as f64 / density;
                let h = hash01(((pitch as u64) << 32) | e as u64);
                sum += (h * 2.0 - 1.0) * (-age / tau).exp();
            }
            sum * 0.5 * (m2 as f64 / 100.0)
        }
        11 => {
            // Rain: tonal droplets at the note pitch with jitter,
            // Tone sets the ring time (resonance), Rate the droplet
            // density. Droplets overlap analytically over a window
            // covering roughly three Tone decay times at the current
            // density (4..24 events), instead of a fixed last 4 that
            // truncated long rings at dense rates. The sum is scaled
            // by 0.5*sqrt(4/window) — exactly the previous 0.5 at the
            // minimum window 4 — so wider windows keep comparable
            // RMS instead of accumulating level. Tone sweeps ring
            // time logarithmically 10..210 ms (10*21^Tone), matching
            // Meld's other time/frequency sweeps: endpoints unchanged,
            // midpoint now ~46 ms instead of 110 ms. Rate (m2) likewise
            // sweeps density logarithmically 1..40/s (40^Rate; midpoint
            // ~6.3/s instead of linear 20.5/s).
            let density = 40f64.powf((m2 as f64 / 100.0).clamp(0.0, 1.0));
            let tau = 0.01 * 21f64.powf((m1 as f64 / 100.0).clamp(0.0, 1.0));
            let window = ((3.0 * tau * density).ceil() as i64).clamp(4, 24);
            let cur = (t * density).floor() as i64;
            let mut sum = 0.0;
            for e in (cur - window + 1)..=cur {
                if e < 0 {
                    continue;
                }
                let age = t - e as f64 / density;
                let jitter = 0.9 + 0.2 * hash01(((pitch as u64) << 32) | (e as u64 ^ 0xaa55));
                sum += (TAU * freq * jitter * age).sin() * (-age / tau).exp();
            }
            sum * 0.5 * (4.0 / window as f64).sqrt()
        }
        12 => {
            // Bubble: chirping droplets rising in pitch within each
            // event; Spread randomizes each bubble's pitch excursion
            // and lengthens its lifetime to 1..2 event spacings
            // (1 + Spread), so the previous droplet genuinely
            // overlaps the next instead of ending exactly at the
            // boundary. Both effects use a square Spread curve for
            // finer low-end control: endpoints 0/100 unchanged,
            // midpoint now 1.25 spacings at quarter excursion.
            // Bubbles overlap analytically (sum over the last 4,
            // scaled by 0.5) like Rain. Density (m1) sweeps
            // logarithmically 1..30 bubbles/s (30^Density; midpoint
            // ~5.5/s instead of linear 15.5/s), matching Meld's
            // other rate sweeps.
            let density = 30f64.powf((m1 as f64 / 100.0).clamp(0.0, 1.0));
            let spread_raw = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let spread_amt = spread_raw * spread_raw;
            let lifetime_spacings = 1.0 + spread_amt;
            let cur = (t * density).floor() as i64;
            let mut sum = 0.0;
            for e in (cur - 3)..=cur {
                if e < 0 {
                    continue;
                }
                let age = t - e as f64 / density;
                let p = (age * density / lifetime_spacings).clamp(0.0, 1.0);
                let spread =
                    0.5 + hash01(((pitch as u64) << 32) | (e as u64 ^ 0xbb66)) * spread_amt;
                let chirp = 1.0 + p * spread;
                let env = (std::f64::consts::PI * p).sin();
                sum += (TAU * freq * chirp * age).sin() * env;
            }
            sum * 0.5
        }
        13 => {
            // Dual Basic Shapes: Shape morph + a detuned copy. Detune
            // (m2) is bipolar around unison: knob 50 = 0 cents (both
            // copies identical), 0 = -50 cents, 100 = +50 cents
            // (previously one-sided 0..+50 with the default already
            // detuned +25). The copy's pulse width starts from the
            // detune magnitude (0.5 - 0.3*|cents|/50: 50% at unison,
            // 20% at full detune) since Detune occupies m2 and no free
            // macro remains for Tone in this type, capped by the main
            // voice's effective-morph pulse so both voices share the
            // morph narrowing. The main voice's pulse derives from
            // the effective (square-curved) Shape morph
            // (0.5 - 0.3*shaped^2, as in Sub): irrelevant at the sine
            // endpoint, 20% at the exact square endpoint.
            let morph = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped = morph * morph;
            let main_pulse = (0.5 - 0.3 * shaped * shaped).clamp(0.05, 0.95);
            let detuned = freq * 2f64.powf((m2 as f64 - 50.0) / 1200.0);
            let detune_pulse = 0.5 - 0.3 * ((m2 as f64 - 50.0).abs() / 50.0);
            let copy_pulse = detune_pulse.min(main_pulse);
            let copy = basic_wave(morph, copy_pulse, TAU * detuned * t, (detuned * t).fract());
            (basic_wave(morph, main_pulse, phase, frac) + copy) * 0.5
        }
        14 => {
            // Noisy Shapes: Shape morph plus Rough noise distortion,
            // normalized by (1 + rough*0.5) so the sum stays bounded
            // by 1 at full Rough (previously reached 1.5). The noise is
            // smoothed with a 2-sample average (less aliasing harshness
            // than raw per-sample hash noise); Rough 0 is unchanged.
            // Rough amount uses a square curve for finer low-end
            // control (endpoint 0.5 unchanged, midpoint now 0.125).
            // With Rough occupying m2 there is no free Tone macro, so
            // the square component pulse derives from the effective
            // (square-curved) Shape morph (0.5 - 0.3*shaped^2, as in
            // Sub/Dual): irrelevant at the sine endpoint, 20% duty at
            // the exact square endpoint.
            let idx = (t * sr).round() as i64;
            let rough_raw = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let rough = rough_raw * rough_raw * 0.5;
            let smooth_noise = (noise_at(idx) + noise_at(idx - 1)) * 0.5;
            let morph = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped = morph * morph;
            let pulse = (0.5 - 0.3 * shaped * shaped).clamp(0.05, 0.95);
            (basic_wave(morph, pulse, phase, frac) + smooth_noise * rough) / (1.0 + rough)
        }
        15 => {
            // Fold Fm: FM (Amount/m1) at modulator ratio 1 whose
            // modulator and carrier both take the Shape waveform (m2),
            // then wavefolded at a drive of 1 + Amount*0.25 (triangle
            // fold into [-1, 1]). At Amount 0 the fold is the identity
            // on [-1, 1] and Shape 0/sine is plain sine FM. Amount and
            // Shape occupy both macros, so the square component pulse
            // derives from the effective (square-curved) Shape morph
            // (0.5 - 0.3*shaped^2, as in Sub/Dual/Noisy Shapes) for
            // both modulator and carrier. A
            // dedicated modulator-ratio macro does not exist in the
            // two-macro layout, so ratio stays 1.0 (recorded gap).
            // Amount uses the same square curve as Harmonic FM
            // (index = 10*amt^2, and fold drive follows that index):
            // endpoints 0/10 unchanged, Amt 50 now index 2.5.
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let index = 10.0 * amt * amt;
            let shape = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped = shape * shape;
            let pulse = (0.5 - 0.3 * shaped * shaped).clamp(0.05, 0.95);
            let modulator = basic_wave(shape, pulse, phase, frac);
            let mod_ph = phase + index * modulator;
            let mfrac = (mod_ph / TAU).fract();
            let driven = basic_wave(shape, pulse, mod_ph, mfrac) * (1.0 + index * 0.25);
            let folded = (driven + 1.0).rem_euclid(4.0);
            if folded < 2.0 {
                folded - 1.0
            } else {
                3.0 - folded
            }
        }
        16 => {
            // Squelch: true feedback FM with per-voice state — the
            // previous output sample feeds back into the carrier phase
            // (classic bright-saw feedback FM). Bounded by the sine, so
            // stable at any feedback; fb=0 is plain sine FM. Amount
            // uses the same square curve as Harmonic/Fold FM
            // (index = 10*amt^2): endpoints 0/10 unchanged, Amt 50
            // now index 2.5 instead of 5. Feedback (m2) uses the same
            // square curve scaled to 0..3: endpoints 0/3 unchanged,
            // midpoint now 0.75 instead of 1.5, keeping mid-knob
            // feedback in the stable bright regime for longer.
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let index = 10.0 * amt * amt;
            let fb_amt = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let fb = 3.0 * fb_amt * fb_amt;
            let y = (phase + index * phase.sin() + fb * *fb_state).sin();
            *fb_state = y;
            y
        }
        17 => {
            // Simple Fm: sine FM, gentler index than Harmonic Fm and a
            // quantized ratio sweep over 0.5x..2x (see meld_simple_fm_ratio).
            // Amount uses the same square curve as Harmonic Fm scaled
            // to this range (index = 5*amt^2): endpoints 0 and 5 are
            // unchanged, Amt 50 now sits at index 1.25 instead of 2.5.
            let ratio = meld_simple_fm_ratio(m2);
            let amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let index = 5.0 * amt * amt;
            (phase + index * (TAU * freq * ratio * t).sin()).sin()
        }
        18 => {
            // Tarp: viscous smear — true stateful one-pole lag (per-voice
            // state in fb_state) whose time constant grows with Decay
            // (0.5 ms..25 ms log), plus Tone-scaled grit noise. The
            // lag accumulates from zero at note start (real attack
            // smear), replacing the previous analytic steady-state
            // magnitude/phase approximation. Tone uses a square
            // curve for the grit crossfade (finer low-end control):
            // endpoints 0/100 unchanged, Tone 50 now mixes 25% of
            // the previous grit amount instead of 50%.
            let tau = 0.0005 * 50f64.powf((m1 as f64 / 100.0).clamp(0.0, 1.0));
            let coeff = 1.0 - (-1.0 / (tau * sr).max(1.0)).exp();
            *fb_state += coeff * (phase.sin() - *fb_state);
            let idx = (t * sr).round() as i64;
            let tone = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let grit = tone * tone;
            *fb_state * (1.0 - grit * 0.3) + noise_at(idx) * grit * 0.2
        }
        19 => {
            // Extratone: pitch multiplier from Pitch macro with an
            // exponential pitch envelope (Env Amount) at note start.
            // Env Amount uses a square curve for finer low-end
            // control: endpoints 0/1 unchanged, midpoint now 0.25
            // instead of 0.5 of the pitch-envelope excursion.
            let mult = 2f64.powf((m1 as f64 - 50.0) / 25.0);
            let env_raw = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let env_amt = env_raw * env_raw;
            let extra_cycles = env_amt * 0.05 * (1.0 - (-t / 0.05).exp());
            (TAU * freq * mult * (t + extra_cycles)).sin()
        }
        20 => {
            // Filtered Noise: moving-average bandpass over hashed noise.
            // Freq macro sets the short-window center (log 100 Hz..8 kHz),
            // Width sets the long-window span with a guaranteed minimum
            // separation (long >= 1.5x short) so Width 0 is the narrowest
            // band, not silence (previously long == short gave exactly 0).
            // Width uses a square curve for finer low-end control:
            // endpoints 1.5x/9x unchanged, midpoint now 3.375x instead
            // of 5.25x the short window.
            let center = 100.0 * 80f64.powf((m1 as f64 / 100.0).clamp(0.0, 1.0));
            // Clamp raised 64 -> 128 so the 100 Hz endpoint is
            // actually reachable at 44.1/48 kHz (needs ~110/120
            // samples); the old clamp bottomed out near 172 Hz.
            let short = ((sr / (center * 4.0)).round() as i64).clamp(1, 128);
            let width = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let long = ((short as f64 * (1.5 + width * width * 7.5)).round() as i64)
                .clamp(short + 1, 4096);
            let idx = (t * sr).round() as i64;
            let avg = |from: i64, to: i64| -> f64 {
                let mut sum = 0.0f64;
                let mut n = 0.0f64;
                for k in from..=to {
                    sum += noise_at(idx + k);
                    n += 1.0;
                }
                sum / n.max(1.0)
            };
            (avg(-short, short) - avg(-long, long)) * 4.0
        }
        21 => {
            // Chord: four saws on a chord shape (Shape), rotated by
            // Inversion. Shape crossfades between adjacent shapes
            // (semitone lerp per voice) instead of hard-switching at
            // zone boundaries; endpoints are pure: m1=0 is shape 0 and
            // m1=100 is shape 5, exactly as before. Shape position uses
            // a square curve for finer low-shape control (midpoint now
            // pos 1.25 instead of linear 2.5). Inversion likewise
            // blends fractionally between rotations (semitone lerp)
            // instead of switching at quarter-knob boundaries;
            // integer rotation anchors are unchanged.
            let shapes: [[i32; 4]; 6] = [
                [0, 4, 7, 12],
                [0, 3, 7, 12],
                [0, 4, 7, 11],
                [0, 5, 7, 12],
                [0, 3, 6, 12],
                [0, 4, 8, 12],
            ];
            let shape_amt = (m1 as f64 / 100.0).clamp(0.0, 1.0);
            let pos = (5.0 * shape_amt * shape_amt).clamp(0.0, 5.0);
            let idx = pos.floor().min(4.0) as usize;
            let frac = pos - idx as f64;
            let rot_pos = ((m2 as f64 / 100.0) * 4.0).clamp(0.0, 4.0);
            let rot = rot_pos.floor().min(4.0) as usize;
            let rot_frac = rot_pos - rot as f64;
            let next_rot = (rot + 1).min(4);
            let mut sum = 0.0;
            for i in 0..4 {
                let semi_at = |r: usize| -> f64 {
                    let semi_a = shapes[idx][(i + r) % 4] + 12 * ((i + r) / 4) as i32;
                    let semi_b = shapes[idx + 1][(i + r) % 4] + 12 * ((i + r) / 4) as i32;
                    semi_a as f64 * (1.0 - frac) + semi_b as f64 * frac
                };
                let semi = semi_at(rot) * (1.0 - rot_frac) + semi_at(next_rot) * rot_frac;
                let f = freq * 2f64.powf(semi / 12.0);
                sum += 2.0 * (f * t).fract() - 1.0;
            }
            sum * 0.25
        }
        _ => {
            // Basic Shapes: morph sine -> triangle -> saw -> square.
            // Tone (m2) derives the square component's pulse width
            // over an endpoint-safe 5%..95% range through a piecewise
            // quadratic ease (50% at Tone 50, as before; Tone 25 now
            // ~16.3% instead of linear ~27.5%). At morph 0 the sine
            // endpoint makes the pulse irrelevant; at morph 1 the
            // now-exact square endpoint exposes the derived duty.
            let tone = (m2 as f64 / 100.0).clamp(0.0, 1.0);
            let shaped_tone = if tone < 0.5 {
                2.0 * tone * tone
            } else {
                1.0 - 2.0 * (1.0 - tone) * (1.0 - tone)
            };
            let pulse = 0.05 + 0.9 * shaped_tone;
            basic_wave(m1 as f64 / 100.0, pulse, phase, frac)
        }
    }
}

/// One Meld engine filter (manual §31.8.9): 0 one-pole LP, 1 SVF with
/// L-B-H-N morph, 2 MS2 LP, 3 MS2 HP, 4 six-stage Phaser, 5 Comb+
/// (feedforward), 6 Comb− (feedback), 7 EQ Peak, 8 EQ Notch, 9 OSR BP,
/// 10 LP Crunch, 11 LP Switched Res, 12 Filther, 13 Redux resampling,
/// 14 Vowel formant morph, 15 Plate Resonator, 16 Membrane Resonator.
/// `morph` is the morph/Q macro (0..1); `drive_db` pre-saturates SVF/MS2;
/// `macro2` is the per-type second macro (0..1, 0.5 = neutral/v1 sound):
/// SVF/OSR resonance, MS2 feedback, Phaser sweep rate, Comb+ feedback,
/// Comb- damping, EQ/Vowel Q factor, LP Crunch input gain, Switched-Res
/// feedback, Filther diode threshold, Redux rate factor, Plate/Membrane
/// mode-decay tilt.
/// Plate/Membrane modal ratios for the 32-mode resonator banks
/// (manual §31.8.9 counts 32 modes). The first 8 ratios are the v1
/// bank values (preserved so low modes render as before); modes 9–32
/// continue the sequence with geometrically decaying spacing
/// (×0.95 per step), an approximation — the exact modal ratios are
/// not in our catalog (unknown #8).
fn meld_modal_ratios(plate: bool) -> [f64; 32] {
    let base: [f64; 8] = if plate {
        [1.0, 2.32, 4.16, 5.43, 6.79, 8.21, 9.69, 11.4]
    } else {
        [1.0, 2.295, 3.598, 4.903, 5.863, 6.706, 7.5, 8.27]
    };
    let mut ratios = [0.0f64; 32];
    ratios[..8].copy_from_slice(&base);
    let mut inc = base[7] - base[6];
    let mut r = base[7];
    for slot in &mut ratios[8..] {
        inc *= 0.95;
        r += inc;
        *slot = r;
    }
    ratios
}

/// Chamberlin SVF coefficient clamp for stability: the state matrix
/// is stable iff f² + 2fr < 4 (Jury criterion), which the default
/// 12 kHz cutoff violated at r=0.6 (f=1.51: 4.09 > 4, states blew up
/// to NaN). Clamp f to f² + 2fr <= 3.6 with margin.
fn meld_svf_stable_f(f: f32, r: f32) -> f32 {
    let f_max = -r + (r * r + 3.6).sqrt();
    f.min(f_max.max(0.01))
}

#[allow(clippy::too_many_arguments)]
fn meld_filter(
    kind: u8,
    x: f32,
    cutoff: f32,
    morph: f32,
    drive_db: f32,
    macro2: f32,
    sr: f64,
    t: f64,
    svf: &mut [f32; 2],
    ph: &mut [f32; 6],
    eq: &mut [f32; 4],
    eq2: &mut [f32; 4],
    modal: &mut [[f32; 4]; 32],
    comb: &mut [f32],
    comb_pos: usize,
) -> f32 {
    let drive_g = db_gain(drive_db);
    let saturate = |v: f32| -> f32 {
        if drive_db > 0.0 {
            (v * drive_g).tanh() / drive_g.sqrt().max(1.0)
        } else {
            v
        }
    };
    match kind {
        1 => {
            // Chamberlin SVF; morph blends LP -> BP -> HP -> Notch outputs.
            let input = saturate(x);
            let f =
                (2.0 * (std::f64::consts::PI * cutoff as f64 / sr).sin()).clamp(0.01, 1.8) as f32;
            let r = (1.2 - macro2 * 1.2).clamp(0.02, 0.99);
            let f = meld_svf_stable_f(f, r);
            svf[0] += f * svf[1];
            let hp = input - svf[0] - svf[1] * r;
            svf[1] += f * hp;
            let lp = svf[0];
            let bp = svf[1];
            let notch = hp + lp;
            let outs = [lp, bp, hp, notch];
            let pos = (morph.clamp(0.0, 1.0) * 3.0).min(2.999);
            let idx = pos.floor() as usize;
            let frac = pos - idx as f32;
            outs[idx] * (1.0 - frac) + outs[idx + 1] * frac
        }
        2 => {
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            let fb = ((macro2 - 0.5) * 1.6).clamp(-0.8, 0.8);
            let sat = saturate((x + eq[0] * fb) * drive_g.max(1.0));
            svf[0] += (a as f32) * (sat - svf[0]);
            let out = (svf[0] * 1.5).tanh();
            eq[0] = out;
            out
        }
        3 => {
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            let fb = ((macro2 - 0.5) * 1.6).clamp(-0.8, 0.8);
            let sat = saturate((x + eq[0] * fb) * drive_g.max(1.0));
            svf[0] += (a as f32) * (sat - svf[0]);
            let out = sat - svf[0];
            eq[0] = out;
            out
        }
        4 => {
            // Six-stage phaser, coefficient swept slowly, morph = feedback.
            let sweep_rate = 0.5 * (2.0 * macro2).powi(2);
            let sweep = 1.0 + 0.3 * (TAU * sweep_rate as f64 * t).sin();
            let c = (-TAU * (cutoff as f64 * sweep) / sr).exp() as f32;
            let feedback = morph.clamp(0.0, 1.0) * 0.7;
            let mut signal = x + eq[0] * feedback;
            for stage in ph.iter_mut() {
                let y = -c * signal + *stage;
                *stage = signal + c * y;
                signal = y;
            }
            eq[0] = signal;
            signal
        }
        5 | 6 => {
            if comb.is_empty() {
                return x;
            }
            let at = comb_pos % comb.len();
            if kind == 5 {
                let y = x + comb[at] * morph;
                let fb = ((macro2 - 0.5) * 1.4).clamp(-0.7, 0.7);
                comb[at] = x + y * fb;
                y
            } else {
                let y = x + comb[at] * morph;
                let damp = ((macro2 - 0.5) * 2.0).clamp(0.0, 1.0);
                if damp <= 0.0 {
                    comb[at] = y;
                } else {
                    let ca = 1.0 - damp * 0.9;
                    svf[0] += ca * (y - svf[0]);
                    comb[at] = svf[0];
                }
                y
            }
        }
        7 | 8 => {
            let w = TAU * cutoff as f64 / sr;
            let q = (0.5 + morph as f64 * 3.5).max(0.1) * (0.25 + macro2 as f64 * 1.5);
            let (b0, b1, b2, a1, a2) = if kind == 7 {
                let gain_db = (morph as f64 - 0.5) * 24.0;
                let big_a = 10f64.powf(gain_db / 40.0);
                let alpha = w.sin() / (2.0 * q);
                let cos_w = w.cos();
                (
                    1.0 + alpha * big_a,
                    -2.0 * cos_w,
                    1.0 - alpha * big_a,
                    -2.0 * cos_w,
                    1.0 - alpha / big_a,
                )
            } else {
                let alpha = w.sin() / (2.0 * q);
                let cos_w = w.cos();
                (1.0, -2.0 * cos_w, 1.0, -2.0 * cos_w, 1.0 - alpha)
            };
            let a0 = if kind == 7 {
                let (alpha, big_a) = {
                    let gain_db = (morph as f64 - 0.5) * 24.0;
                    let big_a = 10f64.powf(gain_db / 40.0);
                    (w.sin() / (2.0 * q), big_a)
                };
                1.0 + alpha / big_a
            } else {
                1.0 + w.sin() / (2.0 * q)
            };
            let (nb0, nb1, nb2, na1, na2) = (
                (b0 / a0) as f32,
                (b1 / a0) as f32,
                (b2 / a0) as f32,
                (a1 / a0) as f32,
                (a2 / a0) as f32,
            );
            let y = nb0 * x + nb1 * eq[0] + nb2 * eq[1] - na1 * eq[2] - na2 * eq[3];
            eq[1] = eq[0];
            eq[0] = x;
            eq[3] = eq[2];
            eq[2] = y;
            y
        }
        9 => {
            // OSR: SVF band-pass with hard diode limiting on the resonance.
            let input = saturate(x);
            let f =
                (2.0 * (std::f64::consts::PI * cutoff as f64 / sr).sin()).clamp(0.01, 1.8) as f32;
            let r = (1.2 - macro2 * 1.2).clamp(0.02, 0.99);
            let f = meld_svf_stable_f(f, r);
            svf[0] += f * svf[1];
            let hp = input - svf[0] - svf[1] * r;
            svf[1] += f * hp;
            let bp = svf[1];
            bp.clamp(-1.0, 1.0) * (1.0 + drive_db / 24.0)
        }
        10 => {
            // LP Crunch: low-pass whose own distortion feeds back into itself.
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            let fb = morph.clamp(0.0, 1.0) * 0.9;
            let driven = (x * (0.5 + macro2) * drive_g.max(1.0) + svf[0] * fb).tanh();
            svf[0] += a as f32 * (driven - svf[0]);
            svf[0]
        }
        11 => {
            // LP Switched Res: switched-resistor downsampling (sample and
            // hold at the Morph-set rate) into the cutoff low-pass. Higher
            // Morph = lower switch rate = more crushed (manual).
            let rate_hz = 8000.0 * (0.02f64).powf(morph.clamp(0.0, 1.0) as f64);
            let period = ((sr / rate_hz).round() as usize).max(1);
            if !comb.is_empty() && comb_pos.is_multiple_of(period) {
                comb[0] = x;
            }
            let held = if comb.is_empty() { x } else { comb[0] };
            let fb = ((macro2 - 0.5) * 1.4).clamp(-0.7, 0.7);
            let held = held + svf[0] * fb;
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            svf[0] += a as f32 * (held - svf[0]);
            svf[0]
        }
        12 => {
            // Filther: hard diode clip at the input, soft saturation out.
            let thresh = (0.7 * (1.5 - macro2)).clamp(0.1, 1.2);
            let hard = (x * drive_g.max(1.0)).clamp(-thresh, thresh) / thresh;
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            svf[0] += a as f32 * (hard - svf[0]);
            (svf[0] * 1.5).tanh()
        }
        13 => {
            // Redux filter: sample-rate reduction (rate from Cutoff) plus
            // bit crushing (depth from Morph), blended by fixed half.
            let period = ((sr / (cutoff.max(100.0) as f64 * (0.25 + macro2 as f64 * 1.5))).round()
                as usize)
                .max(1);
            if comb_pos.is_multiple_of(period) {
                comb[0] = x;
            }
            let held = comb[0];
            let bits = 16.0 - morph.clamp(0.0, 1.0) * 12.0;
            let steps = 2f32.powf(bits - 1.0).max(1.0);
            let crushed = (held * steps).round() / steps;
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            svf[0] += a as f32 * (held - svf[0]);
            // Morph (Lofi) blends filtered held signal <-> crushed artifacts.
            svf[0] * (1.0 - morph) + crushed * morph
        }
        14 => {
            // Vowel: two RBJ peaking formants morphing a->e->i->o->u.
            let vowels = [
                (730.0f32, 1090.0f32),
                (530.0, 1840.0),
                (270.0, 2290.0),
                (570.0, 840.0),
                (440.0, 1020.0),
            ];
            let pos = (morph.clamp(0.0, 1.0) * 4.0).min(3.999);
            let idx = pos.floor() as usize;
            let frac = pos - idx as f32;
            let f1 = vowels[idx].0 * (1.0 - frac) + vowels[idx + 1].0 * frac;
            let f2 = vowels[idx].1 * (1.0 - frac) + vowels[idx + 1].1 * frac;
            let peak = |input: f32, freq: f32, state: &mut [f32; 4]| -> f32 {
                let w = TAU * freq as f64 / sr;
                let big_a = 10f64.powf(9.0 / 40.0);
                let alpha = w.sin() / (2.0 * (0.25 + macro2 as f64 * 1.5));
                let cos_w = w.cos();
                let a0 = 1.0 + alpha / big_a;
                let nb0 = ((1.0 + alpha * big_a) / a0) as f32;
                let nb1 = ((-2.0 * cos_w) / a0) as f32;
                let nb2 = ((1.0 - alpha * big_a) / a0) as f32;
                let na1 = ((-2.0 * cos_w) / a0) as f32;
                let na2 = ((1.0 - alpha / big_a) / a0) as f32;
                let y =
                    nb0 * input + nb1 * state[0] + nb2 * state[1] - na1 * state[2] - na2 * state[3];
                state[1] = state[0];
                state[0] = input;
                state[3] = state[2];
                state[2] = y;
                y
            };
            let after_f1 = peak(x, f1, eq);
            peak(after_f1, f2, eq2)
        }
        15 | 16 => {
            // Plate / Membrane modal resonators: a bank of peaking
            // biquads at modal ratios around the Cutoff fundamental; Morph
            // sets their Q. 32 modes (see meld_modal_ratios).
            let ratios = meld_modal_ratios(kind == 15);
            let q = 0.7 + morph.clamp(0.0, 1.0) as f64 * 8.0;
            let mut sum = 0.0f32;
            for (mode, state) in modal.iter_mut().enumerate() {
                let f = cutoff as f64 * ratios[mode];
                if f >= sr * 0.45 {
                    continue;
                }
                let w = TAU * f / sr;
                let alpha = w.sin() / (2.0 * q);
                let cos_w = w.cos();
                let a0 = 1.0 + alpha;
                let nb0 = ((1.0 + alpha) / a0) as f32;
                let nb1 = ((-2.0 * cos_w) / a0) as f32;
                let nb2 = ((1.0 - alpha) / a0) as f32;
                let na1 = ((-2.0 * cos_w) / a0) as f32;
                let na2 = ((1.0 - alpha) / a0) as f32;
                let y = nb0 * x + nb1 * state[0] + nb2 * state[1] - na1 * state[2] - na2 * state[3];
                state[1] = state[0];
                state[0] = x;
                state[3] = state[2];
                state[2] = y;
                sum += if macro2 == 0.5 {
                    y / (mode as f32 + 1.0)
                } else {
                    y / (mode as f32 + 1.0).powf(0.5 + macro2)
                };
            }
            sum * 0.5
        }
        _ => {
            let a = 1.0 - (-TAU * cutoff as f64 / sr).exp();
            svf[0] += a as f32 * (x - svf[0]);
            svf[0]
        }
    }
}

/// Render a MIDI clip through `voice`: one note at a time, placed at clip start plus note start.
#[allow(clippy::too_many_arguments)]
fn render_notes(
    clip: &Clip,
    mix: &mut Mixdown,
    frames: usize,
    sample_rate: u32,
    tempo: f64,
    gains: [f32; 2],
    voice: Voice,
    robin: Option<&[Voice]>,
    loaded: Option<&Mixdown>,
) {
    let [gain_l, gain_r] = gains;
    let sr = sample_rate as f64;
    let attack = (0.005 * sr).max(1.0);
    let release = (0.02 * sr).max(1.0);
    let step_sec = if tempo > 0.0 { 15.0 / tempo } else { 0.125 };
    let beat_sec = if tempo > 0.0 { 60.0 / tempo } else { 0.5 };
    let mut prev_freq: Option<f64> = None;
    // Meld voice management (§31.8.11 v1): precompute per-note plans —
    // a truncation time when the note is voice-stolen (steps-model:
    // when a new note starts while `cap` voices are still sounding,
    // the oldest is cut) and a legato time offset continuing the
    // previous voice's envelope clock in Mono+Legato. Mono is cap 1.
    // Non-Meld voices (and Poly at the default 12 voices with no
    // overlap beyond it) keep empty plans = current behaviour.
    let meld_plans: Vec<(Option<f64>, f64)> = {
        let mut plans = vec![(None, 0.0f64); clip.notes.len()];
        if let Voice::Meld {
            voice_mono,
            poly_voices,
            legato,
            a_rel,
            b_rel,
            link_env,
            ..
        } = voice
        {
            let cap = if voice_mono {
                1usize
            } else {
                poly_voices.max(1)
            };
            let rel_ms = if link_env { a_rel } else { a_rel.max(b_rel) } as f64 / 1000.0;
            let mut entries: Vec<(usize, f64, f64, f64)> = clip
                .notes
                .iter()
                .enumerate()
                .map(|(idx, n)| {
                    let groove = groove_offset(idx, clip.groove_amount, step_sec);
                    let start = (clip.start + n.start + groove).max(0.0);
                    let end_dur = start + n.duration.max(0.01);
                    (idx, start, end_dur, end_dur + rel_ms)
                })
                .collect();
            entries.sort_by(|a, b| a.1.total_cmp(&b.1));
            let mut active: std::collections::VecDeque<(usize, f64)> =
                std::collections::VecDeque::new();
            let mut chain_start: Option<f64> = None;
            let mut prev_end_dur = f64::NEG_INFINITY;
            for (idx, start, end_dur, end_rel) in entries {
                while matches!(active.front(), Some(&(_, end)) if end <= start) {
                    active.pop_front();
                }
                if active.len() >= cap {
                    if let Some((stolen_idx, _)) = active.pop_front() {
                        plans[stolen_idx].0 = Some(start);
                    }
                }
                let mut t_offset = 0.0;
                if voice_mono && legato {
                    match chain_start {
                        Some(cs) if start <= prev_end_dur + 1e-9 => {
                            t_offset = start - cs;
                        }
                        _ => chain_start = Some(start),
                    }
                }
                plans[idx].1 = t_offset;
                active.push_back((idx, end_rel));
                prev_end_dur = end_dur;
            }
        }
        plans
    };
    // Looplet sample source (Live 13 row 12 v1): the clip's wav, read
    // once per clip render; playheads loop its Start..End region.
    // No readable source falls back to the synth playheads.
    let want_looplet_sample = matches!(voice, Voice::Looplet { .. })
        || robin.is_some_and(|vs| vs.iter().any(|v| matches!(v, Voice::Looplet { .. })));
    let looplet_sample: Option<Mixdown> = if want_looplet_sample {
        clip.source
            .as_ref()
            .and_then(|p| read_wav(Path::new(p)).ok())
    } else {
        None
    };
    // Round Robin ranks: chronological position of each note (by
    // start, then pitch), cycling through the rack's chain voices.
    let robin_rank: Vec<usize> = {
        let mut order: Vec<usize> = (0..clip.notes.len()).collect();
        order.sort_by(|&a, &b| {
            clip.notes[a]
                .start
                .total_cmp(&clip.notes[b].start)
                .then(clip.notes[a].pitch.cmp(&clip.notes[b].pitch))
        });
        let mut rank = vec![0usize; clip.notes.len()];
        for (r, idx) in order.iter().enumerate() {
            rank[*idx] = r;
        }
        rank
    };
    for (note_index, note) in clip.notes.iter().enumerate() {
        let voice = match robin {
            Some(voices) if !voices.is_empty() => voices[robin_rank[note_index] % voices.len()],
            _ => voice,
        };
        let (skip, span, gain) = match voice {
            Voice::Sine => (0.0, 1.0, 1.0),
            // With a sample, Start/End select the sample region below.
            Voice::Simpler { gain, .. } if loaded.is_some() => (0.0, 1.0, gain),
            Voice::Simpler { start, end, gain } => {
                let span = ((end - start) / 100.0).clamp(0.01, 1.0);
                (start / 100.0, span, gain)
            }
            Voice::Drum { gain } => (0.0, 1.0, gain),
            Voice::DrumSynth { gain, .. } => (0.0, 1.0, gain),
            Voice::Sampler { gain, .. } if loaded.is_some() => (0.0, 1.0, gain),
            Voice::Sampler {
                start, end, gain, ..
            } => {
                let span = ((end - start) / 100.0).clamp(0.01, 1.0);
                (start / 100.0, span, gain)
            }
            Voice::Looplet { gain, .. } => (0.0, 1.0, gain),
            Voice::Operator { gain, .. } => (0.0, 1.0, gain),
            Voice::Wavetable { gain, .. } => (0.0, 1.0, gain),
            Voice::Analog { gain, .. } => (0.0, 1.0, gain),
            Voice::Pluck { gain, .. } => (0.0, 1.0, gain),
            Voice::Collision { gain, .. } => (0.0, 1.0, gain),
            Voice::Electric { gain, .. } => (0.0, 1.0, gain),
            Voice::Drift { gain, .. } => (0.0, 1.0, gain),
            Voice::Meld { gain, .. } => (0.0, 1.0, gain),
        };
        let note_len = note.duration.max(0.01) * span as f64;
        let groove = groove_offset(note_index, clip.groove_amount, step_sec);
        let start = ((clip.start + note.start + note.duration * skip as f64 + groove).max(0.0) * sr)
            .round() as usize;
        let length = (note_len * sr).round() as usize;
        // Meld notes ring out over their release segment past the note end.
        let length = if let Voice::Meld {
            a_rel,
            b_rel,
            link_env,
            ..
        } = voice
        {
            let rel = if link_env { a_rel } else { a_rel.max(b_rel) };
            length + ((rel as f64 / 1000.0) * sr).round() as usize
        } else if let Some(adsr) = voice_adsr(&voice) {
            // Notes ring out over their amp envelope Release.
            length + (adsr[3] as f64 * sr).round() as usize
        } else {
            length
        };
        // Voice-stealing truncation (Meld plans; empty for other voices).
        let (trunc_end_sec, t_offset_sec) =
            meld_plans.get(note_index).copied().unwrap_or((None, 0.0));
        let length = if let Some(te) = trunc_end_sec {
            let end_frame = (te * sr).round() as usize;
            if end_frame > start {
                length.min(end_frame - start)
            } else {
                0
            }
        } else {
            length
        };
        let freq = 440.0 * 2f64.powf((note.pitch as f64 - 69.0) / 12.0);
        // Meld key tracking: 100% follows the note, 0% pins to C3 (pitch 60).
        let base_freq = if let Voice::Meld { key_track, .. } = voice {
            let tracked = 60.0 + (note.pitch as f64 - 60.0) * (key_track as f64 / 100.0);
            440.0 * 2f64.powf((tracked - 69.0) / 12.0)
        } else {
            freq
        };
        let amp = 0.2 * (note.velocity as f32 / 127.0) * gain;
        // LFO1 FX slot-1 state (slew previous value / lag state).
        let mut meld_lfo_fx_a = 0.0f64;
        let mut meld_lfo_fx_b = 0.0f64;
        // Squelch feedback-FM state, per stacked voice per engine.
        let mut meld_fb_a = [0.0f64; 4];
        let mut meld_fb_b = [0.0f64; 4];
        // Per-note physical-model state (pluck line, drift low-pass).
        let mut pluck_line: Vec<f32> = Vec::new();
        let mut pluck_pos = 0usize;
        // Bouncing-hammer second strike: the shaped first excitation.
        let mut pluck_init: Vec<f32> = Vec::new();
        let mut drift_lp = 0.0f32;
        // Operator modulator feedback and Tone low-pass state.
        let mut op_fb = 0.0f64;
        let mut op_lp = 0.0f32;
        // Analog filter (TPT state-variable) integrator state.
        let mut an_svf = [0.0f64; 2];
        let mut an_svf2 = [0.0f64; 2];
        let mut an_noise = 0.0f64;
        let mut an_svf3 = [0.0f64; 2];
        // Sampler filter: two cascaded stages for 24 dB.
        let mut smp_svf = [[0.0f64; 2]; 2];
        // Per-stacked-voice filter state (index 0..4 = stacked voice):
        // each stacked copy runs through its own filter instance.
        let mut meld_svf_a = [[0.0f32; 2]; 4];
        let mut meld_svf_b = [[0.0f32; 2]; 4];
        let mut meld_ph_a = [[0.0f32; 6]; 4];
        let mut meld_ph_b = [[0.0f32; 6]; 4];
        let mut meld_eq_a = [[0.0f32; 4]; 4];
        let mut meld_eq_b = [[0.0f32; 4]; 4];
        let mut meld_eq2_a = [[0.0f32; 4]; 4];
        let mut meld_eq2_b = [[0.0f32; 4]; 4];
        let mut meld_modal_a = [[[0.0f32; 4]; 32]; 4];
        let mut meld_modal_b = [[[0.0f32; 4]; 32]; 4];
        let (comb_len_a, comb_len_b) = if let Voice::Meld {
            a_cutoff, b_cutoff, ..
        } = voice
        {
            (
                ((sr / a_cutoff as f64).round() as usize).clamp(1, 8192),
                ((sr / b_cutoff as f64).round() as usize).clamp(1, 8192),
            )
        } else {
            (1, 1)
        };
        let mut meld_comb_a: Vec<Vec<f32>> = vec![vec![0.0f32; comb_len_a]; 4];
        let mut meld_comb_b: Vec<Vec<f32>> = vec![vec![0.0f32; comb_len_b]; 4];
        // With vibrato the note renders into a buffer first, then is read
        // through a delay swinging at the LFO rate (pitch = 1 - delay'):
        // flat first, then sharp, with no delay at the note start.
        let vibrato = voice_vibrato(&voice);
        let mut vib_buf: Option<Vec<f32>> = vibrato.map(|_| Vec::with_capacity(length));
        for i in 0..length {
            let out = start + i;
            if out >= frames {
                break;
            }
            let env = match voice {
                Voice::Drum { .. } => (-(i as f64) / (0.12 * sr)).exp() as f32,
                Voice::DrumSynth { decay, .. } => {
                    (-(i as f64) / (decay as f64 * sr).max(1.0)).exp() as f32
                }
                _ => {
                    (if (i as f64) < attack {
                        i as f64 / attack
                    } else if i + release as usize >= length {
                        ((length - i) as f64 / release).clamp(0.0, 1.0)
                    } else {
                        1.0
                    }) as f32
                        * voice_adsr(&voice).map_or(1.0, |a| {
                            env_level(a, i as f64 / sr, note_len, beat_sec, start as f64 / sr)
                        })
                        * voice_tremolo(&voice, i as f64 / sr)
                }
            };
            let sample = match voice {
                Voice::DrumSynth {
                    decay,
                    tone,
                    engine,
                    ..
                } => {
                    let tau = (decay as f64 * sr).max(1.0);
                    let cycles = tone as f64
                        * (0.25 * i as f64 + 0.75 * tau * (1.0 - (-(i as f64) / tau).exp()))
                        / sr;
                    // Engine family (v2: 21 engines; names/order are our
                    // own labels — Live's engine names are not in the
                    // catalog, unknown #9). 0 pitch-drop chirp, 1 noise
                    // burst, 2 square blip, 3 click, 4 sub sine, 5 FM
                    // bell, 6 hat (differenced noise), 7 triangle body,
                    // 8 saw buzz, 9 clap bursts, 10 sine ping, 11 cowbell
                    // (paired squares), 12 shaker, 13 rimshot, 14 long
                    // sub, 15 snare body, 16 metallic FM, 17 granular
                    // spray, 18 vinyl crackle, 19 sweep noise, 20 echo tom.
                    let noise_at = |k: usize, seed: u64| -> f64 {
                        ((splitmix64(k as u64 ^ seed) >> 11) as f64 / (1u64 << 53) as f64) * 2.0
                            - 1.0
                    };
                    let frac = cycles.fract();
                    match engine {
                        0 => (TAU * cycles).sin() as f32 * amp * env,
                        1 => {
                            let noise = noise_at(i, 0x5eed);
                            (noise * 0.7 + (TAU * cycles).sin() * 0.3) as f32 * amp * env
                        }
                        2 => {
                            let v = if frac < 0.5 { 1.0 } else { -1.0 };
                            v as f32 * amp * env
                        }
                        3 => {
                            let click_env = (-(i as f64) / (tau * 0.04).max(1.0)).exp();
                            (noise_at(i, 0xc11c) * click_env) as f32 * amp
                        }
                        4 => (TAU * cycles * 0.5).sin() as f32 * amp * env,
                        5 => {
                            let mod_idx = 4.0 * (-(i as f64) / (tau * 0.35).max(1.0)).exp();
                            (TAU * cycles + (TAU * cycles * 2.76).sin() * mod_idx).sin() as f32
                                * amp
                                * env
                        }
                        6 => {
                            let d = noise_at(i, 0xaa7) - noise_at(i.saturating_sub(1), 0xaa7);
                            (d * 0.7) as f32 * amp * env
                        }
                        7 => {
                            let tri = if frac < 0.5 {
                                4.0 * frac - 1.0
                            } else {
                                3.0 - 4.0 * frac
                            };
                            tri as f32 * amp * env
                        }
                        8 => ((2.0 * frac - 1.0) * amp as f64 * env as f64) as f32,
                        9 => {
                            let ts = i as f64 / sr;
                            let gate = if ts < 0.12 {
                                (-(ts % 0.03) / 0.008).exp()
                            } else {
                                (-(ts - 0.12) / (decay as f64 * 0.5).max(0.01)).exp()
                            };
                            (noise_at(i, 0xc1a9) * gate) as f32 * amp
                        }
                        10 => {
                            let ping_env = (-(i as f64) / (tau * 0.25).max(1.0)).exp();
                            let click_env = (-(i as f64) / (tau * 0.04).max(1.0)).exp();
                            ((TAU * tone as f64 * i as f64 / sr).sin() * ping_env
                                + noise_at(i, 0xc11c) * 0.3 * click_env)
                                as f32
                                * amp
                        }
                        11 => {
                            let sq = |c: f64| if c.fract() < 0.5 { 1.0 } else { -1.0 };
                            let bell_env = (-(i as f64) / (tau * 0.2).max(1.0)).exp();
                            ((sq(cycles) + sq(cycles * 1.5)) * 0.5 * bell_env) as f32 * amp
                        }
                        // 12: shaker (slow-attack smoothed noise).
                        12 => {
                            let attack = 1.0 - (-(i as f64) / (0.03 * sr)).exp();
                            let sm = (noise_at(i, 0x51a5)
                                + noise_at(i.saturating_sub(1), 0x51a5)
                                + noise_at(i.saturating_sub(2), 0x51a5))
                                / 3.0;
                            (sm * attack) as f32 * amp * env
                        }
                        // 13: rimshot (fast square+sine ping at 2.7x).
                        13 => {
                            let rim_env = (-(i as f64) / (tau * 0.15).max(1.0)).exp();
                            let ph = tone as f64 * 2.7 * i as f64 / sr;
                            let sq = if ph.fract() < 0.5 { 1.0 } else { -1.0 };
                            ((sq * 0.6 + (TAU * ph).sin() * 0.4) * rim_env) as f32 * amp
                        }
                        // 14: 808-style long sub (sqrt envelope tail).
                        14 => (TAU * cycles * 0.8).sin() as f32 * amp * env.sqrt(),
                        // 15: snare body (noise + triangle at chirp).
                        15 => {
                            let tri = if frac < 0.5 {
                                4.0 * frac - 1.0
                            } else {
                                3.0 - 4.0 * frac
                            };
                            (noise_at(i, 0x51a5) * 0.6 + tri * 0.4) as f32 * amp * env
                        }
                        // 16: metallic FM (fast-decaying high index).
                        16 => {
                            let mod_idx = 6.0 * (-(i as f64) / (tau * 0.15).max(1.0)).exp();
                            (TAU * cycles + (TAU * cycles * 5.4).sin() * mod_idx).sin() as f32
                                * amp
                                * env
                        }
                        // 17: granular spray (50 Hz gated noise).
                        17 => {
                            let gate = if (TAU * 50.0 * i as f64 / sr).sin() > 0.0 {
                                1.0
                            } else {
                                0.0
                            };
                            (noise_at(i, 0x6a17) * gate) as f32 * amp * env
                        }
                        // 18: vinyl crackle (sparse impulses).
                        18 => {
                            let h = hash01((i as u64).wrapping_mul(0x2545F4914F6CDD1D));
                            let v = if h > 0.998 {
                                if h > 0.999 {
                                    1.0
                                } else {
                                    -1.0
                                }
                            } else {
                                0.0
                            };
                            v as f32 * amp * env
                        }
                        // 19: sweep noise (rising differenced noise).
                        19 => {
                            let rise =
                                ((i as f64 / sr) / (decay as f64 * 0.5).max(0.01)).clamp(0.0, 1.0);
                            let d = noise_at(i, 0x51a5) - noise_at(i.saturating_sub(1), 0x51a5);
                            (d * rise) as f32 * amp * env
                        }
                        // 20: echo tom (chirp with gaussian echo bumps).
                        20 => {
                            let ts = i as f64 / sr;
                            let bump = |c: f64, w: f64| (-((ts - c) / w).powi(2)).exp();
                            let echo_env = (env as f64
                                * (1.0 + 0.6 * bump(0.09, 0.012) + 0.36 * bump(0.18, 0.012)))
                                as f32;
                            (TAU * cycles).sin() as f32 * amp * echo_env
                        }
                        _ => {
                            let v = if frac < 0.5 { 1.0 } else { -1.0 };
                            v as f32 * amp * env
                        }
                    }
                }
                Voice::Sampler {
                    start,
                    end,
                    loop_start,
                    root,
                    detune,
                    reverse,
                    sustain,
                    filter,
                    cutoff,
                    res,
                    steep,
                    lfo,
                    fenv,
                    release: [loop_end, release_mode, release_loop, crossfade],
                    ..
                } if loaded.is_some() => match loaded {
                    None => 0.0,
                    Some(smp) => {
                        // Sample from Start; past End it loops back to Loop
                        // Start (a fraction of the Start..End window),
                        // ping-pongs, or stops, per Sustain Mode. Root Key
                        // plays unpitched; Reverse reads the window backward.
                        let n = smp.frames() as f64;
                        let first = n * start as f64 / 100.0;
                        let last = (n * end as f64 / 100.0).min(n - 1.0).max(first + 1.0);
                        let at = |pct: f32| first + (last - first) * (pct as f64 / 100.0);
                        let loop_from = at(loop_start);
                        let loop_to = at(loop_end).max(loop_from + 1.0).min(last);
                        let semis = note.pitch as f64 - root as f64 + detune as f64 / 100.0;
                        let rate = smp.sample_rate as f64 / sr * 2f64.powf(semis / 12.0);
                        // Fold a forward read position into a loop from..to:
                        // plain (mode 1) or back-and-forth (2).
                        let fold = |pos: f64, from: f64, to: f64, mode: u8| {
                            let len = (to - from).max(1.0);
                            let over = pos - to;
                            if over < 0.0 {
                                pos
                            } else if mode == 2 {
                                let t = over % (2.0 * len);
                                if t < len {
                                    to - t
                                } else {
                                    from + (t - len)
                                }
                            } else {
                                from + over % len
                            }
                        };
                        let held = (note_len * sr) as usize;
                        let raw = |i: usize| first + i as f64 * rate;
                        // `open`: the read runs unlooped and stops at End.
                        let sustained = |i: usize| {
                            if sustain == 0 {
                                (raw(i), true)
                            } else {
                                (fold(raw(i), loop_from, loop_to, sustain), false)
                            }
                        };
                        let (mut pos, open) = if release_mode >= 1.0 && sustain > 0 && i > held {
                            // Release Mode: leave the sustain loop at note-off
                            // and read on to End, then loop the release region.
                            let on = sustained(held).0 + (i - held) as f64 * rate;
                            match release_mode as u8 {
                                1 => (on, true),
                                m => (
                                    fold(on, at(release_loop).min(last - 1.0), last, m - 1),
                                    false,
                                ),
                            }
                        } else {
                            sustained(i)
                        };
                        let silent = open && pos >= last;
                        pos = pos.min(last);
                        // Loop Crossfade: over the last `xf` frames of a forward
                        // sustain loop, fade in the audio just before Loop
                        // Start (constant power) so the seam is smooth.
                        let xf = (crossfade as f64 / 100.0 * (loop_to - loop_from))
                            .min(loop_from - first);
                        let in_loop = sustain == 1 && !open && (i <= held || release_mode < 1.0);
                        let fade = (in_loop && xf >= 1.0 && pos > loop_to - xf)
                            .then(|| ((pos - (loop_to - xf)) / xf, pos - (loop_to - loop_from)));
                        let read = |mut pos: f64| {
                            if reverse {
                                pos = first + last - pos;
                            }
                            let k = (pos as usize).min(smp.frames().saturating_sub(2));
                            let t = (pos - k as f64).clamp(0.0, 1.0) as f32;
                            let l = smp.left[k] + (smp.left[k + 1] - smp.left[k]) * t;
                            let r = smp.right[k] + (smp.right[k + 1] - smp.right[k]) * t;
                            0.5 * (l + r)
                        };
                        let dry = if smp.frames() < 2 || silent {
                            0.0
                        } else if let Some((x, before)) = fade {
                            let x = x * std::f64::consts::FRAC_PI_2;
                            read(pos) * x.cos() as f32 + read(before) * x.sin() as f32
                        } else {
                            read(pos)
                        };
                        let mut v = dry as f64;
                        if filter > 0 {
                            for stage in smp_svf.iter_mut().take(if steep { 2 } else { 1 }) {
                                let [lp, bp, hp] = svf_tick(
                                    stage,
                                    v,
                                    mod_cutoff(cutoff, lfo, fenv, i as f64 / sr),
                                    res as f64,
                                    sr,
                                );
                                v = match filter {
                                    1 => lp,
                                    2 => hp,
                                    3 => bp,
                                    _ => lp + hp,
                                };
                            }
                        }
                        v as f32 * amp * 5.0 * env
                    }
                },
                Voice::Sampler {
                    start,
                    end,
                    loop_start,
                    ..
                } => {
                    // Play the start..end window; after Loop Start the window
                    // loops back to Loop Start for the rest of the note.
                    let span = ((end - start) / 100.0).clamp(0.01, 1.0) as f64;
                    let loop_at = (loop_start / 100.0).clamp(0.0, 1.0) as f64 * span;
                    let rel = span * i as f64 / (length.max(1) as f64);
                    let window_pos = if rel <= loop_at {
                        rel
                    } else {
                        let loop_len = (span - loop_at).max(0.001);
                        loop_at + (rel - loop_at) % loop_len
                    };
                    // window_pos is a fraction of the note; note_len is seconds.
                    let phase = TAU * freq * (start as f64 / 100.0 + window_pos) * note_len;
                    phase.sin() as f32 * amp * env
                }
                Voice::Looplet {
                    heads,
                    spread,
                    start,
                    end,
                    ..
                } => {
                    // Sample-backed playheads (Live 13 row 12 v1): each
                    // head loops the clip sample's Start..End region at
                    // the note's pitch ratio, offset across the region
                    // and detuned by Spread; averaged like the synth
                    // fallback used when no sample is loaded.
                    let sampled: Option<f32> = looplet_sample.as_ref().and_then(|sample| {
                        let total = sample.left.len();
                        if total == 0 || sample.sample_rate == 0 {
                            return None;
                        }
                        let region_start = (start as f64 / 100.0 * total as f64)
                            .floor()
                            .clamp(0.0, total as f64 - 1.0);
                        let region_end = (end as f64 / 100.0 * total as f64)
                            .clamp(region_start + 1.0, total as f64);
                        let region_len = (region_end - region_start).max(1.0);
                        let rate_ratio = freq / 440.0;
                        let mut sum = 0.0f64;
                        for h in 0..heads {
                            let detune = 1.0 + (spread as f64 / 100.0) * 0.5 * h as f64 / 3.0;
                            let advance = rate_ratio * detune * (sr / sample.sample_rate as f64);
                            let offset = h as f64 * region_len / heads.max(1) as f64;
                            let pos = region_start + (offset + i as f64 * advance) % region_len;
                            let idx = pos.floor() as usize;
                            let frac = pos - idx as f64;
                            let a = sample.left[idx] as f64;
                            let b = sample.left[(idx + 1).min(total - 1)] as f64;
                            sum += a + (b - a) * frac;
                        }
                        Some((sum / heads.max(1) as f64) as f32)
                    });
                    match sampled {
                        Some(v) => v * amp * env,
                        None => {
                            // Synth fallback: `heads` detuned oscillators.
                            let mut sum = 0.0f32;
                            for h in 0..heads {
                                let detune = 1.0 + (spread as f64 / 100.0) * 0.5 * h as f64 / 3.0;
                                sum += (TAU * freq * detune * i as f64 / sr).sin() as f32;
                            }
                            sum / heads.max(1) as f32 * amp * env
                        }
                    }
                }
                Voice::Operator {
                    ratio,
                    index,
                    feedback,
                    transpose,
                    tone,
                    wave,
                    algorithm,
                    osc_cd,
                    op_decay,
                    op_attack,
                    op_sustain,
                    op_release,
                    ..
                } => {
                    // FM: carrier A's phase modulated by B (ratio x freq,
                    // depth Mod Index); B feeds back on itself (one-sample
                    // delay). Algorithms 1-4 bring in C and D (levels as
                    // FM depth up to 5, or as mix level when they sound).
                    let f = freq * 2f64.powf(transpose as f64 / 12.0);
                    let ph = |r: f64| TAU * f * r * i as f64 / sr;
                    let shape = |carrier: f64| {
                        let x = (carrier / TAU).rem_euclid(1.0);
                        match wave {
                            1 => 2.0 * x - 1.0,
                            2 => {
                                if x < 0.5 {
                                    1.0
                                } else {
                                    -1.0
                                }
                            }
                            3 => 1.0 - 4.0 * (x - 0.5).abs(),
                            _ => carrier.sin(),
                        }
                    };
                    // Oscillator envelopes: each modulator's level falls
                    // linearly to silence over its decay time.
                    let t = i as f64 / sr;
                    let fall = |k: usize| {
                        let (a, d, r) = (op_attack[k], op_decay[k], op_release[k]);
                        if a == 0.0 && d == 0.0 && r == 0.0 {
                            1.0
                        } else {
                            // Decay 0 holds full level after the attack; with
                            // a Release the level falls from note-off.
                            let s = if d == 0.0 { 1.0 } else { op_sustain[k] };
                            let held = if r > 0.0 { note_len } else { f64::INFINITY };
                            amp_adsr([a, d, s, r], t, held) as f64
                        }
                    };
                    let [rc, lc, rd, ld] = osc_cd.map(|v| v as f64);
                    let (lc, ld) = (lc * fall(1), ld * fall(2));
                    let (index, fb) = (index as f64 * fall(0), feedback as f64);
                    let raw = match algorithm {
                        // D -> C -> B -> A stack; D carries the feedback.
                        1 => {
                            let d = (ph(rd) + fb * op_fb).sin();
                            op_fb = d;
                            let c = (ph(rc) + 5.0 * ld * d).sin();
                            let b = (ph(ratio as f64) + 5.0 * lc * c).sin();
                            shape(ph(1.0) + index * b)
                        }
                        // B, C and D all modulate A.
                        2 => {
                            let b = (ph(ratio as f64) + fb * op_fb).sin();
                            op_fb = b;
                            let cd = 5.0 * lc * ph(rc).sin() + 5.0 * ld * ph(rd).sin();
                            shape(ph(1.0) + index * b + cd)
                        }
                        // Two pairs: B -> A and D -> C, both heard.
                        3 => {
                            let b = (ph(ratio as f64) + fb * op_fb).sin();
                            op_fb = b;
                            let d = ph(rd).sin();
                            let a = shape(ph(1.0) + index * b);
                            let c = shape(ph(rc) + 5.0 * ld * d);
                            (a + lc * c) / (1.0 + lc)
                        }
                        // Additive: all four heard, B at Mod Index / 10.
                        4 => {
                            let lb = index / 10.0;
                            let b = (ph(ratio as f64) + fb * op_fb).sin();
                            op_fb = b;
                            let sum =
                                shape(ph(1.0)) + lb * b + lc * ph(rc).sin() + ld * ph(rd).sin();
                            sum / (1.0 + lb + lc + ld)
                        }
                        _ => {
                            let modulator = (ph(ratio as f64) + fb * op_fb).sin();
                            op_fb = modulator;
                            shape(ph(1.0) + index * modulator)
                        }
                    } as f32;
                    let shaped = if tone >= 1.0 {
                        raw
                    } else {
                        // Tone: one-pole low-pass from 200 Hz (0) up the
                        // spectrum, about 25.6 kHz just below 1.
                        let cutoff = 200.0 * 2f64.powf(tone as f64 * 7.0);
                        let a = 1.0 - (-TAU * cutoff / sr).exp() as f32;
                        op_lp += a * (raw - op_lp);
                        op_lp
                    };
                    shaped * amp * env
                }
                Voice::Wavetable {
                    position,
                    transpose,
                    sub,
                    sub_octave,
                    unison,
                    spread,
                    ..
                } => {
                    // Harmonic morph: pure sine at 0, saw-like 1/k stack at 1.
                    // Classic unison: copies detuned evenly across +-50
                    // cents at full Amount, averaged.
                    let pos = position as f64;
                    let f = freq * 2f64.powf(transpose as f64 / 12.0);
                    let t = i as f64 / sr;
                    let voices = unison.max(1) as usize;
                    let mut out = 0.0f64;
                    for v in 0..voices {
                        let cents = if voices > 1 {
                            spread as f64 * 50.0 * (2.0 * v as f64 / (voices - 1) as f64 - 1.0)
                        } else {
                            0.0
                        };
                        let fv = f * 2f64.powf(cents / 1200.0);
                        let mut sum = 0.0f64;
                        let mut norm = 0.0f64;
                        for k in 1..=8usize {
                            let amp_k =
                                (1.0 - pos) * if k == 1 { 1.0 } else { 0.0 } + pos / k as f64;
                            sum += amp_k * (TAU * fv * k as f64 * t).sin();
                            norm += amp_k;
                        }
                        out += sum / norm.max(1e-6);
                    }
                    out /= voices as f64;
                    let sub_f = f / 2f64.powi(sub_octave.max(1) as i32);
                    out += sub as f64 * (TAU * sub_f * t).sin();
                    out as f32 * amp * env
                }
                Voice::Analog {
                    wave,
                    detune,
                    width,
                    sub,
                    cutoff,
                    reso,
                    osc2,
                    noise,
                    lfo,
                    fenv,
                    filter2,
                    color_sync,
                    type_balance,
                    ..
                } => {
                    let detuned = freq * 2f64.powf(detune as f64 / 1200.0);
                    let cycles = detuned * i as f64 / sr;
                    let [color, sync] = color_sync;
                    // Sync: the audible phase restarts each hidden cycle.
                    let heard = if sync > 0.0 {
                        cycles.fract() * (1.0 + 3.0 * sync as f64)
                    } else {
                        cycles
                    };
                    let frac = heard.fract();
                    let duty = 0.5 * width as f64;
                    let mut v = match wave as i32 {
                        0 => (TAU * heard).sin(),
                        2 => {
                            if frac < duty {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        _ => 2.0 * frac - 1.0,
                    };
                    if sub > 0.0 {
                        // Sine under sine, square under saw/rectangle.
                        let sub_cycles = cycles * 0.5;
                        v += sub as f64
                            * if wave as i32 == 0 {
                                (TAU * sub_cycles).sin()
                            } else if sub_cycles.fract() < 0.5 {
                                1.0
                            } else {
                                -1.0
                            };
                    }
                    let white = |seed: u64| {
                        (splitmix64(i as u64 ^ seed) >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
                    };
                    let [level2, shape2, semi2, cents2] = osc2;
                    if level2 > 0.0 {
                        let ratio = 2f64.powf((semi2 as f64 + cents2 as f64 / 100.0) / 12.0);
                        let c2 = freq * ratio * i as f64 / sr;
                        v += level2 as f64
                            * match shape2 as i32 {
                                0 => (TAU * c2).sin(),
                                2 => {
                                    if c2.fract() < 0.5 * width as f64 {
                                        1.0
                                    } else {
                                        -1.0
                                    }
                                }
                                3 => white(0xa2),
                                _ => 2.0 * c2.fract() - 1.0,
                            };
                    }
                    if noise > 0.0 {
                        let n = white(0x4e01);
                        let n = if color < 1.0 {
                            // One-pole low-pass from 200 Hz (0%) upward.
                            let cutoff = 200.0 * 2f64.powf(color as f64 * 7.0);
                            let a = 1.0 - (-TAU * cutoff / sr).exp();
                            an_noise += a * (n - an_noise);
                            an_noise
                        } else {
                            n
                        };
                        v += noise as f64 * n;
                    }
                    let mix_in = v;
                    let [type1, balance] = type_balance;
                    if type1 == 4.0 {
                        // Formant: two band-passes at the first two
                        // formants of a vowel (textbook values), Reso
                        // picking A, E, I, O or U.
                        const VOWELS: [[f64; 2]; 5] = [
                            [800.0, 1200.0],
                            [400.0, 2000.0],
                            [300.0, 2300.0],
                            [450.0, 800.0],
                            [325.0, 700.0],
                        ];
                        let [f1, f2] = VOWELS[(reso * 4.0).round() as usize];
                        let a = svf_tick(&mut an_svf, v, f1, 0.8, sr)[1];
                        let b = svf_tick(&mut an_svf3, v, f2, 0.8, sr)[1];
                        v = a + 0.7 * b;
                    } else if cutoff < 18_000.0 || type1 > 0.0 {
                        // 12 dB/oct state-variable filter; Q from 0.5 (Reso
                        // 0) to ~25; low-pass unless Filter 1 Type says so.
                        let swept = mod_cutoff(cutoff, lfo, fenv, i as f64 / sr);
                        let [lp, bp, hp] = svf_tick(&mut an_svf, v, swept, reso as f64, sr);
                        v = match type1 as u8 {
                            1 => hp,
                            2 => bp,
                            3 => lp + hp,
                            _ => lp,
                        };
                    }
                    let [kind2, cutoff2, reso2, parallel] = filter2;
                    if kind2 > 0.0 {
                        // Series feeds Filter 1's output; parallel feeds the
                        // oscillator mix and sums both filters at half level.
                        let input = if parallel > 0.5 { mix_in } else { v };
                        let [lp, bp, hp] =
                            svf_tick(&mut an_svf2, input, cutoff2 as f64, reso2 as f64, sr);
                        let out2 = match kind2 as u8 {
                            1 => lp,
                            2 => hp,
                            3 => bp,
                            _ => lp + hp,
                        };
                        v = if parallel > 0.5 {
                            // Balance 50% is the even 0.5/0.5 sum.
                            (1.0 - balance as f64) * v + balance as f64 * out2
                        } else {
                            out2
                        };
                    }
                    v as f32 * amp * env
                }
                Voice::Collision {
                    hit,
                    kind,
                    decay,
                    material,
                    inharm,
                    stiffness,
                    tune,
                    ..
                } => {
                    // Modal synthesis: six decaying partials at the
                    // object's ratios (our v1 tables from textbook
                    // physics), weighted by strike point and mallet.
                    const RATIOS: [[f64; 6]; 7] = [
                        [1.0, 2.756, 5.404, 8.933, 13.345, 18.638], // beam
                        [1.0, 4.0, 10.0, 17.5, 26.5, 37.0],         // marimba bar
                        [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],             // string
                        [1.0, 1.594, 2.136, 2.296, 2.653, 2.918],   // membrane
                        [1.0, 2.5, 4.0, 5.0, 6.5, 8.5],             // plate
                        [1.0, 3.0, 5.0, 7.0, 9.0, 11.0],            // pipe, one end closed
                        [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],             // tube, both ends open
                    ];
                    let f0 = freq * 2f64.powf(tune as f64 / 12.0);
                    let t = i as f64 / sr;
                    let x = 0.5 - 0.45 * hit as f64;
                    let mut sum = 0.0f64;
                    let mut norm = 0.0f64;
                    for (k, ratio) in RATIOS[kind as usize].iter().enumerate() {
                        let n = k as f64;
                        let r = ratio * (1.0 + inharm as f64 * 0.05 * n);
                        let fk = f0 * r;
                        if fk >= 0.45 * sr {
                            continue;
                        }
                        let weight = (std::f64::consts::PI * (n + 1.0) * x).sin().abs()
                            * (-(n) * (1.0 - stiffness as f64) * 0.8).exp();
                        let tau = decay as f64 / (1.0 + n * (1.0 - material as f64) * 2.0);
                        sum += weight * (-t / tau).exp() * (TAU * fk * t).sin();
                        norm += weight;
                    }
                    (sum / norm.max(1e-6)) as f32 * amp * env
                }
                Voice::Pluck {
                    feedback,
                    exciter,
                    damping,
                    semi,
                    ..
                } => {
                    let noise = |k: u64| {
                        let h = splitmix64((note.pitch as u64) << 32 | k);
                        (((h >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
                    };
                    if pluck_line.is_empty() {
                        let f = freq * 2f64.powf(semi as f64 / 12.0);
                        let n = ((sr / f).round() as usize).clamp(1, sample_rate as usize);
                        pluck_line = (0..n).map(|k| noise(k as u64)).collect();
                        match exciter {
                            // Bow: a quiet start; the bow feeds energy below.
                            0 => pluck_line.iter_mut().for_each(|v| *v *= 0.1),
                            // Hammers: a felt-smoothed (low-passed) strike.
                            1 | 2 => {
                                for _ in 0..3 {
                                    let prev = pluck_line.clone();
                                    for k in 0..n {
                                        pluck_line[k] = 0.25 * prev[(k + n - 1) % n]
                                            + 0.5 * prev[k]
                                            + 0.25 * prev[(k + 1) % n];
                                    }
                                }
                                if exciter == 2 {
                                    pluck_init = pluck_line.clone();
                                }
                            }
                            _ => {}
                        }
                    }
                    let len = pluck_line.len();
                    if exciter == 0 && env > 0.0 {
                        pluck_line[pluck_pos] += 0.02 * noise(len as u64 + i as u64);
                    }
                    if exciter == 2 && i == (0.03 * sr) as usize {
                        for (v, s0) in pluck_line.iter_mut().zip(&pluck_init) {
                            *v += 0.5 * s0;
                        }
                    }
                    let cur = pluck_line[pluck_pos];
                    let next = pluck_line[(pluck_pos + 1) % len];
                    let v = feedback * ((1.0 - damping) * cur + damping * next);
                    pluck_line[pluck_pos] = v;
                    pluck_pos = (pluck_pos + 1) % len;
                    v * 2.0 * amp * env
                }
                Voice::Electric {
                    stiffness,
                    decay,
                    asym,
                    tune,
                    ..
                } => {
                    let f = freq * 2f64.powf(tune as f64 / 12.0);
                    let ph = TAU * f * i as f64 / sr;
                    let t = i as f64 / sr;
                    let st = stiffness as f64;
                    let fundamental = match decay {
                        Some(d) => (-t / d as f64).exp(),
                        None => 1.0,
                    };
                    let mut v = (ph.sin() * fundamental
                        + st * 0.6 * (ph * 3.9).sin() * (-4.0 * t).exp()
                        + st * 0.3 * (ph * 8.9).sin() * (-9.0 * t).exp())
                        / 1.9;
                    if asym != 0.0 {
                        // Pickup offset: a square term adds even harmonics.
                        v += 0.5 * asym as f64 * v * v;
                    }
                    v as f32 * amp * env
                }
                Voice::Drift {
                    cutoff,
                    wave,
                    noise,
                    drift,
                    transpose,
                    ..
                } => {
                    // Drift: a per-note random offset in [-1, 1] detunes by
                    // up to 25 cents and moves the cutoff up to 3 semitones.
                    let r = if drift > 0.0 {
                        let h = splitmix64((note_index as u64) << 20 ^ note.pitch as u64);
                        ((h >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
                    } else {
                        0.0
                    };
                    let cents = transpose as f64 * 100.0 + drift as f64 * 25.0 * r;
                    let f = freq * 2f64.powf(cents / 1200.0);
                    let x = (f * i as f64 / sr).fract();
                    let osc = match wave {
                        0 => (TAU * x).sin(),
                        1 => 1.0 - 4.0 * (x - 0.5).abs(),
                        // Shark tooth: slow rise, fast fall.
                        2 => {
                            if x < 0.8 {
                                2.0 * x / 0.8 - 1.0
                            } else {
                                1.0 - 2.0 * (x - 0.8) / 0.2
                            }
                        }
                        3 => (3.0 * (TAU * x).sin()).tanh() / 3f64.tanh(),
                        5 => {
                            if x < 0.25 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        6 => {
                            if x < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        _ => 2.0 * x - 1.0,
                    };
                    let osc = if noise > 0.0 {
                        let h = splitmix64(((note_index as u64) << 32) ^ i as u64 ^ 0xD81F);
                        let n = ((h >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0;
                        osc + noise as f64 * n
                    } else {
                        osc
                    };
                    let fc = cutoff as f64 * 2f64.powf(drift as f64 * 3.0 * r / 12.0);
                    let a = 1.0 - (-TAU * fc / sr).exp();
                    drift_lp += a as f32 * (osc as f32 - drift_lp);
                    let sub = (TAU * f * 0.5 * i as f64 / sr).sin();
                    ((drift_lp as f64 + 0.5 * sub) / 1.5) as f32 * amp * env
                }
                Voice::Meld {
                    a_type,
                    a_m1,
                    a_m2,
                    a_detune,
                    a_gain,
                    b_type,
                    b_m1,
                    b_m2,
                    b_detune,
                    b_gain,
                    a_cutoff,
                    b_cutoff,
                    drive_db,
                    glide_ms,
                    a_atk,
                    a_dec,
                    a_sus,
                    a_rel,
                    b_atk,
                    b_dec,
                    b_sus,
                    b_rel,
                    link_env,
                    a_lfo_rate,
                    a_lfo_level,
                    a_lfo_detune,
                    b_lfo_rate,
                    b_lfo_level,
                    b_lfo_detune,
                    matrix_ab,
                    matrix_ba,
                    a_ftype,
                    b_ftype,
                    a_morph,
                    b_morph,
                    a_fdrive,
                    b_fdrive,
                    a_mode,
                    b_mode,
                    a_lfo2_rate,
                    a_lfo2_level,
                    a_lfo2_detune,
                    b_lfo2_rate,
                    b_lfo2_level,
                    b_lfo2_detune,
                    a_scale_amt,
                    b_scale_amt,
                    scale_root,
                    filter_scale_amt,
                    stack_n,
                    stack_spread,
                    a_lfo_wave,
                    b_lfo_wave,
                    a_lfo2_wave,
                    b_lfo2_wave,
                    matrix_ab_dest,
                    matrix_ba_dest,
                    a_mod_atk,
                    a_mod_dec,
                    a_mod_final,
                    a_mod_rel,
                    a_mod_init,
                    a_mod_peak,
                    b_mod_atk,
                    b_mod_dec,
                    b_mod_final,
                    b_mod_rel,
                    b_mod_init,
                    b_mod_peak,
                    mod_ab_amt,
                    mod_ba_amt,
                    vel_ab_amt,
                    vel_ba_amt,
                    pitch_ab_amt,
                    pitch_ba_amt,
                    rand_ab_amt,
                    rand_ba_amt,
                    stack_phase,
                    a_mod_mode,
                    b_mod_mode,
                    a_slope,
                    b_slope,
                    a_mod_slope,
                    b_mod_slope,
                    mod_own_a_amt,
                    mod_own_a_dest,
                    mod_own_b_amt,
                    mod_own_b_dest,
                    a_fx1_type,
                    a_fx1_amt,
                    b_fx1_type,
                    b_fx1_amt,
                    a_fx2_type,
                    a_fx2_amt,
                    b_fx2_type,
                    b_fx2_amt,
                    a_fmacro2,
                    b_fmacro2,
                    ..
                } => {
                    // Legato (Mono): envelopes/LFOs/oscillator phase run
                    // on the continuing voice clock (t_offset past the
                    // takeover), while pitch glide still keys off the
                    // takeover instant (t_local).
                    let t_local = i as f64 / sr;
                    let t = t_local + t_offset_sec;
                    let note_len = note_len + t_offset_sec;
                    // Portamento: pitch glides from the previous note over
                    // Glide ms (exponential approach, tau = glide/3).
                    let f_now = if glide_ms > 0.0 {
                        if let Some(prev) = prev_freq {
                            let tau = (glide_ms as f64 / 1000.0 / 3.0).max(1e-4);
                            let k = (-t_local / tau).exp();
                            base_freq * (prev / base_freq).powf(k)
                        } else {
                            base_freq
                        }
                    } else {
                        base_freq
                    };
                    // Per-engine ADSR with loop modes (manual §31.8.4):
                    // 0 sustain-hold (our v2 default), 1 Trigger (plays
                    // A-D-R once, sustain ignored), 2 Loop (whole A-D-R
                    // cycle repeats), 3 AD Loop (attack+decay repeat while
                    // held, then release). Release tails extend past
                    // note_len in modes 0 and 3.
                    let adsr = |t: f64,
                                atk: f32,
                                dec: f32,
                                sus: f32,
                                rel: f32,
                                mode: u8,
                                slope: f32|
                     -> f32 {
                        let (a, d, r) = (
                            atk as f64 / 1000.0,
                            dec as f64 / 1000.0,
                            rel as f64 / 1000.0,
                        );
                        // Slope curve: segment progress shaped by
                        // prog^slope (slope 1 = linear, bit-identical).
                        let shaped = |x: f64| -> f64 {
                            if slope == 1.0 {
                                x
                            } else {
                                x.clamp(0.0, 1.0).powf(slope as f64)
                            }
                        };
                        let attack = if a <= 0.0 {
                            1.0f64
                        } else if t < a {
                            shaped(t / a)
                        } else {
                            1.0
                        };
                        let decay_to = |from: f64, to: f64, x: f64| -> f64 {
                            if d <= 0.0 {
                                to
                            } else {
                                from + (to - from) * shaped(x)
                            }
                        };
                        match mode {
                            1 => {
                                if t < a {
                                    attack as f32
                                } else if t < a + d {
                                    decay_to(1.0, 0.0, (t - a) / d.max(1e-9)) as f32
                                } else {
                                    0.0
                                }
                            }
                            2 => {
                                let cycle = (a + d + r).max(0.001);
                                let ph = t % cycle;
                                if ph < a {
                                    attack as f32
                                } else if ph < a + d {
                                    decay_to(1.0, sus as f64, (ph - a) / d.max(1e-9)) as f32
                                } else if r <= 0.0 {
                                    0.0
                                } else {
                                    (sus as f64 * (1.0 - shaped((ph - a - d) / r)).max(0.0)) as f32
                                }
                            }
                            3 => {
                                if t < a {
                                    attack as f32
                                } else if t < note_len {
                                    if d <= 0.0 {
                                        sus
                                    } else {
                                        let ph = (t - a) % d;
                                        decay_to(1.0, sus as f64, ph / d) as f32
                                    }
                                } else if r <= 0.0 {
                                    0.0
                                } else {
                                    (sus as f64 * (1.0 - shaped((t - note_len) / r)).max(0.0))
                                        as f32
                                }
                            }
                            _ => {
                                if t < a {
                                    attack as f32
                                } else if t < a + d {
                                    decay_to(1.0, sus as f64, (t - a) / d.max(1e-9)) as f32
                                } else if t < note_len {
                                    sus
                                } else if r <= 0.0 {
                                    0.0
                                } else {
                                    (sus as f64 * (1.0 - shaped((t - note_len) / r)).max(0.0))
                                        as f32
                                }
                            }
                        }
                    };
                    // Per-voice envelope evaluation (stacked voices may
                    // run on phase-shifted voice clocks, see below).
                    let env_pair = |tt: f64| -> (f32, f32) {
                        if link_env {
                            let e = adsr(tt, a_atk, a_dec, a_sus, a_rel, a_mode, a_slope);
                            (e, e)
                        } else {
                            (
                                adsr(tt, a_atk, a_dec, a_sus, a_rel, a_mode, a_slope),
                                adsr(tt, b_atk, b_dec, b_sus, b_rel, b_mode, b_slope),
                            )
                        }
                    };
                    // Modulation envelopes (§31.8.4): bipolar piecewise
                    // Initial -> (attack) -> Peak -> (decay) -> Final,
                    // with loop modes mirroring the amp envelopes:
                    // 0 sustain-hold (Final while held, release to
                    // Initial), 1 Trigger (one shot decaying Peak back
                    // to Initial, Final ignored), 2 Loop (whole
                    // Initial-Peak-Final-Initial cycle repeats), 3 AD
                    // Loop (attack once, then Peak->Final decay repeats
                    // while held, then release to Initial). Linked
                    // envelopes make B follow A's mod-env params and mode.
                    let modenv = |t: f64,
                                  atk: f32,
                                  dec: f32,
                                  fin: f32,
                                  rel: f32,
                                  init: f32,
                                  peak: f32,
                                  mode: u8,
                                  slope: f32|
                     -> f32 {
                        let (a, d, r) = (
                            atk as f64 / 1000.0,
                            dec as f64 / 1000.0,
                            rel as f64 / 1000.0,
                        );
                        let (init, peak, fin) = (init as f64, peak as f64, fin as f64);
                        let shaped = |x: f64| -> f64 {
                            if slope == 1.0 {
                                x
                            } else {
                                x.clamp(0.0, 1.0).powf(slope as f64)
                            }
                        };
                        let attack_at = |tt: f64| -> f64 {
                            if a <= 0.0 {
                                peak
                            } else if tt < a {
                                init + (peak - init) * shaped(tt / a)
                            } else {
                                peak
                            }
                        };
                        let release_tail = |from: f64| -> f64 {
                            if r <= 0.0 {
                                init
                            } else {
                                let prog = ((t - note_len) / r).clamp(0.0, 1.0);
                                from + (init - from) * shaped(prog)
                            }
                        };
                        match mode {
                            1 => {
                                if t < a {
                                    attack_at(t) as f32
                                } else if t < a + d {
                                    if d <= 0.0 {
                                        init as f32
                                    } else {
                                        (peak + (init - peak) * shaped((t - a) / d)) as f32
                                    }
                                } else {
                                    init as f32
                                }
                            }
                            2 => {
                                let cycle = (a + d + r).max(0.001);
                                let ph = t % cycle;
                                if ph < a {
                                    attack_at(ph) as f32
                                } else if ph < a + d {
                                    if d <= 0.0 {
                                        fin as f32
                                    } else {
                                        (peak + (fin - peak) * shaped((ph - a) / d)) as f32
                                    }
                                } else if r <= 0.0 {
                                    init as f32
                                } else {
                                    (fin + (init - fin) * shaped((ph - a - d) / r)) as f32
                                }
                            }
                            3 => {
                                if t < a {
                                    attack_at(t) as f32
                                } else if t < note_len {
                                    if d <= 0.0 {
                                        fin as f32
                                    } else {
                                        let ph = (t - a) % d;
                                        (peak + (fin - peak) * shaped(ph / d)) as f32
                                    }
                                } else {
                                    release_tail(fin) as f32
                                }
                            }
                            _ => {
                                if t < a {
                                    attack_at(t) as f32
                                } else if t < a + d {
                                    if d <= 0.0 {
                                        fin as f32
                                    } else {
                                        (peak + (fin - peak) * shaped((t - a) / d)) as f32
                                    }
                                } else if t < note_len {
                                    fin as f32
                                } else {
                                    release_tail(fin) as f32
                                }
                            }
                        }
                    };
                    let (mod_a, mod_b) = if link_env {
                        let e = modenv(
                            t,
                            a_mod_atk,
                            a_mod_dec,
                            a_mod_final,
                            a_mod_rel,
                            a_mod_init,
                            a_mod_peak,
                            a_mod_mode,
                            a_mod_slope,
                        );
                        (e, e)
                    } else {
                        (
                            modenv(
                                t,
                                a_mod_atk,
                                a_mod_dec,
                                a_mod_final,
                                a_mod_rel,
                                a_mod_init,
                                a_mod_peak,
                                a_mod_mode,
                                a_mod_slope,
                            ),
                            modenv(
                                t,
                                b_mod_atk,
                                b_mod_dec,
                                b_mod_final,
                                b_mod_rel,
                                b_mod_init,
                                b_mod_peak,
                                b_mod_mode,
                                b_mod_slope,
                            ),
                        )
                    };
                    let seed_base = 0xA5A5_0000u64 ^ ((note.pitch as u64) << 8);
                    let lfo_a_raw = meld_lfo(a_lfo_wave, a_lfo_rate as f64, t, seed_base ^ 0xA1);
                    let lfo_b_raw = meld_lfo(b_lfo_wave, b_lfo_rate as f64, t, seed_base ^ 0xB2);
                    // LFO1 serial FX slots (§31.8.5 v1; LFO2 stays raw):
                    // FX1 = slew limiter (Amt² × 40 units/s max slope) or
                    // one-pole lag (tau = Amt² × 0.5 s), state per note;
                    // FX2 = waveshaper blend. Type 0 = bypass (defaults
                    // render bit-identically to the pre-FX LFOs).
                    let lfo_a = {
                        let mut v = lfo_a_raw;
                        match a_fx1_type {
                            1 => {
                                let max_delta = (a_fx1_amt as f64).powi(2) * 40.0 / sr;
                                meld_lfo_fx_a = meld_lfo_slew(meld_lfo_fx_a, v, max_delta);
                                v = meld_lfo_fx_a;
                            }
                            2 => {
                                let tau = (a_fx1_amt as f64).powi(2) * 0.5;
                                let coeff = (-1.0 / (tau * sr).max(1.0)).exp();
                                meld_lfo_fx_a = coeff * meld_lfo_fx_a + (1.0 - coeff) * v;
                                v = meld_lfo_fx_a;
                            }
                            _ => {}
                        }
                        meld_lfo_fx_shape(a_fx2_type, v, a_fx2_amt as f64)
                    };
                    let lfo_b = {
                        let mut v = lfo_b_raw;
                        match b_fx1_type {
                            1 => {
                                let max_delta = (b_fx1_amt as f64).powi(2) * 40.0 / sr;
                                meld_lfo_fx_b = meld_lfo_slew(meld_lfo_fx_b, v, max_delta);
                                v = meld_lfo_fx_b;
                            }
                            2 => {
                                let tau = (b_fx1_amt as f64).powi(2) * 0.5;
                                let coeff = (-1.0 / (tau * sr).max(1.0)).exp();
                                meld_lfo_fx_b = coeff * meld_lfo_fx_b + (1.0 - coeff) * v;
                                v = meld_lfo_fx_b;
                            }
                            _ => {}
                        }
                        meld_lfo_fx_shape(b_fx2_type, v, b_fx2_amt as f64)
                    };
                    let lfo2_a = meld_lfo(a_lfo2_wave, a_lfo2_rate as f64, t, seed_base ^ 0xA3);
                    let lfo2_b = meld_lfo(b_lfo2_wave, b_lfo2_rate as f64, t, seed_base ^ 0xB4);
                    // Matrix destinations (§31.8.6 v1): 0 Level (v2 default),
                    // 1 Detune (+/-50c), 2 Cutoff (+/-1 octave), 3 Morph (+/-1).
                    // A destination other than Level removes the level term.
                    // Generalized matrix source per direction: the
                    // cross-engine LFO term plus the source engine's
                    // modulation envelope term plus the per-note MIDI
                    // sources (Velocity/Pitch/Random, §31.8.7 v1), summed
                    // (clamped to +/-4) then routed by the destination
                    // selector. MIDI sources are constant for the note:
                    // Velocity bipolar (0..1 -> -1..1), Pitch centred on
                    // C4 (60) over +/-60 st, Random a deterministic hash
                    // of pitch/velocity/start. With all amounts at their
                    // 0 defaults this is exactly the v7 LFO-only matrix.
                    let vel_src = (note.velocity as f32 / 127.0) * 2.0 - 1.0;
                    let pitch_src = ((note.pitch as f32 - 60.0) / 60.0).clamp(-1.0, 1.0);
                    let rand_seed = ((note.pitch as u64) << 16)
                        ^ ((note.velocity as u64) << 8)
                        ^ ((note.start * 1000.0) as u64);
                    let rand_src = (hash01(rand_seed ^ 0xC0FFEE) * 2.0 - 1.0) as f32;
                    let src_ab = (matrix_ab * lfo_a as f32
                        + mod_ab_amt * mod_a
                        + vel_ab_amt * vel_src
                        + pitch_ab_amt * pitch_src
                        + rand_ab_amt * rand_src)
                        .clamp(-4.0, 4.0);
                    let src_ba = (matrix_ba * lfo_b as f32
                        + mod_ba_amt * mod_b
                        + vel_ba_amt * vel_src
                        + pitch_ba_amt * pitch_src
                        + rand_ba_amt * rand_src)
                        .clamp(-4.0, 4.0);
                    let m_ab_src = if matrix_ab_dest == 0 { src_ab } else { 0.0 };
                    let m_ba_src = if matrix_ba_dest == 0 { src_ba } else { 0.0 };
                    // Own-envelope targets (§31.8.6 v1): each engine's mod
                    // envelope can also drive its own destinations,
                    // summed with the cross-engine terms per destination.
                    // Amount 0 defaults keep every term bit-identical.
                    let own_a = mod_own_a_amt * mod_a;
                    let own_b = mod_own_b_amt * mod_b;
                    let m_own_a_src = if mod_own_a_dest == 0 { own_a } else { 0.0 };
                    let m_own_b_src = if mod_own_b_dest == 0 { own_b } else { 0.0 };
                    let a_det_x = (if matrix_ba_dest == 1 {
                        src_ba as f64 * 50.0
                    } else {
                        0.0
                    }) + (if mod_own_a_dest == 1 {
                        own_a as f64 * 50.0
                    } else {
                        0.0
                    });
                    let b_det_x = (if matrix_ab_dest == 1 {
                        src_ab as f64 * 50.0
                    } else {
                        0.0
                    }) + (if mod_own_b_dest == 1 {
                        own_b as f64 * 50.0
                    } else {
                        0.0
                    });
                    let a_cut_x = (if matrix_ba_dest == 2 {
                        2f64.powf(src_ba as f64)
                    } else {
                        1.0
                    }) * (if mod_own_a_dest == 2 {
                        2f64.powf(own_a as f64)
                    } else {
                        1.0
                    });
                    let b_cut_x = (if matrix_ab_dest == 2 {
                        2f64.powf(src_ab as f64)
                    } else {
                        1.0
                    }) * (if mod_own_b_dest == 2 {
                        2f64.powf(own_b as f64)
                    } else {
                        1.0
                    });
                    let a_morph_x = (a_morph
                        + (if matrix_ba_dest == 3 { src_ba } else { 0.0 })
                        + (if mod_own_a_dest == 3 { own_a } else { 0.0 }))
                    .clamp(0.0, 1.0);
                    let b_morph_x = (b_morph
                        + (if matrix_ab_dest == 3 { src_ab } else { 0.0 })
                        + (if mod_own_b_dest == 3 { own_b } else { 0.0 }))
                    .clamp(0.0, 1.0);
                    let fa = f_now
                        * 2f64.powf(
                            (a_detune as f64
                                + a_lfo_detune as f64 * 50.0 * lfo_a
                                + a_lfo2_detune as f64 * 50.0 * lfo2_a
                                + a_det_x)
                                / 1200.0,
                        );
                    let fb = f_now
                        * 2f64.powf(
                            (b_detune as f64
                                + b_lfo_detune as f64 * 50.0 * lfo_b
                                + b_lfo2_detune as f64 * 50.0 * lfo2_b
                                + b_det_x)
                                / 1200.0,
                        );
                    // Scale awareness: snap scale-aware engine pitches
                    // (Swarm, Chip, Dual Basic Shapes, Chord) to the scale.
                    let fa = if matches!(a_type, 3 | 5 | 13 | 21) {
                        snap_freq(fa, scale_root, a_scale_amt as f64)
                    } else {
                        fa
                    };
                    let fb = if matches!(b_type, 3 | 5 | 13 | 21) {
                        snap_freq(fb, scale_root, b_scale_amt as f64)
                    } else {
                        fb
                    };
                    let a_cut_eff = if matches!(a_ftype, 15 | 16) {
                        snap_freq(a_cutoff as f64, scale_root, filter_scale_amt as f64) as f32
                    } else {
                        a_cutoff
                    };
                    let b_cut_eff = if matches!(b_ftype, 15 | 16) {
                        snap_freq(b_cutoff as f64, scale_root, filter_scale_amt as f64) as f32
                    } else {
                        b_cutoff
                    };
                    let a_cut_eff = a_cut_eff * a_cut_x as f32;
                    let b_cut_eff = b_cut_eff * b_cut_x as f32;
                    // Stacked voices (v2): each stacked copy runs its own
                    // oscillator (spread-detuned, phase-shifted by
                    // vi * Stack Phase cycles), its own filter instance,
                    // and its own envelope evaluation on that shifted
                    // voice clock; the per-voice filtered/enveloped
                    // outputs are averaged. With Stack Phase 0 and
                    // Spread 0 this is bit-identical to one voice.
                    let mut filt_a = 0.0f32;
                    let mut filt_b = 0.0f32;
                    for vi in 0..stack_n {
                        let vi = vi as usize;
                        let cents =
                            (vi as f64 - (stack_n as f64 - 1.0) / 2.0) * stack_spread as f64 * 50.0;
                        let mult = 2f64.powf(cents / 1200.0);
                        let fa_v = fa * mult;
                        let fb_v = fb * mult;
                        let ta = if fa_v > 0.0 {
                            t + vi as f64 * stack_phase as f64 / fa_v
                        } else {
                            t
                        };
                        let tb = if fb_v > 0.0 {
                            t + vi as f64 * stack_phase as f64 / fb_v
                        } else {
                            t
                        };
                        let oa_v = meld_osc(
                            a_type,
                            a_m1,
                            a_m2,
                            fa_v,
                            ta,
                            note.pitch,
                            sr,
                            lfo_a,
                            &mut meld_fb_a[vi],
                        );
                        let ob_v = meld_osc(
                            b_type,
                            b_m1,
                            b_m2,
                            fb_v,
                            tb,
                            note.pitch,
                            sr,
                            lfo_b,
                            &mut meld_fb_b[vi],
                        );
                        let fa_filt = meld_filter(
                            a_ftype,
                            oa_v as f32,
                            a_cut_eff,
                            a_morph_x,
                            a_fdrive,
                            a_fmacro2,
                            sr,
                            ta,
                            &mut meld_svf_a[vi],
                            &mut meld_ph_a[vi],
                            &mut meld_eq_a[vi],
                            &mut meld_eq2_a[vi],
                            &mut meld_modal_a[vi],
                            &mut meld_comb_a[vi],
                            i,
                        );
                        let fb_filt = meld_filter(
                            b_ftype,
                            ob_v as f32,
                            b_cut_eff,
                            b_morph_x,
                            b_fdrive,
                            b_fmacro2,
                            sr,
                            tb,
                            &mut meld_svf_b[vi],
                            &mut meld_ph_b[vi],
                            &mut meld_eq_b[vi],
                            &mut meld_eq2_b[vi],
                            &mut meld_modal_b[vi],
                            &mut meld_comb_b[vi],
                            i,
                        );
                        let (ea_v, _) = env_pair(ta);
                        let (_, eb_v) = env_pair(tb);
                        filt_a += fa_filt * ea_v;
                        filt_b += fb_filt * eb_v;
                    }
                    let filt_a = filt_a / stack_n.max(1) as f32;
                    let filt_b = filt_b / stack_n.max(1) as f32;
                    let level_a = a_gain
                        * (1.0
                            + a_lfo_level * lfo_a as f32
                            + a_lfo2_level * lfo2_a as f32
                            + m_ba_src
                            + m_own_a_src)
                            .max(0.0);
                    let level_b = b_gain
                        * (1.0
                            + b_lfo_level * lfo_b as f32
                            + b_lfo2_level * lfo2_b as f32
                            + m_ab_src
                            + m_own_b_src)
                            .max(0.0);

                    let mixed = filt_a * level_a + filt_b * level_b;
                    let g = db_gain(drive_db);
                    let driven = if drive_db > 0.0 {
                        (mixed * g).tanh() / g.sqrt().max(1.0)
                    } else {
                        mixed
                    };
                    driven.clamp(-0.99, 0.99) * amp
                }
                Voice::Simpler { start, end, .. } if loaded.is_some() => {
                    // Sample playback, original pitch at C3 (note 60).
                    match loaded {
                        None => 0.0,
                        Some(smp) => {
                            let n = smp.frames() as f64;
                            let first = n * start as f64 / 100.0;
                            let last = n * end as f64 / 100.0;
                            let rate = smp.sample_rate as f64 / sr
                                * 2f64.powf((note.pitch as f64 - 60.0) / 12.0);
                            let pos = first + i as f64 * rate;
                            let k = pos as usize;
                            if pos >= last || k + 1 >= smp.frames() {
                                0.0
                            } else {
                                let t = (pos - k as f64) as f32;
                                let l = smp.left[k] + (smp.left[k + 1] - smp.left[k]) * t;
                                let r = smp.right[k] + (smp.right[k + 1] - smp.right[k]) * t;
                                // amp carries 0.2 x velocity; undo the 0.2 so a
                                // full-velocity note plays the file at unity.
                                0.5 * (l + r) * amp * 5.0 * env
                            }
                        }
                    }
                }
                _ => (TAU * freq * i as f64 / sr).sin() as f32 * amp * env,
            };
            match vib_buf.as_mut() {
                Some(buf) => buf.push(sample),
                None => {
                    mix.left[out] += sample * gain_l;
                    mix.right[out] += sample * gain_r;
                }
            }
        }
        if let (Some(buf), Some((rate, depth))) = (vib_buf, vibrato) {
            for i in 0..buf.len() {
                let t = i as f64 / sr;
                let delay = depth * (1.0 - (TAU * rate * t).cos()) * sr;
                let pos = (i as f64 - delay).max(0.0);
                let k = pos as usize;
                let next = buf.get(k + 1).copied().unwrap_or(buf[k]);
                let sample = buf[k] + (next - buf[k]) * (pos - k as f64) as f32;
                mix.left[start + i] += sample * gain_l;
                mix.right[start + i] += sample * gain_r;
            }
        }
        prev_freq = Some(base_freq);
    }
}

/// Groove timing pattern in sixteenths, repeating every four steps.
const GROOVE_PATTERN: [f64; 4] = [-0.5, 0.25, 0.5, -0.25];

fn groove_offset(index: usize, amount: f64, step_sec: f64) -> f64 {
    GROOVE_PATTERN[index % 4] * amount.clamp(0.0, 1.0) * step_sec
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Rendering context for step clips under a tempo map.
struct StepRender<'a> {
    frames: usize,
    sample_rate: u32,
    base_tempo: f64,
    tempo_points: &'a [ableton_model::TempoPoint],
    gain: f32,
    voice: Voice,
    robin: Option<&'a [Voice]>,
}

/// One audible step-sequencer event: pitch, absolute start (seconds,
/// tempo map + swing/shift/groove applied), velocity, gate seconds
/// and repeat count. Shared by step rendering and by note-triggered
/// audio-rack Round Robin onset collection.
struct StepEvent {
    pitch: u8,
    start_sec: f64,
    velocity: u8,
    gate_sec: f64,
    repeats: usize,
}

fn step_events(
    clip: &Clip,
    base_tempo: f64,
    tempo_points: &[ableton_model::TempoPoint],
) -> Vec<StepEvent> {
    let mut events = Vec::new();
    if clip.steps.is_empty() || base_tempo <= 0.0 {
        return events;
    }
    let count = clip.steps.len();
    let rate = if clip.step_rate > 0.0 {
        clip.step_rate
    } else {
        1.0
    };
    let step_sec_at =
        |position: usize| 15.0 / tempo_at(base_tempo, tempo_points, position as f64 * 0.25) / rate;
    let mut cum_sec = vec![0.0f64; count];
    for position in 1..count {
        cum_sec[position] = cum_sec[position - 1] + step_sec_at(position - 1);
    }
    for (position, &cum_position) in cum_sec.iter().enumerate() {
        let index = if clip.step_reverse {
            count - 1 - position
        } else {
            position
        };
        let step = &clip.steps[index];
        let Some(pitch) = step.pitch else { continue };
        let roll = (splitmix64(
            clip.id
                ^ clip.step_seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
                ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
        ) >> 11) as f64
            / (1u64 << 53) as f64;
        if roll >= step.chance.clamp(0.0, 1.0) {
            continue;
        }
        let step_sec = step_sec_at(position);
        let swing_delay = if position % 2 == 1 {
            clip.swing.clamp(0.0, 1.0) * 0.5 * step_sec
        } else {
            0.0
        };
        let start_sec = clip.start
            + cum_position
            + step.shift_beats * 4.0 * step_sec
            + swing_delay
            + groove_offset(position, clip.groove_amount, step_sec);
        events.push(StepEvent {
            pitch,
            start_sec,
            velocity: step.velocity,
            gate_sec: step_sec * step.gate.clamp(0.01, 1.0),
            repeats: step.repeat.clamp(1, 16) as usize,
        });
    }
    events
}

/// Render a step-sequencer clip: one step per sixteenth, following the
/// tempo map (each playback position uses the tempo in effect at its beat),
/// honouring gate, repeat, swing, reverse order and seeded chance rolls.
fn render_steps(clip: &Clip, mix: &mut Mixdown, ctx: &StepRender) {
    let StepRender {
        frames,
        sample_rate,
        base_tempo,
        tempo_points,
        gain,
        voice,
        robin,
    } = *ctx;
    if clip.steps.is_empty() || base_tempo <= 0.0 {
        return;
    }
    let sr = sample_rate as f64;
    let events = step_events(clip, base_tempo, tempo_points);
    // Round Robin (Live 13 row 11): with rack voices, hand the events
    // to render_notes as ordinary notes (full voice rendering, cycling
    // by chronological rank, repeats counting as successive hits).
    if let Some(voices) = robin.filter(|v| !v.is_empty()) {
        let mut tmp = clip.clone();
        tmp.start = 0.0;
        tmp.groove_amount = 0.0;
        tmp.notes = events
            .iter()
            .flat_map(|e| {
                let chunk = e.gate_sec / e.repeats.max(1) as f64;
                (0..e.repeats).map(move |r| ableton_model::Note {
                    pitch: e.pitch,
                    start: e.start_sec + r as f64 * chunk,
                    duration: chunk,
                    velocity: e.velocity,
                })
            })
            .collect();
        render_notes(
            &tmp,
            mix,
            frames,
            sample_rate,
            base_tempo,
            [gain, gain],
            voice,
            Some(voices),
            None,
        );
        return;
    }
    let voice_gain = match voice {
        Voice::Sine => 1.0,
        Voice::Simpler { gain, .. } => gain,
        Voice::Drum { gain } => gain,
        Voice::DrumSynth { gain, .. } => gain,
        Voice::Sampler { gain, .. } => gain,
        Voice::Looplet { gain, .. } => gain,
        Voice::Operator { gain, .. } => gain,
        Voice::Wavetable { gain, .. } => gain,
        Voice::Analog { gain, .. } => gain,
        Voice::Pluck { gain, .. } => gain,
        Voice::Collision { gain, .. } => gain,
        Voice::Electric { gain, .. } => gain,
        Voice::Drift { gain, .. } => gain,
        Voice::Meld { gain, .. } => gain,
    };
    for e in &events {
        let note_len = (e.gate_sec / e.repeats as f64 * sr).round() as usize;
        let amp = 0.2 * (e.velocity as f32 / 127.0) * voice_gain * gain;
        let start = (e.start_sec.max(0.0) * sr).round() as usize;
        for repeat in 0..e.repeats {
            let note_start = start + repeat * note_len.max(1);
            // An amp envelope shapes each step and rings over its Release.
            let adsr = voice_adsr(&voice);
            let ring = adsr.map_or(0, |a| (a[3] as f64 * sr).round() as usize);
            let length = note_len + ring;
            for i in 0..length {
                let out = note_start + i;
                if out >= frames {
                    return;
                }
                let env = match voice {
                    Voice::Drum { .. } => (-(i as f64) / (0.12 * sr)).exp() as f32,
                    _ => {
                        let attack = (0.005 * sr).max(1.0);
                        let release = (0.02 * sr).max(1.0);
                        let declick = if (i as f64) < attack {
                            (i as f64 / attack) as f32
                        } else if i + release as usize >= length {
                            ((length - i) as f64 / release).clamp(0.0, 1.0) as f32
                        } else {
                            1.0
                        };
                        let held = note_len as f64 / sr;
                        declick
                            * adsr.map_or(1.0, |a| {
                                env_level(
                                    a,
                                    i as f64 / sr,
                                    held,
                                    60.0 / base_tempo,
                                    note_start as f64 / sr,
                                )
                            })
                            * voice_tremolo(&voice, i as f64 / sr)
                    }
                };
                let freq = 440.0 * 2f64.powf((e.pitch as f64 - 69.0) / 12.0);
                // Vibrato as in note clips: time read through the swinging delay.
                let t = i as f64 / sr;
                let t = voice_vibrato(&voice).map_or(t, |(rate, depth)| {
                    t - depth * (1.0 - (TAU * rate * t).cos())
                });
                let sample = (TAU * freq * t).sin() as f32 * amp * env;
                mix.left[out] += sample;
                mix.right[out] += sample;
            }
        }
    }
}

/// External Instrument (§32.6): a track whose first active device is one
/// plays its notes through the instrument of the track its MIDI To names
/// (1-based), at Return Gain. MIDI To 0 is a hardware port: offline there
/// is no audio to return, so its notes are silent.
fn route_external(tracks: &[Track], track: &Track) -> Option<Track> {
    let index = track
        .devices
        .iter()
        .position(|d| !d.bypass && d.id == "extinstrument")?;
    let device = &track.devices[index];
    let gain = db_gain(device.values.get(1).copied().unwrap_or(0.0));
    let to = device.values.get(2).copied().unwrap_or(0.0).round() as usize;
    let mut routed = track.clone();
    let instrument = tracks
        .get(to.wrapping_sub(1))
        .filter(|t| t.id != track.id)
        .and_then(|t| {
            t.devices
                .iter()
                .find(|d| !d.bypass && voice_from_device(d).is_some())
        });
    match instrument {
        Some(instrument) => {
            routed.devices[index] = instrument.clone();
            routed.volume *= gain;
        }
        None => routed
            .clips
            .retain(|c| !matches!(c.kind, ClipKind::Midi | ClipKind::Step)),
    }
    Some(routed)
}

/// One loaded Drum Rack pad: the note it receives, its Simpler voice and
/// sample, and the rack's own volume.
struct DrumPad {
    note: u8,
    voice: Voice,
    sample: Mixdown,
    rack_gain: f32,
    choke: Option<u8>,
}

/// The pads of the track's first active Drum Rack whose sample loads.
fn drum_pads(track: &Track) -> Vec<DrumPad> {
    let Some(rack) = track
        .devices
        .iter()
        .find(|d| !d.bypass && d.id == "drumrack")
    else {
        return Vec::new();
    };
    let rack_gain = db_gain(rack.values.first().copied().unwrap_or(0.0));
    rack.chain
        .iter()
        .filter(|c| !c.bypass)
        .filter_map(|c| {
            Some(DrumPad {
                note: c.receive?,
                voice: voice_from_device(c)?,
                sample: read_wav(Path::new(c.source.as_deref()?)).ok()?,
                rack_gain,
                choke: c.choke,
            })
        })
        .collect()
}

/// One Instrument Rack chain: its voice, zone and loaded sample.
/// The last item is the key fade width below and above the zone, in keys,
/// the fade curve exponent (1 Lin, 2 Pow), the velocity fade widths and
/// the zone's Sample Select fade scale.
type Layer = (
    Voice,
    Option<ableton_model::Zone>,
    Option<Mixdown>,
    [f32; 6],
);

/// The parallel chains of the track's first active Instrument Rack, when it
/// layers (two or more instruments, or any zone) and Round Robin is off.
fn rack_layers(track: &Track) -> Option<Vec<Layer>> {
    let rack = track
        .devices
        .iter()
        .find(|d| !d.bypass && d.id == "instrrack")?;
    if rack.values.get(1).copied().unwrap_or(0.0) > 0.5 {
        return None;
    }
    let layers: Vec<Layer> = rack
        .chain
        .iter()
        .filter(|c| !c.bypass)
        .filter_map(|c| {
            let sample = c
                .source
                .as_deref()
                .and_then(|p| read_wav(Path::new(p)).ok());
            Some((
                voice_from_device(c)?,
                c.zone,
                sample,
                [0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
            ))
        })
        .collect();
    (layers.len() >= 2 || layers.iter().any(|l| l.1.is_some())).then_some(layers)
}

/// Sampler key zones (§32.10.5): the first active Sampler's zone entries
/// (`chain`), each a sample with its key/velocity zone and Root Key
/// (`receive`), all played through that Sampler's settings. A note sounds
/// in every zone that contains it.
fn sampler_zones(track: &Track) -> Option<Vec<Layer>> {
    let sampler = track
        .devices
        .iter()
        .find(|d| !d.bypass && d.id == "sampler" && !d.chain.is_empty())?;
    let base = voice_from_device(sampler)?;
    // Sample Select: a zone's `values` hold its select range (empty is
    // 0-127); only zones holding the selector can trigger.
    let selector = sampler.values.get(23).copied().unwrap_or(0.0).round();
    let curve = if sampler.values.get(24).copied().unwrap_or(0.0) > 0.5 {
        2.0
    } else {
        1.0
    };
    let layers: Vec<Layer> = sampler
        .chain
        .iter()
        .filter(|z| !z.bypass)
        .filter(|z| {
            let low = z.values.first().copied().unwrap_or(0.0);
            let high = z.values.get(1).copied().unwrap_or(127.0);
            (low..=high).contains(&selector)
        })
        .filter_map(|z| {
            let sample = read_wav(Path::new(z.source.as_deref()?)).ok()?;
            let mut voice = base;
            if let (Voice::Sampler { root, .. }, Some(key)) = (&mut voice, z.receive) {
                *root = key as f32;
            }
            // Key fades (values 2, 3), velocity fades (4, 5) and select
            // fades (6, 7): velocity scales down toward the edges.
            let fade = |i: usize| z.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let low = z.values.first().copied().unwrap_or(0.0);
            let high = z.values.get(1).copied().unwrap_or(127.0);
            let select = ((selector - low + 1.0) / (fade(6) + 1.0))
                .min((high - selector + 1.0) / (fade(7) + 1.0))
                .min(1.0);
            let fades = [fade(2), fade(3), curve, fade(4), fade(5), select];
            Some((voice, z.zone, Some(sample), fades))
        })
        .collect();
    Some(layers)
}

/// The Round Robin mode of the track's first active Sampler with zones
/// (0 off, 1 Forward, 2 Backward, 3 Random).
fn sampler_robin(track: &Track) -> u8 {
    track
        .devices
        .iter()
        .find(|d| !d.bypass && d.id == "sampler" && !d.chain.is_empty())
        .and_then(|d| d.values.get(28).copied())
        .unwrap_or(0.0)
        .round()
        .clamp(0.0, 3.0) as u8
}

/// The sample loaded into the track's first Simpler, Impulse or Sampler, if any
/// (`DeviceState::source`); unreadable files play as if none were loaded.
fn instrument_sample(track: &Track) -> Option<Mixdown> {
    let device = track
        .devices
        .iter()
        .find(|d| !d.bypass && matches!(d.id.as_str(), "simpler" | "impulse" | "sampler"))?;
    read_wav(Path::new(device.source.as_deref()?)).ok()
}

/// Render the whole Set offline. Solo overrides mute. Track sends feed the return tracks.
pub fn render_set(set: &LiveSet, seconds: f64, sample_rate: u32) -> Mixdown {
    render_set_with_input(set, seconds, sample_rate, None)
}

/// Build the MIDI-correction timeline for a track's Auto Shift device in
/// MIDI mode: (start s, end s, midi, velocity) from the source track's
/// notes, sorted by start. `None` when the track has no such device.
fn correction_timeline(
    state: &ableton_model::SetState,
    track: &Track,
) -> Option<Vec<(f64, f64, f64, f64)>> {
    let device = track.devices.iter().find(|d| d.id == "autoshift")?;
    let mode_midi = device.values.get(7).copied().unwrap_or(0.0) > 0.5;
    if !mode_midi {
        return None;
    }
    let source_idx = device.values.get(8).copied().unwrap_or(0.0).round() as usize;
    let source = state.tracks.get(source_idx)?;
    let mut notes: Vec<(f64, f64, f64, f64)> = Vec::new();
    for clip in &source.clips {
        for note in &clip.notes {
            let start = clip.start + note.start;
            notes.push((
                start,
                start + note.duration,
                note.pitch as f64,
                note.velocity as f64 / 127.0,
            ));
        }
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(notes)
}

/// Like [`render_set`], but armed empty audio tracks monitor `monitor_input`
/// (mono live samples from the input device) instead of the generated-tone
/// fallback. `Some(&[])` means a live device that has delivered nothing yet:
/// silence, not the fallback tone.
pub fn render_set_with_input(
    set: &LiveSet,
    seconds: f64,
    sample_rate: u32,
    monitor_input: Option<&[f32]>,
) -> Mixdown {
    let frames = (seconds * sample_rate as f64).round() as usize;
    let tempo = set.state().tempo;
    let tracks = &set.state().tracks;
    let returns: Vec<&Track> = tracks
        .iter()
        .filter(|track| track.kind == TrackKind::Return)
        .collect();
    let any_solo = tracks.iter().any(|t| t.solo);
    let mut out = Mixdown::with_capacity(sample_rate, frames);
    out.left.resize(frames, 0.0);
    out.right.resize(frames, 0.0);
    let mut buses: Vec<Mixdown> = (0..returns.len())
        .map(|_| {
            let mut bus = Mixdown::with_capacity(sample_rate, frames);
            bus.left.resize(frames, 0.0);
            bus.right.resize(frames, 0.0);
            bus
        })
        .collect();
    for track in tracks.iter().filter(|t| t.kind != TrackKind::Return) {
        let audible = track.solo || (!any_solo && !track.mute);
        if !audible {
            continue;
        }
        let routed = route_external(tracks, track);
        let track = routed.as_ref().unwrap_or(track);
        let timeline = correction_timeline(set.state(), track);
        let part = render_track_map(
            track,
            frames,
            sample_rate,
            tempo,
            &set.state().tempo_points,
            monitor_input,
            timeline.as_deref(),
        );
        // Output routing "None" removes the direct path; sends below still feed returns.
        if track.output != "None" {
            for frame in 0..frames {
                out.left[frame] += part.left[frame];
                out.right[frame] += part.right[frame];
            }
        }
        for (index, send) in track.sends.iter().enumerate().take(returns.len()) {
            // Send automation lanes (`send:{i}`, written by Capture
            // Automation): per-frame interpolated level replaces the
            // static send where a lane exists.
            let lane = track
                .automation
                .iter()
                .find(|l| l.target == format!("send:{index}"))
                .filter(|l| !l.points.is_empty());
            if *send <= 0.0 && lane.is_none() {
                continue;
            }
            let return_volume = returns[index].volume;
            for frame in 0..frames {
                let send_level = match lane {
                    Some(l) => value_at(l, frame as f64 / sample_rate as f64).max(0.0),
                    None => *send,
                };
                let level = send_level * return_volume;
                buses[index].left[frame] += part.left[frame] * level;
                buses[index].right[frame] += part.right[frame] * level;
            }
        }
    }
    for (index, ret) in returns.iter().enumerate() {
        let audible = ret.solo || (!any_solo && !ret.mute);
        if !audible {
            continue;
        }
        let mut bus = buses[index].clone();
        if !ret.clips.is_empty() {
            let own = render_clips_map(ret, frames, sample_rate, tempo, &set.state().tempo_points);
            for frame in 0..frames {
                bus.left[frame] += own.left[frame];
                bus.right[frame] += own.right[frame];
            }
        }
        process_track(ret, &mut bus, sample_rate);
        if ret.output != "None" {
            for frame in 0..frames {
                out.left[frame] += bus.left[frame];
                out.right[frame] += bus.right[frame];
            }
        }
    }
    out
}

/// Slice mono samples to a punch range in seconds (clamped to the buffer).
pub fn slice_samples(samples: &[f32], sample_rate: u32, punch_in: f64, punch_out: f64) -> Vec<f32> {
    let sr = sample_rate as f64;
    let start = ((punch_in.max(0.0)) * sr).round() as usize;
    let end = ((punch_out.max(0.0)) * sr).round() as usize;
    if start >= samples.len() || end <= start {
        return Vec::new();
    }
    samples[start..end.min(samples.len())].to_vec()
}

/// Linear-interpolation resample of mono `samples` from `from` Hz to `to`
/// Hz (identity when the rates match), so device-rate captures can be stored
/// at [`SAMPLE_RATE`].
pub fn resample_linear(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() || from == 0 || to == 0 {
        return samples.to_vec();
    }
    let n = (samples.len() as u64 * to as u64 / from as u64) as usize;
    let step = from as f64 / to as f64;
    (0..n)
        .map(|k| {
            let x = k as f64 * step;
            let i = x as usize;
            let a = samples[i.min(samples.len() - 1)];
            let b = samples[(i + 1).min(samples.len() - 1)];
            a + (b - a) * (x - i as f64) as f32
        })
        .collect()
}

/// Record captured mono input samples into a new audio clip on `track_id`:
/// writes the samples as a stereo WAV at `path`, creates the clip (armed,
/// routed audio tracks only), sets its source and arm flag. Returns clip id.
pub fn record_live_clip(
    set: &mut LiveSet,
    track_id: u64,
    name: &str,
    samples: &[f32],
    path: &Path,
    start_sec: f64,
) -> Result<u64, String> {
    use ableton_model::{TrackFlag, TrackKind};
    let kind = set
        .state()
        .tracks
        .iter()
        .find(|t| t.id == track_id)
        .map(|t| (t.kind, t.input.clone()))
        .ok_or_else(|| format!("track {track_id} not found"))?;
    if kind.0 != TrackKind::Audio {
        return Err(format!(
            "record-live needs an audio track, got {}",
            kind.0.label()
        ));
    }
    if kind.1 == "None" {
        return Err("record-live needs a routed input (track input is None)".to_string());
    }
    if samples.is_empty() {
        return Err("no input samples captured".to_string());
    }
    let mut mix = Mixdown::with_capacity(SAMPLE_RATE, samples.len());
    mix.left.extend_from_slice(samples);
    mix.right.extend_from_slice(samples);
    write_wav(path, &mix).map_err(|e| e.to_string())?;
    let length = samples.len() as f64 / SAMPLE_RATE as f64;
    let clip = set
        .add_clip(track_id, name, length)
        .map_err(|e| e.to_string())?;
    set.set_clip_start(clip, start_sec)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    let _ = set.set_track_flag(track_id, TrackFlag::Arm, true);
    Ok(clip)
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
    fn resample_linear_keeps_identity_and_scales_length() {
        let x = vec![0.0, 1.0, 0.0, -1.0];
        assert_eq!(resample_linear(&x, 44_100, 44_100), x);
        let up = resample_linear(&x, 1, 2);
        assert_eq!(up, vec![0.0, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -1.0]);
        // One second at 48 kHz becomes one second at 44.1 kHz.
        assert_eq!(
            resample_linear(&vec![0.0; 48_000], 48_000, 44_100).len(),
            44_100
        );
    }

    #[test]
    fn a_sine_modulator_moves_a_device_parameter() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hold", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_device(track, default_state("utility").unwrap())
            .unwrap();
        set.add_modulation(track, "device:0:0", 2.0, 1.0, -35.0, 0.0)
            .unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let peak = |range: std::ops::Range<usize>| {
            mix.left[range].iter().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        let loud = peak(5_000..7_000);
        let quiet = peak(16_000..18_000);
        assert!(loud > quiet * 10.0, "loud {loud}, quiet {quiet}");
    }

    #[test]
    fn a_macro_driven_by_a_modulator_moves_a_device_parameter() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hold", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_device(track, default_state("utility").unwrap())
            .unwrap();
        set.add_macro(track, "Tone").unwrap();
        set.map_macro(track, 0, 0, 0, -35.0, 0.0).unwrap();
        // A 2 Hz modulator on macro:0 sweeps the macro 1 -> 0 -> 1.
        set.add_modulation(track, "macro:0", 2.0, 1.0, 0.0, 1.0)
            .unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let peak = |range: std::ops::Range<usize>| {
            mix.left[range].iter().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        let loud = peak(5_000..7_000);
        let quiet = peak(16_000..18_000);
        assert!(loud > quiet * 10.0, "loud {loud}, quiet {quiet}");
    }

    #[test]
    fn pan_and_device_automation_move_the_signal() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hold", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_automation_point(track, "pan", 0.0, -1.0).unwrap();
        set.add_automation_point(track, "pan", 1.0, 1.0).unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
        assert!(energy(&mix.left[..10_000]) > energy(&mix.right[..10_000]) * 4.0);
        assert!(energy(&mix.right[40_000..]) > energy(&mix.left[40_000..]) * 4.0);

        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hold", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_device(track, default_state("utility").unwrap())
            .unwrap();
        set.add_automation_point(track, "device:0:0", 0.0, 0.0)
            .unwrap();
        set.add_automation_point(track, "device:0:0", 1.0, -35.0)
            .unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let head = mix.left[..4_000].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let tail = mix.left[40_000..]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(tail < head * 0.1, "device gain did not follow the lane");
    }

    #[test]
    fn volume_automation_fades_the_track() {
        use ableton_model::TrackKind;
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hold", 4.0).unwrap();
        set.add_note(
            clip,
            ableton_model::Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_automation_point(track, "volume", 0.0, 0.0).unwrap();
        set.add_automation_point(track, "volume", 1.0, -60.0)
            .unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let head = mix.left[..4_000].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let tail = mix.left[40_000..]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(head > 0.05, "start was silent");
        assert!(tail < head * 0.01, "fade did not reach the end");
    }

    #[test]
    fn warped_audio_keeps_its_beats_on_the_grid() {
        use ableton_model::TrackKind;
        let dir = std::env::temp_dir().join("ableton-warp-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("click.wav");
        let sr = 44_100u32;
        let len = (1.2 * sr as f64) as usize;
        let mut click = Mixdown::with_capacity(sr, len);
        click.left.resize(len, 0.0);
        click.right.resize(len, 0.0);
        for beat in 0..3 {
            let at = (beat as f64 * 0.5 * sr as f64) as usize;
            for i in 0..441 {
                click.left[at + i] = 0.8;
                click.right[at + i] = 0.8;
            }
        }
        write_wav(&path, &click).unwrap();

        let mut set = LiveSet::new();
        set.set_tempo(140.0).unwrap();
        let track = set.add_track(TrackKind::Audio);
        let clip = set.add_clip(track, "Click", 1.5).unwrap();
        set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
            .unwrap();
        set.set_clip_warp(clip, 120.0).unwrap();
        let mix = render_set(&set, 1.2, sr);

        let mut onsets = Vec::new();
        let mut quiet = true;
        for (i, x) in mix.left.iter().enumerate() {
            if x.abs() > 0.3 && quiet {
                onsets.push(i as f64 / sr as f64);
                quiet = false;
            }
            if x.abs() < 0.05 {
                quiet = true;
            }
        }
        assert_eq!(onsets.len(), 3, "onsets: {onsets:?}");
        for (got, want) in onsets.iter().zip([0.0, 0.4286, 0.8571]) {
            assert!((got - want).abs() < 0.005, "click at {got}, want {want}");
        }
    }

    #[test]
    fn midi_clips_render_notes_at_their_positions() {
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.5,
                duration: 0.25,
                velocity: 127,
            },
        )
        .unwrap();
        let mix = render_set(&set, 1.0, 44_100);
        let early = mix.left[..22_000]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        let late = mix.left[22_050..33_000]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        assert_eq!(early, 0.0, "note started before its position");
        assert!(late > 0.05, "note did not sound");
    }

    #[test]
    fn simpler_volume_and_drum_decay_shape_the_voice() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 60,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        let loud = render_set(&set, 0.5, 44_100);
        let mut quiet = default_state("simpler").unwrap();
        quiet.values[2] = -35.0;
        set.add_device(track, quiet).unwrap();
        let soft = render_set(&set, 0.5, 44_100);
        let peak = |m: &Mixdown| m.left.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(
            peak(&soft) < peak(&loud) * 0.1,
            "Simpler volume did not apply"
        );

        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hit", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 36,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        set.add_device(track, default_state("drumrack").unwrap())
            .unwrap();
        let hit = render_set(&set, 0.5, 44_100);
        let head = hit.left[..2_000].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let tail = hit.left[15_000..20_000]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(head > 0.05, "drum hit did not sound");
        assert!(tail < head * 0.1, "drum hit did not decay");
    }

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
    fn warp_markers_map_beats_to_source_frames() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let clip = set.add_clip(track, "Loop", 4.0).unwrap();
        set.add_warp_marker(clip, 0.0, 0.0).unwrap();
        set.add_warp_marker(clip, 4.0, 44_100.0).unwrap();
        let clip = &set.state().tracks[1].clips[0];
        assert_eq!(warped_source_frame(0, 44_100, 120.0, clip), 0);
        assert_eq!(warped_source_frame(44_100, 44_100, 120.0, clip), 22_050);
        assert_eq!(warped_source_frame(88_200, 44_100, 120.0, clip), 44_100);
    }

    #[test]
    fn punch_keeps_only_its_range() {
        let (mut mix, _) = render_tone(440.0, 44_100, SAMPLE_RATE, 0.5, BLOCK);
        apply_punch(&mut mix, 0.25, 0.5, SAMPLE_RATE);
        assert_eq!(mix.left[0], 0.0);
        assert!(mix.left[20_000].abs() > 0.1);
        assert_eq!(mix.left[30_000], 0.0);
    }

    #[test]
    fn loop_record_tiles_the_segment() {
        let (source, _) = render_tone(440.0, 44_100, SAMPLE_RATE, 0.5, BLOCK);
        let tiled = loop_record(&source, 0.0, 0.25, 3, SAMPLE_RATE);
        assert_eq!(tiled.frames(), 33_075);
        assert_eq!(tiled.left[0], source.left[0]);
        assert_eq!(tiled.left[11_025], source.left[0]);
        assert!(tiled.peak() > 0.4);
        let empty = loop_record(&source, 5.0, 0.25, 3, SAMPLE_RATE);
        assert_eq!(empty.frames(), 0);
    }

    #[test]
    fn output_routing_none_removes_the_direct_path() {
        use ableton_model::{Note, TrackKind};
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 1.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        assert!(render_set(&set, 0.5, 44_100).peak() > 0.05);
        set.set_routing(track, "All-Ins", "None").unwrap();
        assert_eq!(render_set(&set, 0.5, 44_100).peak(), 0.0);
        // A send to a return still sounds while the direct output is None.
        let ret = set.add_track(TrackKind::Return);
        set.set_send(track, 0, 1.0).unwrap();
        assert!(render_set(&set, 0.5, 44_100).peak() > 0.03);
        let _ = ret;
    }

    #[test]
    fn a_clap_device_in_the_chain_processes_and_restores_state() {
        // The stub library is built by `cargo xtask plugin`; when it is absent
        // this test has nothing to host and returns without asserting.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let candidates = [
            root.join("target/debug/libableton_clap_stub.so"),
            root.join("target/debug/libableton_clap_stub.dylib"),
        ];
        let Some(library) = candidates.iter().find(|p| p.is_file()).cloned() else {
            return;
        };
        let path = write_tone_fixture("ableton-clap-chain.wav", 0.5);
        let build = |state_hex: Option<&str>| {
            let mut set = LiveSet::new();
            let track = set.state().tracks[0].id;
            let clip = set.add_clip(track, "Tone", 0.5).unwrap();
            set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
                .unwrap();
            set.add_device(
                track,
                ableton_model::DeviceState {
                    id: "clap:dev.ableton.stub.gain".to_string(),
                    name: "Able-ton Stub Gain".to_string(),
                    values: Vec::new(),
                    bypass: false,
                    chain: Vec::new(),
                    source: Some(library.to_string_lossy().to_string()),
                    state_hex: state_hex.map(str::to_string),
                    receive: None,
                    choke: None,
                    zone: None,
                },
            )
            .unwrap();
            render_set(&set, 0.5, SAMPLE_RATE).peak()
        };
        let dry_peak = {
            let mut set = LiveSet::new();
            let track = set.state().tracks[0].id;
            let clip = set.add_clip(track, "Tone", 0.5).unwrap();
            set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
                .unwrap();
            render_set(&set, 0.5, SAMPLE_RATE).peak()
        };
        let default_gain = build(None);
        // Stub default gain is 0.5.
        assert!(
            default_gain > 0.0 && default_gain < dry_peak * 0.75,
            "{default_gain} vs dry {dry_peak}"
        );
        // State for gain 0.25 (f32 LE hex) halves the default-gain output again.
        let quarter = build(Some("0000803e"));
        assert!(
            quarter > 0.0 && quarter < default_gain * 0.75,
            "{quarter} vs {default_gain}"
        );
        // Malformed state leaves the plugin at its default gain, not silent.
        let malformed = build(Some("zz"));
        assert!((malformed - default_gain).abs() < 1e-6);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn step_clips_play_on_the_sixteenth_grid() {
        use ableton_model::{Step, TrackKind};
        let build = |reverse: bool, chance: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_step_clip(track, "Seq", 16).unwrap();
            set.set_step(
                clip,
                15,
                Step {
                    pitch: Some(69),
                    velocity: 127,
                    gate: 0.9,
                    repeat: 1,
                    chance,
                    shift_beats: 0.0,
                },
            )
            .unwrap();
            set.set_step_playback(clip, 0.0, reverse).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        // Forward: step 15 at 120 BPM starts at 15 * 0.125 s = 1.875 s.
        let forward = build(false, 1.0);
        assert_eq!(forward.left[44_100].abs(), 0.0);
        assert!(forward.left[44_100 * 2 - 4000..]
            .iter()
            .any(|x| x.abs() > 0.05));
        // Reverse: the last step sounds first.
        let reversed = build(true, 1.0);
        assert!(reversed.left[1000..8000].iter().any(|x| x.abs() > 0.05));
        // Chance 0 never sounds.
        let muted = build(false, 0.0);
        assert_eq!(muted.peak(), 0.0);
    }

    #[test]
    fn drum_synth_decay_and_looplet_heads_shape_the_voice() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |device: &str, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "Hit", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 36,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state(device).unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let peak = |m: &Mixdown, range: std::ops::Range<usize>| {
            m.left[range].iter().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        let short = build("drumsynth", &[(0, 0.05)]);
        let long = build("drumsynth", &[(0, 1.0)]);
        assert!(peak(&short, 0..4000) > 0.05);
        assert!(
            peak(&long, 20_000..24_000) > peak(&short, 20_000..24_000) * 3.0,
            "long decay tail {} vs short {}",
            peak(&long, 20_000..24_000),
            peak(&short, 20_000..24_000)
        );
        let looped = build("looplet", &[(0, 4.0), (1, 60.0)]);
        let plain = build("looplet", &[(0, 1.0), (1, 0.0)]);
        assert!(looped.peak() > 0.05);
        assert_ne!(looped.left, plain.left);
        assert!(looped.left.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn drum_synth_engine_family_behaves() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |engine: usize| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "Hit", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 36,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("drumsynth").unwrap();
            state.values[0] = 0.3;
            state.values[3] = engine as f32;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // All twenty-one engines sound, are finite, and are pairwise
        // distinct renders.
        let mut renders: Vec<Mixdown> = Vec::new();
        for engine in 0..21usize {
            let m = build(engine);
            assert!(m.peak() > 0.03, "engine {engine} peak {}", m.peak());
            assert!(
                m.left.iter().all(|x| x.is_finite()),
                "engine {engine} finite"
            );
            for prev in &renders {
                assert_ne!(m.left, prev.left, "engine {engine} pairwise distinct");
            }
            renders.push(m);
        }
        // Click (3) is gone long before the chirp (0) rings down.
        assert!(
            peak(&renders[3], 0.2, 0.3) < peak(&renders[0], 0.2, 0.3) * 0.3,
            "click late {} chirp late {}",
            peak(&renders[3], 0.2, 0.3),
            peak(&renders[0], 0.2, 0.3)
        );
        // Sub (4) crosses at roughly half the chirp's early rate.
        let c_sub = crossings(&renders[4].left[0..2205]);
        let c_chirp = crossings(&renders[0].left[0..2205]);
        assert!(
            c_sub < c_chirp * 3 / 4,
            "sub crossings {c_sub} chirp {c_chirp}"
        );
        // Hat (6) differenced noise crosses vastly more than the sine
        // chirp in the same window.
        let c_hat = crossings(&renders[6].left[2205..6615]);
        let c_sine = crossings(&renders[0].left[2205..6615]);
        assert!(c_hat > c_sine * 4, "hat crossings {c_hat} sine {c_sine}");
        // Clap (9) still has burst energy at 0.1-0.13 s where the
        // click (3) is long silent.
        assert!(
            peak(&renders[9], 0.1, 0.13) > peak(&renders[3], 0.1, 0.13) * 3.0 + 0.005,
            "clap late {} click late {}",
            peak(&renders[9], 0.1, 0.13),
            peak(&renders[3], 0.1, 0.13)
        );
        // Shaker (12) attacks slowly: near-silent in the first 5 ms
        // where the chirp (0) is already at full level.
        assert!(
            peak(&renders[12], 0.0, 0.005) < peak(&renders[0], 0.0, 0.005) * 0.5,
            "shaker early {} chirp early {}",
            peak(&renders[12], 0.0, 0.005),
            peak(&renders[0], 0.0, 0.005)
        );
        // Long sub (14, sqrt envelope) outlasts sub (4) in the tail.
        assert!(
            peak(&renders[14], 0.35, 0.45) > peak(&renders[4], 0.35, 0.45) * 1.3,
            "808 tail {} sub tail {}",
            peak(&renders[14], 0.35, 0.45),
            peak(&renders[4], 0.35, 0.45)
        );
        // Vinyl crackle (18) is sparse: under 2% loud samples.
        let crackle = &renders[18].left[2205..8820];
        let loud = crackle.iter().filter(|x| x.abs() > 0.01).count();
        assert!(
            loud < crackle.len() / 50,
            "crackle loud samples {loud} of {}",
            crackle.len()
        );
        // Sweep noise (19) rises: mid window peaks far above the
        // opening window.
        assert!(
            peak(&renders[19], 0.15, 0.25) > peak(&renders[19], 0.0, 0.03) * 1.8,
            "sweep mid {} early {}",
            peak(&renders[19], 0.15, 0.25),
            peak(&renders[19], 0.0, 0.03)
        );
        // Echo tom (20): the 90 ms gaussian echo bump makes the
        // 80-100 ms window louder than the preceding gap window.
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        assert!(
            rms(&renders[20], 0.08, 0.1) > rms(&renders[20], 0.05, 0.07) * 1.2,
            "echo bump {} gap {}",
            rms(&renders[20], 0.08, 0.1),
            rms(&renders[20], 0.05, 0.07)
        );
    }

    #[test]
    fn step_clips_follow_the_tempo_map() {
        use ableton_model::{Step, TrackKind};
        let build = |slow: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_step_clip(track, "Seq", 16).unwrap();
            set.set_step(
                clip,
                8,
                Step {
                    pitch: Some(69),
                    velocity: 127,
                    gate: 0.9,
                    repeat: 1,
                    chance: 1.0,
                    shift_beats: 0.0,
                },
            )
            .unwrap();
            if slow {
                set.set_tempo_point(0.0, 60.0).unwrap();
            }
            render_set(&set, 3.0, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b].iter().fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // At 120 BPM step 8 is at 1.0 s; under a 60 BPM map it is at 2.0 s.
        let fast = build(false);
        assert!(peak(&fast, 0.9, 1.2) > 0.05);
        assert_eq!(peak(&fast, 1.9, 2.2), 0.0);
        let slow = build(true);
        assert_eq!(peak(&slow, 0.9, 1.2), 0.0);
        assert!(peak(&slow, 1.9, 2.2) > 0.05);
    }

    #[test]
    fn armed_empty_audio_track_monitors_its_input() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        // Disarmed: silent even though the default input is Ext-In.
        assert_eq!(render_set(&set, 0.5, 44_100).peak(), 0.0);
        // Armed with an input: the monitor tone sounds.
        set.set_track_flag(track, ableton_model::TrackFlag::Arm, true)
            .unwrap();
        assert!(render_set(&set, 0.5, 44_100).peak() > 0.1);
        // Armed but input None: silent.
        set.set_routing(track, "None", "Master").unwrap();
        assert_eq!(render_set(&set, 0.5, 44_100).peak(), 0.0);
        // Muted armed track: silent.
        set.set_routing(track, "Ext-In", "Master").unwrap();
        set.set_track_flag(track, ableton_model::TrackFlag::Mute, true)
            .unwrap();
        assert_eq!(render_set(&set, 0.5, 44_100).peak(), 0.0);
    }

    #[test]
    fn drum_rack_pads_play_their_samples_unpitched() {
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("able-ton-drum-pad-test");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, hz: f64| {
            let tone: Vec<f32> = (0..22_050)
                .map(|i| (TAU * hz * i as f64 / 44_100.0).sin() as f32 * 0.5)
                .collect();
            let path = dir.join(name);
            write_wav(
                &path,
                &Mixdown {
                    sample_rate: 44_100,
                    left: tone.clone(),
                    right: tone,
                },
            )
            .unwrap();
            path.to_string_lossy().to_string()
        };
        let kick = write("kick.wav", 100.0);
        let snare = write("snare.wav", 1000.0);
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        set.add_device(track, ableton_devices::default_state("drumrack").unwrap())
            .unwrap();
        let pad = ableton_devices::default_state("simpler").unwrap();
        set.set_drum_pad_sample(track, 0, 36, kick, pad.clone())
            .unwrap();
        set.set_drum_pad_sample(track, 0, 38, snare, pad).unwrap();
        let clip = set.add_clip(track, "Beat", 4.0).unwrap();
        for (pitch, start) in [(36u8, 0.0), (38, 1.0), (50, 2.0)] {
            let note = Note {
                pitch,
                start,
                duration: 0.4,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
        }
        let mix = render_set(&set, 3.0, 44_100).left;
        let window = |from: f64| {
            let a = (from * 44_100.0) as usize;
            &mix[a..a + 8_820]
        };
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        // 0.2 s windows: the kick pad at 100 Hz (~40), the snare pad at
        // 1 kHz (~400), both unpitched whatever the note.
        let k = crossings(window(0.0));
        let sn = crossings(window(1.0));
        assert!((36..=44).contains(&k), "kick crossings {k}");
        assert!((390..=410).contains(&sn), "snare crossings {sn}");
        // A note with no pad still plays the rack's decaying hit.
        assert!(window(2.0).iter().any(|v| v.abs() > 0.01));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn instrument_rack_chains_layer_inside_their_zones() {
        use ableton_model::{Note, TrackKind, Zone};
        let dir = std::env::temp_dir().join("able-ton-rack-zone-test");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, hz: f64| {
            let tone: Vec<f32> = (0..88_200)
                .map(|i| (TAU * hz * i as f64 / 44_100.0).sin() as f32 * 0.5)
                .collect();
            let path = dir.join(name);
            let mix = Mixdown {
                sample_rate: 44_100,
                left: tone.clone(),
                right: tone,
            };
            write_wav(&path, &mix).unwrap();
            path.to_string_lossy().to_string()
        };
        let low = write("low.wav", 200.0);
        let high = write("high.wav", 1000.0);
        let render = |zoned: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let mut rack = ableton_devices::default_state("instrrack").unwrap();
            for (path, keys) in [(&low, [0, 59]), (&high, [60, 127])] {
                let mut chain = ableton_devices::default_state("simpler").unwrap();
                chain.source = Some(path.clone());
                chain.zone = zoned.then_some(Zone {
                    keys,
                    velocities: [1, 127],
                });
                rack.chain.push(chain);
            }
            set.add_device(track, rack).unwrap();
            let clip = set.add_clip(track, "Split", 4.0).unwrap();
            let note = Note {
                pitch: 60,
                start: 0.0,
                duration: 4.0,
                velocity: 100,
            };
            set.add_note(clip, note).unwrap();
            render_set(&set, 1.0, 44_100).left
        };
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        // C3 is in the high chain's zone only: 1 kHz alone (~400 crossings
        // in 0.2 s). Without zones both chains layer, which adds the
        // 200 Hz chain and changes the count.
        let zoned = crossings(&render(true)[4_410..13_230]);
        assert!((390..=410).contains(&zoned), "zoned crossings {zoned}");
        let layered = render(false);
        let peak = layered[4_410..13_230]
            .iter()
            .fold(0f32, |m, v| m.max(v.abs()));
        let zoned_peak = render(true)[4_410..13_230]
            .iter()
            .fold(0f32, |m, v| m.max(v.abs()));
        assert!(
            peak > zoned_peak * 1.3,
            "layered {peak} vs zoned {zoned_peak}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sampler_release_modes_leave_the_sustain_loop() {
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("able-ton-sampler-release-test");
        std::fs::create_dir_all(&dir).unwrap();
        // 1 s sample: 200 Hz in the first half, 1 kHz in the second.
        let tone: Vec<f32> = (0..44_100)
            .map(|i| {
                let hz = if i < 22_050 { 200.0 } else { 1000.0 };
                (TAU * hz * i as f64 / 44_100.0).sin() as f32 * 0.5
            })
            .collect();
        let path = dir.join("split.wav");
        let mix = Mixdown {
            sample_rate: 44_100,
            left: tone.clone(),
            right: tone,
        };
        write_wav(&path, &mix).unwrap();
        let render = |values: &[(usize, f32)], truncate: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let mut state = ableton_devices::default_state("sampler").unwrap();
            state.source = Some(path.to_string_lossy().to_string());
            state.values[15] = 2_000.0; // long Release keeps it sounding
            for &(i, v) in values {
                state.values[i] = v;
            }
            if truncate {
                state.values.truncate(29);
            }
            set.add_device(track, state).unwrap();
            let clip = set.add_clip(track, "R", 8.0).unwrap();
            let note = Note {
                pitch: 60,
                start: 0.0,
                duration: 0.6,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            render_set(&set, 2.5, 44_100).left
        };
        let crossings = |x: &[f32], from: f64| {
            let a = (from * 44_100.0) as usize;
            x[a..a + 4_410]
                .windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        let near = |n: usize, want: usize| n.abs_diff(want) <= 5;
        // Defaults equal a Set saved before Loop End/Release existed.
        assert_eq!(render(&[], true), render(&[], false));
        // Sustain loop over the first half (Loop Start 0%, Loop End 50%).
        let held = render(&[(2, 0.0), (29, 50.0)], false);
        assert!(near(crossings(&held, 1.1), 40), "stays in loop");
        // Release: at note-off (0.6 s, loop read at 0.1 s) it reads on and
        // reaches the 1 kHz half at 1.0 s, then stops at End (1.5 s).
        let on = render(&[(2, 0.0), (29, 50.0), (30, 1.0)], false);
        assert!(near(crossings(&on, 1.1), 200), "release reads on");
        assert!(crossings(&on, 1.7) < 5, "release stops at End");
        // Release Loop at 75%: past End it loops the last quarter (1 kHz).
        let looped = render(&[(2, 0.0), (29, 50.0), (30, 2.0), (31, 75.0)], false);
        assert!(near(crossings(&looped, 1.7), 200), "release loop");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sampler_loop_crossfade_smooths_the_seam() {
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("able-ton-sampler-xfade-test");
        std::fs::create_dir_all(&dir).unwrap();
        // A rising ramp: looping its second half jumps 0.5 -> 0.25 at the seam.
        let ramp: Vec<f32> = (0..44_100).map(|i| 0.5 * i as f32 / 44_100.0).collect();
        let path = dir.join("ramp.wav");
        let mix = Mixdown {
            sample_rate: 44_100,
            left: ramp.clone(),
            right: ramp,
        };
        write_wav(&path, &mix).unwrap();
        let render = |crossfade: f32, truncate: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let mut state = ableton_devices::default_state("sampler").unwrap();
            state.source = Some(path.to_string_lossy().to_string());
            state.values[32] = crossfade;
            if truncate {
                state.values.truncate(32);
            }
            set.add_device(track, state).unwrap();
            let clip = set.add_clip(track, "X", 8.0).unwrap();
            let note = Note {
                pitch: 60,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            render_set(&set, 2.0, 44_100).left
        };
        // Largest step between neighbouring samples while the loop runs.
        let jump = |x: &[f32]| {
            x[30_000..80_000]
                .windows(2)
                .fold(0f32, |m, w| m.max((w[1] - w[0]).abs()))
        };
        let hard = render(0.0, false);
        assert_eq!(render(0.0, true), hard, "default is no crossfade");
        let soft = render(50.0, false);
        assert!(
            jump(&soft) < 0.2 * jump(&hard),
            "crossfade {} vs {}",
            jump(&soft),
            jump(&hard)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sampler_round_robin_alternates_overlapping_zones() {
        use ableton_model::{Note, TrackKind, Zone};
        let dir = std::env::temp_dir().join("able-ton-sampler-robin-test");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, hz: f64| {
            let tone: Vec<f32> = (0..88_200)
                .map(|i| (TAU * hz * i as f64 / 44_100.0).sin() as f32 * 0.5)
                .collect();
            let path = dir.join(name);
            let mix = Mixdown {
                sample_rate: 44_100,
                left: tone.clone(),
                right: tone,
            };
            write_wav(&path, &mix).unwrap();
            path.to_string_lossy().to_string()
        };
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        set.add_device(track, ableton_devices::default_state("sampler").unwrap())
            .unwrap();
        let full = Zone {
            keys: [0, 127],
            velocities: [1, 127],
        };
        for (name, hz) in [("a.wav", 200.0), ("b.wav", 1000.0)] {
            set.add_sampler_zone(track, 0, write(name, hz), 60, full)
                .unwrap();
        }
        let clip = set.add_clip(track, "Robin", 8.0).unwrap();
        for start in [0.0, 0.5] {
            let note = Note {
                pitch: 60,
                start,
                duration: 0.4,
                velocity: 100,
            };
            set.add_note(clip, note).unwrap();
        }
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        // Zero crossings in 0.1 s of each note: ~40 is 200 Hz, ~200 is 1 kHz.
        let mut notes = |mode: f32| {
            set.set_device_param(track, 0, 28, mode).unwrap();
            let mix = render_set(&set, 1.0, 44_100).left;
            [
                crossings(&mix[2_205..6_615]),
                crossings(&mix[24_255..28_665]),
            ]
        };
        let near = |n: usize, want: usize| n.abs_diff(want) <= 5;
        let [a, b] = notes(1.0);
        assert!(near(a, 40) && near(b, 200), "forward {a} {b}");
        let [a, b] = notes(2.0);
        assert!(near(a, 200) && near(b, 40), "backward {a} {b}");
        // Off layers both zones on every note: the mix is no single tone.
        let [a, _] = notes(0.0);
        assert!(!near(a, 40), "off layers {a}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sampler_key_zones_pick_the_sample_and_root() {
        use ableton_model::{Note, TrackKind, Zone};
        let dir = std::env::temp_dir().join("able-ton-sampler-zone-test");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, hz: f64| {
            let tone: Vec<f32> = (0..88_200)
                .map(|i| (TAU * hz * i as f64 / 44_100.0).sin() as f32 * 0.5)
                .collect();
            let path = dir.join(name);
            let mix = Mixdown {
                sample_rate: 44_100,
                left: tone.clone(),
                right: tone,
            };
            write_wav(&path, &mix).unwrap();
            path.to_string_lossy().to_string()
        };
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        set.add_device(track, ableton_devices::default_state("sampler").unwrap())
            .unwrap();
        for (path, keys, root) in [
            (write("low.wav", 200.0), [0, 59], 48),
            (write("high.wav", 1000.0), [60, 127], 72),
        ] {
            let zone = Zone {
                keys,
                velocities: [1, 127],
            };
            set.add_sampler_zone(track, 0, path, root, zone).unwrap();
        }
        let clip = set.add_clip(track, "Keys", 8.0).unwrap();
        for (pitch, start) in [(48u8, 0.0), (72, 0.5)] {
            let note = Note {
                pitch,
                start,
                duration: 0.4,
                velocity: 100,
            };
            set.add_note(clip, note).unwrap();
        }
        let mix = render_set(&set, 1.0, 44_100).left;
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        // Each note plays its zone's sample at the root's own pitch:
        // 200 Hz (~40 in 0.1 s) then 1 kHz (~200).
        let low = crossings(&mix[2_205..6_615]);
        let high = crossings(&mix[24_255..28_665]);
        assert!((38..=42).contains(&low), "low zone {low}");
        assert!((195..=205).contains(&high), "high zone {high}");
        // Velocity zones: the high zone only answers velocity 110+, so the
        // velocity-100 note at C5 is now silent.
        set.set_sampler_zone_velocity(track, 1, [110, 127]).unwrap();
        let mix = render_set(&set, 1.0, 44_100).left;
        assert!(mix[24_255..28_665].iter().all(|v| v.abs() < 1e-6));
        assert_eq!(crossings(&mix[2_205..6_615]), low);
        // Key fade: a 100-key fade at the low zone's top (59) scales note
        // 48 (12 keys in) to 12/101 velocity: quieter, same pitch.
        set.set_sampler_zone_fades(track, 0, 0, [0, 100]).unwrap();
        let faded = render_set(&set, 1.0, 44_100).left;
        let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
        let ratio = peak(&faded[2_205..6_615]) / peak(&mix[2_205..6_615]);
        assert!(ratio < 0.15, "fade ratio {ratio}");
        // Pow mode squares the fade: far quieter at the same key.
        set.set_device_param(track, 0, 24, 1.0).unwrap();
        let squared = render_set(&set, 1.0, 44_100).left;
        let pow_ratio = peak(&squared[2_205..6_615]) / peak(&mix[2_205..6_615]);
        assert!(pow_ratio < 0.3 * ratio, "pow {pow_ratio} vs lin {ratio}");
        assert_eq!(crossings(&faded[2_205..6_615]), low);
        set.set_sampler_zone_fades(track, 0, 0, [0, 0]).unwrap();
        set.set_device_param(track, 0, 24, 0.0).unwrap();
        // Velocity fade: 100 values down from 127 put velocity 100 at
        // 28/101 of its level; the key fade is untouched.
        set.set_sampler_zone_fades(track, 0, 1, [0, 100]).unwrap();
        let vel = render_set(&set, 1.0, 44_100).left;
        let vel_ratio = peak(&vel[2_205..6_615]) / peak(&mix[2_205..6_615]);
        assert!((0.05..0.5).contains(&vel_ratio), "vel fade {vel_ratio}");
        assert_eq!(crossings(&vel[2_205..6_615]), low);
        set.set_sampler_zone_fades(track, 0, 1, [0, 0]).unwrap();
        assert_eq!(render_set(&set, 1.0, 44_100).left, mix);
        // Sample Select: give the low zone the range 64-127; at the
        // default selector (0) it can no longer trigger.
        set.set_sampler_zone_select(track, 0, [64, 127]).unwrap();
        let mix = render_set(&set, 1.0, 44_100).left;
        assert!(mix[2_205..6_615].iter().all(|v| v.abs() < 1e-6));
        // Selector 70 is 7 values inside; a 100-value select fade there
        // plays the zone at 7/101 of its level.
        set.set_device_param(track, 0, 23, 70.0).unwrap();
        let full = render_set(&set, 1.0, 44_100).left;
        set.set_sampler_zone_fades(track, 0, 2, [100, 0]).unwrap();
        let sel = render_set(&set, 1.0, 44_100).left;
        let sel_ratio = peak(&sel[2_205..6_615]) / peak(&full[2_205..6_615]);
        assert!(sel_ratio < 0.15, "select fade {sel_ratio}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn drum_rack_choke_group_cuts_other_members() {
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("able-ton-drum-choke-test");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, amp: f32| {
            let tone: Vec<f32> = (0..132_300)
                .map(|i| (TAU * 200.0 * i as f64 / 44_100.0).sin() as f32 * amp)
                .collect();
            let path = dir.join(name);
            let mix = Mixdown {
                sample_rate: 44_100,
                left: tone.clone(),
                right: tone,
            };
            write_wav(&path, &mix).unwrap();
            path.to_string_lossy().to_string()
        };
        let open = write("open.wav", 0.5);
        let closed = write("closed.wav", 0.0);
        let tail = |choke: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            set.add_device(track, ableton_devices::default_state("drumrack").unwrap())
                .unwrap();
            let pad = ableton_devices::default_state("simpler").unwrap();
            set.set_drum_pad_sample(track, 0, 46, open.clone(), pad.clone())
                .unwrap();
            set.set_drum_pad_sample(track, 0, 42, closed.clone(), pad)
                .unwrap();
            if choke {
                set.set_drum_pad_choke(track, 46, Some(1)).unwrap();
                set.set_drum_pad_choke(track, 42, Some(1)).unwrap();
            }
            let clip = set.add_clip(track, "Hats", 4.0).unwrap();
            for (pitch, start, duration) in [(46u8, 0.0, 4.0), (42, 1.0, 0.25)] {
                let note = Note {
                    pitch,
                    start,
                    duration,
                    velocity: 127,
                };
                set.add_note(clip, note).unwrap();
            }
            let mix = render_set(&set, 3.0, 44_100).left;
            mix[88_200..110_250]
                .iter()
                .fold(0f32, |m, v| m.max(v.abs()))
        };
        assert!(tail(false) > 0.1, "open hat rings without a choke group");
        assert!(tail(true) < 1e-4, "the closed hat chokes the open hat");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn simpler_plays_its_sample_pitched_from_c3() {
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("able-ton-simpler-sample-test");
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("tone.wav");
        // One second of a 441 Hz sine at 44.1 kHz.
        let tone: Vec<f32> = (0..44_100)
            .map(|i| (TAU * 441.0 * i as f64 / 44_100.0).sin() as f32 * 0.5)
            .collect();
        let mix = Mixdown {
            sample_rate: 44_100,
            left: tone.clone(),
            right: tone,
        };
        write_wav(&wav, &mix).unwrap();
        let build = |pitch: u8, end: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = ableton_devices::default_state("simpler").unwrap();
            state.values[1] = end;
            set.add_device(track, state).unwrap();
            set.set_device_source(track, 0, Some(wav.to_string_lossy().to_string()))
                .unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        let c3 = build(60, 100.0);
        // 441 Hz for ~0.5 s: about 441 crossings; the file, not a sine at
        // the note's own 261.6 Hz.
        let n = crossings(&c3);
        assert!((430..=450).contains(&n), "C3 crossings {n}");
        let c4 = crossings(&build(72, 100.0));
        assert!((860..=900).contains(&c4), "C4 crossings {c4}");
        // End at 10% stops the sample after 0.1 s of the file.
        let short = build(60, 10.0);
        let tail = &short[(0.2 * 44_100.0) as usize..];
        assert!(tail.iter().all(|v| v.abs() < 1e-6));
        let peak = c3.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.3 && peak <= 0.5 * 1.0001, "peak {peak}");
        // Sampler with End 10%: loops instead of stopping.
        let sampler = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 60,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = ableton_devices::default_state("sampler").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            set.set_device_source(track, 0, Some(wav.to_string_lossy().to_string()))
                .unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let looped = sampler(&[(1, 10.0)], None);
        let window = |x: &[f32]| x[(0.2 * 44_100.0) as usize..(0.4 * 44_100.0) as usize].to_vec();
        assert!(window(&looped).iter().any(|v| v.abs() > 0.1));
        // v2 defaults render exactly like a four-value v1 Set.
        assert_eq!(sampler(&[(1, 10.0)], Some(4)), looped);
        // Sustain Mode 0: no loop, silent past End; 2: back-and-forth sounds.
        let stop = sampler(&[(1, 10.0), (7, 0.0)], None);
        assert!(window(&stop).iter().all(|v| v.abs() < 1e-6));
        let pong = sampler(&[(1, 10.0), (7, 2.0)], None);
        assert!(window(&pong).iter().any(|v| v.abs() > 0.1));
        assert_ne!(pong, looped);
        // Root Key C4 plays C3 an octave down (~220 crossings); Detune +50
        // ct raises it a quarter tone; Reverse keeps the pitch.
        let low = crossings(&sampler(&[(4, 72.0)], None));
        assert!((210..=230).contains(&low), "root C4 crossings {low}");
        let up = crossings(&sampler(&[(5, 50.0)], None));
        assert!((445..=470).contains(&up), "detune crossings {up}");
        let back = sampler(&[(6, 1.0)], None);
        let rev = crossings(&back);
        assert!((430..=450).contains(&rev), "reverse crossings {rev}");
        assert_ne!(back, c3);
        // Filter (§32.10.8.1): off by default; a 100 Hz low-pass cuts the
        // 441 Hz file, 24 dB more than 12; high-pass at 100 Hz keeps it;
        // a notch at 441 Hz cuts it.
        let peak = |x: &[f32]| window(x).iter().fold(0f32, |m, v| m.max(v.abs()));
        let open = peak(&c3);
        let lp12 = peak(&sampler(&[(8, 1.0), (9, 100.0)], None));
        let lp24 = peak(&sampler(&[(8, 1.0), (9, 100.0), (11, 1.0)], None));
        let hp = peak(&sampler(&[(8, 2.0), (9, 100.0)], None));
        let notch = peak(&sampler(&[(8, 4.0), (9, 441.0)], None));
        assert!(lp12 < open * 0.15, "lp12 {lp12} vs {open}");
        assert!(lp24 < lp12 * 0.3, "lp24 {lp24} vs lp12 {lp12}");
        assert!(hp > open * 0.9, "hp {hp} vs {open}");
        assert!(notch < open * 0.1, "notch {notch} vs {open}");
        // Volume envelope (§32.10.6.1): Sustain 0% after a 50 ms Decay is
        // silent in the window; a 400 ms Attack starts quiet. The note
        // outlasts the render, so Release is checked on amp_adsr.
        let decayed = sampler(&[(13, 50.0), (14, 0.0)], None);
        assert!(peak(&decayed) < 1e-6);
        let slow = sampler(&[(12, 400.0)], None);
        assert!(slow[..2_205].iter().fold(0f32, |m, v| m.max(v.abs())) < 0.05);
        assert!((amp_adsr([0.0, 0.0, 0.5, 0.2], 1.1, 1.0) - 0.25).abs() < 1e-6);
        assert_eq!(amp_adsr([0.0, 0.0, 1.0, 0.2], 1.3, 1.0), 0.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tension_and_electric_v2() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |id: &str, values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state(id).unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100).left
        };
        let bright = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        // Tension: plectrum default equals an older two-value Set.
        let pick = build("tension", &[], None);
        assert_eq!(build("tension", &[], Some(2)), pick);
        let ex: Vec<Vec<f32>> = (0..4)
            .map(|e| build("tension", &[(2, e as f32)], None))
            .collect();
        assert_eq!(ex[3], pick);
        for a in 0..4 {
            for b in (a + 1)..4 {
                assert_ne!(ex[a], ex[b]);
            }
        }
        // A hammer is mellower than a plectrum; the bow sustains.
        assert!(bright(&ex[1]) < bright(&pick));
        let half = pick.len() / 2;
        assert!(rms(&ex[0][half..]) > 0.0);
        assert!(ex.iter().flatten().all(|v| v.is_finite()));
        // Less damping rings brighter.
        assert!(bright(&build("tension", &[(3, 0.0)], None)) > bright(&pick));
        // Electric: a one-value Set equals the v2 defaults except decay,
        // which older Sets lack (the tine rings on).
        let legacy = build("electric", &[], Some(1));
        let soft = build("electric", &[(1, 0.0)], None);
        let hard = build("electric", &[(1, 100.0)], None);
        assert!(bright(&hard) > bright(&soft));
        let short = build("electric", &[(2, 0.2)], None);
        assert!(rms(&short[half..]) < 0.1 * rms(&legacy[half..]));
        assert_ne!(
            build("electric", &[(3, 100.0)], None),
            build("electric", &[], None)
        );
        assert_ne!(
            build("electric", &[(4, 12.0)], None),
            build("electric", &[], None)
        );
    }

    #[test]
    fn collision_v2_modal_types_decay_and_legacy_pluck() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("collision").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.5, 44_100).left
        };
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let types: Vec<Vec<f32>> = (0..7).map(|k| build(&[(2, k as f32)], None)).collect();
        // String and open tube share ratios; every other pair differs.
        for a in 0..7 {
            for b in (a + 1)..7 {
                if (a, b) != (2, 6) {
                    assert_ne!(types[a], types[b], "types {a} and {b}");
                }
            }
        }
        assert!(types.iter().flatten().all(|v| v.is_finite()));
        // Short decay is quiet by the second half; long decay still rings.
        let short = build(&[(3, 0.1)], None);
        let long = build(&[(3, 5.0)], None);
        let half = short.len() / 2;
        assert!(rms(&short[half..]) < 0.01 * rms(&long[half..]));
        assert_ne!(build(&[(7, 12.0)], None), build(&[], None));
        // A two-value Set keeps the v1 pluck (shared with Tension).
        let legacy = build(&[], Some(2));
        assert_ne!(legacy, build(&[], None));
        assert!(rms(&legacy) > 0.0);
    }

    #[test]
    fn drift_v2_wave_noise_drift_and_transpose() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("drift").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let saw = build(&[], None);
        // Every wave differs from the next and stays finite.
        let waves: Vec<Vec<f32>> = (0..7).map(|w| build(&[(2, w as f32)], None)).collect();
        assert_eq!(waves[4], saw);
        for pair in waves.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
        assert!(waves.iter().flatten().all(|v| v.is_finite()));
        assert_ne!(build(&[(3, 50.0)], None), saw);
        assert_ne!(build(&[(4, 100.0)], None), saw);
        assert_ne!(build(&[(5, 7.0)], None), saw);
        // A Set saved with Cutoff and Volume only plays the old saw.
        assert_eq!(build(&[], Some(2)), saw);
    }

    #[test]
    fn synth_amp_envelopes_shape_and_release() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build_loop = |id: &str, env: [f32; 4], truncate: bool, looping: bool| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state(id).unwrap();
            let base = match id {
                "operator" | "wavetable" => 7,
                "analog" => 12,
                _ => 6,
            };
            state.values[base..base + 4].copy_from_slice(&env);
            if looping {
                let at = match id {
                    "operator" => 31,
                    "wavetable" => 14,
                    "analog" => 29,
                    _ => 13,
                };
                state.values[at] = 1.0;
            }
            if truncate {
                state.values.truncate(base);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100).left
        };
        let build = |id: &str, env: [f32; 4], truncate: bool| build_loop(id, env, truncate, false);
        let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
        let open = [0.0, 0.0, 100.0, 0.0];
        for id in ["operator", "wavetable", "analog", "drift"] {
            let plain = build(id, open, false);
            // Defaults equal a Set saved before the envelope existed.
            assert_eq!(build(id, open, true), plain, "{id} defaults");
            let end = plain.iter().rposition(|v| v.abs() > 1e-4).unwrap();
            // Sustain 0% after a 20 ms Decay: silent well before note end.
            let plucked = build(id, [0.0, 20.0, 0.0, 0.0], false);
            assert!(peak(&plucked[4_410..end - 4_410]) < 1e-3, "{id} decay");
            // Env Loop: the same pluck re-triggers every 20 ms while held.
            let pulsing = build_loop(id, [0.0, 20.0, 0.0, 0.0], false, true);
            assert!(peak(&pulsing[4_410..end - 4_410]) > 0.05, "{id} loop");
            // A 300 ms Release rings past where the plain note stopped.
            let tail = build(id, [0.0, 0.0, 100.0, 300.0], false);
            assert!(peak(&tail[end + 2_205..end + 6_615]) > 0.01, "{id} release");
        }
    }

    #[test]
    fn env_loop_beat_sync_and_trigger_modes() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        // (device, env base, loop index): Repeat follows the loop index.
        for (id, base, at) in [("operator", 7, 31), ("sampler", 12, 25)] {
            let build_env =
                |env: [f32; 4], mode: f32, start: f64, dur: f64, back: f32, truncate: bool| {
                    let mut set = LiveSet::new();
                    let track = set.add_track(TrackKind::Midi);
                    let clip = set.add_clip(track, "N", 4.0).unwrap();
                    let note = Note {
                        pitch: 57,
                        start,
                        duration: dur,
                        velocity: 127,
                    };
                    set.add_note(clip, note).unwrap();
                    let mut state = default_state(id).unwrap();
                    state.values[base..base + 4].copy_from_slice(&env);
                    state.values[at] = mode;
                    // One beat (0.5 s at 120 BPM); Loop must ignore Repeat.
                    state.values[at + 1] = if mode == 1.0 { 4.0 } else { 1.0 };
                    state.values[at + 2] = back;
                    if truncate {
                        state.values.truncate(at + 1);
                    }
                    set.add_device(track, state).unwrap();
                    render_set(&set, 1.0, 44_100).left
                };
            let build = |mode: f32, start: f64, dur: f64, release: f32, truncate: bool| {
                build_env([0.0, 50.0, 0.0, release], mode, start, dur, 0.0, truncate)
            };
            let peak = |x: &[f32], from: f64, to: f64| {
                x[(from * 44_100.0) as usize..(to * 44_100.0) as usize]
                    .iter()
                    .fold(0f32, |m, v| m.max(v.abs()))
            };
            // Repeat absent equals one beat, as in older Sets.
            assert_eq!(
                build(1.0, 0.25, 2.0, 0.0, true),
                build(1.0, 0.25, 2.0, 0.0, false),
                "{id} loop ignores repeat"
            );
            // Beat: a note at 0.25 s restarts every beat (0.5 s) of its own time.
            let beat = build(2.0, 0.25, 2.0, 0.0, false);
            assert!(peak(&beat, 0.76, 0.79) > 0.05, "{id} beat restart");
            assert!(peak(&beat, 0.51, 0.54) < 1e-3, "{id} beat off grid");
            // Sync: restarts fall on the song's beat grid instead.
            let sync = build(3.0, 0.25, 2.0, 0.0, false);
            assert!(peak(&sync, 0.51, 0.54) > 0.05, "{id} sync restart");
            assert!(peak(&sync, 0.76, 0.79) < 1e-3, "{id} sync off grid");
            // Trigger keeps looping through the release; Loop releases.
            let looped = build(1.0, 0.0, 0.5, 300.0, false);
            let trigger = build(4.0, 0.0, 0.5, 300.0, false);
            assert!(peak(&looped, 0.6, 0.75) < 1e-3, "{id} loop releases");
            assert!(
                peak(&trigger, 0.6, 0.75) > 0.05,
                "{id} trigger ignores note-off"
            );

            // Loop Time: Sustain 50% falls to zero over 100 ms before the
            // next Attack, so late in the first cycle the level is near 0.
            let env = [0.0, 50.0, 50.0, 0.0];
            let snap = build_env(env, 1.0, 0.0, 0.5, 0.0, false);
            let glide = build_env(env, 1.0, 0.0, 0.5, 100.0, false);
            let ratio = peak(&glide, 0.13, 0.145) / peak(&snap, 0.13, 0.145);
            assert!(ratio < 0.3, "{id} loop time {ratio}");
            assert!(peak(&glide, 0.155, 0.17) > 0.05, "{id} loop time restarts");
        }
    }

    #[test]
    fn synth_lfo_tremolo_dips_the_level() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |id: &str, amount: Option<f32>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state(id).unwrap();
            let filtered = matches!(id, "analog" | "sampler");
            let base = match id {
                "operator" | "analog" | "sampler" => 16,
                "wavetable" => 11,
                _ => 10,
            };
            let _ = filtered;
            match amount {
                Some(a) => {
                    state.values[base] = 2.0;
                    state.values[base + 1] = a;
                }
                None => state.values.truncate(base),
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100).left
        };
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        for id in ["operator", "wavetable", "analog", "drift", "sampler"] {
            // Amount 0 equals a Set saved before the LFO existed.
            assert_eq!(build(id, Some(0.0)), build(id, None), "{id} default");
            // 2 Hz at 100%: full level near 0.5 s, silent near 0.25 s.
            let wobble = build(id, Some(100.0));
            let peak = rms(&wobble[20_947..23_153]);
            let trough = rms(&wobble[9_922..12_128]);
            assert!(trough < 0.1 * peak, "{id} trough {trough} vs peak {peak}");
        }
        // LFO to Filter (Analog): a 500 Hz low-pass swept ±4 octaves at
        // 2 Hz is far brighter at the sweep top (0.125 s) than the bottom.
        let sweep = |depth: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 45,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("analog").unwrap();
            state.values[5] = 500.0;
            state.values[16] = 2.0;
            state.values[18] = depth;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let bright = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
        let swept = sweep(100.0);
        let top = bright(&swept[4_410..6_615]);
        let bottom = bright(&swept[15_435..17_640]);
        assert!(top > 20.0 * bottom, "sweep top {top} vs bottom {bottom}");
        let still = sweep(0.0);
        // Filter 2 (high-pass 2 kHz after the 500 Hz low-pass) thins the
        // sound further; Type 0 leaves it unchanged.
        let filter2 = |kind: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 45,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("analog").unwrap();
            state.values[5] = 500.0;
            if kind < 0.0 {
                state.values.truncate(23); // a Set saved before Filter 2
            } else {
                state.values[23] = kind;
                state.values[24] = 2000.0;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let open2 = filter2(0.0);
        let hp2 = filter2(2.0);
        assert!(rms(&hp2[4_410..]) < 0.3 * rms(&open2[4_410..]));
        // Parallel: the 2 kHz high-pass sees the unfiltered mix, so the
        // sum keeps far more than the series chain, and differs from it.
        let parallel = {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 45,
                start: 0.0,
                duration: 2.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("analog").unwrap();
            state.values[5] = 500.0;
            state.values[23] = 2.0;
            state.values[24] = 2000.0;
            state.values[26] = 1.0;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        assert!(rms(&parallel[4_410..]) > 2.0 * rms(&hp2[4_410..]));
        assert_eq!(filter2(-1.0), open2);
        assert!((bright(&still[4_410..6_615]) / bright(&still[15_435..17_640]) - 1.0).abs() < 0.3);
        // Filter envelope: +5 octaves decaying over 100 ms opens the
        // 500 Hz low-pass at the start only.
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "N", 4.0).unwrap();
        let note = Note {
            pitch: 45,
            start: 0.0,
            duration: 2.0,
            velocity: 127,
        };
        set.add_note(clip, note).unwrap();
        let mut state = default_state("analog").unwrap();
        state.values[5] = 500.0;
        state.values[20] = 100.0;
        state.values[21] = 5.0;
        set.add_device(track, state).unwrap();
        let env = render_set(&set, 0.5, 44_100).left;
        let early = bright(&env[441..2_646]);
        let late = bright(&env[15_435..17_640]);
        assert!(early > 10.0 * late, "f.env early {early} vs late {late}");
        let settled = bright(&still[15_435..17_640]);
        assert!(
            (late / settled - 1.0).abs() < 0.05,
            "settled {late} vs {settled}"
        );
    }

    #[test]
    fn synth_lfo_vibrato_bends_pitch_both_ways() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        for (id, rate_at, pitch_at) in [
            ("operator", 16, 18),
            ("wavetable", 11, 13),
            ("analog", 16, 22),
            ("drift", 10, 12),
        ] {
            let build = |cents: Option<f32>| {
                let mut set = LiveSet::new();
                let track = set.add_track(TrackKind::Midi);
                let clip = set.add_clip(track, "N", 8.0).unwrap();
                let note = Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 3.0,
                    velocity: 127,
                };
                set.add_note(clip, note).unwrap();
                let mut state = default_state(id).unwrap();
                if id == "operator" {
                    state.values[1] = 0.0; // plain sine carrier
                }
                if id == "analog" {
                    state.values[0] = 0.0;
                }
                match cents {
                    Some(c) => {
                        state.values[rate_at] = 1.0;
                        state.values[pitch_at] = c;
                    }
                    None => state.values.truncate(pitch_at),
                }
                set.add_device(track, state).unwrap();
                render_set(&set, 1.0, 44_100).left
            };
            assert_eq!(build(Some(0.0)), build(None), "{id} default");
            // 1 Hz, 100 cents: the swing starts flat (near 0.25 s) and
            // turns sharp (near 0.75 s), so the note onset is not delayed.
            let bent = build(Some(100.0));
            let low = crossings(&bent[6_615..15_435]);
            let high = crossings(&bent[28_665..37_485]);
            let ratio = high as f32 / low as f32;
            assert!((ratio - 1.12).abs() < 0.05, "{id} vibrato ratio {ratio}");
        }
    }

    #[test]
    fn external_instrument_routes_notes_to_another_tracks_instrument() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let note = Note {
            pitch: 57,
            start: 0.0,
            duration: 1.0,
            velocity: 127,
        };
        // Reference: the notes played by Analog on their own track.
        let mut direct = LiveSet::new();
        let synth = direct.add_track(TrackKind::Midi);
        direct
            .add_device(synth, default_state("analog").unwrap())
            .unwrap();
        let clip = direct.add_clip(synth, "N", 4.0).unwrap();
        direct.add_note(clip, note.clone()).unwrap();
        let reference = render_set(&direct, 0.5, 44_100);
        let routed = |to: f32, gain: f32| {
            let mut set = LiveSet::new();
            let synth = set.add_track(TrackKind::Midi);
            set.add_device(synth, default_state("analog").unwrap())
                .unwrap();
            let position = set
                .state()
                .tracks
                .iter()
                .position(|t| t.id == synth)
                .unwrap();
            let player = set.add_track(TrackKind::Midi);
            let mut ext = default_state("extinstrument").unwrap();
            ext.values[1] = gain;
            ext.values[2] = if to > 0.0 { position as f32 + 1.0 } else { 0.0 };
            set.add_device(player, ext).unwrap();
            let clip = set.add_clip(player, "N", 4.0).unwrap();
            set.add_note(clip, note.clone()).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown| m.left.iter().fold(0f32, |a, v| a.max(v.abs()));
        let via = routed(1.0, 0.0);
        assert_eq!(via.left, reference.left);
        // Hardware port: nothing returns offline.
        assert_eq!(peak(&routed(0.0, 0.0)), 0.0);
        // Return Gain -6 dB halves the returned level.
        let ratio = peak(&routed(1.0, -6.0206)) / peak(&via);
        assert!((ratio - 0.5).abs() < 0.01, "gain ratio {ratio}");
    }

    #[test]
    fn step_clips_follow_the_amp_envelope() {
        use ableton_devices::default_state;
        use ableton_model::TrackKind;
        let build = |env: Option<[f32; 4]>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let mut state = default_state("analog").unwrap();
            if let Some(env) = env {
                state.values[12..16].copy_from_slice(&env);
            }
            set.add_device(track, state).unwrap();
            let clip = set.add_step_clip(track, "Steps", 16).unwrap();
            let step = ableton_model::Step {
                pitch: Some(60),
                velocity: 127,
                gate: 0.9,
                repeat: 1,
                chance: 1.0,
                shift_beats: 0.0,
            };
            set.set_step(clip, 0, step).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let plain = build(None);
        let end = plain.iter().rposition(|v| v.abs() > 1e-4).unwrap();
        let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
        let long = build(Some([0.0, 0.0, 100.0, 200.0]));
        assert!(peak(&long[end + 441..end + 4_410]) > 0.01, "release rings");
        let short = build(Some([0.0, 10.0, 0.0, 0.0]));
        assert!(peak(&short[2_205..]) < 1e-3, "decay to zero sustain");
        // LFO to Pitch also bends step notes (Analog: rate 16, pitch 22).
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let mut state = default_state("analog").unwrap();
        state.values[16] = 8.0;
        state.values[22] = 100.0;
        set.add_device(track, state).unwrap();
        let clip = set.add_step_clip(track, "Steps", 16).unwrap();
        let step = ableton_model::Step {
            pitch: Some(60),
            velocity: 127,
            gate: 0.9,
            repeat: 1,
            chance: 1.0,
            shift_beats: 0.0,
        };
        set.set_step(clip, 0, step).unwrap();
        assert_ne!(render_set(&set, 0.5, 44_100).left, plain);
    }

    #[test]
    fn analog_v2_width_sub_and_filter() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("analog").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let bright = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
        let mean = |x: &[f32]| x.iter().sum::<f32>() / x.len() as f32;
        // Square: Width 100 is symmetric; a narrow pulse has a DC offset.
        let square = build(&[(0, 2.0)], None);
        let narrow = build(&[(0, 2.0), (3, 20.0)], None);
        assert!(mean(&square).abs() < 0.002);
        assert!(mean(&narrow) < -0.02);
        // Sub adds a lower partial; the filter darkens; resonance boosts.
        let saw = build(&[], None);
        assert_ne!(build(&[(4, 100.0)], None), saw);
        let dark = build(&[(5, 300.0)], None);
        assert!(bright(&dark) < 0.2 * bright(&saw));
        let reso = build(&[(5, 300.0), (6, 90.0)], None);
        assert!(
            reso.iter().fold(0.0f32, |a, v| a.max(v.abs()))
                > dark.iter().fold(0.0f32, |a, v| a.max(v.abs()))
        );
        assert!(reso.iter().all(|v| v.is_finite()));
        // A Set saved with three values plays like defaults.
        assert_eq!(build(&[], Some(3)), saw);
        assert_eq!(build(&[], Some(7)), saw);
        // Osc 2 (§32.1): a sine an octave up over a sine osc 1 doubles the
        // zero crossings once it dominates; noise brightens a sine a lot.
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        let sine = build(&[(0, 0.0)], None);
        let octave = build(&[(0, 0.0), (7, 100.0), (8, 0.0), (9, 12.0)], None);
        let (c1, c2) = (crossings(&sine), crossings(&octave));
        assert!(c2 > c1 * 3 / 2, "osc2 octave crossings {c2} vs {c1}");
        let detuned = build(&[(0, 0.0), (7, 100.0), (8, 0.0), (10, 300.0)], None);
        assert_ne!(detuned, octave);
        let noisy = build(&[(0, 0.0), (11, 50.0)], None);
        assert!(bright(&noisy) > 20.0 * bright(&sine));
        // Noise Color 0% darkens the noise; Sync adds upper harmonics.
        let dull = build(&[(0, 0.0), (11, 50.0), (27, 0.0)], None);
        assert!(bright(&dull) < 0.2 * bright(&noisy));
        let synced = build(&[(28, 60.0)], None);
        assert!(bright(&synced) > 1.5 * bright(&saw));
        assert_eq!(build(&[], Some(27)), saw);
        assert_eq!(build(&[], Some(30)), saw);
        // Filter 1 Type high-pass at 2 kHz thins the saw; formant vowels
        // differ from each other.
        let thin = build(&[(5, 2000.0), (30, 1.0)], None);
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!(rms(&thin) < 0.5 * rms(&saw));
        let vowel_a = build(&[(30, 4.0), (6, 0.0)], None);
        let vowel_i = build(&[(30, 4.0), (6, 50.0)], None);
        assert_ne!(vowel_a, vowel_i);
        assert!(vowel_a.iter().chain(&vowel_i).all(|v| v.is_finite()));
        assert!(rms(&vowel_a) > 0.001);
        assert!(noisy.iter().chain(&octave).all(|v| v.is_finite()));
    }

    #[test]
    fn wavetable_v2_transpose_sub_and_unison() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("wavetable").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        let sine = build(&[(0, 0.0)], None);
        let up = build(&[(0, 0.0), (2, 12.0)], None);
        let ratio = crossings(&up) as f32 / crossings(&sine) as f32;
        assert!((ratio - 2.0).abs() < 0.05, "transpose ratio {ratio}");
        // Sub one and two octaves down change the sound differently.
        let sub1 = build(&[(0, 0.0), (3, 100.0)], None);
        let sub2 = build(&[(0, 0.0), (3, 100.0), (4, 2.0)], None);
        assert_ne!(sub1, sine);
        assert_ne!(sub1, sub2);
        // One unison voice ignores Amount; four detuned voices differ.
        assert_eq!(build(&[(6, 100.0)], None), build(&[], None));
        let wide = build(&[(5, 4.0), (6, 100.0)], None);
        assert_ne!(wide, build(&[], None));
        assert!(wide.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        // A Set saved with only Position and Volume plays like defaults.
        assert_eq!(build(&[], Some(2)), build(&[], None));
    }

    #[test]
    fn operator_v2_transpose_tone_feedback_and_wave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], truncate: Option<usize>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("operator").unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            if let Some(n) = truncate {
                state.values.truncate(n);
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let crossings = |x: &[f32]| {
            x.windows(2)
                .filter(|w| (w[0] <= 0.0) != (w[1] <= 0.0))
                .count()
        };
        // Diff energy: a high-pass proxy for brightness.
        let bright = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
        let base = build(&[(1, 0.0)], None);
        let up = build(&[(1, 0.0), (4, 12.0)], None);
        let ratio = crossings(&up) as f32 / crossings(&base) as f32;
        assert!((ratio - 2.0).abs() < 0.05, "transpose ratio {ratio}");
        let saw = build(&[(1, 0.0), (6, 1.0)], None);
        let dark = build(&[(1, 0.0), (6, 1.0), (5, 0.0)], None);
        assert!(bright(&dark) < 0.1 * bright(&saw));
        assert_ne!(saw, base);
        let fb = build(&[(3, 100.0)], None);
        assert_ne!(fb, build(&[], None));
        assert!(fb.iter().all(|v| v.is_finite()));
        // A Set saved with only the first three values plays like defaults.
        assert_eq!(build(&[], Some(3)), build(&[], None));
        // Algorithms (our own routings, unknown #11): with C and D at
        // level 0, algorithms 0-2 sound the same; a level makes each
        // routing distinct, and the output stays bounded.
        let plain = build(&[], None);
        assert_eq!(build(&[], Some(11)), plain);
        assert_eq!(build(&[(11, 2.0)], None), plain);
        let cd = [(13, 60.0), (15, 60.0)];
        let mut outs = Vec::new();
        for alg in 0..5 {
            let mut values = cd.to_vec();
            values.push((11, alg as f32));
            let out = build(&values, None);
            let peak = out.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.01 && peak < 1.0, "alg {alg} peak {peak}");
            outs.push(out);
        }
        // Algorithm 0 ignores C and D.
        assert_eq!(outs[0], plain);
        for a in 1..5 {
            for b in 0..a {
                assert_ne!(outs[a], outs[b], "alg {a} vs {b}");
            }
        }
        // The D -> C -> B -> A stack is brighter than B -> A alone.
        assert!(bright(&outs[1]) > bright(&plain));
        // Oscillator envelope: B decaying over 100 ms leaves a bright FM
        // attack and a plain sine after it; 0 holds (the defaults).
        assert_eq!(build(&[], Some(19)), plain);
        let bell = build(&[(19, 100.0)], None);
        let sine = build(&[(1, 0.0)], None);
        let (b0, s0) = (bright(&bell[441..2_646]), bright(&sine[441..2_646]));
        assert!(b0 > 1.4 * s0, "bell {b0} vs sine {s0}");
        let tail = &bell[8_820..13_230];
        assert!((bright(tail) / bright(&sine[8_820..13_230]) - 1.0).abs() < 0.02);
        // Attack 200 ms: the FM brightness grows in instead (dull start);
        // Sustain 100% keeps the modulator after its decay.
        assert_eq!(build(&[], Some(22)), plain);
        let swell = build(&[(22, 200.0)], None);
        assert!(bright(&swell[441..2_646]) < bright(&plain[441..2_646]));
        let held = build(&[(19, 50.0), (25, 100.0)], None);
        let late = 8_820..13_230;
        assert!((bright(&held[late.clone()]) / bright(&plain[late]) - 1.0).abs() < 0.02);
        // Release: with the amp ringing 300 ms past note-off, a 30 ms
        // B Release turns the FM tail into a plain sine.
        assert_eq!(build(&[], Some(28)), plain);
        let short = |release_b: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            let note = Note {
                pitch: 57,
                start: 0.0,
                duration: 0.2,
                velocity: 127,
            };
            set.add_note(clip, note).unwrap();
            let mut state = default_state("operator").unwrap();
            state.values[10] = 300.0;
            state.values[28] = release_b;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100).left
        };
        let (ring, dulled) = (short(0.0), short(30.0));
        let tail = 11_025..15_435;
        let (r, d) = (bright(&ring[tail.clone()]), bright(&dulled[tail]));
        assert!(d < 0.8 * r, "release dulls the tail: {d} vs {r}");
    }

    #[test]
    fn operator_wavetable_and_analog_voices_differ_from_sine() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |device: Option<(&str, &[(usize, f32)])>| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            if let Some((id, values)) = device {
                let mut state = default_state(id).unwrap();
                for (i, v) in values {
                    state.values[*i] = *v;
                }
                set.add_device(track, state).unwrap();
            }
            render_set(&set, 1.0, 44_100)
        };
        let plain = build(None);
        // Operator at index 0 is the plain sine; index 5 adds FM sidebands.
        let fm0 = build(Some(("operator", &[(1, 0.0)])));
        assert!((fm0.peak() - plain.peak()).abs() < 1e-5);
        let fm = build(Some(("operator", &[(1, 5.0)])));
        assert_ne!(fm.left, plain.left);
        assert!(fm.peak() > 0.05);
        // Wavetable at position 0 is sine; at 100 it is saw-like (brighter).
        let wt0 = build(Some(("wavetable", &[(0, 0.0)])));
        assert!((wt0.peak() - plain.peak()).abs() < 0.02 * plain.peak() + 1e-6);
        let wt100 = build(Some(("wavetable", &[(0, 100.0)])));
        assert_ne!(wt100.left, plain.left);
        // Analog square differs from sine and stays bounded.
        let square = build(Some(("analog", &[(0, 2.0)])));
        assert_ne!(square.left, plain.left);
        assert!(square.peak() <= plain.peak() * 1.05 + 0.01);
        let saw = build(Some(("analog", &[(0, 1.0), (1, 0.0)])));
        assert_ne!(saw.left, square.left);
    }

    #[test]
    fn sampler_loops_and_synth_engines_differ() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |device: &str, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state(device).unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let plain = build("simpler", &[]);
        let looped = build("sampler", &[(2, 50.0)]);
        assert!(looped.peak() > 0.05);
        assert_ne!(looped.left, plain.left);
        let chirp = build("drumsynth", &[(3, 0.0)]);
        let noise = build("drumsynth", &[(3, 1.0)]);
        let square = build("drumsynth", &[(3, 2.0)]);
        assert_ne!(chirp.left, noise.left);
        assert_ne!(chirp.left, square.left);
        assert!(noise.peak() > 0.05 && square.peak() > 0.05);
    }

    #[test]
    fn groove_shifts_notes_and_step_rate_scales_steps() {
        use ableton_model::{Note, Step, TrackKind};
        // Groove: note index 2 has pattern +0.5 sixteenths; at 120 BPM a
        // sixteenth is 0.125 s, so amount 1.0 moves it +62.5 ms late.
        let build_notes = |groove: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            for i in 0..3 {
                set.add_note(
                    clip,
                    Note {
                        pitch: 69,
                        start: i as f64 * 0.5,
                        duration: 0.1,
                        velocity: 127,
                    },
                )
                .unwrap();
            }
            set.set_groove_amount(clip, groove).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b].iter().fold(0.0f32, |x, y| x.max(y.abs()))
        };
        let plain = build_notes(0.0);
        assert!(peak(&plain, 0.99, 1.05) > 0.05, "third note on time");
        let grooved = build_notes(1.0);
        assert_eq!(peak(&grooved, 0.99, 1.05), 0.0, "third note moved late");
        assert!(peak(&grooved, 1.05, 1.15) > 0.05, "third note lands late");

        // Step rate 2: step 8 at 120 BPM moves from 1.0 s to 0.5 s.
        let build_steps = |rate: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_step_clip(track, "Seq", 16).unwrap();
            set.set_step(
                clip,
                8,
                Step {
                    pitch: Some(69),
                    velocity: 127,
                    gate: 0.9,
                    repeat: 1,
                    chance: 1.0,
                    shift_beats: 0.0,
                },
            )
            .unwrap();
            set.set_step_rate(clip, rate).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let normal = build_steps(1.0);
        assert!(peak(&normal, 0.95, 1.15) > 0.05);
        let doubled = build_steps(2.0);
        assert!(peak(&doubled, 0.45, 0.65) > 0.05);
        assert_eq!(peak(&doubled, 0.95, 1.15), 0.0);
    }

    #[test]
    fn live_input_monitors_through_pan_and_devices() {
        use ableton_devices::default_state;
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        set.set_track_flag(track, ableton_model::TrackFlag::Arm, true)
            .unwrap();
        set.add_device(track, default_state("utility").unwrap())
            .unwrap();
        set.set_device_param(track, 0, 0, -6.0).unwrap();
        set.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track) {
                t.pan = -1.0;
            }
        });
        // Live mono input: constant 0.5 samples.
        let live = vec![0.5f32; 22_050];
        let mix = render_set_with_input(&set, 0.5, 44_100, Some(&live));
        let peak_l = mix.left.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let peak_r = mix.right.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        // Pan -1 sends (constant power) almost everything left, and the
        // Utility -6 dB halves it: 0.5 * 0.85 (track vol) * ~1.0 * 0.5 ≈ 0.21.
        assert!(peak_l > 0.15 && peak_l < 0.3, "left peak {peak_l}");
        assert!(
            peak_r < peak_l * 0.1,
            "right peak {peak_r} vs left {peak_l}"
        );
        // No live input supplied: generated-tone fallback still monitors.
        let fallback = render_set_with_input(&set, 0.5, 44_100, None);
        assert!(fallback.peak() > 0.05);
        // Live device present but nothing captured yet: silence, no fallback.
        let empty = render_set_with_input(&set, 0.5, 44_100, Some(&[]));
        assert_eq!(empty.peak(), 0.0);
        // Short live input zero-pads past its end instead of wrapping.
        let short = render_set_with_input(&set, 0.5, 44_100, Some(&live[..100]));
        let tail_peak = short.left[10_000..]
            .iter()
            .fold(0.0f32, |a, x| a.max(x.abs()));
        assert_eq!(tail_peak, 0.0);
    }

    #[test]
    fn recording_live_samples_creates_an_audible_clip() {
        use ableton_model::TrackKind;
        let dir = std::env::temp_dir().join("ableton-record-live");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("live-take.wav");
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        // Constant-ish captured input.
        let samples: Vec<f32> = (0..22050)
            .map(|i| (TAU * 440.0 * i as f64 / 44_100.0).sin() as f32 * 0.5)
            .collect();
        let clip = record_live_clip(&mut set, track, "Live Take", &samples, &path, 0.25).unwrap();
        let stored = &set.state().tracks[0].clips[0];
        assert_eq!(stored.id, clip);
        assert_eq!(
            stored.source.as_deref(),
            Some(path.to_string_lossy().as_ref())
        );
        assert_eq!(stored.start, 0.25);
        assert!(set.state().tracks[0].arm);
        // The written WAV reads back and the clip renders audibly at 0.25 s.
        let back = read_wav(&path).unwrap();
        assert_eq!(back.frames(), 22050);
        let mix = render_set(&set, 1.0, 44_100);
        assert_eq!(mix.left[1000], 0.0);
        assert!(mix.left[20_000..30_000].iter().any(|x| x.abs() > 0.1));
        // Rejections: wrong track kind, no routed input, empty capture.
        let midi = set.add_track(TrackKind::Midi);
        assert!(record_live_clip(&mut set, midi, "x", &samples, &path, 0.0).is_err());
        set.set_routing(track, "None", "Master").unwrap();
        assert!(record_live_clip(&mut set, track, "x", &samples, &path, 0.0).is_err());
        set.set_routing(track, "Ext-In", "Master").unwrap();
        assert!(record_live_clip(&mut set, track, "x", &[], &path, 0.0).is_err());
        // Punch slicing clamps to the buffer.
        assert_eq!(slice_samples(&samples, 44_100, 0.1, 0.2).len(), 4410);
        assert!(slice_samples(&samples, 44_100, 9.0, 10.0).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn pluck_electric_drift_and_instrrack_voices_sound() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |device: &str, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state(device).unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b].iter().fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Tension plucks and decays: loud at the attack, quieter later.
        let tension = build("tension", &[]);
        assert!(peak(&tension, 0.0, 0.05) > 0.05);
        assert!(peak(&tension, 0.8, 1.0) < peak(&tension, 0.0, 0.05));
        assert!(tension.left.iter().all(|x| x.is_finite()));
        let collision = build("collision", &[]);
        assert!(collision.peak() > 0.05);
        assert_ne!(collision.left, tension.left);
        let electric = build("electric", &[]);
        assert!(electric.peak() > 0.05);
        assert_ne!(electric.left, tension.left);
        let drift = build("drift", &[]);
        assert!(drift.peak() > 0.05);
        assert_ne!(drift.left, electric.left);
        // Instrument Rack descends to the Operator inside it (FM differs
        // from the plain sine an empty rack would give).
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "N", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 69,
                start: 0.0,
                duration: 1.0,
                velocity: 127,
            },
        )
        .unwrap();
        let mut rack = default_state("instrrack").unwrap();
        let mut op = default_state("operator").unwrap();
        op.values[1] = 5.0;
        rack.chain.push(op);
        set.add_device(track, rack).unwrap();
        let racked = render_set(&set, 1.0, 44_100);
        let plain = build("operator", &[(1, 0.0)]);
        assert_ne!(racked.left, plain.left);
        assert!(racked.peak() > 0.05);
    }

    #[test]
    fn impulse_plays_its_slice_like_simpler() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |device: &str, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state(device).unwrap();
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let impulse = build("impulse", &[]);
        let simpler = build("simpler", &[]);
        assert!(impulse.peak() > 0.05);
        // Same slice defaults (0..100%) -> same voice rendering.
        assert_eq!(impulse.left, simpler.left);
        let shortened = build("impulse", &[(1, 25.0)]);
        assert_ne!(shortened.left, impulse.left);
    }

    #[test]
    fn meld_engines_keytracking_glide_and_limiter() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |pitches: &[(u8, f64)], meld_values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            for (pitch, start) in pitches {
                set.add_note(
                    clip,
                    Note {
                        pitch: *pitch,
                        start: *start,
                        duration: 0.5,
                        velocity: 127,
                    },
                )
                .unwrap();
            }
            if !meld_values.is_empty() || true {
                let mut state = default_state("meld").unwrap();
                for (i, v) in meld_values {
                    state.values[*i] = *v;
                }
                set.add_device(track, state).unwrap();
            }
            render_set(&set, 2.0, 44_100)
        };
        let plain_build = |pitch: u8| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            render_set(&set, 2.0, 44_100)
        };
        // Default Meld (sine A + quiet FM B) sounds and differs from plain.
        let meld = build(&[(69, 0.0)], &[]);
        assert!(meld.peak() > 0.05);
        assert_ne!(meld.left, plain_build(69).left);
        // Key tracking 0%: pitch 69 and pitch 33 render identically (C3 drone).
        let lo = build(&[(33, 0.0)], &[(15, 0.0), (9, -35.0)]);
        let hi = build(&[(69, 0.0)], &[(15, 0.0), (9, -35.0)]);
        assert_eq!(lo.left, hi.left);
        // Glide: note 81 after 69 with 500 ms glide starts nearer 69's pitch.
        let glided = build(&[(69, 0.0), (81, 0.5)], &[(9, -35.0), (14, 500.0)]);
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let at = |sec: f64| (sec * 44_100.0) as usize;
        let early = crossings(&glided.left[at(0.5)..at(0.6)]);
        let late = crossings(&glided.left[at(0.9)..at(1.0)]);
        assert!(late > early * 14 / 10, "early {early} late {late}");
        // Drive + limiter bound the output.
        let driven = build(&[(69, 0.0)], &[(12, 24.0), (13, 6.0)]);
        assert!(
            driven.peak() <= 0.99 * 0.2 * 2.0 + 0.05,
            "peak {}",
            driven.peak()
        );
    }

    #[test]
    fn meld_adsr_lfo_link_and_matrix_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            // B quiet by default in these probes unless overridden.
            state.values[9] = -35.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Sustain 0 with fast decay: late note is silent; sustain 100 sustains.
        let decayed = build(&[(16, 5.0), (17, 50.0), (18, 0.0)]);
        assert!(
            peak(&decayed, 0.4, 0.5) < 0.01,
            "decayed late {}",
            peak(&decayed, 0.4, 0.5)
        );
        let sustained = build(&[(18, 100.0)]);
        assert!(peak(&sustained, 0.4, 0.5) > 0.08);
        // Release 500 ms rings past the 0.5 s note end; release 5 ms does not.
        let ringing = build(&[(19, 500.0), (18, 100.0)]);
        assert!(
            peak(&ringing, 0.7, 0.9) > 0.03,
            "release tail {}",
            peak(&ringing, 0.7, 0.9)
        );
        let cut = build(&[(19, 5.0), (18, 100.0)]);
        assert!(peak(&cut, 0.7, 0.9) < 0.01);
        // LFO level 100% at 10 Hz: tremolo peaks half a period apart differ.
        let lfo = build(&[(18, 100.0), (25, 10.0), (26, 100.0)]);
        let crest = peak(&lfo, 0.22, 0.23);
        let trough = peak(&lfo, 0.27, 0.28);
        assert!(crest > trough * 2.5, "crest {crest} trough {trough}");
        // No LFO: those windows are level.
        let plain = build(&[(18, 100.0)]);
        assert!(peak(&plain, 0.20, 0.25) < peak(&plain, 0.25, 0.30) * 1.5);
        // Link envelopes: B sustain forced to A's 100% — late level doubles
        // vs unlinked (B sustain 0), with B type sine at equal level.
        let linked = build(&[
            (5, 0.0),
            (9, 0.0),
            (18, 100.0),
            (22, 0.0),
            (21, 50.0),
            (24, 1.0),
        ]);
        let unlinked = build(&[
            (5, 0.0),
            (9, 0.0),
            (18, 100.0),
            (22, 0.0),
            (21, 50.0),
            (24, 0.0),
        ]);
        // RMS (not peak): B's morph peaks where A crosses zero, so peaks
        // coincide but B adds measurable energy when linked.
        let rms_at = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        assert!(
            rms_at(&linked, 0.4, 0.5) > rms_at(&unlinked, 0.4, 0.5) * 1.15,
            "linked late {} unlinked {}",
            rms_at(&linked, 0.4, 0.5),
            rms_at(&unlinked, 0.4, 0.5)
        );
        // Matrix A->B: A's LFO now also moves B's level (B audible at -35 dB
        // base is too quiet; raise B level and compare buffers).
        let with_matrix = build(&[
            (5, 0.0),
            (9, -6.0),
            (18, 100.0),
            (22, 100.0),
            (25, 10.0),
            (31, 100.0),
        ]);
        let without = build(&[(5, 0.0), (9, -6.0), (18, 100.0), (22, 100.0), (25, 10.0)]);
        assert_ne!(with_matrix.left, without.left);
    }

    #[test]
    fn meld_oscillator_types_batch2_sound_and_differ() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |a_type: f32, a_m1: f32, a_m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[0] = a_type;
            state.values[1] = a_m1;
            state.values[2] = a_m2;
            state.values[9] = -35.0;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let sine = build(0.0, 0.0, 50.0);
        let mut prev = sine.left.clone();
        for (kind, m1, m2, name) in [
            (6.0f32, 50.0f32, 50.0f32, "Square Sync"),
            (7.0, 100.0, 25.0, "Square 5th amt100"),
            (8.0, 100.0, 50.0, "Shepard rising"),
            (9.0, 50.0, 0.0, "Bitgrunge many subs"),
            (10.0, 50.0, 100.0, "Crackle"),
            (11.0, 50.0, 50.0, "Rain"),
            (12.0, 50.0, 50.0, "Bubble"),
        ] {
            let out = build(kind, m1, m2);
            assert!(out.peak() > 0.02, "{name} silent: {}", out.peak());
            assert!(out.left.iter().all(|x| x.is_finite()), "{name} not finite");
            assert_ne!(out.left, prev, "{name} identical to previous type");
            prev = out.left.clone();
            assert_ne!(out.left, sine.left, "{name} identical to plain sine");
        }
        // Square 5th at amount 0 is the plain pulse square (differs from sine),
        // at 100 it is the fifth above (crossings ~1.5x the root rate early).
        let fifth = build(7.0, 100.0, 50.0);
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let dry_cross = crossings(&sine.left[10_000..20_000]);
        let fifth_cross = crossings(&fifth.left[10_000..20_000]);
        assert!(
            fifth_cross > dry_cross * 13 / 10,
            "fifth crossings {fifth_cross} vs sine {dry_cross}"
        );
        // Shepard at Rate 50 is static: first and last quarters have similar RMS.
        let static_shep = build(8.0, 50.0, 50.0);
        let rms =
            |v: &[f32]| -> f32 { (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt() };
        let q = 11_025usize;
        let r_early = rms(&static_shep.left[q..2 * q]);
        let r_late = rms(&static_shep.left[3 * q..4 * q]);
        assert!(
            (r_early - r_late).abs() < r_early * 0.25,
            "static shepard {r_early} vs {r_late}"
        );
        // Crackle is sparse: most samples near zero, some loud pops.
        let crackle = build(10.0, 50.0, 100.0);
        let loud = crackle.left.iter().filter(|x| x.abs() > 0.01).count();
        let frac = loud as f64 / crackle.left.len() as f64;
        assert!(frac > 0.001 && frac < 0.5, "crackle density frac {frac}");
    }

    #[test]
    fn meld_modal_ratios_extend_to_32_modes() {
        let plate = meld_modal_ratios(true);
        let membrane = meld_modal_ratios(false);
        // First 8 ratios preserved from the v1 8-mode banks.
        assert_eq!(
            &plate[..8],
            &[1.0, 2.32, 4.16, 5.43, 6.79, 8.21, 9.69, 11.4]
        );
        assert_eq!(
            &membrane[..8],
            &[1.0, 2.295, 3.598, 4.903, 5.863, 6.706, 7.5, 8.27]
        );
        // Strictly increasing, spacing decaying, plate tops out higher
        // than membrane (its observed spacings are wider throughout).
        for ratios in [&plate, &membrane] {
            assert!(ratios.windows(2).all(|w| w[1] > w[0]));
            let first_inc = ratios[8] - ratios[7];
            let last_inc = ratios[31] - ratios[30];
            assert!(
                last_inc < first_inc * 0.5,
                "spacing decay {first_inc} -> {last_inc}"
            );
        }
        assert!(plate[31] > membrane[31]);
        assert!((25.0..45.0).contains(&plate[31]), "plate top {}", plate[31]);
        assert!(
            (12.0..30.0).contains(&membrane[31]),
            "membrane top {}",
            membrane[31]
        );
    }

    #[test]
    fn meld_32mode_resonators_sound_across_cutoffs() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |ftype: f32, cutoff: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[19] = 4000.0; // long amp release: filter tail audible
            state.values[33] = ftype;
            state.values[10] = cutoff;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let tail = |m: &Mixdown| -> f32 {
            m.left[39_690..44_100]
                .iter()
                .fold(0.0f32, |a, b| a.max(b.abs()))
        };
        // At a 100 Hz fundamental all 32 plate modes sit below ~3.5 kHz
        // and ring into the tail; at 3000 Hz only the lowest few modes
        // are below Nyquist and the render changes character.
        let plate_low = build(15.0, 100.0);
        let plate_high = build(15.0, 3000.0);
        let memb_low = build(16.0, 100.0);
        let memb_high = build(16.0, 3000.0);
        assert_ne!(plate_low.left, plate_high.left);
        assert_ne!(memb_low.left, memb_high.left);
        assert_ne!(plate_low.left, memb_low.left);
        for m in [&plate_low, &plate_high, &memb_low, &memb_high] {
            assert!(m.peak() > 0.02);
            assert!(m.left.iter().all(|x| x.is_finite()));
        }
        assert!(tail(&plate_low) > 0.005, "plate tail {}", tail(&plate_low));
        assert!(tail(&memb_low) > 0.005, "membrane tail {}", tail(&memb_low));
        // Resonators differ from the plain one-pole lowpass (type 0).
        let plain = build(0.0, 100.0);
        assert_ne!(plate_low.left, plain.left);
    }

    #[test]
    fn meld_filter_types_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |pitch: u8, ftype: f32, morph: f32, fdrive: f32, cutoff: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[10] = cutoff;
            state.values[18] = 100.0;
            state.values[33] = ftype;
            state.values[35] = morph;
            state.values[37] = fdrive;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let rms = |m: &Mixdown| -> f32 {
            let s: f32 = m.left.iter().map(|x| x * x).sum();
            (s / m.left.len() as f32).sqrt()
        };
        let tail = |m: &Mixdown| -> f32 {
            let s: f32 = m.left[20_000..].iter().map(|x| x * x).sum();
            (s / (m.left.len() - 20_000) as f32).sqrt()
        };
        // SVF morph 0 = LP (high note attenuated), morph 100 = HP (low attenuated).
        let svf_lp = build(93, 1.0, 0.0, 0.0, 1000.0);
        let lp_plain = build(93, 0.0, 50.0, 0.0, 1000.0);
        assert!(tail(&svf_lp) < tail(&lp_plain) * 1.6);
        // Morph stops: 0=LP, 33=BP, 66=HP, 100=Notch (manual L-B-H-N control).
        let svf_hp = build(45, 1.0, 67.0, 0.0, 1000.0);
        let hp_plain = build(45, 0.0, 50.0, 0.0, 1000.0);
        assert!(
            tail(&svf_hp) < tail(&hp_plain) * 0.7,
            "svf hp {} plain {}",
            tail(&svf_hp),
            tail(&hp_plain)
        );
        // MS2 LP with drive differs from clean SVF LP at same settings.
        let ms2 = build(93, 2.0, 50.0, 18.0, 1000.0);
        assert_ne!(ms2.left, svf_lp.left);
        assert!(ms2.peak() > 0.02);
        // MS2 HP attenuates the low note.
        let ms2hp = build(45, 3.0, 50.0, 0.0, 1000.0);
        assert!(tail(&ms2hp) < tail(&hp_plain));
        // Phaser sounds and differs from plain LP.
        let phaser = build(69, 4.0, 70.0, 0.0, 1000.0);
        assert!(phaser.peak() > 0.03);
        assert_ne!(phaser.left, lp_plain.left);
        // Comb+ vs Comb- differ; both ring at the cutoff-tuned delay.
        let comb_plus = build(69, 5.0, 80.0, 0.0, 440.0);
        let comb_minus = build(69, 6.0, 80.0, 0.0, 440.0);
        assert_ne!(comb_plus.left, comb_minus.left);
        assert!(comb_plus.peak() > 0.03 && comb_minus.peak() > 0.03);
        // EQ Peak boosts the cutoff note; EQ Notch cuts it.
        let peak_on = build(69, 7.0, 100.0, 0.0, 440.0);
        let notch_on = build(69, 8.0, 50.0, 0.0, 440.0);
        let plain69 = build(69, 0.0, 50.0, 0.0, 12000.0);
        assert!(
            rms(&peak_on) > rms(&plain69) * 1.3,
            "peak {} plain {}",
            rms(&peak_on),
            rms(&plain69)
        );
        assert!(
            rms(&notch_on) < rms(&plain69) * 0.6,
            "notch {} plain {}",
            rms(&notch_on),
            rms(&plain69)
        );
    }

    #[test]
    fn meld_oscillator_types_batch3_sound_and_differ() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |a_type: f32, a_m1: f32, a_m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[0] = a_type;
            state.values[1] = a_m1;
            state.values[2] = a_m2;
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let sine = build(0.0, 0.0, 50.0);
        let mut prev = sine.left.clone();
        for (kind, m1, m2, name) in [
            (13.0f32, 50.0f32, 50.0f32, "Dual Basic Shapes"),
            (14.0, 50.0, 80.0, "Noisy Shapes"),
            (15.0, 70.0, 50.0, "Fold Fm"),
            (16.0, 60.0, 60.0, "Squelch"),
            (17.0, 60.0, 50.0, "Simple Fm"),
            (18.0, 20.0, 20.0, "Tarp"),
            (19.0, 75.0, 80.0, "Extratone"),
            (20.0, 50.0, 50.0, "Filtered Noise"),
            (21.0, 0.0, 0.0, "Chord major"),
            (21.0, 0.0, 50.0, "Chord inverted"),
        ] {
            let out = build(kind, m1, m2);
            assert!(out.peak() > 0.02, "{name} silent: {}", out.peak());
            assert!(out.left.iter().all(|x| x.is_finite()), "{name} not finite");
            assert_ne!(out.left, prev, "{name} identical to previous type");
            assert_ne!(out.left, sine.left, "{name} identical to plain sine");
            prev = out.left.clone();
        }
        // Tarp with Decay (macro1) 100 smears the attack vs Decay 0.
        let tarped = build(18.0, 100.0, 0.0);
        let plain_tarp = build(18.0, 0.0, 0.0);
        let early = |m: &Mixdown| m.left[..882].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(
            early(&tarped) < early(&plain_tarp) * 0.6,
            "tarp early {} plain {}",
            early(&tarped),
            early(&plain_tarp)
        );
        // Extratone pitch env: Env Amount 0 vs 100 buffers differ.
        let env_off = build(19.0, 75.0, 0.0);
        let env_on = build(19.0, 75.0, 100.0);
        assert_ne!(env_off.left, env_on.left);
    }

    #[test]
    fn meld_filter_types_batch2_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |pitch: u8, ftype: f32, morph: f32, fdrive: f32, cutoff: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[10] = cutoff;
            state.values[18] = 100.0;
            state.values[33] = ftype;
            state.values[35] = morph;
            state.values[37] = fdrive;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let tail = |m: &Mixdown| -> f32 {
            let s: f32 = m.left[20_000..].iter().map(|x| x * x).sum();
            (s / (m.left.len() - 20_000) as f32).sqrt()
        };
        // OSR BP at 440 passes the note and differs from plain LP.
        let osr = build(69, 9.0, 50.0, 12.0, 440.0);
        assert!(osr.peak() > 0.02);
        assert_ne!(osr.left, build(69, 0.0, 50.0, 0.0, 440.0).left);
        // LP Crunch with drive differs from the clean LP.
        let crunch = build(69, 10.0, 80.0, 18.0, 4000.0);
        let clean = build(69, 0.0, 50.0, 0.0, 4000.0);
        assert_ne!(crunch.left, clean.left);
        assert!(crunch.peak() > 0.02);
        // Switched Res: high Morph (slow switching) holds samples longer —
        // more identical consecutive samples than Morph 0.
        let switched = build(69, 11.0, 100.0, 0.0, 4000.0);
        let smooth = build(69, 11.0, 0.0, 0.0, 4000.0);
        let mean_step = |m: &Mixdown| -> f64 {
            let tail = &m.left[10_000..20_000];
            let total: f32 = tail.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
            total as f64 / tail.len() as f64
        };
        assert!(
            mean_step(&switched) < mean_step(&smooth) * 0.6,
            "held step {} smooth step {}",
            mean_step(&switched),
            mean_step(&smooth)
        );
        // Filther bounds loud input.
        let filther = build(69, 12.0, 50.0, 24.0, 4000.0);
        assert!(filther.peak() <= 0.35, "filther peak {}", filther.peak());
        // Redux filter: Morph 100 (4-bit crushed) has far fewer distinct
        // output levels than Morph 0 (filtered held signal).
        let level_count = |m: &Mixdown| -> usize {
            let mut levels: Vec<i32> = m.left[10_000..20_000]
                .iter()
                .map(|x| (x * 1000.0).round() as i32)
                .collect();
            levels.sort_unstable();
            levels.dedup();
            levels.len()
        };
        let redux_crushed = build(69, 13.0, 100.0, 0.0, 4000.0);
        let redux_clean = build(69, 13.0, 0.0, 0.0, 4000.0);
        assert!(
            level_count(&redux_crushed) < level_count(&redux_clean) * 3 / 5,
            "crushed {} clean {}",
            level_count(&redux_crushed),
            level_count(&redux_clean)
        );
        // Vowel morph changes the formant emphasis (buffers differ, both sound).
        let vowel_a = build(69, 14.0, 0.0, 0.0, 440.0);
        let vowel_u = build(69, 14.0, 100.0, 0.0, 440.0);
        assert_ne!(vowel_a.left, vowel_u.left);
        assert!(vowel_a.peak() > 0.02 && vowel_u.peak() > 0.02);
        // Plate vs Membrane modal banks ring differently and both sound.
        let plate = build(69, 15.0, 50.0, 0.0, 220.0);
        let membrane = build(69, 16.0, 50.0, 0.0, 220.0);
        assert_ne!(plate.left, membrane.left);
        assert!(plate.peak() > 0.02 && membrane.peak() > 0.02);
        assert!(tail(&plate) > 0.005 && tail(&membrane) > 0.005);
    }

    #[test]
    fn meld_env_loop_modes_and_lfo2_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Trigger (mode 1): sustain 100 ignored — silent after attack+decay.
        let triggered = build(&[(18, 100.0), (17, 50.0), (39, 1.0)]);
        assert!(peak(&triggered, 0.0, 0.03) > 0.03);
        assert!(
            peak(&triggered, 0.4, 0.5) < 0.01,
            "trigger late {}",
            peak(&triggered, 0.4, 0.5)
        );
        // Loop (mode 2): cycle 5+100+100=205 ms repeats — loud again at 0.45 s.
        let looped = build(&[(18, 0.0), (17, 100.0), (19, 100.0), (39, 2.0)]);
        assert!(
            peak(&looped, 0.44, 0.5) > 0.03,
            "loop late {}",
            peak(&looped, 0.44, 0.5)
        );
        // AD Loop (mode 3): attack+decay repeats while held — loud late too.
        let adloop = build(&[(18, 0.0), (17, 50.0), (39, 3.0)]);
        assert!(
            peak(&adloop, 0.44, 0.5) > 0.03,
            "adloop late {}",
            peak(&adloop, 0.44, 0.5)
        );
        // Sustain-hold (mode 0, default): sustain 0 stays silent late.
        let held = build(&[(18, 0.0), (17, 50.0), (39, 0.0)]);
        assert!(peak(&held, 0.44, 0.5) < 0.01);
        // Link envelopes: B in Trigger mode follows A's sustain-hold when linked.
        let linked = build(&[
            (5, 0.0),
            (9, 0.0),
            (18, 100.0),
            (22, 100.0),
            (40, 1.0),
            (24, 1.0),
        ]);
        let unlinked = build(&[
            (5, 0.0),
            (9, 0.0),
            (18, 100.0),
            (22, 100.0),
            (40, 1.0),
            (24, 0.0),
        ]);
        let rms = |m: &Mixdown| -> f32 {
            let s: f32 = m.left[17_640..22_050].iter().map(|x| x * x).sum();
            (s / 4410.0).sqrt()
        };
        assert!(
            rms(&linked) > rms(&unlinked) * 1.15,
            "linked {} unlinked {}",
            rms(&linked),
            rms(&unlinked)
        );
        // LFO2 level tremolo at 10 Hz (LFO1 amounts zero).
        let lfo2 = build(&[(18, 100.0), (41, 10.0), (42, 100.0)]);
        let crest = peak(&lfo2, 0.22, 0.23);
        let trough = peak(&lfo2, 0.27, 0.28);
        assert!(crest > trough * 2.5, "lfo2 crest {crest} trough {trough}");
        // LFO2 detune changes the buffer vs no LFO2.
        let detuned = build(&[(18, 100.0), (41, 2.0), (43, 100.0)]);
        let plain = build(&[(18, 100.0)]);
        assert_ne!(detuned.left, plain.left);
    }

    #[test]
    fn meld_scale_snap_and_stacked_voices_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |pitch: u8, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Swarm (scale-aware) at pitch 61 (C#4): amount 100 snaps to C4/D4,
        // audibly fewer crossings over 0.8 s than the unsnapped C#.
        // Swarm macros zeroed (unison voices) so crossings measure the
        // snapped pitch directly, not detune beating.
        let snapped = build(61, &[(0, 3.0), (1, 0.0), (2, 0.0), (47, 100.0)]);
        let unsnapped = build(61, &[(0, 3.0), (1, 0.0), (2, 0.0), (47, 0.0)]);
        let c_snap = crossings(&snapped.left[4410..39_690]);
        let c_unsnap = crossings(&unsnapped.left[4410..39_690]);
        assert!(
            c_snap < c_unsnap - 3,
            "snapped crossings {c_snap} vs unsnapped {c_unsnap}"
        );
        // Root 2 (D major): C# is in scale, so snapping changes nothing
        // relative to root 0's snap.
        let snapped_d = build(61, &[(0, 3.0), (1, 0.0), (2, 0.0), (47, 100.0), (49, 2.0)]);
        assert_ne!(snapped_d.left, snapped.left);
        // Basic Shapes (not scale-aware): amount changes nothing.
        let basic_on = build(61, &[(0, 0.0), (47, 100.0)]);
        let basic_off = build(61, &[(0, 0.0), (47, 0.0)]);
        assert_eq!(basic_on.left, basic_off.left);
        // Filter scale: Plate cutoff 300 Hz snaps toward D4 with amount 100.
        let plate_snap = build(69, &[(33, 15.0), (10, 300.0), (50, 100.0)]);
        let plate_raw = build(69, &[(33, 15.0), (10, 300.0), (50, 0.0)]);
        assert_ne!(plate_snap.left, plate_raw.left);
        assert!(plate_snap.peak() > 0.02);
        // Stacked voices: spread 0 with 4 voices is identical to 1 voice;
        // spread 100 detunes the copies and changes the buffer.
        let single = build(69, &[]);
        let stacked_flat = build(69, &[(51, 3.0), (52, 0.0)]);
        assert_eq!(stacked_flat.left, single.left);
        let stacked_wide = build(69, &[(51, 3.0), (52, 100.0)]);
        assert_ne!(stacked_wide.left, single.left);
        assert!(stacked_wide.peak() > 0.02);
    }

    #[test]
    fn snap_helpers_quantize_to_the_scale() {
        assert_eq!(snap_midi(61.0, 0), 60.0);
        assert_eq!(snap_midi(61.0, 2), 61.0);
        assert_eq!(snap_midi(69.0, 0), 69.0);
        let snapped = snap_freq(277.18263, 0, 1.0);
        assert!((snapped - 261.6256).abs() < 0.01, "snapped {snapped}");
        assert_eq!(snap_freq(277.18263, 0, 0.0), 277.18263);
    }

    #[test]
    fn autoshift_midi_mode_corrects_to_source_notes() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let dir = std::env::temp_dir().join("ableton-autoshift-midi");
        std::fs::create_dir_all(&dir).unwrap();
        let tone_path = write_tone_fixture("ableton-autoshift-in.wav", 2.0);
        let build = |attack_ms: f32, latch: f32| {
            let mut set = LiveSet::new();
            let audio = set.state().tracks[0].id;
            let clip = set.add_clip(audio, "Tone", 2.0).unwrap();
            set.set_clip_source(clip, Some(tone_path.to_string_lossy().to_string()))
                .unwrap();
            set.set_clip_warp(clip, 120.0).unwrap();
            let midi_track = set.add_track(TrackKind::Midi);
            let mclip = set.add_clip(midi_track, "Guide", 2.0).unwrap();
            // Guide: A4 for 0.5 s, then E5 (76) from 0.5 s to 1.0 s.
            set.add_note(
                mclip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            set.add_note(
                mclip,
                Note {
                    pitch: 76,
                    start: 0.5,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("autoshift").unwrap();
            state.values[7] = 1.0; // MIDI mode
            state.values[8] = 1.0; // source track index 1
            state.values[11] = attack_ms;
            state.values[10] = latch;
            set.add_device(audio, state).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let at = |sec: f64| (sec * 44_100.0) as usize;
        // Fast attack: second half (target E5 659 Hz) crosses ~1.5x the
        // first half (A4 440 Hz) rate.
        let fast = build(10.0, 0.0);
        let c1 = crossings(&fast.left[at(0.1)..at(0.3)]);
        let c2 = crossings(&fast.left[at(0.7)..at(0.9)]);
        assert!(c2 > c1 * 13 / 10, "fast attack c1 {c1} c2 {c2}");
        // Slow attack (800 ms): second half still mostly near A4 rate.
        let slow = build(800.0, 0.0);
        let s1 = crossings(&slow.left[at(0.1)..at(0.3)]);
        let s2 = crossings(&slow.left[at(0.7)..at(0.9)]);
        assert!(
            s2 < c2 * 9 / 10,
            "slow attack should lag: s2 {s2} fast c2 {c2}"
        );
        let _ = s1;
        // Latch: after the guide ends at 1.0 s the E5 correction holds
        // (crossings stay high at 1.2-1.4 s); without latch it falls back.
        let latched = build(10.0, 1.0);
        let unlatched = build(10.0, 0.0);
        let l1 = crossings(&latched.left[at(1.2)..at(1.4)]);
        let u1 = crossings(&unlatched.left[at(1.2)..at(1.4)]);
        assert!(l1 > u1 * 12 / 10, "latched {l1} unlatched {u1}");
        let _ = std::fs::remove_file(&tone_path);
    }

    #[test]
    fn meld_lfo_waveforms_are_correct() {
        // Sine (0): 0 at phase 0, peak at quarter period.
        assert!((meld_lfo(0, 1.0, 0.0, 7) - 0.0).abs() < 1e-12);
        assert!((meld_lfo(0, 1.0, 0.25, 7) - 1.0).abs() < 1e-12);
        // Triangle (1): zero at 0, peak at quarter, trough at three-quarter.
        assert!(meld_lfo(1, 1.0, 0.0, 7).abs() < 1e-12);
        assert!((meld_lfo(1, 1.0, 0.25, 7) - 1.0).abs() < 1e-9);
        assert!(meld_lfo(1, 1.0, 0.5, 7).abs() < 1e-9);
        assert!((meld_lfo(1, 1.0, 0.75, 7) + 1.0).abs() < 1e-9);
        // Square (2): +1 first half, -1 second half.
        assert_eq!(meld_lfo(2, 1.0, 0.25, 7), 1.0);
        assert_eq!(meld_lfo(2, 1.0, 0.75, 7), -1.0);
        // Ramp up (3) / down (4).
        assert!((meld_lfo(3, 1.0, 0.0, 7) + 1.0).abs() < 1e-12);
        assert!((meld_lfo(3, 1.0, 0.5, 7)).abs() < 1e-12);
        assert!((meld_lfo(4, 1.0, 0.0, 7) - 1.0).abs() < 1e-12);
        assert!((meld_lfo(4, 1.0, 0.5, 7)).abs() < 1e-12);
        // Random S&H (5): constant within a cycle, bounded, deterministic,
        // and (for this seed) changes between cycles.
        let v1 = meld_lfo(5, 10.0, 0.011, 99);
        let v2 = meld_lfo(5, 10.0, 0.031, 99);
        let v3 = meld_lfo(5, 10.0, 0.111, 99);
        assert_eq!(v1, v2);
        assert!((-1.0..=1.0).contains(&v1));
        assert_ne!(v1, v3);
        // Rate scales phase: 2 Hz at t=0.125 is a quarter period.
        assert!((meld_lfo(0, 2.0, 0.125, 7) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn meld_lfo_waves_and_matrix_destinations_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Wave 0 explicit == default (sine regression), other waves differ.
        let plain = build(&[]);
        let sine0 = build(&[(53, 0.0), (54, 0.0), (55, 0.0), (56, 0.0)]);
        assert_eq!(plain.left, sine0.left);
        let square = build(&[(25, 10.0), (26, 100.0), (53, 2.0), (9, -35.0)]);
        let sine_lfo = build(&[(25, 10.0), (26, 100.0), (53, 0.0), (9, -35.0)]);
        assert_ne!(square.left, sine_lfo.left);
        // Square tremolo: first-half-of-cycle window louder than second half.
        let c_sq = peak(&square, 0.22, 0.23);
        let t_sq = peak(&square, 0.27, 0.28);
        assert!(c_sq > t_sq * 1.5, "square crest {c_sq} trough {t_sq}");
        // Random S&H detune: deterministic across renders, differs from sine.
        let rnd1 = build(&[(25, 7.0), (27, 100.0), (53, 5.0), (9, -35.0)]);
        let rnd2 = build(&[(25, 7.0), (27, 100.0), (53, 5.0), (9, -35.0)]);
        assert_eq!(rnd1.left, rnd2.left);
        let sine_det = build(&[(25, 7.0), (27, 100.0), (53, 0.0), (9, -35.0)]);
        assert_ne!(rnd1.left, sine_det.left);
        // Matrix destinations, B sounding alone (A level -35 dB).
        let base_b = [(4usize, -35.0f32), (9, 0.0), (22, 100.0)];
        let with = |extra: &[(usize, f32)]| {
            let mut v: Vec<(usize, f32)> = base_b.to_vec();
            v.extend_from_slice(extra);
            build(&v)
        };
        let cal = |m: &Mixdown| m.left.iter().any(|x| x.abs() > 0.01);
        let no_matrix = with(&[(31, 0.0)]);
        assert!(cal(&no_matrix));
        // Level (0): A-LFO tremolo on B.
        let lvl = with(&[(25, 10.0), (31, 100.0), (57, 0.0)]);
        assert_ne!(lvl.left, no_matrix.left);
        // Detune (1): B wobbles in pitch, no level tremolo — distinct buffer.
        let det = with(&[(25, 2.0), (31, 100.0), (57, 1.0)]);
        assert_ne!(det.left, no_matrix.left);
        assert_ne!(det.left, lvl.left);
        // Cutoff (2): SVF on B at 300 Hz swept +/-1 octave by A's LFO.
        let cut = with(&[(34, 1.0), (11, 300.0), (25, 2.0), (31, 100.0), (57, 2.0)]);
        let cut_static = with(&[(34, 1.0), (11, 300.0), (31, 0.0), (57, 2.0)]);
        assert_ne!(cut.left, cut_static.left);
        // Morph (3): SVF morph swept by A's LFO.
        let morph = with(&[(34, 1.0), (11, 800.0), (25, 2.0), (31, 100.0), (57, 3.0)]);
        let morph_static = with(&[(34, 1.0), (11, 800.0), (31, 0.0), (57, 3.0)]);
        assert_ne!(morph.left, morph_static.left);
        assert_ne!(morph.left, cut.left);
        // B->A destination works too (A sounding, B silent, B LFO detunes A).
        let ba_det = build(&[(9, -35.0), (28, 2.0), (32, 100.0), (58, 1.0)]);
        assert_ne!(ba_det.left, plain.left);
    }

    #[test]
    fn meld_modulation_envelopes_drive_the_matrix() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], secs: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, secs, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // B sounding alone (A level -35 dB) unless a case says otherwise.
        let b_alone: [(usize, f32); 1] = [(4, -35.0)];
        let with_b = |extra: &[(usize, f32)], secs: f64| {
            let mut v: Vec<(usize, f32)> = b_alone.to_vec();
            v.extend_from_slice(extra);
            build(&v, secs)
        };
        // Default mod-env amounts (0) render bit-identically to no params.
        let plain = with_b(&[], 0.5);
        let explicit = with_b(
            &[
                (59, 10.0),
                (60, 100.0),
                (61, 0.0),
                (62, 100.0),
                (63, 0.0),
                (64, 100.0),
                (71, 0.0),
                (72, 0.0),
            ],
            0.5,
        );
        assert_eq!(plain.left, explicit.left);
        assert!(peak(&plain, 0.1, 0.3) > 0.03);
        // Level destination, Peak=100 decaying to Final=0 (decay 200 ms):
        // early window (envelope near peak) is ~2x the late window (Final).
        let env_level = with_b(
            &[
                (59, 10.0),
                (60, 200.0),
                (61, 0.0),
                (64, 100.0),
                (71, 100.0),
                (57, 0.0),
            ],
            0.5,
        );
        let early = peak(&env_level, 0.02, 0.05);
        let late = peak(&env_level, 0.4, 0.5);
        assert!(early > late * 1.5, "modenv level early {early} late {late}");
        assert_ne!(env_level.left, plain.left);
        // Shape ordering Initial(0) -> Peak(0) -> Final(100): quiet early,
        // loud late — the reverse ratio of the case above.
        let rising = with_b(
            &[
                (59, 10.0),
                (60, 200.0),
                (61, 100.0),
                (63, 0.0),
                (64, 0.0),
                (71, 100.0),
            ],
            0.5,
        );
        let r_early = peak(&rising, 0.02, 0.05);
        let r_late = peak(&rising, 0.4, 0.5);
        assert!(
            r_late > r_early * 1.5,
            "modenv rising early {r_early} late {r_late}"
        );
        // Bipolar constant -1 (Initial=Peak=Final=-100) at amount 100 on
        // Level mutes B entirely: (1 + -1) = 0.
        let muted = with_b(
            &[
                (61, -100.0),
                (63, -100.0),
                (64, -100.0),
                (71, 100.0),
                (57, 0.0),
            ],
            0.5,
        );
        assert!(
            peak(&muted, 0.05, 0.45) < 0.005,
            "muted peak {}",
            peak(&muted, 0.05, 0.45)
        );
        // Detune and Cutoff destinations driven by the mod envelope each
        // differ from the Level-destination render and from no routing.
        let env_detune = with_b(
            &[(59, 10.0), (60, 200.0), (64, 100.0), (71, 100.0), (57, 1.0)],
            0.5,
        );
        assert_ne!(env_detune.left, plain.left);
        assert_ne!(env_detune.left, env_level.left);
        let env_cut = with_b(
            &[
                (34, 1.0),
                (11, 300.0),
                (60, 200.0),
                (64, 100.0),
                (71, 100.0),
                (57, 2.0),
            ],
            0.5,
        );
        let env_cut_static = with_b(&[(34, 1.0), (11, 300.0), (71, 0.0)], 0.5);
        assert_ne!(env_cut.left, env_cut_static.left);
        // Linked envelopes: B's mod env (constant -100, would mute A via
        // the B->A Level routing) follows A's (constant +100) when Link
        // Envelopes is on. A sounds alone here (B level -35 dB).
        let link_params: [(usize, f32); 9] = [
            (24, 1.0),
            (9, -35.0),
            (61, 100.0),
            (63, 0.0),
            (64, 100.0),
            (67, -100.0),
            (69, -100.0),
            (70, -100.0),
            (72, 100.0),
        ];
        let linked = build(&link_params, 0.5);
        assert!(
            peak(&linked, 0.3, 0.45) > 0.03,
            "linked modenv should sound, peak {}",
            peak(&linked, 0.3, 0.45)
        );
        let mut unlinked_params = link_params;
        unlinked_params[0].1 = 0.0;
        let unlinked = build(&unlinked_params, 0.5);
        assert!(
            peak(&unlinked, 0.3, 0.45) < 0.005,
            "unlinked modenv should mute, peak {}",
            peak(&unlinked, 0.3, 0.45)
        );
        // Release returns toward Initial: Final=100 constant while held,
        // released to Initial=0 over 100 ms after the 0.5 s note; with a
        // long amp release the late tail thins toward unity level factor.
        let rel = with_b(
            &[
                (23, 4000.0),
                (59, 0.0),
                (60, 0.0),
                (61, 100.0),
                (62, 100.0),
                (63, 0.0),
                (64, 100.0),
                (71, 100.0),
            ],
            1.0,
        );
        let held = peak(&rel, 0.42, 0.48);
        let tail_early = peak(&rel, 0.52, 0.56);
        let tail_late = peak(&rel, 0.68, 0.8);
        assert!(held > 0.03);
        assert!(
            tail_early > tail_late * 1.25,
            "modenv release early {tail_early} late {tail_late}"
        );
    }

    #[test]
    fn meld_midi_matrix_sources_drive_destinations() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |pitch: u8, vel: u8, start: f64, values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 16.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start,
                    duration: 0.5,
                    velocity: vel,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, start + 0.5, 44_100)
        };
        let peak = |m: &Mixdown, note_start: f64| {
            let a = ((note_start + 0.1) * 44_100.0) as usize;
            let b = ((note_start + 0.3) * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Defaults identity: explicit zero MIDI amounts == plain render.
        let plain = build(69, 127, 0.0, &[(4, -35.0)]);
        let explicit = build(
            69,
            127,
            0.0,
            &[
                (4, -35.0),
                (73, 0.0),
                (74, 0.0),
                (75, 0.0),
                (76, 0.0),
                (77, 0.0),
                (78, 0.0),
            ],
        );
        assert_eq!(plain.left, explicit.left);
        assert!(peak(&plain, 0.0) > 0.03);
        // Velocity -> B (Level): vel 127 is bipolar +1, so amount 100
        // doubles B's level vs the same note with amount 0. Vel 64 sits
        // at the bipolar midpoint (~0), so amount 100 changes ~nothing.
        let vel127_on = build(69, 127, 0.0, &[(4, -35.0), (73, 100.0), (57, 0.0)]);
        let vel127_off = build(69, 127, 0.0, &[(4, -35.0), (73, 0.0)]);
        assert!(
            peak(&vel127_on, 0.0) > peak(&vel127_off, 0.0) * 1.5,
            "vel127 on {} off {}",
            peak(&vel127_on, 0.0),
            peak(&vel127_off, 0.0)
        );
        let vel64_on = build(69, 64, 0.0, &[(4, -35.0), (73, 100.0)]);
        let vel64_off = build(69, 64, 0.0, &[(4, -35.0), (73, 0.0)]);
        let ratio64 = peak(&vel64_on, 0.0) / peak(&vel64_off, 0.0).max(1e-9);
        assert!(
            (0.85..=1.18).contains(&ratio64),
            "vel64 midpoint ratio {ratio64}"
        );
        // Pitch -> B (Level): centred on C4 (60). Pitch 108 => +0.8
        // (loud), pitch 60 => 0 (unity), pitch 12 => -0.8 (quiet),
        // each vs the same pitch with amount 0.
        let p108_on = build(108, 127, 0.0, &[(4, -35.0), (75, 100.0)]);
        let p108_off = build(108, 127, 0.0, &[(4, -35.0), (75, 0.0)]);
        assert!(
            peak(&p108_on, 0.0) > peak(&p108_off, 0.0) * 1.4,
            "pitch108 on {} off {}",
            peak(&p108_on, 0.0),
            peak(&p108_off, 0.0)
        );
        let p60_on = build(60, 127, 0.0, &[(4, -35.0), (75, 100.0)]);
        let p60_off = build(60, 127, 0.0, &[(4, -35.0), (75, 0.0)]);
        assert_eq!(p60_on.left, p60_off.left);
        let p12_on = build(12, 127, 0.0, &[(4, -35.0), (75, 100.0)]);
        let p12_off = build(12, 127, 0.0, &[(4, -35.0), (75, 0.0)]);
        assert!(
            peak(&p12_on, 0.0) < peak(&p12_off, 0.0) * 0.45,
            "pitch12 on {} off {}",
            peak(&p12_on, 0.0),
            peak(&p12_off, 0.0)
        );
        // Random -> B (Level): deterministic per note and matches the
        // hash-derived source value used by the render.
        let rand_src = |pitch: u8, vel: u8, start: f64| -> f32 {
            let seed = ((pitch as u64) << 16) ^ ((vel as u64) << 8) ^ ((start * 1000.0) as u64);
            (hash01(seed ^ 0xC0FFEE) * 2.0 - 1.0) as f32
        };
        let r1 = build(69, 127, 0.0, &[(4, -35.0), (77, 100.0)]);
        let r2 = build(69, 127, 0.0, &[(4, -35.0), (77, 100.0)]);
        assert_eq!(r1.left, r2.left);
        let expected = (1.0 + rand_src(69, 127, 0.0)).max(0.0);
        let actual = peak(&r1, 0.0) / peak(&plain, 0.0).max(1e-9);
        assert!(
            (actual - expected).abs() < 0.25,
            "random factor actual {actual} expected {expected} (src {})",
            rand_src(69, 127, 0.0)
        );
        // A later note gets a different random draw.
        assert_ne!(rand_src(69, 127, 0.0), rand_src(69, 127, 1.0));
        // Destination routing: Velocity->B Detune differs from Level and
        // from plain; Pitch->A Detune (B silent) differs from plain A.
        let vel_detune = build(69, 127, 0.0, &[(4, -35.0), (73, 100.0), (57, 1.0)]);
        assert_ne!(vel_detune.left, vel127_on.left);
        assert_ne!(vel_detune.left, plain.left);
        let pitch_a = build(96, 127, 0.0, &[(9, -35.0), (76, 100.0), (58, 1.0)]);
        let plain_a = build(96, 127, 0.0, &[(9, -35.0)]);
        assert_ne!(pitch_a.left, plain_a.left);
        // Velocity->A Level with vel 127 doubles A vs amount 0.
        let vel_a_on = build(
            69,
            127,
            0.0,
            &[(4, -12.0), (9, -35.0), (74, 100.0), (58, 0.0)],
        );
        let vel_a_off = build(69, 127, 0.0, &[(4, -12.0), (9, -35.0), (74, 0.0)]);
        assert!(peak(&vel_a_on, 0.0) > peak(&vel_a_off, 0.0) * 1.5);
        // Random->A Amount at the same note changes A (destination 0).
        let rand_a = build(69, 127, 0.0, &[(9, -35.0), (78, 100.0), (58, 0.0)]);
        assert_ne!(rand_a.left, vel_a_off.left);
    }

    #[test]
    fn roar_synced_lfo_follows_the_set_tempo_in_render() {
        use ableton_devices::default_state;
        let tone_path = write_tone_fixture("ableton-roar-sync.wav", 2.0);
        let build = |tempo: f64, synced: bool, free_rate: f32| {
            let mut set = LiveSet::new();
            set.set_tempo(tempo).unwrap();
            let audio = set.state().tracks[0].id;
            let clip = set.add_clip(audio, "Tone", 2.0).unwrap();
            set.set_clip_source(clip, Some(tone_path.to_string_lossy().to_string()))
                .unwrap();
            set.set_clip_warp(clip, 120.0).unwrap();
            let mut state = default_state("roar").unwrap();
            state.values[11] = free_rate;
            state.values[12] = 100.0;
            state.values[5] = 100.0;
            if synced {
                state.values[33] = 1.0;
                state.values[34] = 2.0;
            }
            set.add_device(audio, state).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        // At 60 bpm synced 1/4 notes = 1 Hz, bit-identical to free 1 Hz.
        let synced60 = build(60.0, true, 9.0);
        let free1 = build(60.0, false, 1.0);
        assert_eq!(synced60.left, free1.left);
        // At 120 bpm the same synced setting runs at 2 Hz and differs.
        let synced120 = build(120.0, true, 9.0);
        assert_ne!(synced120.left, synced60.left);
        let _ = std::fs::remove_file(&tone_path);
    }

    #[test]
    fn meld_mono_poly_voice_management_behaves() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |notes: &[(u8, f64, f64)], values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            for (pitch, start, dur) in notes {
                set.add_note(
                    clip,
                    Note {
                        pitch: *pitch,
                        start: *start,
                        duration: *dur,
                        velocity: 127,
                    },
                )
                .unwrap();
            }
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0; // B silent, A sounding
            state.values[18] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 2.0, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        let two_notes = [(69u8, 0.0f64, 1.0f64), (76, 0.25, 1.0)];
        // Defaults identity: explicit Poly/12/No-legato == plain render.
        let plain = build(&two_notes, &[]);
        let explicit = build(&two_notes, &[(79, 0.0), (80, 10.0), (81, 0.0)]);
        assert_eq!(plain.left, explicit.left);
        // Poly (default): both notes sound in the overlap window.
        // Mono: the first note is stolen at 0.25 s, only the second
        // sounds — lower RMS in the overlap, identical before takeover.
        let mono = build(&two_notes, &[(79, 1.0)]);
        assert!(
            rms(&plain, 0.3, 0.45) > rms(&mono, 0.3, 0.45) * 1.25,
            "poly overlap {} mono {}",
            rms(&plain, 0.3, 0.45),
            rms(&mono, 0.3, 0.45)
        );
        let pre_poly = rms(&plain, 0.05, 0.2);
        let pre_mono = rms(&mono, 0.05, 0.2);
        assert!(
            (pre_poly / pre_mono.max(1e-9) - 1.0).abs() < 0.1,
            "pre-takeover poly {pre_poly} mono {pre_mono}"
        );
        // Mono ignores the Poly Voices cap knob (still 1 voice).
        let mono_cap12 = build(&two_notes, &[(79, 1.0), (80, 10.0)]);
        assert_eq!(mono.left, mono_cap12.left);
        // Legato: with a slow 200 ms attack, a retriggered mono takeover
        // dips (envelope restarts) while legato sustains the voice clock.
        let slow_atk = [(16usize, 200.0f32), (17, 0.0)];
        let mut retrig_vals: Vec<(usize, f32)> = vec![(79, 1.0), (81, 0.0)];
        retrig_vals.extend_from_slice(&slow_atk);
        let mut legato_vals: Vec<(usize, f32)> = vec![(79, 1.0), (81, 1.0)];
        legato_vals.extend_from_slice(&slow_atk);
        let retriggered = build(&two_notes, &retrig_vals);
        let legato = build(&two_notes, &legato_vals);
        assert!(
            rms(&legato, 0.27, 0.33) > rms(&retriggered, 0.27, 0.33) * 1.3,
            "legato {} retriggered {}",
            rms(&legato, 0.27, 0.33),
            rms(&retriggered, 0.27, 0.33)
        );
        // Legato only applies while the previous note is held: with a
        // gap before the second note it retriggers like plain Mono.
        let gapped = [(69u8, 0.0f64, 0.2f64), (76, 0.5, 1.0)];
        let gap_legato = build(&gapped, &legato_vals);
        let gap_mono = build(&gapped, &retrig_vals);
        assert_eq!(gap_legato.left, gap_mono.left);
        // Poly cap 2 of three overlapping notes: the oldest (69) is
        // stolen when the third starts at 0.2 s, so the late window has
        // two voices instead of three (lower RMS than the 12-voice cap).
        let three = [(69u8, 0.0f64, 1.0f64), (72, 0.1, 1.0), (76, 0.2, 1.0)];
        let cap2 = build(&three, &[(80, 0.0)]);
        let cap12 = build(&three, &[(80, 10.0)]);
        assert!(
            rms(&cap12, 0.35, 0.5) > rms(&cap2, 0.35, 0.5) * 1.12,
            "cap12 {} cap2 {}",
            rms(&cap12, 0.35, 0.5),
            rms(&cap2, 0.35, 0.5)
        );
        // Before the third note starts both caps render identically.
        assert!((rms(&cap12, 0.02, 0.09) / rms(&cap2, 0.02, 0.09).max(1e-9) - 1.0).abs() < 0.1);
    }

    #[test]
    fn meld_stacked_voice_filters_and_phase_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        // Defaults identity: explicit Stack Phase 0 == plain render.
        let plain = build(&[]);
        let explicit = build(&[(82, 0.0)]);
        assert_eq!(plain.left, explicit.left);
        // Spread 0 with duplicates still identical to one voice (each
        // per-voice filter sees the identical signal from silence).
        let stacked_flat = build(&[(51, 3.0), (52, 0.0), (82, 0.0)]);
        assert_eq!(stacked_flat.left, plain.left);
        // Phase spread: voice 2 shifted half a cycle cancels voice 1
        // (same pitch, spread 0) — RMS collapses vs phase 0 stacking.
        let phased = build(&[(51, 1.0), (52, 0.0), (82, 50.0)]);
        let unphased = build(&[(51, 1.0), (52, 0.0), (82, 0.0)]);
        assert!(
            rms(&phased, 0.1, 0.4) < rms(&unphased, 0.1, 0.4) * 0.35,
            "phased {} unphased {}",
            rms(&phased, 0.1, 0.4),
            rms(&unphased, 0.1, 0.4)
        );
        // Quarter-cycle shift: partial cancellation (RMS between the
        // cancelled and constructive cases).
        let quarter = build(&[(51, 1.0), (52, 0.0), (82, 25.0)]);
        assert!(rms(&quarter, 0.1, 0.4) > rms(&phased, 0.1, 0.4));
        assert!(rms(&quarter, 0.1, 0.4) < rms(&unphased, 0.1, 0.4));
        // Nonlinear per-voice filter (MS2 LP type 2 with +18 dB drive)
        // on detuned stacks: saturating each copy separately changes
        // the crest vs the linear one-pole (type 0) at matched settings.
        let ms2_stack = build(&[(51, 3.0), (52, 100.0), (33, 2.0), (37, 18.0), (10, 2000.0)]);
        let lp_stack = build(&[(51, 3.0), (52, 100.0), (33, 0.0), (10, 2000.0)]);
        assert_ne!(ms2_stack.left, lp_stack.left);
        assert!(ms2_stack.peak() > 0.02 && lp_stack.peak() > 0.02);
        assert!(ms2_stack.left.iter().all(|x| x.is_finite()));
        // Per-voice filters with the resonant Plate bank: detuned stacks
        // excite the modes differently per copy and still ring.
        let plate_stack = build(&[
            (51, 3.0),
            (52, 60.0),
            (33, 15.0),
            (35, 80.0),
            (10, 220.0),
            (19, 4000.0),
        ]);
        let plate_single = build(&[(33, 15.0), (35, 80.0), (10, 220.0), (19, 4000.0)]);
        assert_ne!(plate_stack.left, plate_single.left);
        assert!(plate_stack.peak() > 0.02);
        assert!(plate_stack.left.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn meld_modenv_loop_modes_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // B sounding alone; A mod-env (Initial 0, Peak 100) drives B's
        // Level (amount 71 = 100, destination 57 = Level).
        let b_alone = |extra: &[(usize, f32)]| {
            let mut v: Vec<(usize, f32)> = vec![(4, -35.0), (71, 100.0), (57, 0.0)];
            v.extend_from_slice(extra);
            build(&v)
        };
        // Defaults identity: explicit mode 0 == plain (amounts on).
        let hold = b_alone(&[(61, 100.0), (64, 100.0), (83, 0.0)]);
        let hold_implicit = b_alone(&[(61, 100.0), (64, 100.0)]);
        assert_eq!(hold.left, hold_implicit.left);
        // Trigger (1): decays Peak -> Initial (0) over 100 ms and stays
        // at Initial — Final (100) is ignored, so late is quiet while
        // sustain-hold stays loud at Final.
        let trigger = b_alone(&[(60, 100.0), (61, 100.0), (64, 100.0), (83, 1.0)]);
        assert!(
            peak(&trigger, 0.4, 0.5) < peak(&hold, 0.4, 0.5) * 0.65,
            "trigger late {} hold late {}",
            peak(&trigger, 0.4, 0.5),
            peak(&hold, 0.4, 0.5)
        );
        // Both are loud right after the attack (Peak reached).
        assert!(peak(&trigger, 0.015, 0.045) > peak(&trigger, 0.4, 0.5) * 1.4);
        // Loop (2): cycle = 10 + 90 + 100 = 200 ms. A fresh attack peaks
        // again just after 0.40 s, where sustain-hold (Final 0) is quiet.
        let looped = b_alone(&[(60, 90.0), (62, 100.0), (61, 0.0), (64, 100.0), (83, 2.0)]);
        let held0 = b_alone(&[(60, 90.0), (62, 100.0), (61, 0.0), (64, 100.0), (83, 0.0)]);
        assert!(
            peak(&looped, 0.405, 0.42) > peak(&held0, 0.405, 0.42) * 1.4,
            "loop cycle peak {} held {}",
            peak(&looped, 0.405, 0.42),
            peak(&held0, 0.405, 0.42)
        );
        // AD Loop (3): attack once (10 ms), then Peak->Final decay
        // (50 ms) repeats while held: envelope jumps back to Peak at
        // 0.46 s. Sustain-hold sits at Final (0) there.
        let adloop = b_alone(&[(60, 50.0), (61, 0.0), (64, 100.0), (83, 3.0)]);
        let adhold = b_alone(&[(60, 50.0), (61, 0.0), (64, 100.0), (83, 0.0)]);
        assert!(
            peak(&adloop, 0.458, 0.468) > peak(&adhold, 0.458, 0.468) * 1.4,
            "adloop peak {} hold {}",
            peak(&adloop, 0.458, 0.468),
            peak(&adhold, 0.458, 0.468)
        );
        // Linked envelopes: B's mod-env mode (Trigger) follows A's
        // sustain-hold mode when linked, so B->A Level stays loud late;
        // unlinked, B's Trigger decays to Initial and A returns to base.
        let a_sounding = |extra: &[(usize, f32)]| {
            // Drive 0 and A at -12 dB: the default +12 dB tanh and the
            // output clamp would both saturate and mask the
            // linked/unlinked level contrast.
            let mut v: Vec<(usize, f32)> =
                vec![(12, 0.0), (4, -12.0), (9, -35.0), (72, 100.0), (58, 0.0)];
            v.extend_from_slice(extra);
            build(&v)
        };
        let link_base: [(usize, f32); 5] = [
            (61, 100.0),
            (64, 100.0),
            (67, 100.0),
            (70, 100.0),
            (84, 1.0),
        ];
        let mut lv: Vec<(usize, f32)> = vec![(24, 1.0)];
        lv.extend_from_slice(&link_base);
        let linked = a_sounding(&lv);
        let unlinked = a_sounding(&link_base);
        assert!(
            peak(&linked, 0.4, 0.5) > peak(&unlinked, 0.4, 0.5) * 1.35,
            "linked late {} unlinked late {}",
            peak(&linked, 0.4, 0.5),
            peak(&unlinked, 0.4, 0.5)
        );
        // Modes also route through non-Level destinations (Detune).
        let trig_detune = b_alone(&[(60, 100.0), (61, 100.0), (64, 100.0), (83, 1.0), (57, 1.0)]);
        let hold_detune = b_alone(&[(60, 100.0), (61, 100.0), (64, 100.0), (83, 0.0), (57, 1.0)]);
        assert_ne!(trig_detune.left, hold_detune.left);
    }

    #[test]
    fn meld_envelope_slope_curves_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)], secs: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[12] = 0.0; // Drive 0 (avoid tanh masking)
            state.values[9] = -35.0; // B silent; A sounding
            state.values[18] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, secs, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Defaults identity: explicit slope 1.0 == plain render.
        let plain = build(&[], 0.5);
        let explicit = build(&[(85, 1.0), (86, 1.0), (87, 1.0), (88, 1.0)], 0.5);
        assert_eq!(plain.left, explicit.left);
        // Attack slope: 200 ms attack. Slope 0.25 rushes up (env ~0.59
        // at 20 ms: (0.1)^0.25), slope 4 crawls (~0.0001). Early window
        // peak separates them decisively.
        let fast = build(&[(16, 200.0), (17, 0.0), (85, 0.25)], 0.5);
        let linear = build(&[(16, 200.0), (17, 0.0), (85, 1.0)], 0.5);
        let slow = build(&[(16, 200.0), (17, 0.0), (85, 4.0)], 0.5);
        assert!(
            peak(&fast, 0.015, 0.03) > peak(&linear, 0.015, 0.03) * 1.8,
            "fast {} linear {}",
            peak(&fast, 0.015, 0.03),
            peak(&linear, 0.015, 0.03)
        );
        assert!(
            peak(&linear, 0.015, 0.03) > peak(&slow, 0.015, 0.03) * 2.0,
            "linear {} slow {}",
            peak(&linear, 0.015, 0.03),
            peak(&slow, 0.015, 0.03)
        );
        // All reach sustain by 300 ms (segment endpoints unaffected).
        assert!(peak(&slow, 0.3, 0.4) > 0.03);
        // Decay slope: instant attack, 200 ms decay to sustain 0.
        // Mid-decay (100 ms): slope 4 still near peak (1-0.5^4=0.94),
        // slope 1 halfway (0.5).
        let dec_slow = build(&[(16, 0.0), (17, 200.0), (18, 0.0), (85, 4.0)], 0.5);
        let dec_lin = build(&[(16, 0.0), (17, 200.0), (18, 0.0), (85, 1.0)], 0.5);
        assert!(
            peak(&dec_slow, 0.09, 0.11) > peak(&dec_lin, 0.09, 0.11) * 1.4,
            "decay slow {} lin {}",
            peak(&dec_slow, 0.09, 0.11),
            peak(&dec_lin, 0.09, 0.11)
        );
        // Release slope: sustain held to 0.5 s, 400 ms release.
        // At 0.7 s (prog 0.5): slope 4 env = 1-0.5^4 = 0.94 of sustain,
        // slope 1 env = 0.5.
        let rel_slow = build(&[(19, 400.0), (85, 4.0)], 1.0);
        let rel_lin = build(&[(19, 400.0), (85, 1.0)], 1.0);
        assert!(
            peak(&rel_slow, 0.68, 0.72) > peak(&rel_lin, 0.68, 0.72) * 1.4,
            "release slow {} lin {}",
            peak(&rel_slow, 0.68, 0.72),
            peak(&rel_lin, 0.68, 0.72)
        );
        // Mod-env slope: A mod-env attack 200 ms drives B Level via
        // matrix (71/57); B sounding alone here (A level -35 via idx 4
        // override below), mod slope 0.25 rises fast, 4 crawls.
        let mod_fast = build(
            &[
                (4, -35.0),
                (9, -18.0),
                (59, 200.0),
                (64, 100.0),
                (61, 100.0),
                (71, 100.0),
                (87, 0.25),
            ],
            0.5,
        );
        let mod_slow = build(
            &[
                (4, -35.0),
                (9, -18.0),
                (59, 200.0),
                (64, 100.0),
                (61, 100.0),
                (71, 100.0),
                (87, 4.0),
            ],
            0.5,
        );
        assert!(
            peak(&mod_fast, 0.015, 0.03) > peak(&mod_slow, 0.015, 0.03) * 1.35,
            "mod fast {} slow {}",
            peak(&mod_fast, 0.015, 0.03),
            peak(&mod_slow, 0.015, 0.03)
        );
        // Linked amp slope: B's amp slope (4) follows A's (0.25) when
        // linked, so B's 200 ms attack rises fast early; unlinked B
        // crawls. B sounding alone via (4,-35) in both.
        let with_link = |link: f32| {
            build(
                &[
                    (4, -35.0),
                    (9, 0.0),
                    (15, 0.0),
                    (16, 200.0),
                    (20, 200.0),
                    (21, 0.0),
                    (22, 100.0),
                    (85, 0.25),
                    (86, 4.0),
                    (24, link),
                ],
                0.5,
            )
        };
        let linked = with_link(1.0);
        let unlinked = with_link(0.0);
        assert!(
            peak(&linked, 0.015, 0.03) > peak(&unlinked, 0.015, 0.03) * 1.8,
            "linked slope {} unlinked {}",
            peak(&linked, 0.015, 0.03),
            peak(&unlinked, 0.015, 0.03)
        );
    }

    #[test]
    fn meld_own_envelope_matrix_targets_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[12] = 0.0; // Drive 0
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // A sounding alone (B -35 dB). A mod-env: Initial 0, Peak 100,
        // Final 0, decay 200 ms — early loud, late back to unity.
        let a_own = |extra: &[(usize, f32)]| {
            let mut v: Vec<(usize, f32)> = vec![
                (9, -35.0),
                (4, -12.0),
                (60, 200.0),
                (61, 0.0),
                (63, 0.0),
                (64, 100.0),
            ];
            v.extend_from_slice(extra);
            build(&v)
        };
        // Defaults identity: explicit own amounts 0 == plain render.
        let plain = a_own(&[]);
        let explicit = a_own(&[(89, 0.0), (91, 0.0)]);
        assert_eq!(plain.left, explicit.left);
        // Own Level (dest 0): early window ~2x late window.
        let own_level = a_own(&[(89, 100.0), (90, 0.0)]);
        assert!(
            peak(&own_level, 0.02, 0.05) > peak(&own_level, 0.4, 0.5) * 1.4,
            "own level early {} late {}",
            peak(&own_level, 0.02, 0.05),
            peak(&own_level, 0.4, 0.5)
        );
        assert_ne!(own_level.left, plain.left);
        // Own Detune (dest 1) differs from Level and from plain.
        let own_detune = a_own(&[(89, 100.0), (90, 1.0)]);
        assert_ne!(own_detune.left, own_level.left);
        assert_ne!(own_detune.left, plain.left);
        // Own Cutoff (dest 2): SVF on A at 300 Hz swept +/-1 octave by
        // A's own mod envelope.
        let own_cut = a_own(&[(33, 1.0), (10, 300.0), (89, 100.0), (90, 2.0)]);
        let cut_static = a_own(&[(33, 1.0), (10, 300.0), (89, 0.0), (90, 2.0)]);
        assert_ne!(own_cut.left, cut_static.left);
        // Own Morph (dest 3): SVF L-B-H-N morph swept by A's mod env.
        let own_morph = a_own(&[(33, 1.0), (10, 800.0), (89, 100.0), (90, 3.0)]);
        let morph_static = a_own(&[(33, 1.0), (10, 800.0), (89, 0.0), (90, 3.0)]);
        assert_ne!(own_morph.left, morph_static.left);
        // Bipolar constant -100 own envelope on Level mutes A.
        let muted = a_own(&[
            (61, -100.0),
            (63, -100.0),
            (64, -100.0),
            (89, 100.0),
            (90, 0.0),
        ]);
        assert!(
            peak(&muted, 0.05, 0.45) < 0.005,
            "own-muted peak {}",
            peak(&muted, 0.05, 0.45)
        );
        // B own Level: B sounding (A -35 dB), B mod-env drives B early.
        let b_own = build(&[
            (4, -35.0),
            (9, -12.0),
            (66, 200.0),
            (67, 0.0),
            (69, 0.0),
            (70, 100.0),
            (91, 100.0),
            (92, 0.0),
        ]);
        assert!(
            peak(&b_own, 0.02, 0.05) > peak(&b_own, 0.4, 0.5) * 1.4,
            "B own level early {} late {}",
            peak(&b_own, 0.02, 0.05),
            peak(&b_own, 0.4, 0.5)
        );
        // Own + cross sum: own Level and cross B->A Level (matrix 32)
        // both on A: combined early peak exceeds either alone's trend
        // (buffers all distinct, own+cross differs from own alone).
        let both = a_own(&[(89, 100.0), (90, 0.0), (28, 2.0), (32, 100.0), (58, 0.0)]);
        assert_ne!(both.left, own_level.left);
    }

    #[test]
    fn meld_lfo_fx_shape_helpers_behave() {
        // Identity: type 0, and any type at amount 0.
        assert_eq!(meld_lfo_fx_shape(0, 0.5, 1.0), 0.5);
        assert_eq!(meld_lfo_fx_shape(1, 0.5, 0.0), 0.5);
        assert_eq!(meld_lfo_fx_shape(2, -0.3, 0.0), -0.3);
        // Soft clip pushes mid values toward the peaks, sign preserved.
        let sc = meld_lfo_fx_shape(1, 0.5, 1.0);
        assert!(sc > 0.9 && sc <= 1.0, "softclip {sc}");
        assert!((meld_lfo_fx_shape(1, -0.5, 1.0) + sc).abs() < 1e-12);
        assert!((meld_lfo_fx_shape(1, 1.0, 1.0) - 1.0).abs() < 1e-12);
        // Foldback: 2× input folded into [-1, 1].
        assert!((meld_lfo_fx_shape(2, 0.75, 1.0) - 0.5).abs() < 1e-12);
        assert!((meld_lfo_fx_shape(2, 1.0, 1.0)).abs() < 1e-12);
        assert!((meld_lfo_fx_shape(2, 0.0, 1.0)).abs() < 1e-12);
        // Rectify at full amount; blend at half amount.
        assert_eq!(meld_lfo_fx_shape(3, -0.5, 1.0), 0.5);
        assert_eq!(meld_lfo_fx_shape(3, -0.5, 0.5), 0.0);
        // Slew: moves at most max_delta toward the target.
        assert!((meld_lfo_slew(0.0, 1.0, 0.01) - 0.01).abs() < 1e-12);
        assert!((meld_lfo_slew(0.5, -0.5, 0.1) - 0.4).abs() < 1e-12);
        assert_eq!(meld_lfo_slew(0.5, 0.55, 0.1), 0.55);
    }

    #[test]
    fn meld_lfo1_fx_slots_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[12] = 0.0;
            state.values[18] = 100.0;
            state.values[22] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Defaults identity: FX types 0 explicit == plain render.
        let plain = build(&[(26, 100.0), (25, 10.0)]);
        let explicit = build(&[
            (26, 100.0),
            (25, 10.0),
            (93, 0.0),
            (95, 0.0),
            (97, 0.0),
            (99, 0.0),
        ]);
        assert_eq!(plain.left, explicit.left);
        // Square-wave LFO1 (wave 2, 2 Hz) routed A->B Level at 100%:
        // raw steps to -1 at 0.25 s (B muted); slew (Amt 50 -> 10/s)
        // and lag (Amt 100, tau 0.5 s) are still crossing zero there,
        // so B is loud in the post-step window.
        let square_base: [(usize, f32); 8] = [
            (4, -35.0),
            (9, -12.0),
            (25, 2.0),
            (53, 2.0),
            (31, 100.0),
            (57, 0.0),
            (93, 0.0),
            (94, 50.0),
        ];
        let with_fx = |fx1: f32, amt: f32| {
            let mut v: Vec<(usize, f32)> = square_base.to_vec();
            v[6].1 = fx1;
            v[7].1 = amt;
            build(&v)
        };
        let raw = with_fx(0.0, 50.0);
        let slewed = with_fx(1.0, 50.0);
        let lagged = with_fx(2.0, 100.0);
        assert!(
            peak(&raw, 0.26, 0.29) < 0.01,
            "raw square step should mute B, peak {}",
            peak(&raw, 0.26, 0.29)
        );
        assert!(
            peak(&slewed, 0.26, 0.29) > peak(&raw, 0.26, 0.29) * 3.0 + 0.01,
            "slewed post-step {} raw {}",
            peak(&slewed, 0.26, 0.29),
            peak(&raw, 0.26, 0.29)
        );
        assert!(
            peak(&lagged, 0.26, 0.29) > peak(&raw, 0.26, 0.29) * 3.0 + 0.01,
            "lagged post-step {} raw {}",
            peak(&lagged, 0.26, 0.29),
            peak(&raw, 0.26, 0.29)
        );
        // FX2 waveshaper on sine LFO1 (own Level tremolo): soft clip,
        // fold and rectify each change the render and stay bounded.
        let sine_base: [(usize, f32); 5] =
            [(9, -35.0), (25, 10.0), (26, 100.0), (53, 0.0), (4, -12.0)];
        let with_fx2 = |kind: f32| {
            let mut v: Vec<(usize, f32)> = sine_base.to_vec();
            v.push((97, kind));
            v.push((98, 100.0));
            build(&v)
        };
        let fx_plain = build(&sine_base);
        let clipped = with_fx2(1.0);
        let folded = with_fx2(2.0);
        let rectified = with_fx2(3.0);
        for m in [&clipped, &folded, &rectified] {
            assert_ne!(m.left, fx_plain.left);
            assert!(m.peak() > 0.02);
            assert!(m.left.iter().all(|x| x.is_finite()));
        }
        assert_ne!(clipped.left, folded.left);
        assert_ne!(clipped.left, rectified.left);
        // Serial: FX1 slew + FX2 soft clip differs from slew alone.
        let serial = build(&[
            (4, -35.0),
            (9, -12.0),
            (25, 2.0),
            (53, 2.0),
            (31, 100.0),
            (57, 0.0),
            (93, 1.0),
            (94, 50.0),
            (97, 1.0),
            (98, 100.0),
        ]);
        assert_ne!(serial.left, slewed.left);
        // B-engine FX: B LFO1 square+slew into A via B->A Level matrix.
        let b_fx = build(&[
            (9, -35.0),
            (4, -12.0),
            (28, 2.0),
            (54, 2.0),
            (32, 100.0),
            (58, 0.0),
            (95, 1.0),
            (96, 50.0),
        ]);
        let b_raw = build(&[
            (9, -35.0),
            (4, -12.0),
            (28, 2.0),
            (54, 2.0),
            (32, 100.0),
            (58, 0.0),
            (95, 0.0),
        ]);
        assert_ne!(b_fx.left, b_raw.left);
        assert!(
            peak(&b_fx, 0.26, 0.29) > peak(&b_raw, 0.26, 0.29) * 3.0 + 0.005,
            "B slewed post-step {} raw {}",
            peak(&b_fx, 0.26, 0.29),
            peak(&b_raw, 0.26, 0.29)
        );
    }

    #[test]
    fn meld_lfo_named_waveforms_are_correct() {
        // Wander (6): bounded, continuous across cycle boundaries,
        // deterministic, and not a sine.
        for k in 0..40 {
            let v = meld_lfo(6, 3.0, k as f64 * 0.017, 42);
            assert!((-1.0..=1.0).contains(&v), "wander bound {v}");
        }
        let before = meld_lfo(6, 1.0, 0.999, 42);
        let after = meld_lfo(6, 1.0, 1.001, 42);
        assert!(
            (before - after).abs() < 0.05,
            "wander continuity {before} {after}"
        );
        assert_eq!(meld_lfo(6, 2.0, 0.37, 7), meld_lfo(6, 2.0, 0.37, 7));
        // Alternate (7): sign flips per cycle at 1 Hz.
        assert_eq!(meld_lfo(7, 1.0, 0.5, 7), 1.0);
        assert_eq!(meld_lfo(7, 1.0, 1.5, 7), -1.0);
        assert_eq!(meld_lfo(7, 1.0, 2.5, 7), 1.0);
        assert_eq!(meld_lfo(7, 1.0, 3.5, 7), -1.0);
        // Euclid (8): E(3,8) pulses on steps 0, 3, 6 of each cycle.
        assert_eq!(meld_lfo(8, 1.0, 0.05, 7), 1.0); // step 0
        assert_eq!(meld_lfo(8, 1.0, 0.2, 7), -1.0); // step 1
        assert_eq!(meld_lfo(8, 1.0, 0.4, 7), 1.0); // step 3
        assert_eq!(meld_lfo(8, 1.0, 0.55, 7), -1.0); // step 4
        assert_eq!(meld_lfo(8, 1.0, 0.8, 7), 1.0); // step 6
        assert_eq!(meld_lfo(8, 1.0, 0.95, 7), -1.0); // step 7
        assert_eq!(meld_lfo(8, 1.0, 1.05, 7), 1.0); // wraps to step 0
                                                    // Pulsate (9): 25% duty.
        assert_eq!(meld_lfo(9, 1.0, 0.1, 7), 1.0);
        assert_eq!(meld_lfo(9, 1.0, 0.3, 7), -1.0);
        assert_eq!(meld_lfo(9, 1.0, 0.9, 7), -1.0);
        assert_eq!(meld_lfo(9, 1.0, 1.1, 7), 1.0);
    }

    #[test]
    fn meld_lfo1_named_waveforms_render() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |values: &[(usize, f32)]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[12] = 0.0;
            state.values[9] = -35.0;
            state.values[4] = -12.0;
            state.values[18] = 100.0;
            state.values[25] = 10.0;
            state.values[26] = 100.0;
            for (i, v) in values {
                state.values[*i] = *v;
            }
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        let sine = build(&[(53, 0.0)]);
        // Each named wave differs from sine, sounds, and is finite.
        for kind in [6.0f32, 7.0, 8.0, 9.0] {
            let m = build(&[(53, kind)]);
            assert_ne!(m.left, sine.left, "kind {kind} differs from sine");
            assert!(m.peak() > 0.02);
            assert!(m.left.iter().all(|x| x.is_finite()));
        }
        // Alternate at 10 Hz: cycles 0,2,4 positive (loud windows near
        // 0.22 s), cycle 3 negative (quiet near 0.32 s, factor ~0).
        let alt = build(&[(53, 7.0)]);
        assert!(
            peak(&alt, 0.22, 0.24) > peak(&alt, 0.32, 0.34) * 3.0 + 0.01,
            "alternate loud {} quiet {}",
            peak(&alt, 0.22, 0.24),
            peak(&alt, 0.32, 0.34)
        );
        // Euclid at 10 Hz: steps are 12.5 ms; step 6 pulse window
        // (0.275–0.285 s) is loud, step 4 window (0.25–0.2625) quiet.
        let euc = build(&[(53, 8.0)]);
        assert!(
            peak(&euc, 0.275, 0.285) > peak(&euc, 0.25, 0.26) * 2.0 + 0.005,
            "euclid pulse {} gap {}",
            peak(&euc, 0.275, 0.285),
            peak(&euc, 0.25, 0.26)
        );
        // Wander through Detune differs from sine detune and is
        // deterministic across renders.
        let w1 = build(&[(53, 6.0), (26, 0.0), (27, 100.0), (25, 3.0)]);
        let w2 = build(&[(53, 6.0), (26, 0.0), (27, 100.0), (25, 3.0)]);
        assert_eq!(w1.left, w2.left);
        let sdet = build(&[(53, 0.0), (26, 0.0), (27, 100.0), (25, 3.0)]);
        assert_ne!(w1.left, sdet.left);
        // Pulsate (25% duty) differs from Square (50% duty).
        let pul = build(&[(53, 9.0)]);
        let sq = build(&[(53, 2.0)]);
        assert_ne!(pul.left, sq.left);
        // B engine LFO1 named wave differs from sine too (wave idx 54).
        let b_alt = build(&[(54, 7.0), (29, 100.0), (9, 0.0), (4, -35.0)]);
        let b_sine = build(&[(54, 0.0), (29, 100.0), (9, 0.0), (4, -35.0)]);
        assert_ne!(b_alt.left, b_sine.left);
    }

    #[test]
    fn meld_filter_macro2_per_type_behaves() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |ftype: f32, macro2: f32, secs: f64, cutoff: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[19] = 4000.0;
            state.values[33] = ftype;
            state.values[10] = cutoff;
            state.values[101] = macro2;
            set.add_device(track, state).unwrap();
            render_set(&set, secs, 44_100)
        };
        // Every active filter type responds to Macro2: extremes differ
        // from each other (Comb- damping is neutral in its lower half,
        // so there the 100 end must differ from the neutral 50).
        for kind in 1..=16u32 {
            let lo = build(kind as f32, 0.0, 0.5, 1000.0);
            let mid = build(kind as f32, 50.0, 0.5, 1000.0);
            let hi = build(kind as f32, 100.0, 0.5, 1000.0);
            for m in [&lo, &mid, &hi] {
                assert!(
                    m.peak() > 0.02,
                    "kind {kind} should sound, peak {}",
                    m.peak()
                );
                assert!(m.left.iter().all(|x| x.is_finite()), "kind {kind} finite");
            }
            if kind == 6 {
                assert_ne!(hi.left, mid.left, "kind 6 damp at 100 differs");
            } else {
                assert_ne!(lo.left, hi.left, "kind {kind} macro2 extremes differ");
            }
        }
        // Comb macros at the resonant cutoff (440 Hz = the note pitch,
        // delay = one period): Comb+ positive Feedback boosts the
        // steady-state level vs neutral; Comb- full Damp reduces the
        // resonant build-up vs neutral.
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        let fb_on = build(5.0, 100.0, 0.5, 440.0);
        let fb_off = build(5.0, 50.0, 0.5, 440.0);
        assert!(
            rms(&fb_on, 0.3, 0.5) > rms(&fb_off, 0.3, 0.5) * 1.04,
            "comb+ fb rms {} neutral {}",
            rms(&fb_on, 0.3, 0.5),
            rms(&fb_off, 0.3, 0.5)
        );
        let damp_on = build(6.0, 100.0, 0.5, 440.0);
        let damp_off = build(6.0, 50.0, 0.5, 440.0);
        assert_ne!(damp_on.left, damp_off.left);
        assert!(
            rms(&damp_on, 0.3, 0.5) < rms(&damp_off, 0.3, 0.5) * 0.98,
            "comb- damp rms {} neutral {}",
            rms(&damp_on, 0.3, 0.5),
            rms(&damp_off, 0.3, 0.5)
        );
    }

    #[test]
    fn meld_osc_macro_refinements_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |atype: f32, m1: f32, m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[0] = atype;
            state.values[1] = m1;
            state.values[2] = m2;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Swarm identity: spacing 0 + wobble 0 collapses all seven
        // copies to one sine — bit-identical to Basic Shapes at
        // sine morph (type 0, m1 0).
        let swarm_flat = build(3.0, 0.0, 0.0);
        let sine = build(0.0, 0.0, 50.0);
        let max_diff = swarm_flat
            .left
            .iter()
            .zip(sine.left.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(max_diff < 1e-5, "swarm-flat vs sine max diff {max_diff}");
        // Swarm spreads: detuned copies beat (buffer differs, sounds).
        let swarm_wide = build(3.0, 50.0, 100.0);
        assert_ne!(swarm_wide.left, sine.left);
        assert!(swarm_wide.peak() > 0.02);
        // Chip Rate: at 0 (100 Hz hold) crossings collapse vs the
        // transparent rate at 100; both sound.
        let chip_slow = build(5.0, 50.0, 0.0);
        let chip_fast = build(5.0, 50.0, 100.0);
        let c_slow = crossings(&chip_slow.left);
        let c_fast = crossings(&chip_fast.left);
        assert!(
            c_slow < c_fast / 4,
            "chip slow crossings {c_slow} fast {c_fast}"
        );
        assert!(chip_slow.peak() > 0.02 && chip_fast.peak() > 0.02);
        // Square Sync at equal multipliers (both snap to 1.5x at m=50
        // under the log sweep): the synced pair is a 1.5x-frequency
        // square — crossings ~1.5x the plain square Sub type 2 at
        // morph 100 (square at 1x). At unequal multipliers it still
        // sounds and differs. Multiplier endpoints/anchors:
        assert_eq!(meld_sync_mult(0.0), 0.5);
        assert_eq!(meld_sync_mult(50.0), 1.5);
        assert_eq!(meld_sync_mult(100.0), 4.0);
        let sync_eq = build(6.0, 50.0, 50.0);
        let square1x = build(2.0, 100.0, 0.0);
        let c_sync = crossings(&sync_eq.left);
        let c_sq = crossings(&square1x.left);
        assert!(
            c_sync > c_sq * 13 / 10 && c_sync < c_sq * 17 / 10,
            "sync crossings {c_sync} square1x {c_sq}"
        );
        // Snap zone: m=55 snaps to the same 1.5x as m=50 on both
        // macros, so the renders are bit-identical.
        assert_eq!(meld_sync_mult(55.0), 1.5);
        assert_eq!(build(6.0, 55.0, 55.0).left, sync_eq.left);
        let sync_uneq = build(6.0, 50.0, 0.0);
        assert_ne!(sync_uneq.left, sync_eq.left);
        assert!(sync_uneq.peak() > 0.02);
    }

    #[test]
    fn meld_osc_sub_fold_squelch_refinements_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |atype: f32, m1: f32, m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[0] = atype;
            state.values[1] = m1;
            state.values[2] = m2;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let max_diff = |a: &Mixdown, b: &Mixdown| -> f32 {
            a.left
                .iter()
                .zip(b.left.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f32, f32::max)
        };
        let sine = build(0.0, 0.0, 50.0);
        // Sub identity: morph 0 + sub 0 = plain sine.
        let sub_flat = build(2.0, 0.0, 0.0);
        assert!(
            max_diff(&sub_flat, &sine) < 1e-5,
            "sub identity {}",
            max_diff(&sub_flat, &sine)
        );
        // Sub normalization: full sub level does not exceed the
        // no-sub peak by more than filter ringing (previously the
        // unnormalized sum reached ~1.6x).
        let sub_full = build(2.0, 0.0, 100.0);
        assert!(
            sub_full.peak() <= sine.peak() * 1.15,
            "sub full peak {} sine {}",
            sub_full.peak(),
            sine.peak()
        );
        assert_ne!(sub_full.left, sine.left);
        // Fold FM identity at index 0 + sine shape = plain sine.
        let fold_flat = build(15.0, 0.0, 0.0);
        assert!(max_diff(&fold_flat, &sine) < 1e-5, "fold identity");
        // Fold with square shape (m2 100) + index differs from sine FM
        // at sine shape and sounds.
        let fold_sq = build(15.0, 80.0, 100.0);
        let fold_sine = build(15.0, 80.0, 0.0);
        assert_ne!(fold_sq.left, fold_sine.left);
        assert!(fold_sq.peak() > 0.02 && fold_sq.left.iter().all(|x| x.is_finite()));
        // Squelch identity at index 0 + feedback 0 = plain sine.
        let squelch_flat = build(16.0, 0.0, 0.0);
        assert!(max_diff(&squelch_flat, &sine) < 1e-5, "squelch identity");
        // Squelch feedback (m2 100) changes the render vs no feedback
        // at the same index, stays finite and sounding.
        let squelch_fb = build(16.0, 50.0, 100.0);
        let squelch_plain = build(16.0, 50.0, 0.0);
        assert_ne!(squelch_fb.left, squelch_plain.left);
        assert!(squelch_fb.peak() > 0.02);
        assert!(squelch_fb.left.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn instrrack_round_robin_cycles_notes_through_chains() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |rr: f32, engines: &[usize]| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "Hit", 4.0).unwrap();
            // Inserted out of chronological order on purpose: cycling
            // must follow note time, not insertion order.
            for start in [0.5, 0.0, 0.75, 0.25] {
                set.add_note(
                    clip,
                    Note {
                        pitch: 36,
                        start,
                        duration: 0.2,
                        velocity: 127,
                    },
                )
                .unwrap();
            }
            let mut rack = default_state("instrrack").unwrap();
            if rack.values.len() < 2 {
                rack.values.resize(2, 0.0);
            }
            rack.values[1] = rr;
            for e in engines {
                let mut ds = default_state("drumsynth").unwrap();
                ds.values[0] = 0.3;
                ds.values[3] = *e as f32;
                rack.chain.push(ds);
            }
            set.add_device(track, rack).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        // Chain: [chirp sine (0), square blip (2)].
        let off = build(0.0, &[0, 2]);
        let on = build(1.0, &[0, 2]);
        // RR off: every note plays both chains layered (manual
        // §26.3.1); per-note windows (aligned +50..150 ms) match.
        let off0 = rms(&off, 0.05, 0.15);
        let off1 = rms(&off, 0.3, 0.4);
        assert!(
            (off1 / off0.max(1e-9) - 1.0).abs() < 0.2,
            "rr-off windows {off0} {off1}"
        );
        // RR on: note 1 (t=0.25) is the square blip — RMS ~1.4x the
        // sine chirp of note 0; note 2 (t=0.5) cycles back to chirp.
        let on0 = rms(&on, 0.05, 0.15);
        let on1 = rms(&on, 0.3, 0.4);
        let on2 = rms(&on, 0.55, 0.65);
        assert!(
            on1 > on0 * 1.2,
            "rr note1 square {on1} vs note0 chirp {on0}"
        );
        assert!(
            on2 < on1 * 0.85,
            "rr note2 back to chirp {on2} vs square {on1}"
        );
        assert!(
            (on2 / on0.max(1e-9) - 1.0).abs() < 0.25,
            "rr note2 chirp {on2} vs note0 {on0}"
        );
        // RR off layers both chains, so its first hit is louder than
        // RR on's first hit (chain 0 alone).
        assert!(rms(&off, 0.0, 0.2) > rms(&on, 0.0, 0.2) * 1.2);
        // Single-instrument rack: RR on behaves exactly like off.
        let single_on = build(1.0, &[0]);
        let single_off = build(0.0, &[0]);
        assert_eq!(single_on.left, single_off.left);
    }

    #[test]
    fn looplet_sample_backed_playheads_behave() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        // Custom sample: first half silence, second half 220 Hz sine.
        let dir = std::env::temp_dir().join("ableton-looplet-sample");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("looplet-src.wav");
        let mut left = vec![0.0f32; 44_100];
        for (i, x) in left.iter_mut().enumerate().skip(22_050) {
            *x = (std::f32::consts::TAU * 220.0 * i as f32 / 44_100.0).sin() * 0.8;
        }
        let sample = Mixdown {
            sample_rate: 44_100,
            right: left.clone(),
            left,
        };
        write_wav(&path, &sample).unwrap();
        let build = |pitch: u8, with_source: bool, heads: f32, start: f32, end: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "L", 4.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            if with_source {
                set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
                    .unwrap();
            }
            let mut state = default_state("looplet").unwrap();
            state.values[0] = heads;
            state.values[1] = 30.0;
            state.values[3] = start;
            state.values[4] = end;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let at = |sec: f64| (sec * 44_100.0) as usize;
        // Sample-backed (region 50-100% = the 220 Hz half) at pitch 69:
        // crossings reflect the sample pitch, not the synth fallback.
        let sampled = build(69, true, 1.0, 50.0, 100.0);
        let synth = build(69, false, 1.0, 50.0, 100.0);
        assert_ne!(sampled.left, synth.left);
        let c_sampled = crossings(&sampled.left[at(0.1)..at(0.4)]);
        let c_synth = crossings(&synth.left[at(0.1)..at(0.4)]);
        assert!(
            c_sampled < c_synth * 7 / 10,
            "sampled crossings {c_sampled} synth {c_synth}"
        );
        assert!(sampled.peak() > 0.02);
        // Silent region (0-50%): sample-backed render is quiet, while
        // the synth fallback at the same settings sounds.
        let silent_region = build(69, true, 1.0, 0.0, 50.0);
        assert!(
            silent_region.peak() < 0.01,
            "silent region peak {}",
            silent_region.peak()
        );
        assert!(synth.peak() > 0.02);
        // Pitch ratio: pitch 81 (880 Hz, ratio 2) doubles the sample
        // playback rate vs pitch 69.
        let sampled81 = build(81, true, 1.0, 50.0, 100.0);
        let c81 = crossings(&sampled81.left[at(0.1)..at(0.4)]);
        assert!(
            c81 > c_sampled * 3 / 2,
            "pitch81 crossings {c81} pitch69 {c_sampled}"
        );
        // Four playheads over the sample differ from one head and
        // stay finite/sounding.
        let four = build(69, true, 4.0, 50.0, 100.0);
        assert_ne!(four.left, sampled.left);
        assert!(four.peak() > 0.02);
        assert!(four.left.iter().all(|x| x.is_finite()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn instrrack_round_robin_cycles_step_clip_notes() {
        use ableton_devices::default_state;
        use ableton_model::{Step, TrackKind};
        let build = |rr: f32, first_chance: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_step_clip(track, "Seq", 8).unwrap();
            for step_index in 0..8usize {
                set.set_step(
                    clip,
                    step_index,
                    Step {
                        pitch: Some(36),
                        velocity: 127,
                        gate: 0.9,
                        repeat: 1,
                        chance: if step_index == 0 { first_chance } else { 1.0 },
                        shift_beats: 0.0,
                    },
                )
                .unwrap();
            }
            let mut rack = default_state("instrrack").unwrap();
            if rack.values.len() < 2 {
                rack.values.resize(2, 0.0);
            }
            rack.values[1] = rr;
            for engine in [0.0f32, 2.0] {
                let mut ds = default_state("drumsynth").unwrap();
                ds.values[0] = 0.3;
                ds.values[3] = engine;
                rack.chain.push(ds);
            }
            set.add_device(track, rack).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        // Steps are 125 ms at 120 BPM; windows sit mid-step.
        let on = build(1.0, 1.0);
        let off = build(0.0, 1.0);
        assert_ne!(on.left, off.left);
        // RR off (existing sine step path): step windows match.
        let off0 = rms(&off, 0.04, 0.08);
        let off1 = rms(&off, 0.165, 0.205);
        assert!(
            (off1 / off0.max(1e-9) - 1.0).abs() < 0.25,
            "rr-off step windows {off0} {off1}"
        );
        // RR on: step 0 chirp sine, step 1 square blip (RMS ~1.4x),
        // step 2 back to chirp.
        let on0 = rms(&on, 0.04, 0.08);
        let on1 = rms(&on, 0.165, 0.205);
        let on2 = rms(&on, 0.29, 0.33);
        assert!(on1 > on0 * 1.2, "rr step1 square {on1} step0 chirp {on0}");
        assert!(on2 < on1 * 0.85, "rr step2 chirp {on2} step1 square {on1}");
        // A muted first step (chance 0) does not consume a voice:
        // step 1 is then the first audible hit (chirp), step 2 square.
        let muted_first = build(1.0, 0.0);
        let m1 = rms(&muted_first, 0.165, 0.205);
        let m2 = rms(&muted_first, 0.29, 0.33);
        assert!(
            m2 > m1 * 1.2,
            "muted-first step2 square {m2} step1 chirp {m1}"
        );
    }

    #[test]
    fn meld_squelch_feedback_is_stateful() {
        // Direct oscillator-level proof: with feedback on, carrying
        // the state across samples changes the output vs resetting it
        // every sample; with feedback 0 the state is ignored.
        let run_seq = |m1: f32, m2: f32, carried: bool| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..200)
                .map(|i| {
                    let mut st = if carried { state } else { 0.0 };
                    let y = meld_osc(
                        16,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut st,
                    );
                    if carried {
                        state = st;
                    }
                    y
                })
                .collect()
        };
        let carried_fb = run_seq(50.0, 100.0, true);
        let fresh_fb = run_seq(50.0, 100.0, false);
        assert_ne!(carried_fb, fresh_fb);
        assert!(carried_fb.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        let carried_no_fb = run_seq(50.0, 0.0, true);
        let fresh_no_fb = run_seq(50.0, 0.0, false);
        assert_eq!(carried_no_fb, fresh_no_fb);
        // Brightness: feedback raises the high-frequency content
        // (successive-sample difference energy relative to signal RMS).
        let hf_ratio = |v: &[f64]| -> f64 {
            let rms = (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
            let diff: f64 =
                v.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
            diff.sqrt() / rms.max(1e-9)
        };
        assert!(
            hf_ratio(&carried_fb) > hf_ratio(&carried_no_fb) * 1.3,
            "fb hf {} no-fb {}",
            hf_ratio(&carried_fb),
            hf_ratio(&carried_no_fb)
        );
        // Deterministic: same carried sequence twice is identical.
        assert_eq!(run_seq(50.0, 100.0, true), carried_fb);
    }

    #[test]
    fn meld_squelch_feedback_curve_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        16,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let fund_mag = |v: &[f64]| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (i, y) in v.iter().enumerate() {
                let ph = TAU * 440.0 * i as f64 / 44_100.0;
                re += y * ph.cos();
                im += y * ph.sin();
            }
            2.0 * (re * re + im * im).sqrt() / v.len() as f64
        };
        let hf_ratio = |v: &[f64]| -> f64 {
            let rms = (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
            let diff: f64 =
                v.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
            diff.sqrt() / rms.max(1e-9)
        };

        // Amount 0 isolates the feedback loop. Square Feedback curve:
        // m2=25 -> fb 0.1875 (fundamental ~0.996, still 440 crossings/s)
        // and m2=50 -> fb 0.75 (fundamental ~0.926, still 440/s);
        // the previous linear fb=1.5 at the midpoint went chaotic
        // (~9357 crossings/s, HF ratio ~1.34).
        let fb25 = seq(0.0, 25.0, 44_100);
        let c25 = crossings(&fb25);
        assert!((430..450).contains(&c25), "squelch fb25 crossings {c25}");
        let f25 = fund_mag(&fb25);
        assert!((0.98..1.0).contains(&f25), "squelch fb25 fundamental {f25}");
        assert!(
            hf_ratio(&fb25) < 0.07,
            "squelch fb25 hf {}",
            hf_ratio(&fb25)
        );

        let fb50 = seq(0.0, 50.0, 44_100);
        let c50 = crossings(&fb50);
        assert!((430..450).contains(&c50), "squelch fb50 crossings {c50}");
        let f50 = fund_mag(&fb50);
        assert!(
            (0.90..0.95).contains(&f50),
            "squelch fb50 fundamental {f50}"
        );
        let hf50 = hf_ratio(&fb50);
        assert!((0.07..0.09).contains(&hf50), "squelch fb50 hf {hf50}");

        // Maximum feedback endpoint (fb=3) is unchanged: bounded but
        // dense/bright, with far more crossings than the midpoint.
        let fb100 = seq(0.0, 100.0, 44_100);
        assert!(fb100.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert!(crossings(&fb100) > 4000, "squelch fb100 crossings");
        assert_ne!(fb100, fb50);
        assert_ne!(fb50, fb25);
    }

    #[test]
    fn meld_squelch_amount_curve_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        16,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let fund_mag = |v: &[f64]| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (i, y) in v.iter().enumerate() {
                let ph = TAU * 440.0 * i as f64 / 44_100.0;
                re += y * ph.cos();
                im += y * ph.sin();
            }
            2.0 * (re * re + im * im).sqrt() / v.len() as f64
        };

        // Amount/feedback 0 endpoints: plain sine identity.
        let flat = seq(0.0, 0.0, 44_100);
        let max_diff = flat
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-12, "squelch amount0 identity {max_diff}");

        // With feedback off this reduces to sine FM, exposing the
        // square Amount curve: Amt 25 -> index 0.625 (fundamental
        // ~0.857; linear 2.5 gave ~0.494), Amt 50 -> index 2.5
        // (~0.494; linear 5 gave ~0.224).
        let amt25 = seq(25.0, 0.0, 44_100);
        let f25 = fund_mag(&amt25);
        assert!(
            (0.83..0.88).contains(&f25),
            "squelch amount25 fundamental {f25}"
        );
        let amt50 = seq(50.0, 0.0, 44_100);
        let f50 = fund_mag(&amt50);
        assert!(
            (0.47..0.52).contains(&f50),
            "squelch amount50 fundamental {f50}"
        );

        // Amt 100 keeps index 10; feedback still changes the render
        // at the midpoint and remains bounded.
        let amt100 = seq(100.0, 0.0, 44_100);
        assert!(amt100.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(amt100, amt50);
        let amt50_fb = seq(50.0, 100.0, 44_100);
        assert!(amt50_fb.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(amt50_fb, amt50);
    }

    #[test]
    fn meld_foldfm_morph_pulse_derivation_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        15,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };

        // Sine shape endpoint: derived pulse is irrelevant and
        // Amount 0 remains plain sine through the identity fold.
        let sine = seq(0.0, 0.0, 4_410);
        let sine_err = sine
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(sine_err < 1e-9, "fold sine endpoint error {sine_err}");

        // Square shape endpoint at Amount 0: fold is identity, so
        // the morph-derived 20% carrier pulse is exposed directly
        // as an exact square.
        let square = seq(0.0, 100.0, 44_100);
        assert!(square.iter().all(|y| y.abs() == 1.0));
        let d_square = duty(&square);
        assert!(
            (0.17..0.23).contains(&d_square),
            "fold square duty {d_square}"
        );
        // Effective-morph pulse: Shape 90 (shaped 0.81) gives pulse
        // ~0.303 instead of the raw-morph ~0.257; at Amount 0 the
        // identity fold exposes it directly in the carrier duty.
        let mid_high = seq(0.0, 90.0, 44_100);
        let d_mid_high = duty(&mid_high);
        assert!(
            (0.28..0.32).contains(&d_mid_high),
            "fold shaped-morph duty {d_mid_high}"
        );

        // Full Amount at the square endpoint still folds into the
        // bounded output range and differs from the unfolded square.
        let folded_square = seq(100.0, 100.0, 44_100);
        assert!(folded_square
            .iter()
            .all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(folded_square, square);
    }

    #[test]
    fn meld_foldfm_amount_curve_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        15,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let fund_mag = |v: &[f64]| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (i, y) in v.iter().enumerate() {
                let ph = TAU * 440.0 * i as f64 / 44_100.0;
                re += y * ph.cos();
                im += y * ph.sin();
            }
            2.0 * (re * re + im * im).sqrt() / v.len() as f64
        };

        // Sine shape, Ratio-1 modulator: square Amount curve gives
        // Amt 25 -> index 0.625 (still 440 crossings/s, fundamental
        // ~0.90; linear index 2.5 gave 880 crossings/s, ~0.46) and
        // Amt 50 -> index 2.5 (880 crossings/s, ~0.46; linear index
        // 5 gave ~4400 crossings/s, ~0.09).
        let amt25 = seq(25.0, 0.0, 44_100);
        let c25 = crossings(&amt25);
        assert!((430..450).contains(&c25), "fold amount25 crossings {c25}");
        let f25 = fund_mag(&amt25);
        assert!(
            (0.87..0.93).contains(&f25),
            "fold amount25 fundamental {f25}"
        );

        let amt50 = seq(50.0, 0.0, 44_100);
        let c50 = crossings(&amt50);
        assert!((850..910).contains(&c50), "fold amount50 crossings {c50}");
        let f50 = fund_mag(&amt50);
        assert!(
            (0.43..0.49).contains(&f50),
            "fold amount50 fundamental {f50}"
        );

        // Amt 0 identity and Amt 100 endpoint remain bounded and
        // much denser in crossings than the midpoint.
        let flat = seq(0.0, 0.0, 4_410);
        let max_diff = flat
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(
            max_diff < 1e-9,
            "fold amount curve flat identity {max_diff}"
        );
        let full = seq(100.0, 0.0, 44_100);
        assert!(full.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert!(crossings(&full) > c50 * 4, "fold full crossings");
        assert_ne!(full, amt50);
    }

    #[test]
    fn meld_foldfm_wavefolding_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        15,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Bounded under heavy fold drive.
        let folded = seq(100.0, 0.0, 4000);
        assert!(folded.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Identity at Amount 0 (drive 1: fold is identity on [-1, 1]).
        let flat = seq(0.0, 0.0, 4000);
        let max_diff = flat
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "fold identity max diff {max_diff}");
        // Folding at full Amount creates extra zero crossings vs the
        // unfolded sine at the same pitch.
        let c_folded = crossings(&folded);
        let c_sine = crossings(&flat);
        assert!(
            c_folded > c_sine * 2,
            "folded crossings {c_folded} sine {c_sine}"
        );
        // Square shape at full amount also stays bounded and differs.
        let folded_sq = seq(100.0, 100.0, 4000);
        assert!(folded_sq.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(folded_sq, folded);
    }

    #[test]
    fn meld_harmonic_fm_amount_curve_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        1,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Fundamental magnitude at ratio 1 over exactly 440 cycles.
        let fund_mag = |v: &[f64]| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (i, y) in v.iter().enumerate() {
                let ph = TAU * 440.0 * i as f64 / 44_100.0;
                re += y * ph.cos();
                im += y * ph.sin();
            }
            2.0 * (re * re + im * im).sqrt() / v.len() as f64
        };

        // Amt 0: index 0, plain sine (endpoint unchanged).
        let flat = seq(0.0, 25.0, 44_100);
        let max_diff = flat
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-12, "harmonic amount0 identity {max_diff}");
        assert!((0.98..1.02).contains(&fund_mag(&flat)));

        // Square Amount curve: Amt 25 -> index 0.625 (fundamental
        // still dominant ~0.86; the previous linear index 2.5 gave
        // ~0.49), Amt 50 -> index 2.5 (~0.49; linear gave ~0.22).
        let amt25 = seq(25.0, 25.0, 44_100);
        let f25 = fund_mag(&amt25);
        assert!((0.83..0.88).contains(&f25), "amount25 fundamental {f25}");
        let amt50 = seq(50.0, 25.0, 44_100);
        let f50 = fund_mag(&amt50);
        assert!((0.47..0.52).contains(&f50), "amount50 fundamental {f50}");

        // Amt 100 keeps the previous maximum index 10, sounds, and
        // differs from the midpoint render.
        let amt100 = seq(100.0, 25.0, 44_100);
        assert!(amt100.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(amt100, amt50);
    }

    #[test]
    fn meld_harmonic_fm_ratio_quantization_behaves() {
        // Endpoints and musical anchors of the log sweep.
        assert_eq!(meld_fm_ratio(0.0), 0.5);
        assert_eq!(meld_fm_ratio(25.0), 1.0);
        assert_eq!(meld_fm_ratio(50.0), 2.0);
        assert_eq!(meld_fm_ratio(75.0), 4.0);
        assert_eq!(meld_fm_ratio(100.0), 8.0);
        // Every output is a simple ratio, monotonic non-decreasing.
        let mut prev = 0.0;
        for m2 in 0..=100 {
            let r = meld_fm_ratio(m2 as f32);
            assert!(
                [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0].contains(&r),
                "m2 {m2} ratio {r}"
            );
            assert!(r >= prev, "monotonic at {m2}");
            prev = r;
        }
        // Snap zones: neighboring knob positions around the 2.0 anchor
        // render bit-identically at high index; a different zone (4.0)
        // differs.
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[0] = 1.0;
            state.values[1] = 80.0;
            state.values[2] = m2;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        let at50 = build(50.0);
        let at55 = build(55.0);
        assert_eq!(meld_fm_ratio(55.0), 2.0);
        assert_eq!(at50.left, at55.left);
        let at75 = build(75.0);
        assert_ne!(at75.left, at50.left);
        assert!(at75.peak() > 0.02);
        assert!(at75.left.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn meld_simple_fm_amount_curve_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        17,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Harmonic magnitude at ratio 1 (m2=50) over 440 cycles.
        let mag_at = |v: &[f64], harmonic: f64| -> f64 {
            let mut re = 0.0f64;
            let mut im = 0.0f64;
            for (i, y) in v.iter().enumerate() {
                let ph = TAU * 440.0 * harmonic * i as f64 / 44_100.0;
                re += y * ph.cos();
                im += y * ph.sin();
            }
            2.0 * (re * re + im * im).sqrt() / v.len() as f64
        };

        // Amt 0: index 0, plain sine (endpoint unchanged).
        let flat = seq(0.0, 50.0, 44_100);
        let max_diff = flat
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-12, "simple amount0 identity {max_diff}");

        // Square Amount curve: Amt 25 -> index 0.3125 (fundamental
        // ~0.964; linear index 1.25 gave ~0.475). Amt 50's fundamental
        // is non-monotonic in index (~0.475 at index 1.25 vs ~0.494
        // at the old linear 2.5), so distinguish it by the second
        // harmonic instead: ~0.548 at index 1.25 vs ~0.714 at 2.5.
        let amt25 = seq(25.0, 50.0, 44_100);
        let f25 = mag_at(&amt25, 1.0);
        assert!(
            (0.94..0.99).contains(&f25),
            "simple amount25 fundamental {f25}"
        );
        let amt50 = seq(50.0, 50.0, 44_100);
        let h50 = mag_at(&amt50, 2.0);
        assert!(
            (0.52..0.57).contains(&h50),
            "simple amount50 second harmonic {h50}"
        );

        // Amt 100 keeps the previous maximum index 5 (fundamental
        // ~0.224), sounds, and differs from the midpoint.
        let amt100 = seq(100.0, 50.0, 44_100);
        let f100 = mag_at(&amt100, 1.0);
        assert!(
            (0.20..0.25).contains(&f100),
            "simple amount100 fundamental {f100}"
        );
        assert!(amt100.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(amt100, amt50);
    }

    #[test]
    fn meld_simple_fm_ratio_quantization_behaves() {
        // Anchors and range of the gentle log sweep.
        assert_eq!(meld_simple_fm_ratio(0.0), 0.5);
        assert_eq!(meld_simple_fm_ratio(50.0), 1.0);
        assert_eq!(meld_simple_fm_ratio(100.0), 2.0);
        let mut prev = 0.0;
        for m2 in 0..=100 {
            let r = meld_simple_fm_ratio(m2 as f32);
            assert!([0.5, 1.0, 1.5, 2.0].contains(&r), "m2 {m2} ratio {r}");
            assert!(r >= prev, "monotonic at {m2}");
            prev = r;
        }
        // Harmonic helper unchanged by the refactor.
        assert_eq!(meld_fm_ratio(50.0), 2.0);
        assert_eq!(meld_fm_ratio(100.0), 8.0);
        // Snap-zone identity on Simple Fm (type 17) at high index:
        // m2 50 and 55 both snap to ratio 1.0 and render identically;
        // m2 100 (ratio 2.0) differs.
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |m2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 0.5,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[0] = 17.0;
            state.values[1] = 80.0;
            state.values[2] = m2;
            set.add_device(track, state).unwrap();
            render_set(&set, 0.5, 44_100)
        };
        assert_eq!(meld_simple_fm_ratio(55.0), 1.0);
        assert_eq!(build(50.0).left, build(55.0).left);
        let at100 = build(100.0);
        assert_ne!(at100.left, build(50.0).left);
        assert!(at100.peak() > 0.02);
        assert!(at100.left.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn meld_extratone_env_amount_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        19,
                        50.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();

        // Square Env Amount curve (mult=1 at m1=50): positive
        // crossings in the first 100 ms are ~44 at Env 0, ~46 at
        // Env 25 (env 0.0625), ~49 at Env 50 (env 0.25; the previous
        // linear env 0.5 gave ~54), and ~64 at Env 100 (endpoint
        // unchanged at env 1).
        let c0 = crossings(&seq(0.0, 4410));
        assert!((42..46).contains(&c0), "extratone env0 crossings {c0}");
        let c25 = crossings(&seq(25.0, 4410));
        assert!((45..47).contains(&c25), "extratone env25 crossings {c25}");
        let c50 = crossings(&seq(50.0, 4410));
        assert!((48..50).contains(&c50), "extratone env50 crossings {c50}");
        let full = seq(100.0, 14_700);
        let c100 = crossings(&full[..4410]);
        assert!(
            (62..66).contains(&c100),
            "extratone env100 crossings {c100}"
        );

        // The envelope has settled by 300 ms: late crossings match
        // the settled 440 Hz rate regardless of Env Amount.
        let late = crossings(&full[13_230..14_112]);
        assert!((8..10).contains(&late), "extratone late crossings {late}");
        assert!(full.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_tarp_and_extratone_refinements_behave() {
        // Tarp (18): stateful one-pole lag smears the attack — carried
        // state differs from reset-per-sample, and early energy is
        // below the raw sine's because the lag starts from zero.
        let seq = |kind: u8, m1: f32, m2: f32, carried: bool, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    let mut st = if carried { state } else { 0.0 };
                    let y = meld_osc(
                        kind,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut st,
                    );
                    if carried {
                        state = st;
                    }
                    y
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        let tarp_carried = seq(18, 50.0, 0.0, true, 4410);
        let tarp_fresh = seq(18, 50.0, 0.0, false, 4410);
        assert_ne!(tarp_carried, tarp_fresh);
        // First 10 ms: smeared attack carries far less energy than a
        // plain sine at the same pitch.
        let sine10: Vec<f64> = (0..441)
            .map(|i| (TAU * 440.0 * i as f64 / 44_100.0).sin())
            .collect();
        assert!(
            rms(&tarp_carried[..441]) < rms(&sine10) * 0.7,
            "tarp attack rms {} sine {}",
            rms(&tarp_carried[..441]),
            rms(&sine10)
        );
        // Fully decayed lag (m1=0, tau 0.5 ms) tracks the sine closely
        // after the first few ms: late-window RMS near sine's scaled
        // by the steady-state magnitude (~0.59 at 440 Hz, tau 0.5 ms).
        let tarp_fast = seq(18, 0.0, 0.0, true, 4410);
        let late_ratio = rms(&tarp_fast[2205..]) / rms(&sine10).max(1e-9);
        assert!(
            (0.4..0.8).contains(&late_ratio),
            "tarp fast late ratio {late_ratio}"
        );
        assert!(tarp_carried.iter().all(|y| y.is_finite()));
        // Extratone (19): pitch envelope integral — instantaneous
        // pitch starts at mult*(1+amt) and decays to mult. At
        // mult=1 (m1=50), amt=1 (m2=100): early crossings (first
        // 20 ms, avg freq ~2x decaying) far exceed late crossings
        // (after 300 ms, settled at 440 Hz).
        let extra = seq(19, 50.0, 100.0, true, 14_700);
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let early = crossings(&extra[..882]);
        let late = crossings(&extra[13_230..14_112]);
        assert!(
            early > late * 3 / 2,
            "extratone early crossings {early} late {late}"
        );
        // With env amount 0, Extratone is a plain sine at mult pitch.
        let extra_flat = seq(19, 50.0, 0.0, true, 4410);
        let sine_seq: Vec<f64> = (0..4410)
            .map(|i| (TAU * 440.0 * i as f64 / 44_100.0).sin())
            .collect();
        let max_diff = extra_flat
            .iter()
            .zip(sine_seq.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "extratone flat max diff {max_diff}");
        // Pitch macro: m1=75 -> mult 2.0 doubles the settled rate.
        let extra_oct = seq(19, 75.0, 0.0, true, 4410);
        assert!(
            crossings(&extra_oct[2205..]) > crossings(&extra_flat[2205..]) * 3 / 2,
            "extratone octave crossings {} vs {}",
            crossings(&extra_oct[2205..]),
            crossings(&extra_flat[2205..])
        );
    }

    #[test]
    fn meld_tarp_tone_grit_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        18,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // The lag state evolves identically regardless of Tone, so
        // Tone 0 is the clean lag reference. Subtracting the
        // Tone-scaled reference isolates the grit noise component:
        // residual RMS = 0.2 * grit * (uniform-noise RMS ~0.577).
        let clean = seq(0.0, 4410);
        for (tone, lo, hi) in [
            (25.0f32, 0.005, 0.009),
            (50.0, 0.024, 0.034),
            (100.0, 0.10, 0.13),
        ] {
            let grit = (tone as f64 / 100.0).powi(2);
            let v = seq(tone, 4410);
            let residual: Vec<f64> = v
                .iter()
                .zip(clean.iter())
                .map(|(y, lag)| y - lag * (1.0 - grit * 0.3))
                .collect();
            let r = rms(&residual);
            assert!(
                (lo..hi).contains(&r),
                "tarp tone {tone} grit residual rms {r}"
            );
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        }
        // Tone 0 remains the clean lag (no grit residual).
        let zero_residual: Vec<f64> = clean.iter().map(|y| y - y).collect();
        assert_eq!(rms(&zero_residual), 0.0);
    }

    #[test]
    fn meld_crackle_density_log_sweep_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        10,
                        m1,
                        100.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // At densities where tau caps at 8 ms (density <= 25/s), the
        // first pop renders identically regardless of Density until
        // the second pop arrives. Log sweep second-pop times:
        // Density 50 -> 141 ms, 75 -> ~53 ms (100 -> 20 ms, but tau
        // also shortens there). The previous linear sweep put the
        // Density-50 second pop at ~39 ms.
        let slow = seq(0.0, 4410);
        let mid = seq(50.0, 4410);
        assert_eq!(
            mid, slow,
            "log density 50 still identical through the first pop"
        );
        let quarter = seq(25.0, 4410);
        assert_eq!(quarter, slow, "log density 25 second pop is later still");
        let three_quarter = seq(75.0, 4410);
        assert_eq!(
            three_quarter[..2205],
            slow[..2205],
            "log density 75 identical until its ~53 ms second pop"
        );
        assert_ne!(
            three_quarter[3528..4410],
            slow[3528..4410],
            "log density 75 second pop has arrived by 80-100 ms"
        );
        assert!(mid.iter().all(|y| y.is_finite()));
    }

    #[test]
    fn meld_crackle_density_derived_decay_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        10,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Isolate the t=0 pop before the next event (even at density
        // 50 the next pop is 20 ms away) and measure its envelope
        // 8 ms later. Sparse/mid densities keep tau=8 ms, so the
        // ratio is exp(-1) ~ 0.368.
        let sparse = seq(0.0, 100.0, 4410);
        let mid = seq(50.0, 100.0, 4410);
        let sample8 = (0.008f64 * 44_100.0).round() as usize;
        for (name, v) in [("sparse", &sparse), ("mid", &mid)] {
            assert!(v[0].abs() > 0.2, "{name} pop attack {}", v[0]);
            let ratio = v[sample8].abs() / v[0].abs();
            assert!((0.32..0.42).contains(&ratio), "{name} decay ratio {ratio}");
        }
        // Maximum density (50 pops/s) shortens tau to 0.2/50 = 4 ms,
        // so the same 8 ms ratio drops to exp(-2) ~ 0.135.
        let dense = seq(100.0, 100.0, 4410);
        assert!(dense[0].abs() > 0.2, "dense pop attack {}", dense[0]);
        let dense_ratio = dense[sample8].abs() / dense[0].abs();
        assert!(
            (0.10..0.17).contains(&dense_ratio),
            "dense decay ratio {dense_ratio}"
        );
        assert_ne!(dense, sparse);
        assert!(dense.iter().all(|y| y.is_finite()));
    }

    #[test]
    fn meld_rain_rate_log_sweep_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        11,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Tone 0 (tau 10 ms) keeps the minimum 4-event window/scale
        // at every rate, so renders are bit-identical until the
        // second droplet arrives at 1/density. Log sweep arrivals:
        // Rate 50 -> ~158 ms, 75 -> ~63 ms, 100 -> 25 ms (previous
        // linear Rate 50 arrived at ~49 ms).
        let slow = seq(0.0, 4410);
        let mid = seq(50.0, 4410);
        assert_eq!(mid, slow, "log rain rate50 identical through 100 ms");
        let three_quarter = seq(75.0, 4410);
        assert_eq!(
            three_quarter[..2770],
            slow[..2770],
            "log rain rate75 identical until its ~63 ms droplet"
        );
        assert_ne!(three_quarter[3528..4410], slow[3528..4410]);
        let fast = seq(100.0, 4410);
        assert_eq!(
            fast[..1102],
            slow[..1102],
            "rain rate100 identical until its 25 ms droplet"
        );
        assert_ne!(fast[2205..4410], slow[2205..4410]);
        assert!(fast.iter().all(|y| y.is_finite()));
    }

    #[test]
    fn meld_rain_tone_log_sweep_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        11,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Density 1/s isolates the first droplet for the first
        // 100 ms. Compare its 40-50 ms envelope to the first 10 ms:
        // log Tone gives tau 10/21.4/45.8/210 ms at Tone
        // 0/25/50/100 (previous linear midpoint was 110 ms).
        for (tone, lo, hi) in [
            (0.0f32, 0.01, 0.03),
            (25.0, 0.13, 0.19),
            (50.0, 0.39, 0.46),
            (100.0, 0.80, 0.88),
        ] {
            let v = seq(tone, 4410);
            let ratio = rms(&v[1764..2205]) / rms(&v[..441]).max(1e-9);
            assert!(
                (lo..hi).contains(&ratio),
                "rain tone {tone} decay ratio {ratio}"
            );
            assert!(v.iter().all(|y| y.is_finite()));
        }
    }

    #[test]
    fn meld_rain_spacing_adaptive_overlap_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        11,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        let peak = |v: &[f64]| v.iter().map(|x| x.abs()).fold(0.0f64, f64::max);
        let max_step = |v: &[f64]| {
            v.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f64, f64::max)
        };

        // Dense rate + long Tone ring: density 40/s and tau 210 ms
        // need ~25 events for 3*tau; the capped 24-event window with
        // sqrt normalization keeps RMS/peak/step far below the old
        // fixed-4 window, which truncated still-ringing droplets.
        let dense_long = seq(100.0, 100.0, 44_100);
        assert!(dense_long.iter().all(|y| y.is_finite()));
        assert!(
            peak(&dense_long) <= 1.25,
            "dense long peak {}",
            peak(&dense_long)
        );
        let r_long = rms(&dense_long);
        assert!((0.20..0.32).contains(&r_long), "dense long rms {r_long}");
        let step_long = max_step(&dense_long);
        assert!(step_long < 0.12, "dense long max step {step_long}");
        assert_eq!(dense_long[0], 0.0);

        // Dense rate + short Tone ring (tau 10 ms) keeps the minimum
        // 4-event window and previous 0.5 scale.
        let dense_short = seq(0.0, 100.0, 44_100);
        let r_short = rms(&dense_short);
        assert!((0.13..0.19).contains(&r_short), "dense short rms {r_short}");
        assert!(
            peak(&dense_short) < 0.6,
            "dense short peak {}",
            peak(&dense_short)
        );
        assert_ne!(dense_long, dense_short);

        // Mid-density long ring uses an intermediate window (6
        // events at density ~8/s) and remains bounded.
        let mid = seq(100.0, 18.0, 44_100);
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 2.0));
        assert_ne!(mid, dense_long);
    }

    #[test]
    fn meld_bubble_density_log_sweep_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        12,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Spread 0: each bubble's sine envelope ends at its spacing.
        // At Density 50 the log sweep spacing is ~183 ms, so the
        // 170-182 ms window sits in the envelope's final fade
        // (RMS ~0.046; the previous linear 15.5/s spacing put that
        // window mid-bubble at RMS ~0.27).
        let mid = seq(50.0, 8820);
        let r_mid = rms(&mid[7497..8026]);
        assert!(r_mid < 0.08, "bubble density50 late-window rms {r_mid}");
        // Density 25 (log spacing ~427 ms) is still near envelope
        // peak in that window; Density 0/100 endpoints are unchanged
        // in spacing (1 s / 33 ms) and remain sounding there.
        let quarter = seq(25.0, 8820);
        let r_quarter = rms(&quarter[7497..8026]);
        assert!(
            r_quarter > 0.25,
            "bubble density25 late-window rms {r_quarter}"
        );
        let fast = seq(100.0, 8820);
        let r_fast = rms(&fast[7497..8026]);
        assert!(r_fast > 0.2, "bubble density100 late-window rms {r_fast}");
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(mid, quarter);
    }

    #[test]
    fn meld_bubble_spread_lifetime_envelope_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        12,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Density ~10/s from m1=68 under the log sweep: the first
        // boundary is at ~99 ms.
        // Measure the final 10% before it, where the old
        // one-spacing envelope had already faded to near zero.
        let pre_boundary = |v: &[f64]| rms(&v[3969..4410]);
        let still = seq(68.0, 0.0, 8820);
        let r_still = pre_boundary(&still);
        assert!(r_still < 0.1, "spread0 pre-boundary rms {r_still}");
        assert_eq!(still[0], 0.0);

        // Square Spread curve: Spread 25/50 lengthen the bubble to
        // 1.0625/1.25 spacings (instead of linear 1.25/1.5), so the
        // pre-boundary RMS lands near 0.12/0.24 rather than the
        // previous linear ~0.24/~0.32.
        let quarter = seq(68.0, 25.0, 8820);
        let r_quarter = pre_boundary(&quarter);
        assert!(
            (0.10..0.14).contains(&r_quarter),
            "spread25 pre-boundary rms {r_quarter}"
        );
        let mid = seq(68.0, 50.0, 8820);
        let r_mid = pre_boundary(&mid);
        assert!(
            (0.22..0.27).contains(&r_mid),
            "spread50 pre-boundary rms {r_mid}"
        );
        let wide = seq(68.0, 100.0, 8820);
        let r_wide = pre_boundary(&wide);
        assert!(
            (0.28..0.42).contains(&r_wide),
            "spread100 pre-boundary rms {r_wide}"
        );
        assert!(wide.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(wide, still);
        assert_ne!(wide, mid);
    }

    #[test]
    fn meld_crackle_rain_bubble_overlap_behaves() {
        let seq = |kind: u8, m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        kind,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Crackle at Intensity 0 is exactly silent.
        let silent = seq(10, 50.0, 0.0, 4410);
        assert!(silent.iter().all(|y| *y == 0.0));
        // At sparse density the pop decay is the capped 8 ms value:
        // a pop at t=0 (density 1) is essentially gone by 60 ms.
        let crackle = seq(10, 0.0, 100.0, 4410);
        assert!(crackle[0].abs() > 0.2, "pop attack {}", crackle[0]);
        assert!(
            crackle[2646..].iter().all(|y| y.abs() < 0.02),
            "pop decayed by 60 ms, max {}",
            crackle[2646..]
                .iter()
                .map(|y| y.abs())
                .fold(0.0f64, f64::max)
        );
        // Rain (density ~8/s from m2=56 under the log Rate sweep,
        // long ring m1=100): the step across an event boundary
        // (t=0.125 s) is no larger than ordinary sample-to-sample
        // steps elsewhere — overlapping droplets ring through
        // instead of click-resetting.
        let rain = seq(11, 100.0, 56.0, 44_100);
        assert!(rain.iter().all(|y| y.is_finite() && y.abs() <= 2.0));
        let boundary = (0.125 * 44_100.0) as usize;
        let step = (rain[boundary] - rain[boundary - 1]).abs();
        let typical = (0.05 * 44_100.0) as usize;
        let step_typical = (rain[typical] - rain[typical - 1]).abs();
        assert!(
            step < 0.35,
            "rain boundary step {step} (typical {step_typical})"
        );
        // Bubble bounded with overlap, and silent-ish at t=0 (all
        // droplet envelopes start at sin(0)=0).
        let bubble = seq(12, 50.0, 50.0, 4410);
        assert!(bubble.iter().all(|y| y.is_finite() && y.abs() <= 2.0));
        assert_eq!(bubble[0], 0.0);
        assert!(bubble[2000..].iter().any(|y| y.abs() > 0.05));
    }

    #[test]
    fn meld_filtered_noise_width_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        20,
                        50.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };

        // At m1=50 the short window is 12 samples. Square Width curve
        // gives long windows 18/24/40/108 samples at Width
        // 0/25/50/100 (endpoints unchanged; midpoint 40 instead of
        // the previous linear 63), reflected in RMS/crossings.
        let cases = [
            (0.0f32, 0.24, 0.27, 400usize, 435usize),
            (25.0, 0.285, 0.315, 330, 355),
            (50.0, 0.32, 0.35, 300, 325),
            (100.0, 0.38, 0.405, 240, 260),
        ];
        for (width, lo, hi, clo, chi) in cases {
            let v = seq(width, 4410);
            let r = rms(&v);
            assert!((lo..hi).contains(&r), "filtered width {width} rms {r}");
            let c = crossings(&v);
            assert!(
                (clo..=chi).contains(&c),
                "filtered width {width} crossings {c}"
            );
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 2.0));
        }
    }

    #[test]
    fn meld_chord_shape_curve_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        21,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let expected = |semis: [f64; 4], n: usize| -> Vec<f64> {
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    semis
                        .iter()
                        .map(|s| {
                            let f = 440.0 * 2f64.powf(*s / 12.0);
                            2.0 * (f * t).fract() - 1.0
                        })
                        .sum::<f64>()
                        * 0.25
                })
                .collect()
        };
        let max_diff = |a: &[f64], b: &[f64]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f64, f64::max)
        };
        // Square shape position: m1=50 -> pos 1.25, lerping shape1
        // [0,3,7,12] to shape2 [0,4,7,11] at 25% gives
        // [0, 3.25, 7, 11.75]; m1=25 -> pos 0.3125 lerps shape0->1.
        let mid = seq(50.0, 4410);
        let d_mid = max_diff(&mid, &expected([0.0, 3.25, 7.0, 11.75], 4410));
        assert!(d_mid < 1e-9, "chord shape50 diff {d_mid}");
        let quarter = seq(25.0, 4410);
        let d_q = max_diff(&quarter, &expected([0.0, 3.6875, 7.0, 12.0], 4410));
        assert!(d_q < 1e-9, "chord shape25 diff {d_q}");
        // Endpoints unchanged: pure shape 0 and shape 5 stacks.
        let start = seq(0.0, 4410);
        assert!(max_diff(&start, &expected([0.0, 4.0, 7.0, 12.0], 4410)) < 1e-9);
        let end = seq(100.0, 4410);
        assert!(max_diff(&end, &expected([0.0, 4.0, 8.0, 12.0], 4410)) < 1e-9);
        assert_ne!(mid, start);
    }

    #[test]
    fn meld_chord_fractional_inversion_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        21,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let expected = |semis: [f64; 4], n: usize| -> Vec<f64> {
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    semis
                        .iter()
                        .map(|s| {
                            let f = 440.0 * 2f64.powf(*s / 12.0);
                            2.0 * (f * t).fract() - 1.0
                        })
                        .sum::<f64>()
                        * 0.25
                })
                .collect()
        };
        let max_diff = |a: &[f64], b: &[f64]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f64, f64::max)
        };
        // Shape 0 rotations: rot0 [0,4,7,12], rot1 [4,7,12,12],
        // rot2 [7,12,12,16]. Fractional inversion sits at the
        // semitone midpoint between adjacent rotations.
        let half0 = seq(12.5, 4410);
        let d0 = max_diff(&half0, &expected([2.0, 5.5, 9.5, 12.0], 4410));
        assert!(d0 < 1e-9, "chord inversion 0.5 diff {d0}");
        let half1 = seq(37.5, 4410);
        let d1 = max_diff(&half1, &expected([5.5, 9.5, 12.0, 14.0], 4410));
        assert!(d1 < 1e-9, "chord inversion 1.5 diff {d1}");
        // Integer anchors are unchanged pure rotations.
        let rot0 = seq(0.0, 4410);
        assert!(max_diff(&rot0, &expected([0.0, 4.0, 7.0, 12.0], 4410)) < 1e-9);
        let rot1 = seq(25.0, 4410);
        assert!(max_diff(&rot1, &expected([4.0, 7.0, 12.0, 12.0], 4410)) < 1e-9);
        assert_ne!(half0, rot0);
        assert_ne!(half0, rot1);
    }

    #[test]
    fn meld_filtered_noise_and_chord_refinements_behave() {
        let seq = |kind: u8, m1: f32, m2: f32, freq: f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        kind,
                        m1,
                        m2,
                        freq,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Filtered Noise at Width 0 is now the narrowest band, not
        // silence (previously long == short gave exactly 0 output).
        let narrow = seq(20, 50.0, 0.0, 440.0, 4410);
        assert!(
            rms(&narrow) > 0.01,
            "filtered noise width0 rms {}",
            rms(&narrow)
        );
        assert!(narrow.iter().all(|y| y.is_finite() && y.abs() <= 8.0));
        // Center tracking: 8 kHz center crosses vastly more than the
        // 100 Hz center over the same span.
        let lo = seq(20, 0.0, 50.0, 440.0, 4410);
        let hi = seq(20, 100.0, 50.0, 440.0, 4410);
        assert!(
            crossings(&hi) > crossings(&lo) * 3,
            "filtered noise hi crossings {} lo {}",
            crossings(&hi),
            crossings(&lo)
        );
        // 100 Hz endpoint reachable: short window is 110 samples at
        // 44.1 kHz (clamp 128), giving RMS ~0.164 / ~65 crossings
        // over 100 ms vs the old clamped-64 ~0.192 / ~94.
        let r_lo = rms(&lo);
        assert!((0.15..0.18).contains(&r_lo), "filtered noise lo rms {r_lo}");
        let c_lo = crossings(&lo);
        assert!(
            (55..75).contains(&c_lo),
            "filtered noise lo crossings {c_lo}"
        );
        // Chord inversion rotation: rot 4 (m2=100) transposes the whole
        // chord up an octave — identical (within float tolerance) to
        // root position played at double frequency. Rot 1 differs.
        let rot4 = seq(21, 0.0, 100.0, 440.0, 4410);
        let root_oct = seq(21, 0.0, 0.0, 880.0, 4410);
        let max_diff = rot4
            .iter()
            .zip(root_oct.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "chord rot4 vs octave max diff {max_diff}");
        let rot1 = seq(21, 0.0, 25.0, 440.0, 4410);
        let rot0 = seq(21, 0.0, 0.0, 440.0, 4410);
        assert_ne!(rot1, rot0);
        assert!(rot1.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Shape crossfade under the square curve: m1=50 sits at
        // pos 1.25 (between shapes 1 and 2) and differs from the
        // m1=40/60 neighbors; stays bounded.
        let blend_mid = seq(21, 50.0, 0.0, 440.0, 4410);
        let shape2 = seq(21, 40.0, 0.0, 440.0, 4410);
        let shape3 = seq(21, 60.0, 0.0, 440.0, 4410);
        assert_ne!(blend_mid, shape2);
        assert_ne!(blend_mid, shape3);
        assert!(blend_mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Endpoint m1=100 is exactly the pure shape-5 saw stack.
        let shape5 = seq(21, 100.0, 0.0, 440.0, 4410);
        let expect5: Vec<f64> = (0..4410)
            .map(|i| {
                let t = i as f64 / 44_100.0;
                [0i32, 4, 8, 12]
                    .iter()
                    .map(|s| {
                        let f = 440.0 * 2f64.powf(*s as f64 / 12.0);
                        2.0 * (f * t).fract() - 1.0
                    })
                    .sum::<f64>()
                    * 0.25
            })
            .collect();
        let max_diff5 = shape5
            .iter()
            .zip(expect5.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff5 < 1e-9, "shape5 endpoint max diff {max_diff5}");
    }

    #[test]
    fn meld_noise_loop_and_shapes_refinements_behave() {
        let seq = |kind: u8, m1: f32, m2: f32, freq: f64, sr: f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| meld_osc(kind, m1, m2, freq, i as f64 / sr, 69, sr, 0.0, &mut state))
                .collect()
        };
        // Noise Loop grains advance at the pitch ratio: freq 880 vs
        // 440 (same seed pitch class) produce different sequences,
        // and the render rate now matters (sr is no longer hard-coded).
        let g440 = seq(4, 0.0, 50.0, 440.0, 44_100.0, 4410);
        let g880 = seq(4, 0.0, 50.0, 880.0, 44_100.0, 4410);
        assert_ne!(g440, g880);
        let g22050 = seq(4, 0.0, 50.0, 440.0, 22_050.0, 2205);
        let g44100 = seq(4, 0.0, 50.0, 440.0, 44_100.0, 2205);
        assert_ne!(g22050, g44100);
        assert!(g440.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Fade endpoints: m1=0 pure grain loop, m1=100 raw per-sample
        // noise — both bounded, different buffers.
        let raw = seq(4, 100.0, 50.0, 440.0, 44_100.0, 4410);
        assert_ne!(raw, g440);
        assert!(raw.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Noisy Shapes at full Rough stays bounded by 1 (normalized);
        // at Rough 0 + Shape sine it is a plain sine.
        let noisy = seq(14, 50.0, 100.0, 440.0, 44_100.0, 4410);
        assert!(noisy.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        let clean = seq(14, 0.0, 0.0, 440.0, 44_100.0, 4410);
        let max_diff = clean
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "noisy-shapes clean identity {max_diff}");
        // Dual Basic Shapes at Detune 0: both copies identical, so the
        // average is exactly the single Basic sine at Shape 0.
        // Detune is bipolar around unison: knob 50 = 0 cents.
        let dual_flat = seq(13, 0.0, 50.0, 440.0, 44_100.0, 4410);
        let sine_seq: Vec<f64> = (0..4410)
            .map(|i| (TAU * 440.0 * i as f64 / 44_100.0).sin())
            .collect();
        let dual_max_diff = dual_flat
            .iter()
            .zip(sine_seq.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(dual_max_diff < 1e-9, "dual flat max diff {dual_max_diff}");
        let dual_detuned = seq(13, 0.0, 100.0, 440.0, 44_100.0, 4410);
        assert_ne!(dual_detuned, dual_flat);
        // -50 cents (knob 0) beats the other way: differs from both
        // unison and +50 cents, still bounded.
        let dual_neg = seq(13, 0.0, 0.0, 440.0, 44_100.0, 4410);
        assert_ne!(dual_neg, dual_flat);
        assert_ne!(dual_neg, dual_detuned);
        assert!(dual_neg.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_bitgrunge_fractional_mult_blend_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        9,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let frac_pos =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };
        let one = seq(25.0, 44_100);
        let two = seq(50.0, 44_100);
        // Mult 37.5 = 1.5 subs: the second sub enters at half
        // amplitude instead of rounding straight to two full subs.
        // Positive duty stays at the fundamental-dominated ~0.5
        // (two full subs gave ~0.352), and quantization stays on
        // the 8-step grid of the one-full-sub floor.
        let mid = seq(37.5, 44_100);
        assert_ne!(mid, one);
        assert_ne!(mid, two);
        let p_mid = frac_pos(&mid);
        assert!(
            (0.48..0.52).contains(&p_mid),
            "bitgrunge mult37.5 positive duty {p_mid}"
        );
        assert!(
            mid.iter()
                .all(|y| (y * 8.0 - (y * 8.0).round()).abs() < 1e-9),
            "bitgrunge mult37.5 stays on eighth steps"
        );
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Integer anchors still differ from each other as before.
        assert_ne!(one, two);
    }

    #[test]
    fn meld_bitgrunge_depth_derived_sub_pulses_behave() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        9,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let frac = |v: &[f64], pred: &dyn Fn(f64) -> bool| -> f64 {
            v.iter().filter(|y| pred(**y)).count() as f64 / v.len() as f64
        };

        // Mult 0: only the fundamental sounds, still at the previous
        // exact 50% square (m1=0 -> f0 = 0.25*440 = 110 Hz).
        let plain = seq(0.0, 0.0, 44_100);
        let expected: Vec<f64> = (0..44_100)
            .map(|i| {
                if (110.0 * i as f64 / 44_100.0).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        assert_eq!(plain, expected);

        // Mult 25: one sub-octave whose pulse narrows to 42.5%.
        // With weights 1 / 0.5 and 8 quantization steps, the segment
        // where the fundamental is negative while the sub is still
        // positive renders at -3/8 for ~17.5% of the time (a fixed
        // 50% sub pulse would hold that segment for 25% instead);
        // the opposite discord segment renders at +3/8 for 25%.
        let one_sub = seq(0.0, 25.0, 44_100);
        let neg_mid = frac(&one_sub, &|y| (y + 0.375).abs() < 1e-9);
        let pos_mid = frac(&one_sub, &|y| (y - 0.375).abs() < 1e-9);
        assert!(
            (0.15..0.20).contains(&neg_mid),
            "one-sub -3/8 frac {neg_mid}"
        );
        assert!(
            (0.23..0.27).contains(&pos_mid),
            "one-sub +3/8 frac {pos_mid}"
        );

        // Full Mult: deeper subs narrow further (deepest 20%); the
        // summed/quantized output stays bounded and differs.
        let full = seq(0.0, 100.0, 44_100);
        assert!(full.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(full, one_sub);
        assert_ne!(full, plain);
    }

    #[test]
    fn meld_bitgrunge_and_shepard_refinements_behave() {
        let seq = |kind: u8, m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        kind,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Bitgrunge Mult 0 = plain square at f0. The Freq sweep is
        // logarithmic (-2..+2 octaves): m1=50 lands on 1x440, while
        // the endpoints remain 0.25x/4x as before.
        let plain = seq(9, 50.0, 0.0, 4410);
        let square_seq: Vec<f64> = (0..4410)
            .map(|i| {
                if (440.0 * i as f64 / 44_100.0).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        assert_eq!(plain, square_seq);
        let high = seq(9, 100.0, 0.0, 4410);
        let high_expected: Vec<f64> = (0..4410)
            .map(|i| {
                if (1760.0 * i as f64 / 44_100.0).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        assert_eq!(high, high_expected);
        // Full Mult adds sub-octaves: low-frequency energy (256-sample
        // moving average) is far stronger than the fundamental alone.
        let grunge = seq(9, 50.0, 100.0, 4410);
        let smooth_rms = |v: &[f64]| -> f64 {
            // 1024-sample moving average rejects the 440 Hz fundamental
            // while the deepest sub-octave (f0/16 ~ 27.5 Hz) survives.
            let smoothed: Vec<f64> = v
                .windows(1024)
                .map(|w| w.iter().sum::<f64>() / w.len() as f64)
                .collect();
            rms(&smoothed)
        };
        assert!(
            smooth_rms(&grunge) > smooth_rms(&plain) * 1.5,
            "grunge low energy {} plain {}",
            smooth_rms(&grunge),
            smooth_rms(&plain)
        );
        assert!(grunge.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Bit-crush quantization: full Mult (subs=4, steps=1) leaves
        // only ternary {-1, 0, 1} outputs; default Mult (subs=2,
        // steps=4) leaves quarter-step outputs.
        let levels: std::collections::HashSet<i64> =
            grunge.iter().map(|y| y.round() as i64).collect();
        assert!(
            levels.len() <= 3 && levels.iter().all(|v| (-1..=1).contains(v)),
            "ternary levels {levels:?}"
        );
        let mid = seq(9, 50.0, 50.0, 4410);
        assert!(mid
            .iter()
            .all(|y| (y * 4.0 - (y * 4.0).round()).abs() < 1e-9));
        // Shepard: bounded and normalized at both span extremes,
        // static at Rate 50 (early/late RMS match), span changes the
        // render.
        let shep_lo = seq(8, 50.0, 0.0, 44_100);
        let shep_hi = seq(8, 50.0, 100.0, 44_100);
        assert_ne!(shep_lo, shep_hi);
        for v in [&shep_lo, &shep_hi] {
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        }
        let e_early = rms(&shep_hi[..11_025]);
        let e_late = rms(&shep_hi[33_075..]);
        assert!(
            (e_late - e_early).abs() < e_early * 0.25,
            "shepard static {e_early} {e_late}"
        );
        // Rising (m1=100) still sounds and stays bounded over 2 s
        // (several bell wraps).
        let rising = seq(8, 100.0, 50.0, 88_200);
        assert!(rising.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert!(rms(&rising) > 0.1);
    }

    #[test]
    fn meld_svf_high_cutoff_stays_finite() {
        // Regression: Chamberlin SVF at the default 12 kHz cutoff
        // violated f² + 2fr < 4 (f=1.51, r=0.6) and blew up to NaN.
        // The stability clamp must keep every SVF-family type finite
        // at high cutoffs while still sounding.
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |ftype: f32, cutoff: f32, macro2: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "N", 8.0).unwrap();
            set.add_note(
                clip,
                Note {
                    pitch: 69,
                    start: 0.0,
                    duration: 1.0,
                    velocity: 127,
                },
            )
            .unwrap();
            let mut state = default_state("meld").unwrap();
            state.values[9] = -35.0;
            state.values[18] = 100.0;
            state.values[33] = ftype;
            state.values[35] = 0.0; // LP morph stop so the note passes
            state.values[10] = cutoff;
            state.values[101] = macro2;
            set.add_device(track, state).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        for ftype in [1.0f32, 9.0] {
            for cutoff in [12_000.0f32, 18_000.0] {
                for macro2 in [0.0f32, 50.0, 100.0] {
                    let m = build(ftype, cutoff, macro2);
                    assert!(
                        m.left.iter().all(|x| x.is_finite()),
                        "type {ftype} cutoff {cutoff} macro2 {macro2} finite"
                    );
                    // SVF in LP mode passes the note; OSR is a band-pass
                    // far below cutoff here, so only non-silence is asserted.
                    let min_peak = if ftype == 1.0 { 0.01 } else { 0.001 };
                    assert!(
                        m.peak() > min_peak,
                        "type {ftype} cutoff {cutoff} macro2 {macro2} sounds, peak {}",
                        m.peak()
                    );
                    assert!(m.peak() < 2.0, "type {ftype} cutoff {cutoff} bounded");
                }
            }
        }
        // Helper: clamp bound satisfies f² + 2fr <= 3.6 (with margin)
        // and leaves low coefficients untouched.
        assert!((meld_svf_stable_f(0.5, 0.6) - 0.5).abs() < 1e-6);
        let clamped = meld_svf_stable_f(1.51, 0.6);
        assert!(clamped * clamped + 2.0 * clamped * 0.6 <= 3.61);
        assert!(meld_svf_stable_f(1.8, 0.02) <= 1.8);
    }

    #[test]
    fn audio_rack_note_round_robin_cycles_in_render() {
        use ableton_devices::default_state;
        use ableton_model::{Note, TrackKind};
        let build = |trigger: f32| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_clip(track, "Notes", 4.0).unwrap();
            for start in [0.0f64, 0.25, 0.5, 0.75] {
                set.add_note(
                    clip,
                    Note {
                        pitch: 69,
                        start,
                        duration: 0.2,
                        velocity: 127,
                    },
                )
                .unwrap();
            }
            let mut rack = default_state("rack").unwrap();
            rack.values[1] = 1.0;
            rack.values[3] = trigger;
            for gain in [-20.0f32, 0.0] {
                let mut u = default_state("utility").unwrap();
                u.values[0] = gain;
                rack.chain.push(u);
            }
            set.add_device(track, rack).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        // Note-triggered: segments between note onsets alternate the
        // -20 dB and 0 dB utilities.
        let noted = build(1.0);
        let n0 = rms(&noted, 0.05, 0.2);
        let n1 = rms(&noted, 0.3, 0.45);
        let n2 = rms(&noted, 0.55, 0.7);
        assert!(n1 > n0 * 3.0, "note seg1 loud {n1} vs seg0 {n0}");
        assert!(n2 < n1 * 0.34, "note seg2 quiet {n2} vs {n1}");
        // Time-sliced (trigger off): first half-second is device 0.
        let sliced = build(0.0);
        assert_ne!(sliced.left, noted.left);
        assert!(rms(&sliced, 0.3, 0.45) < n0 * 1.5);
    }

    #[test]
    fn audio_rack_note_round_robin_cycles_step_clip_onsets() {
        use ableton_devices::default_state;
        use ableton_model::{Step, TrackKind};
        let build = |first_chance: f64| {
            let mut set = LiveSet::new();
            let track = set.add_track(TrackKind::Midi);
            let clip = set.add_step_clip(track, "Seq", 8).unwrap();
            for step_index in 0..8usize {
                set.set_step(
                    clip,
                    step_index,
                    Step {
                        pitch: Some(36),
                        velocity: 127,
                        gate: 0.9,
                        repeat: 1,
                        chance: if step_index == 0 { first_chance } else { 1.0 },
                        shift_beats: 0.0,
                    },
                )
                .unwrap();
            }
            let mut rack = default_state("rack").unwrap();
            rack.values[1] = 1.0;
            rack.values[3] = 1.0;
            for gain in [-20.0f32, 0.0] {
                let mut u = default_state("utility").unwrap();
                u.values[0] = gain;
                rack.chain.push(u);
            }
            set.add_device(track, rack).unwrap();
            render_set(&set, 1.0, 44_100)
        };
        let rms = |m: &Mixdown, from: f64, to: f64| -> f32 {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            let s: f32 = m.left[a..b].iter().map(|x| x * x).sum();
            (s / (b - a) as f32).sqrt()
        };
        // Steps are 125 ms at 120 BPM. Segments between step onsets
        // alternate the -20 dB and 0 dB utilities.
        let on = build(1.0);
        let s0 = rms(&on, 0.04, 0.08);
        let s1 = rms(&on, 0.165, 0.205);
        let s2 = rms(&on, 0.29, 0.33);
        assert!(s1 > s0 * 3.0, "step seg1 loud {s1} seg0 {s0}");
        assert!(s2 < s1 * 0.34, "step seg2 quiet {s2} seg1 {s1}");
        // Chance-muted first step emits no onset and consumes no
        // voice: step 1 is on the quiet device, step 2 on the loud one.
        let muted = build(0.0);
        let m1 = rms(&muted, 0.165, 0.205);
        let m2 = rms(&muted, 0.29, 0.33);
        assert!(
            m2 > m1 * 3.0,
            "muted-first step2 loud {m2} step1 quiet {m1}"
        );
    }

    #[test]
    fn meld_square_5th_pitch_morph_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        7,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Amt 0 = plain 50% pulse square at the root frequency.
        let root = seq(0.0, 50.0, 4410);
        let expect: Vec<f64> = (0..4410)
            .map(|i| {
                if (440.0 * i as f64 / 44_100.0).fract() < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        assert_eq!(root, expect);
        // Amt 100 = pure fifth above (1.5x crossings), Amt 50 sits
        // halfway in pitch at sqrt(1.5)x (~1.2247x crossings) — a
        // continuous log pitch morph, no beating pair.
        let fifth = seq(100.0, 50.0, 4410);
        let mid = seq(50.0, 50.0, 4410);
        let (c0, c50, c100) = (crossings(&root), crossings(&mid), crossings(&fifth));
        assert!(c100 > c0 * 14 / 10, "fifth crossings {c100} root {c0}");
        assert!(
            c50 > c0 * 11 / 10 && c50 < c100,
            "mid crossings {c50} root {c0} fifth {c100}"
        );
        // One-second midpoint count separates geometric pitch
        // (1.5^0.5 = 538.9 Hz, ~538 crossings) from the previous
        // linear-frequency midpoint (550 Hz, ~549 crossings).
        let mid_long = crossings(&seq(50.0, 50.0, 44_100));
        assert!(
            (535..542).contains(&mid_long),
            "geometric mid crossings {mid_long}"
        );
        // Width endpoints: m2=0 pins duty near 5% positive, m2=25
        // derives ~16.3% and m2=75 ~83.8% under the quadratic ease,
        // and m2=100 pins duty near 95% positive over a long span.
        let narrow = seq(0.0, 0.0, 44_100);
        let pos_frac = narrow.iter().filter(|y| **y > 0.0).count() as f64 / narrow.len() as f64;
        assert!((0.04..0.06).contains(&pos_frac), "narrow duty {pos_frac}");
        let quarter = seq(0.0, 25.0, 44_100);
        let pos_frac_q = quarter.iter().filter(|y| **y > 0.0).count() as f64 / quarter.len() as f64;
        assert!(
            (0.15..0.18).contains(&pos_frac_q),
            "quarter duty {pos_frac_q}"
        );
        let three_quarter = seq(0.0, 75.0, 44_100);
        let pos_frac_tq =
            three_quarter.iter().filter(|y| **y > 0.0).count() as f64 / three_quarter.len() as f64;
        assert!(
            (0.82..0.85).contains(&pos_frac_tq),
            "three-quarter duty {pos_frac_tq}"
        );
        let wide = seq(0.0, 100.0, 44_100);
        let pos_frac_w = wide.iter().filter(|y| **y > 0.0).count() as f64 / wide.len() as f64;
        assert!((0.94..0.96).contains(&pos_frac_w), "wide duty {pos_frac_w}");
    }

    #[test]
    fn meld_noisy_shapes_morph_pulse_derivation_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        14,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };

        // Sine morph endpoint: the derived pulse is irrelevant and
        // Rough 0 remains the plain sine.
        let sine = seq(0.0, 0.0, 4_410);
        let sine_err = sine
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(sine_err < 1e-9, "noisy sine endpoint error {sine_err}");

        // Square morph endpoint at Rough 0: exact square at the
        // morph-derived 20% pulse duty.
        let square = seq(100.0, 0.0, 44_100);
        assert!(square.iter().all(|y| y.abs() == 1.0));
        let d_square = duty(&square);
        assert!(
            (0.17..0.23).contains(&d_square),
            "noisy square duty {d_square}"
        );
        // Effective-morph pulse: knob 90 (shaped 0.81) gives pulse
        // ~0.303 instead of the raw-morph ~0.257, visible in duty.
        let mid_high = seq(90.0, 0.0, 44_100);
        let d_mid_high = duty(&mid_high);
        assert!(
            (0.28..0.32).contains(&d_mid_high),
            "noisy shaped-morph duty {d_mid_high}"
        );

        // Rough still adds bounded noise at the square endpoint and
        // changes the render; intermediate morphs stay bounded.
        let rough_square = seq(100.0, 100.0, 44_100);
        assert!(rough_square.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(rough_square, square);
        let mid = seq(50.0, 50.0, 4_410);
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(mid, sine);
    }

    #[test]
    fn meld_noisy_shapes_rough_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        14,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Sine shape isolates the noise: output = (sin + noise*rough)
        // / (1+rough), so subtracting sin/(1+rough) leaves the noise
        // component with RMS ~0.408 * rough/(1+rough) (2-sample
        // averaged uniform hash noise). Square curve: Rough 25/50
        // -> rough 0.03125/0.125 (residual ~0.012/~0.045; linear
        // rough gave ~0.045/~0.082).
        for (rough_knob, lo, hi) in [(25.0f32, 0.010, 0.015), (50.0, 0.038, 0.053)] {
            let amt = rough_knob as f64 / 100.0;
            let rough = amt * amt * 0.5;
            let v = seq(rough_knob, 4410);
            let residual: Vec<f64> = v
                .iter()
                .enumerate()
                .map(|(i, y)| y - (TAU * 440.0 * i as f64 / 44_100.0).sin() / (1.0 + rough))
                .collect();
            let r = rms(&residual);
            assert!(
                (lo..hi).contains(&r),
                "noisy rough {rough_knob} residual rms {r}"
            );
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        }
        // Endpoint Rough 100 unchanged: residual matches the
        // previous rough=0.5 normalization.
        let full = seq(100.0, 4410);
        let residual_full: Vec<f64> = full
            .iter()
            .enumerate()
            .map(|(i, y)| y - (TAU * 440.0 * i as f64 / 44_100.0).sin() / 1.5)
            .collect();
        let r_full = rms(&residual_full);
        assert!(
            (0.12..0.15).contains(&r_full),
            "noisy rough100 residual rms {r_full}"
        );
    }

    #[test]
    fn meld_noisy_shapes_smoothing_behaves() {
        let mut state = 0.0f64;
        let seq: Vec<f64> = (0..4410)
            .map(|i| {
                meld_osc(
                    14,
                    0.0,
                    100.0,
                    440.0,
                    i as f64 / 44_100.0,
                    69,
                    44_100.0,
                    0.0,
                    &mut state,
                )
            })
            .collect();
        // Bounded by the normalization.
        assert!(seq.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Isolate the noise component (sine shape at Rough 100:
        // wave contribution is sin/1.5) and measure its smoothness:
        // 2-sample averaging roughly halves successive-difference RMS
        // vs raw white hash noise (~0.27 expected unsmoothed here).
        let noise_comp: Vec<f64> = seq
            .iter()
            .enumerate()
            .map(|(i, y)| y - (TAU * 440.0 * i as f64 / 44_100.0).sin() / 1.5)
            .collect();
        let diff_rms = (noise_comp
            .windows(2)
            .map(|w| (w[1] - w[0]).powi(2))
            .sum::<f64>()
            / (noise_comp.len() - 1) as f64)
            .sqrt();
        assert!(
            (0.05..0.2).contains(&diff_rms),
            "smoothed noise diff rms {diff_rms}"
        );
        // Rough 0 is still a plain sine (smoothing term vanishes).
        let mut state2 = 0.0f64;
        let clean: Vec<f64> = (0..4410)
            .map(|i| {
                meld_osc(
                    14,
                    0.0,
                    0.0,
                    440.0,
                    i as f64 / 44_100.0,
                    69,
                    44_100.0,
                    0.0,
                    &mut state2,
                )
            })
            .collect();
        let max_diff = clean
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "rough0 identity {max_diff}");
    }

    #[test]
    fn meld_swarm_wobble_follows_engine_lfo() {
        // Swarm wobble now tracks the engine LFO1 value passed in:
        // with Amount (m1) 0 the LFO input is ignored (identical
        // buffers), with Amount on, a 2 Hz LFO wobble changes the
        // render vs a constant LFO value, and stays bounded.
        let seq = |m1: f32, lfo: &dyn Fn(f64) -> f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    meld_osc(3, m1, 50.0, 440.0, t, 69, 44_100.0, lfo(t), &mut state)
                })
                .collect()
        };
        let wobbling = seq(100.0, &|t| (TAU * 2.0 * t).sin(), 4410);
        let still = seq(100.0, &|_| 0.0, 4410);
        assert_ne!(wobbling, still);
        assert!(wobbling.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        let flat_a = seq(0.0, &|t| (TAU * 2.0 * t).sin(), 4410);
        let flat_b = seq(0.0, &|_| 0.0, 4410);
        assert_eq!(flat_a, flat_b);
        // Constant nonzero LFO value shifts the whole swarm sharp:
        // differs from wobbling and from still.
        let shifted = seq(100.0, &|_| 1.0, 4410);
        assert_ne!(shifted, still);
        assert_ne!(shifted, wobbling);
    }

    #[test]
    fn meld_shepard_lfo_rate_coupling_curve_behaves() {
        let seq = |m1: f32, lfo: f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        8,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        lfo,
                        &mut state,
                    )
                })
                .collect()
        };
        let voice_amp = |v: &[f64], k: i32| -> f64 {
            let f = 440.0 * 2f64.powi(k);
            let s: f64 = v
                .iter()
                .enumerate()
                .map(|(i, y)| y * (TAU * f * i as f64 / 44_100.0).sin())
                .sum();
            (2.0 * s / v.len() as f64).abs()
        };
        // First 50 ms at Rate 75, LFO=+1, Octaves=1: time travel is
        // negligible (speed +0.5), so the bell sits near the LFO
        // offset. Signed-square coupling gives factor 1.25 (center
        // ~+0.25, sigma ~0.81: voice+1/voice0 ~0.69); the previous
        // linear factor 1.5 centered it at +0.5 (ratio ~1.0).
        let driven = seq(75.0, 1.0, 2205);
        let r = voice_amp(&driven, 1) / voice_amp(&driven, 0).max(1e-9);
        assert!(
            (0.62..0.76).contains(&r),
            "shepard lfo coupling75 ratio {r}"
        );
        assert!(driven.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Anchors unchanged: Rate 50 still couples at factor 1
        // (center ~0 at LFO +1, voice+1 clearly below voice0), and
        // Rate 0 ignores the LFO entirely.
        let at50 = seq(50.0, 1.0, 2205);
        let r50 = voice_amp(&at50, 1) / voice_amp(&at50, 0).max(1e-9);
        assert!(r50 < 0.45, "shepard lfo coupling50 ratio {r50}");
        let fall_a = seq(0.0, 1.0, 4410);
        let fall_b = seq(0.0, 0.0, 4410);
        assert_eq!(fall_a, fall_b);
    }

    #[test]
    fn meld_shepard_lfo_driven_bell_behaves() {
        let seq = |m1: f32, m2: f32, lfo: &dyn Fn(f64) -> f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    meld_osc(8, m1, m2, 440.0, t, 69, 44_100.0, lfo(t), &mut state)
                })
                .collect()
        };
        // At Rate 50 with a zero LFO value the bell is static (the
        // pre-LFO behavior): identical to the pre-change formula is
        // not asserted, but early/late RMS stay close.
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        let still = seq(50.0, 100.0, &|_| 0.0, 44_100);
        let e = rms(&still[..11_025]);
        let l = rms(&still[33_075..]);
        assert!((l - e).abs() < e * 0.25, "static shepard {e} {l}");
        // A 0.5 Hz LFO at Rate 50 now moves the bell: differs from
        // static, still bounded/normalized.
        let driven = seq(50.0, 100.0, &|t| (TAU * 0.5 * t).sin(), 44_100);
        assert_ne!(driven, still);
        assert!(driven.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // At Rate 0 the LFO term vanishes (depth 0): driven == falling
        // base travel regardless of LFO input.
        let fall_a = seq(0.0, 50.0, &|t| (TAU * 0.5 * t).sin(), 4410);
        let fall_b = seq(0.0, 50.0, &|_| 0.0, 4410);
        assert_eq!(fall_a, fall_b);
        // Rising (Rate 100) with LFO differs from LFO-zero rising.
        let rising = seq(100.0, 50.0, &|t| (TAU * 0.5 * t).sin(), 4410);
        let rising_still = seq(100.0, 50.0, &|_| 0.0, 4410);
        assert_ne!(rising, rising_still);
    }

    #[test]
    fn meld_swarm_weight_shaping_behaves() {
        // Measure per-voice amplitudes by correlating the rendered
        // 1 s swarm against sines at each voice frequency. With
        // Amount 0 (no wobble) and spacing ~25c (m2=71 under the
        // square spacing curve), the edge voice (k=+3) should sit
        // at ~0.68 of the center voice under the Gaussian taper
        // with square sigma growth (sigma ~85c at 25c spacing),
        // instead of the previous linear-sigma ~0.79.
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        3,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let voice_amp = |v: &[f64], cents: f64| -> f64 {
            let f = 440.0 * 2f64.powf(cents / 1200.0);
            let s: f64 = v
                .iter()
                .enumerate()
                .map(|(i, y)| y * (TAU * f * i as f64 / 44_100.0).sin())
                .sum();
            (2.0 * s / v.len() as f64).abs()
        };
        let at25 = seq(71.0, 44_100);
        let ratio25 = voice_amp(&at25, 75.6) / voice_amp(&at25, 0.0).max(1e-9);
        assert!(
            (0.62..0.72).contains(&ratio25),
            "swarm edge ratio at 25c spacing {ratio25}"
        );
        // Square spacing curve: m2=50 now gives 12.5c spacing, so
        // the edge voice sits 37.5c out at ~0.85 of center (square
        // sigma ~66c) instead of 75c out.
        let at125 = seq(50.0, 176_400);
        let ratio125 = voice_amp(&at125, 37.5) / voice_amp(&at125, 0.0).max(1e-9);
        assert!(
            (0.84..0.96).contains(&ratio125),
            "swarm edge ratio at 12.5c spacing {ratio125}"
        );
        // At spacing 50c (m2=100) the edge voice (k=+3, 150c out)
        // tapers further to ~0.64.
        let at50 = seq(100.0, 44_100);
        let ratio50 = voice_amp(&at50, 150.0) / voice_amp(&at50, 0.0).max(1e-9);
        assert!(
            (0.53..0.76).contains(&ratio50),
            "swarm edge ratio at 50c spacing {ratio50}"
        );
        // Center voice dominates in both cases.
        assert!(voice_amp(&at25, 0.0) > voice_amp(&at25, 75.0));
        assert!(voice_amp(&at50, 0.0) > voice_amp(&at50, 150.0));
    }

    #[test]
    fn meld_noise_loop_amount_curve_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        4,
                        m1,
                        50.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // Endpoints are the pure components: Amount 0 = grain loop,
        // Amount 100 = raw per-sample noise. Intermediate amounts
        // must be the square-curve blend of those exact buffers.
        let grains = seq(0.0, 4410);
        let raw = seq(100.0, 4410);
        for (amt, fade) in [(25.0f32, 0.0625f64), (50.0, 0.25)] {
            let v = seq(amt, 4410);
            let max_diff = v
                .iter()
                .zip(grains.iter().zip(raw.iter()))
                .map(|(y, (g, r))| (y - (g * (1.0 - fade) + r * fade)).abs())
                .fold(0.0f64, f64::max);
            assert!(
                max_diff < 1e-12,
                "noise loop amount {amt} square blend diff {max_diff}"
            );
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        }
        // The old linear midpoint blend (50% raw) is clearly different.
        let mid = seq(50.0, 4410);
        let lin_diff = mid
            .iter()
            .zip(grains.iter().zip(raw.iter()))
            .map(|(y, (g, r))| (y - (g * 0.5 + r * 0.5)).abs())
            .fold(0.0f64, f64::max);
        assert!(
            lin_diff > 0.05,
            "noise loop linear midpoint diff {lin_diff}"
        );
    }

    #[test]
    fn meld_noise_loop_rate_log_sweep_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        4,
                        0.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        // At ratio 1 every rate renders grain 0 identically until
        // its hop (grain_len - fade), where the crossfade to grain 1
        // begins. Log sweep hops (sr=44100): m2=0 -> 16537,
        // m2=25 -> ~7396, m2=50 -> ~3308, m2=100 -> ~662 samples.
        // The previous linear sweep put the m2=50 hop at 1272.
        let slow = seq(0.0, 4410);
        let quarter = seq(25.0, 4410);
        assert_eq!(quarter, slow, "log rate 25 still in grain 0 at 100 ms");
        let mid = seq(50.0, 4410);
        assert_eq!(
            mid[..3307],
            slow[..3307],
            "log rate 50 diverges only after its 3308-sample hop"
        );
        assert_ne!(
            mid[4000..4410],
            slow[4000..4410],
            "log rate 50 crossfades to grain 1 after the hop"
        );
        let fast = seq(100.0, 4410);
        assert_eq!(
            fast[..661],
            slow[..661],
            "rate 100 diverges only after its ~662-sample hop"
        );
        assert_ne!(fast[1000..2205], slow[1000..2205]);
        assert!(fast.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_noise_loop_grain_crossfade_behaves() {
        let mut state = 0.0f64;
        let seq: Vec<f64> = (0..4410)
            .map(|i| {
                meld_osc(
                    4,
                    0.0,
                    50.0,
                    440.0,
                    i as f64 / 44_100.0,
                    69,
                    44_100.0,
                    0.0,
                    &mut state,
                )
            })
            .collect();
        // Grain content is bounded (4-sample averaged hash noise).
        assert!(seq.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // No click at the first fragment boundary (hop = 3308 samples
        // at the log-swept 10 grains/s for m2=50, ratio 1): steps
        // around it stay within the smoothed-content step bound
        // instead of jumping hash values.
        let boundary = 3308usize;
        for idx in (boundary - 2)..=(boundary + 2) {
            let step = (seq[idx] - seq[idx - 1]).abs();
            assert!(step < 0.65, "boundary step at {idx}: {step}");
        }
        // Content is still noise-like later in the buffer (grains
        // advance and change), not a frozen DC value.
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        assert!(rms(&seq[3000..]) > 0.1);
    }

    #[test]
    fn meld_shepard_rate_curve_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        8,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let voice_amp = |v: &[f64], k: i32| -> f64 {
            let f = 440.0 * 2f64.powi(k);
            let s: f64 = v
                .iter()
                .enumerate()
                .map(|(i, y)| y * (TAU * f * i as f64 / 44_100.0).sin())
                .sum();
            (2.0 * s / v.len() as f64).abs()
        };
        // Octaves=1 (sigma 0.5, initial center -1). In the
        // 0.45-0.55 s window the rising center has moved by
        // 0.5*speed octaves: Rate 75 signed-square speed +0.5 puts
        // it near -0.75 (voice0/voice-1 ~0.37; the previous linear
        // speed +1 centered it at -0.5 for a ratio of ~1), while
        // Rate 100 keeps speed +2 (center ~0, ratio ~7.2).
        let rising75 = seq(75.0, 44_100);
        let w75 = &rising75[19_845..24_255];
        let r75 = voice_amp(w75, 0) / voice_amp(w75, -1).max(1e-9);
        assert!(r75 < 0.55, "shepard rate75 voice ratio {r75}");
        let rising100 = seq(100.0, 44_100);
        let w100 = &rising100[19_845..24_255];
        let r100 = voice_amp(w100, 0) / voice_amp(w100, -1).max(1e-9);
        assert!(r100 > 4.0, "shepard rate100 voice ratio {r100}");
        // Static center stays at voice -1.
        let still = seq(50.0, 44_100);
        let w_still = &still[19_845..24_255];
        let r_still = voice_amp(w_still, 0) / voice_amp(w_still, -1).max(1e-9);
        assert!(r_still < 0.25, "shepard rate50 voice ratio {r_still}");
        assert!(rising75.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_shepard_octaves_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        8,
                        50.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let voice_amp = |v: &[f64], k: i32| -> f64 {
            let f = 440.0 * 2f64.powi(k);
            let s: f64 = v
                .iter()
                .enumerate()
                .map(|(i, y)| y * (TAU * f * i as f64 / 44_100.0).sin())
                .sum();
            (2.0 * s / v.len() as f64).abs()
        };
        // Static bell (Rate 50, LFO 0) centers at -octaves with
        // sigma = octaves/2. Square curve: m2=50 -> 2 octaves
        // (sigma 1, center voice -2), so voice -1 sits at
        // exp(-0.5) ~0.607 of center; the previous linear 3-octave
        // midpoint put voice -1 at ~0.41 of its center voice -3.
        let mid = seq(50.0, 44_100);
        let r_mid = voice_amp(&mid, -1) / voice_amp(&mid, -2).max(1e-9);
        assert!(
            (0.52..0.69).contains(&r_mid),
            "shepard octaves50 ratio {r_mid}"
        );
        // m2=71 -> ~3.02 octaves (sigma ~1.51, center near voice
        // -3), so voice -2 sits at ~0.80 of center.
        let at71 = seq(71.0, 44_100);
        let r71 = voice_amp(&at71, -2) / voice_amp(&at71, -3).max(1e-9);
        assert!((0.72..0.88).contains(&r71), "shepard octaves71 ratio {r71}");
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(mid, at71);
    }

    #[test]
    fn meld_shepard_bell_width_behaves() {
        // Measure voice amplitudes by correlation at each octave
        // component (static bell at Rate 50, LFO 0: center = -octaves).
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        8,
                        50.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let voice_amp = |v: &[f64], k: i32| -> f64 {
            let f = 440.0 * 2f64.powi(k);
            let s: f64 = v
                .iter()
                .enumerate()
                .map(|(i, y)| y * (TAU * f * i as f64 / 44_100.0).sin())
                .sum();
            (2.0 * s / v.len() as f64).abs()
        };
        // Octaves=1 (m2=0, sigma=0.5, center=-1): voice -2 sits at
        // exp(-2)=0.135 of the center voice -1 (fixed sigma=1 gave 0.61).
        let narrow = seq(0.0, 44_100);
        let r_narrow = voice_amp(&narrow, -2) / voice_amp(&narrow, -1).max(1e-9);
        assert!(
            (0.05..0.3).contains(&r_narrow),
            "shepard narrow bell ratio {r_narrow}"
        );
        // Octaves=5 (m2=100, sigma=2.5, center=-5): voice -3 sits at
        // exp(-0.32)=0.73 of the center voice -5 (fixed sigma=1: 0.135).
        let wide = seq(100.0, 44_100);
        let r_wide = voice_amp(&wide, -3) / voice_amp(&wide, -5).max(1e-9);
        assert!(
            (0.55..0.9).contains(&r_wide),
            "shepard wide bell ratio {r_wide}"
        );
        assert!(narrow.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert!(wide.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_chip_tone_quantization_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        5,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };
        // Tone 33: quadratic ease gives shaped 0.218, raw width
        // ~0.246 quantizes to 4/16 = 0.25 (linear Tone gave 6/16).
        let d33 = duty(&seq(33.0, 100.0, 44_100));
        assert!((0.23..0.27).contains(&d33), "chip tone33 duty {d33}");
        // Tone 75: shaped 0.875, raw width ~0.838 quantizes to
        // 13/16 = 0.8125 (linear Tone gave 12/16 = 0.75).
        let d75 = duty(&seq(75.0, 100.0, 44_100));
        assert!((0.79..0.84).contains(&d75), "chip tone75 duty {d75}");
        // Tone 50 stays exactly 50%.
        let d50 = duty(&seq(50.0, 100.0, 44_100));
        assert!((0.48..0.52).contains(&d50), "chip tone50 duty {d50}");
        // Endpoints land on the nearest timer steps (1/16 and 15/16).
        let d0 = duty(&seq(0.0, 100.0, 44_100));
        assert!((0.04..0.09).contains(&d0), "chip tone0 duty {d0}");
        let d100 = duty(&seq(100.0, 100.0, 44_100));
        assert!((0.91..0.96).contains(&d100), "chip tone100 duty {d100}");
        // Rate crush still collapses crossings at Rate 0.
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!(crossings(&seq(50.0, 0.0, 4410)) < crossings(&seq(50.0, 100.0, 4410)) / 4);
    }

    #[test]
    fn meld_sub_morph_curve_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        2,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let expected = |amt: f64, n: usize| -> Vec<f64> {
            let morph = amt * amt;
            let width = (0.5 - 0.3 * morph * morph).clamp(0.05, 0.95);
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    let square = if (440.0 * t).fract() < width {
                        1.0
                    } else {
                        -1.0
                    };
                    (TAU * 440.0 * t).sin() * (1.0 - morph) + square * morph
                })
                .collect()
        };
        let max_diff = |a: &[f64], b: &[f64]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f64, f64::max)
        };
        // Square morph curve: knob 25/50 land at effective morph
        // 0.0625/0.25 (not the previous linear 0.25/0.5), with the
        // pulse width derived from the effective morph.
        for (knob, amt) in [(25.0f32, 0.25f64), (50.0, 0.5)] {
            let v = seq(knob, 4410);
            let d = max_diff(&v, &expected(amt, 4410));
            assert!(d < 1e-12, "sub morph curve knob {knob} diff {d}");
            assert!(v.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        }
        // Endpoints unchanged: knob 0 is plain sine, knob 100 is the
        // previous full-morph pulse square.
        let flat = seq(0.0, 4410);
        assert!(max_diff(&flat, &expected(0.0, 4410)) < 1e-12);
        let full = seq(100.0, 4410);
        assert!(max_diff(&full, &expected(1.0, 4410)) < 1e-12);
        assert_ne!(seq(50.0, 4410), flat);
    }

    #[test]
    fn meld_sub_morph_pulse_derivation_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        2,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };
        // Full morph (m1=100, sub 0): pure pulse square at the derived
        // 20% duty (previously fixed 50%).
        let full = seq(100.0, 0.0, 44_100);
        let d = duty(&full);
        assert!((0.17..0.23).contains(&d), "sub full-morph duty {d}");
        assert!(full.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Morph 0: square term vanishes, plain sine regardless of the
        // derived width.
        let sine_part = seq(0.0, 0.0, 4410);
        let max_diff = sine_part
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(max_diff < 1e-9, "sub morph0 identity {max_diff}");
        // Mid morph duty sits between the sine-crossing mean and the
        // full-pulse duty in output sign terms: just assert it
        // differs from both endpoints' duty and stays bounded.
        let mid = seq(50.0, 0.0, 44_100);
        assert!(mid.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(mid, full);
    }

    #[test]
    fn meld_swarm_amount_curve_behaves() {
        // Spacing 0 + constant LFO +1: the whole stack is unison, so
        // crossings over 4 s measure the wobble depth directly
        // (base depth 12.5c at spacing 0 before the Amount curve).
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        3,
                        m1,
                        0.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        1.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let n = 176_400; // 4 s
        let base = crossings(&seq(0.0, n));
        assert!(
            (1758..1762).contains(&base),
            "swarm amount0 crossings {base}"
        );
        // Square curve: Amt 25 -> 0.78125c (~1761 crossings; linear
        // depth 3.125c gave ~1764), Amt 50 -> 3.125c (~1764; linear
        // 6.25c gave ~1767).
        let c25 = crossings(&seq(25.0, n));
        assert!(
            (1760..1762).contains(&c25),
            "swarm amount25 crossings {c25}"
        );
        let c50 = crossings(&seq(50.0, n));
        assert!(
            (1763..1765).contains(&c50),
            "swarm amount50 crossings {c50}"
        );
        // Amt 100 endpoint unchanged at full 12.5c depth (~1773).
        let c100 = crossings(&seq(100.0, n));
        assert!(
            (1771..1775).contains(&c100),
            "swarm amount100 crossings {c100}"
        );
        assert!(c100 > c50 && c50 > c25 && c25 >= base);
    }

    #[test]
    fn meld_swarm_wobble_depth_spacing_curve_behaves() {
        let seq = |m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        3,
                        100.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        1.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Quadratic depth coupling: spacing ~25c (m2=71) depth is
        // ~15.7c, giving ~1776 crossings over 4 s (previous linear
        // coupling depth ~18.8c gave ~1779). Endpoints unchanged:
        // spacing 0 depth 12.5c (~1773), spacing 50 depth 25c.
        let mid = crossings(&seq(71.0, 176_400));
        assert!(
            (1774..1778).contains(&mid),
            "swarm depth-curve crossings {mid}"
        );
        let wide = crossings(&seq(100.0, 176_400));
        assert!(
            wide > mid + 8,
            "swarm depth-curve wide crossings {wide} mid {mid}"
        );
        assert!(seq(71.0, 4410)
            .iter()
            .all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_swarm_wobble_spacing_coupling_behaves() {
        // Constant LFO +1 shifts every voice sharp by the wobble depth;
        // at spacing 0 the stack is unison, so crossings measure the
        // shift directly over 1 s (440 Hz base).
        let seq = |m2: f32, lfo: f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        3,
                        100.0,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        lfo,
                        &mut state,
                    )
                })
                .collect()
        };
        let crossings = |v: &[f64]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        let base = crossings(&seq(0.0, 0.0, 44_100));
        // Spacing 0: depth 12.5c -> +0.72% rate -> ~3 extra crossings/s.
        let shifted0 = crossings(&seq(0.0, 1.0, 44_100));
        assert!(
            shifted0 >= base + 2,
            "spacing0 wobble crossings {shifted0} base {base}"
        );
        // Spacing 50 (m2=100): depth 25c -> +1.45% -> ~6 extra, more
        // than at spacing 0 (the coupling).
        let shifted50 = crossings(&seq(100.0, 1.0, 44_100));
        let base50 = crossings(&seq(100.0, 0.0, 44_100));
        assert!(
            shifted50 - base50 > shifted0 - base,
            "coupled delta50 {} delta0 {}",
            shifted50 - base50,
            shifted0 - base
        );
        // Amount 0 still ignores the LFO entirely.
        let mut state = 0.0f64;
        let a: Vec<f64> = (0..4410)
            .map(|i| {
                meld_osc(
                    3,
                    0.0,
                    100.0,
                    440.0,
                    i as f64 / 44_100.0,
                    69,
                    44_100.0,
                    1.0,
                    &mut state,
                )
            })
            .collect();
        let mut state = 0.0f64;
        let b: Vec<f64> = (0..4410)
            .map(|i| {
                meld_osc(
                    3,
                    0.0,
                    100.0,
                    440.0,
                    i as f64 / 44_100.0,
                    69,
                    44_100.0,
                    0.0,
                    &mut state,
                )
            })
            .collect();
        assert_eq!(a, b);
        assert!(a.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
    }

    #[test]
    fn meld_shepard_bell_width_follows_lfo_depth() {
        let seq = |lfo: &dyn Fn(f64) -> f64, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    meld_osc(8, 50.0, 0.0, 440.0, t, 69, 44_100.0, lfo(t), &mut state)
                })
                .collect()
        };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        let still = seq(&|_| 0.0, 44_100);
        let driven = seq(&|t| (TAU * 0.5 * t).sin(), 44_100);
        assert_ne!(driven, still);
        assert!(driven.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Around t=0.5 s the LFO peaks (|lfo|=1): the bell widens
        // (sigma x1.5) and centers at 0, spreading energy across more
        // voices — normalized RMS there drops vs the tight static bell.
        let w_still = rms(&still[19_845..24_255]);
        let w_driven = rms(&driven[19_845..24_255]);
        assert!(
            w_driven < w_still * 0.85,
            "driven window rms {w_driven} still {w_still}"
        );
        // LFO 0 identity: width factor is exactly 1 (static bell from
        // the Octaves-width revision is preserved).
        let still2 = seq(&|_| 0.0, 4410);
        assert_eq!(still2, still[..4410].to_vec());
    }

    #[test]
    fn meld_basic_wave_shape_curve_behaves() {
        let seq = |m1: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        0,
                        m1,
                        50.0,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let expected = |morph: f64, n: usize| -> Vec<f64> {
            let shaped = morph * morph;
            (0..n)
                .map(|i| {
                    let t = i as f64 / 44_100.0;
                    let fr = (440.0 * t).fract();
                    let tri = 2.0 * (2.0 * fr - 1.0).abs() - 1.0;
                    let saw = 2.0 * fr - 1.0;
                    let square = if fr < 0.5 { 1.0 } else { -1.0 };
                    let waves = [(TAU * 440.0 * t).sin(), tri, saw, square];
                    let pos = (shaped * 3.0).min(3.0);
                    let idx = (pos.floor() as usize).min(2);
                    let f = pos - idx as f64;
                    waves[idx] * (1.0 - f) + waves[idx + 1] * f
                })
                .collect()
        };
        let max_diff = |a: &[f64], b: &[f64]| -> f64 {
            a.iter()
                .zip(b.iter())
                .map(|(x, y)| (x - y).abs())
                .fold(0.0f64, f64::max)
        };
        // Square curve: knob 25/50 land at pos 0.1875/0.75 in the
        // sine->triangle segment (previously linear pos 0.75/1.5).
        for (knob, morph) in [(25.0f32, 0.25f64), (50.0, 0.5)] {
            let v = seq(knob, 4410);
            let d = max_diff(&v, &expected(morph, 4410));
            assert!(d < 1e-12, "basic shape curve knob {knob} diff {d}");
        }
        // Endpoints unchanged: pure sine at 0, pure square at 100
        // (pulse 50 in this helper).
        assert!(max_diff(&seq(0.0, 4410), &expected(0.0, 4410)) < 1e-12);
        assert!(max_diff(&seq(100.0, 4410), &expected(1.0, 4410)) < 1e-12);
        assert_ne!(seq(50.0, 4410), seq(25.0, 4410));
    }

    #[test]
    fn meld_basic_shapes_pulse_at_morph_extremes_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        0,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };

        // Sine morph extreme: Tone cannot affect the pure sine
        // endpoint, so all Tone settings render the same waveform.
        let sine0 = seq(0.0, 0.0, 4_410);
        let sine50 = seq(0.0, 50.0, 4_410);
        let sine100 = seq(0.0, 100.0, 4_410);
        assert_eq!(sine0, sine50);
        assert_eq!(sine50, sine100);
        let sine_err = sine50
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(sine_err < 1e-12, "basic sine endpoint error {sine_err}");

        // Square morph extreme: the exact endpoint exposes the
        // Tone-derived 5%..95% pulse range directly, with the
        // quadratic-ease Tone curve (25 -> ~16.3% instead of linear
        // ~27.5%; center preserved).
        for (tone, lo, hi) in [
            (0.0, 0.04, 0.06),
            (25.0, 0.15, 0.18),
            (50.0, 0.48, 0.52),
            (100.0, 0.94, 0.96),
        ] {
            let square = seq(100.0, tone, 44_100);
            assert!(
                square.iter().all(|y| y.abs() == 1.0),
                "basic square endpoint must be exact at tone {tone}"
            );
            let d = duty(&square);
            assert!((lo..hi).contains(&d), "basic square tone {tone} duty {d}");
        }
    }

    #[test]
    fn meld_square_sync_duty_derivation_behaves() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        6,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };
        // Endpoint identity (both multipliers snap 0.5): osc1 duty
        // derivation gives width 0.5 exactly — the previous synced
        // squares are identical, so the output has no zero samples.
        assert_eq!(meld_sync_mult(0.0), 0.5);
        let endpoint = seq(0.0, 0.0, 44_100);
        assert!(endpoint.iter().all(|y| y.abs() == 1.0));
        let d_end = duty(&endpoint);
        assert!((0.48..0.52).contains(&d_end), "endpoint sync duty {d_end}");
        // Equal multipliers (both snap 1.5): osc1 duty narrows to
        // 0.44 while osc2 stays at 0.5, so both-positive overlap —
        // the summed output's positive duty — is 0.44.
        assert_eq!(meld_sync_mult(50.0), 1.5);
        let equal = seq(50.0, 50.0, 44_100);
        let d_eq = duty(&equal);
        assert!((0.42..0.46).contains(&d_eq), "equal sync duty {d_eq}");
        // Highest equal multipliers (both snap 4): osc1 duty narrows
        // to 0.29 and both-positive overlap follows it.
        assert_eq!(meld_sync_mult(100.0), 4.0);
        let high = seq(100.0, 100.0, 44_100);
        let d_high = duty(&high);
        assert!((0.27..0.31).contains(&d_high), "high sync duty {d_high}");
        // Ratio 2 (m1=25 snaps 1.0, m2=67 snaps 2.0): osc2 duty
        // narrows to 0.25, so the summed output is positive only
        // ~12.5% of the time (both squares positive overlap).
        assert_eq!(meld_sync_mult(25.0), 1.0);
        assert_eq!(meld_sync_mult(67.0), 2.0);
        let ratio2 = seq(25.0, 67.0, 44_100);
        let d2 = duty(&ratio2);
        assert!((0.08..0.17).contains(&d2), "ratio2 sync duty {d2}");
        // Ratio 0.5 (m1=67 snaps 2.0, m2=25 snaps 1.0): osc2 never
        // leaves its first half-cycle within a master cycle, so the
        // summed output is {0, 1} (DC-shifted sync). Its positive
        // duty now follows osc1's derived 0.41 width at mult 2.0.
        let sub = seq(67.0, 25.0, 4410);
        assert!(sub.iter().all(|y| *y == 0.0 || *y == 1.0));
        let d_sub = duty(&sub);
        assert!((0.39..0.43).contains(&d_sub), "sub sync duty {d_sub}");
    }

    #[test]
    fn meld_dual_main_morph_and_copy_detune_pulses_behave() {
        let seq = |m1: f32, m2: f32, n: usize| -> Vec<f64> {
            let mut state = 0.0f64;
            (0..n)
                .map(|i| {
                    meld_osc(
                        13,
                        m1,
                        m2,
                        440.0,
                        i as f64 / 44_100.0,
                        69,
                        44_100.0,
                        0.0,
                        &mut state,
                    )
                })
                .collect()
        };
        let duty =
            |v: &[f64]| -> f64 { v.iter().filter(|y| **y > 0.0).count() as f64 / v.len() as f64 };
        let rms = |v: &[f64]| -> f64 {
            (v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64).sqrt()
        };
        // Square morph at unison (m2=50): main pulse is morph-derived
        // 20% and the copy pulse caps to the same 20%; with identical
        // phase the total positive duty is ~20%.
        let uni = seq(100.0, 50.0, 44_100);
        let d_uni = duty(&uni);
        assert!((0.17..0.23).contains(&d_uni), "dual unison duty {d_uni}");
        // Main pulse follows the effective squared morph: at knob
        // 90 (shaped 0.81) main pulse is ~0.303 (raw-morph formula
        // gave 0.257), so unison positive duty lands near 0.30.
        let mid_high = seq(90.0, 50.0, 44_100);
        let d_mid_high = duty(&mid_high);
        assert!(
            (0.28..0.32).contains(&d_mid_high),
            "dual shaped-morph duty {d_mid_high}"
        );
        // Copy pulse is capped by the same effective-morph pulse: at
        // knob 90 unison both voices now share pulse ~0.303, so the
        // identical voices render at full single-voice RMS (~0.29)
        // instead of the previous discord-diluted ~0.18.
        let r_mid_high = rms(&mid_high);
        assert!(
            (0.25..0.33).contains(&r_mid_high),
            "dual shaped-morph rms {r_mid_high}"
        );
        // Full detune (m2=100, +50c): main pulse remains morph-derived
        // 20% and copy pulse narrows to 20% by detune, so both-positive
        // overlap over drifting phases drops to ~4% (0.2 x 0.2).
        let det = seq(100.0, 100.0, 44_100);
        let d_det = duty(&det);
        assert!((0.025..0.06).contains(&d_det), "dual detuned duty {d_det}");
        assert_ne!(det, uni);
        assert!(det.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        // Negative full detune (m2=0) narrows identically (magnitude).
        let neg = seq(100.0, 0.0, 44_100);
        let d_neg = duty(&neg);
        assert!((0.025..0.06).contains(&d_neg), "dual neg duty {d_neg}");
        // Sine morph endpoint: main pulse is irrelevant; unison remains
        // a plain sine and full detune stays bounded/distinct.
        let sine_uni = seq(0.0, 50.0, 4_410);
        let sine_err = sine_uni
            .iter()
            .enumerate()
            .map(|(i, y)| (y - (TAU * 440.0 * i as f64 / 44_100.0).sin()).abs())
            .fold(0.0f64, f64::max);
        assert!(sine_err < 1e-9, "dual sine endpoint error {sine_err}");
        let sine_det = seq(0.0, 100.0, 4_410);
        assert!(sine_det.iter().all(|y| y.is_finite() && y.abs() <= 1.0));
        assert_ne!(sine_det, sine_uni);
    }

    #[test]
    fn a_send_feeds_the_return_track() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 1.0).unwrap();
        set.add_note(
            clip,
            ableton_model::Note {
                pitch: 60,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        let ret = set.add_track(TrackKind::Return);
        set.add_device(ret, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        let dry = render_set(&set, 0.5, 44_100).peak();
        set.set_send(track, 0, 1.0).unwrap();
        let wet = render_set(&set, 0.5, 44_100).peak();
        assert!(wet > dry * 1.5, "dry {dry}, wet {wet}");
        set.set_track_flag(ret, ableton_model::TrackFlag::Mute, true)
            .unwrap();
        let muted = render_set(&set, 0.5, 44_100).peak();
        assert!((muted - dry).abs() < 1e-6, "dry {dry}, muted {muted}");
    }

    #[test]
    fn send_automation_lane_is_rendered() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 1.0).unwrap();
        set.add_note(
            clip,
            ableton_model::Note {
                pitch: 60,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        let ret = set.add_track(TrackKind::Return);
        set.add_device(ret, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        let peak = |m: &Mixdown, from: f64, to: f64| {
            let a = (from * 44_100.0) as usize;
            let b = (to * 44_100.0) as usize;
            m.left[a..b.min(m.left.len())]
                .iter()
                .fold(0.0f32, |x, y| x.max(y.abs()))
        };
        // Static send 0 + captured lane ramping 0 -> 1 by 0.25 s:
        // early window is dry-only, late window carries the return.
        set.add_automation_point(track, "send:0", 0.0, 0.0).unwrap();
        set.add_automation_point(track, "send:0", 0.25, 1.0)
            .unwrap();
        set.set_send(track, 0, 0.0).unwrap(); // create the send slot
        let automated = render_set(&set, 0.5, 44_100);
        assert!(
            peak(&automated, 0.35, 0.45) > peak(&automated, 0.02, 0.06) * 1.4,
            "automated late {} early {}",
            peak(&automated, 0.35, 0.45),
            peak(&automated, 0.02, 0.06)
        );
        // A constant-zero lane overrides a static send of 1.
        let mut set2 = LiveSet::new();
        let track2 = set2.add_track(TrackKind::Midi);
        let clip2 = set2.add_clip(track2, "Hook", 1.0).unwrap();
        set2.add_note(
            clip2,
            ableton_model::Note {
                pitch: 60,
                start: 0.0,
                duration: 0.5,
                velocity: 127,
            },
        )
        .unwrap();
        let ret2 = set2.add_track(TrackKind::Return);
        set2.add_device(ret2, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        set2.set_send(track2, 0, 1.0).unwrap();
        let wet = render_set(&set2, 0.5, 44_100).peak();
        set2.add_automation_point(track2, "send:0", 0.0, 0.0)
            .unwrap();
        let zeroed = render_set(&set2, 0.5, 44_100).peak();
        assert!(zeroed < wet * 0.75, "zeroed lane peak {zeroed} wet {wet}");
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
    fn an_empty_clip_renders_silence() {
        let mut set = LiveSet::new();
        let id = set.state().tracks[0].id;
        set.add_clip(id, "Test", 1.0).unwrap();
        let track = &set.state().tracks[0];
        let mix = render_track(track, 100, SAMPLE_RATE, 120.0);
        assert_eq!(mix.frames(), 100);
        assert_eq!(mix.peak(), 0.0);
        assert_eq!(set.state().tracks[0].kind, TrackKind::Audio);
    }

    fn write_tone_fixture(name: &str, seconds: f64) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(name);
        let (mix, _) = render_tone(
            440.0,
            (seconds * SAMPLE_RATE as f64) as usize,
            SAMPLE_RATE,
            0.5,
            BLOCK,
        );
        write_wav(&path, &mix).unwrap();
        path
    }

    #[test]
    fn a_clip_with_a_wav_source_renders_that_source() {
        let path = write_tone_fixture("ableton-clip-source.wav", 0.5);
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let clip = set.add_clip(track, "Tone", 0.5).unwrap();
        set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
            .unwrap();
        let mix = render_set(&set, 0.5, SAMPLE_RATE);
        assert!(mix.peak() > 0.2, "peak {}", mix.peak());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn the_device_chain_changes_the_render() {
        let path = write_tone_fixture("ableton-chain-source.wav", 0.5);
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let clip = set.add_clip(track, "Tone", 0.5).unwrap();
        set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
            .unwrap();
        let dry = render_set(&set, 0.5, SAMPLE_RATE).peak();
        let device = ableton_devices::default_state("utility").unwrap();
        set.add_device(track, device).unwrap();
        set.set_device_param(track, 0, 0, -12.0).unwrap();
        let wet = render_set(&set, 0.5, SAMPLE_RATE).peak();
        assert!(wet < dry * 0.6, "dry {dry} wet {wet}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_clip_start_offsets_the_render() {
        let path = write_tone_fixture("ableton-offset-source.wav", 0.25);
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let clip = set.add_clip(track, "Tone", 0.25).unwrap();
        set.set_clip_source(clip, Some(path.to_string_lossy().to_string()))
            .unwrap();
        set.set_clip_start(clip, 0.5).unwrap();
        let mix = render_set(&set, 1.0, SAMPLE_RATE);
        assert_eq!(mix.left[0], 0.0);
        assert!(mix.peak() > 0.2);
        let _ = std::fs::remove_file(path);
    }
}
