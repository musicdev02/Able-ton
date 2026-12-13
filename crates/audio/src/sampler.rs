//! Sample playback for Simpler and Sampler, built from `docs/live12/devices.md` §1g/§1h.
//!
//! A device whose `source` names a readable WAV plays that file per note: pitched
//! from its root key (C3 = 60 for Simpler), linear interpolation, a start/end
//! region, sustain looping (forward or back-and-forth, with a crossfade), reverse,
//! an ADSR amp envelope that releases after key-up, an optional state-variable
//! filter, a waveshaper (Sampler), key and velocity zones (Sampler), velocity to
//! volume and pan. Simpler adds One-Shot (plays the region to its end; Gate fades
//! out on release) and Slicing (the region split into equal slices, one per note
//! from C1 up). A device without a source keeps its v1 synthetic sound.
//! Parameter indices of v1 keep their meaning.

use crate::analog::{Adsr, Svf};
use crate::Mixdown;

/// Number of parameters in `ableton_devices::SIMPLER_PARAMS`.
pub const SIMPLER_PARAM_COUNT: usize = 22;
/// Number of parameters in `ableton_devices::SAMPLER_PARAMS`.
pub const SAMPLER_PARAM_COUNT: usize = 27;

/// The first note of Simpler's slices (C1), shared with Drum Rack pads.
const FIRST_SLICE_NOTE: u8 = 36;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Classic,
    /// `gate`: a key-up fades the note out over `fade_out` seconds.
    OneShot {
        gate: bool,
        fade_out: f64,
    },
    Slicing {
        slices: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleParams {
    pub mode: Mode,
    /// Region as fractions of the file, `start < end`.
    pub start: f64,
    pub end: f64,
    /// 0 off, 1 forward, 2 back-and-forth.
    pub loop_mode: u8,
    /// Loop bounds as fractions of the region.
    pub loop_start: f64,
    pub loop_end: f64,
    /// Crossfade as a fraction of the loop length.
    pub crossfade: f64,
    pub root: f64,
    /// Transpose plus detune, in semitones.
    pub tune: f64,
    pub reverse: bool,
    pub amp_env: Adsr,
    /// (type 0 LP, 1 HP, 2 BP, 3 notch; cutoff Hz; resonance 0..=1).
    pub filter: Option<(u8, f64, f64)>,
    /// 0 off, 1 soft, 2 hard, 3 sine, 4 4-bit; amount 0..=1.
    pub shaper: (u8, f64),
    pub keys: (u8, u8),
    pub velocities: (u8, u8),
    /// Velocity to volume depth, 0..=1.
    pub vel_amount: f64,
    /// -1..=1.
    pub pan: f64,
    pub gain: f32,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn adsr(value: &impl Fn(usize) -> f32, base: usize) -> Adsr {
    Adsr {
        attack: value(base).clamp(0.0, 20_000.0) as f64 / 1000.0,
        decay: value(base + 1).clamp(1.0, 20_000.0) as f64 / 1000.0,
        sustain: value(base + 2).clamp(0.0, 100.0) as f64 / 100.0,
        release: value(base + 3).clamp(1.0, 20_000.0) as f64 / 1000.0,
    }
}

fn filter(value: &impl Fn(usize) -> f32, base: usize) -> Option<(u8, f64, f64)> {
    (value(base) >= 0.5).then(|| {
        (
            value(base + 1).round().clamp(0.0, 3.0) as u8,
            value(base + 2).clamp(30.0, 18_000.0) as f64,
            value(base + 3).clamp(0.0, 100.0) as f64 / 100.0,
        )
    })
}

fn region(value: &impl Fn(usize) -> f32) -> (f64, f64) {
    let start = value(0).clamp(0.0, 99.0) as f64 / 100.0;
    let end = (value(1).clamp(0.0, 100.0) as f64 / 100.0).max(start + 0.01);
    (start, end.min(1.0))
}

impl SampleParams {
    /// Simpler: 0 Start, 1 End, 2 Volume (v1); 3 Mode, 4 Loop, 5 Loop Length,
    /// 6 Fade, 7 Transpose, 8 Detune, 9..=12 A/D/S/R, 13..=16 filter (On, Type,
    /// Frequency, Resonance), 17 Slices, 18 One-Shot Gate, 19 Fade Out,
    /// 20 Vel > Vol, 21 Pan.
    pub fn simpler(value: impl Fn(usize) -> f32) -> Self {
        let (start, end) = region(&value);
        let mode = match value(3).round() as i32 {
            1 => Mode::OneShot {
                gate: value(18) >= 0.5,
                fade_out: value(19).clamp(0.0, 2000.0) as f64 / 1000.0,
            },
            2 => Mode::Slicing {
                slices: value(17).round().clamp(2.0, 64.0) as usize,
            },
            _ => Mode::Classic,
        };
        let looping = value(4) >= 0.5 && mode == Mode::Classic;
        Self {
            mode,
            start,
            end,
            loop_mode: looping as u8,
            loop_start: 1.0 - value(5).clamp(1.0, 100.0) as f64 / 100.0,
            loop_end: 1.0,
            crossfade: value(6).clamp(0.0, 100.0) as f64 / 100.0,
            root: 60.0,
            tune: value(7).round().clamp(-48.0, 48.0) as f64
                + value(8).clamp(-50.0, 50.0) as f64 / 100.0,
            reverse: false,
            amp_env: adsr(&value, 9),
            filter: filter(&value, 13),
            shaper: (0, 0.0),
            keys: (0, 127),
            velocities: (1, 127),
            vel_amount: value(20).clamp(0.0, 100.0) as f64 / 100.0,
            pan: value(21).clamp(-50.0, 50.0) as f64 / 50.0,
            gain: db_gain(value(2).clamp(-70.0, 24.0)),
        }
    }

    /// Sampler: 0 Start, 1 End, 2 Loop Start, 3 Volume (v1); 4 Sustain Mode,
    /// 5 Loop End, 6 Crossfade, 7 Root Key, 8 Detune, 9 Transpose, 10 Reverse,
    /// 11..=14 A/D/S/R, 15..=18 filter, 19 Shaper Type, 20 Shaper Amount,
    /// 21/22 Key zone, 23/24 Velocity zone, 25 Vol < Vel, 26 Pan.
    pub fn sampler(value: impl Fn(usize) -> f32) -> Self {
        let (start, end) = region(&value);
        let loop_start = value(2).clamp(0.0, 99.0) as f64 / 100.0;
        let low_key = value(21).round().clamp(0.0, 127.0) as u8;
        let low_vel = value(23).round().clamp(1.0, 127.0) as u8;
        Self {
            mode: Mode::Classic,
            start,
            end,
            loop_mode: value(4).round().clamp(0.0, 2.0) as u8,
            loop_start,
            loop_end: (value(5).clamp(1.0, 100.0) as f64 / 100.0).max(loop_start + 0.01),
            crossfade: value(6).clamp(0.0, 100.0) as f64 / 100.0,
            root: value(7).round().clamp(0.0, 127.0) as f64,
            tune: value(9).round().clamp(-48.0, 48.0) as f64
                + value(8).clamp(-50.0, 50.0) as f64 / 100.0,
            reverse: value(10) >= 0.5,
            amp_env: adsr(&value, 11),
            filter: filter(&value, 15),
            shaper: (
                value(19).round().clamp(0.0, 4.0) as u8,
                value(20).clamp(0.0, 100.0) as f64 / 100.0,
            ),
            keys: (
                low_key,
                value(22).round().clamp(low_key as f32, 127.0) as u8,
            ),
            velocities: (
                low_vel,
                value(24).round().clamp(low_vel as f32, 127.0) as u8,
            ),
            vel_amount: value(25).clamp(0.0, 100.0) as f64 / 100.0,
            pan: value(26).clamp(-50.0, 50.0) as f64 / 50.0,
            gain: db_gain(value(3).clamp(-70.0, 24.0)),
        }
    }
}

/// One note to play, times in seconds.
#[derive(Clone, Copy, Debug)]
pub struct NoteEvent {
    pub start: f64,
    pub duration: f64,
    pub pitch: u8,
    pub velocity: u8,
}

fn shape(kind: u8, amount: f64, x: f64) -> f64 {
    if kind == 0 || amount <= 0.0 {
        return x;
    }
    let drive = 1.0 + amount * 9.0;
    let wet = match kind {
        1 => (x * drive).tanh(),
        2 => (x * drive).clamp(-1.0, 1.0),
        3 => (x * drive * std::f64::consts::FRAC_PI_2).sin(),
        _ => {
            let steps = 2f64.powf(4.0 - 3.0 * amount);
            (x * steps).round() / steps
        }
    };
    x + (wet - x) * amount.min(1.0)
}

/// Read the file at fractional frame `pos` (linear interpolation; 0 outside).
fn read(sample: &Mixdown, pos: f64) -> (f64, f64) {
    let n = sample.left.len();
    if pos < 0.0 || n == 0 {
        return (0.0, 0.0);
    }
    let i = pos.floor() as usize;
    if i >= n {
        return (0.0, 0.0);
    }
    let frac = pos - i as f64;
    let j = (i + 1).min(n - 1);
    let lerp = |c: &[f32]| c[i] as f64 + (c[j] as f64 - c[i] as f64) * frac;
    (lerp(&sample.left), lerp(&sample.right))
}

/// Play `notes` from `sample` into `mix` with `gains` (track volume, left/right).
pub fn render(
    params: &SampleParams,
    sample: &Mixdown,
    notes: &[NoteEvent],
    mix: &mut Mixdown,
    gains: [f32; 2],
) {
    let sr = mix.sample_rate as f64;
    let frames = mix.left.len();
    let file_frames = sample.left.len() as f64;
    if file_frames < 2.0 {
        return;
    }
    let (pan_l, pan_r) = (
        (1.0 - params.pan).min(1.0) as f32,
        (1.0 + params.pan).min(1.0) as f32,
    );
    for note in notes {
        let (kl, kh) = params.keys;
        let (vl, vh) = params.velocities;
        if note.pitch < kl || note.pitch > kh || note.velocity < vl || note.velocity > vh {
            continue;
        }
        // Region in file frames and the pitch for this note.
        let (mut a, mut b) = (params.start * file_frames, params.end * file_frames);
        let semis = match params.mode {
            Mode::Slicing { slices } => {
                let Some(k) = note.pitch.checked_sub(FIRST_SLICE_NOTE) else {
                    continue;
                };
                if k as usize >= slices {
                    continue;
                }
                let width = (b - a) / slices as f64;
                a += width * k as f64;
                b = a + width;
                params.tune
            }
            _ => note.pitch as f64 - params.root + params.tune,
        };
        let len = b - a;
        let step = 2f64.powf(semis / 12.0) * sample.sample_rate as f64 / sr;
        let held = (note.duration.max(0.0) * sr).round() as usize;
        let one_shot = !matches!(params.mode, Mode::Classic);
        let (ls, le) = (params.loop_start * len, params.loop_end * len);
        let looping = params.loop_mode > 0 && !one_shot && le - ls >= 2.0;
        let release = (params.amp_env.release * sr).round() as usize;
        let to_end = (len / step).ceil() as usize;
        let length = match (looping, params.mode) {
            (true, _) => held + release,
            (
                false,
                Mode::OneShot {
                    gate: true,
                    fade_out,
                },
            ) => to_end.min(held + (fade_out * sr).round() as usize),
            (false, Mode::Classic) => to_end.min(held + release),
            (false, _) => to_end,
        };
        let vel = note.velocity as f64 / 127.0;
        let amp = params.gain as f64 * (1.0 - params.vel_amount * (1.0 - vel));
        let start = (note.start.max(0.0) * sr).round() as usize;
        let xfade = params.crossfade * (le - ls);
        let mut svf = [Svf::default(); 2];
        for i in 0..length {
            let out = start + i;
            if out >= frames {
                break;
            }
            // Position within the region, wrapped by the sustain loop.
            let mut v = i as f64 * step;
            let mut blend = None;
            if looping && v >= le {
                let span = le - ls;
                let t = v - ls;
                v = if params.loop_mode == 2 {
                    let p = t % (2.0 * span);
                    ls + if p < span { p } else { 2.0 * span - p }
                } else {
                    ls + t % span
                };
                // Forward loops fade the loop's end into the audio before its start.
                if params.loop_mode == 1 && xfade > 0.0 && v > le - xfade {
                    blend = Some(((v - (le - xfade)) / xfade, v - span));
                }
            }
            let at = |v: f64| {
                let pos = if params.reverse { b - v } else { a + v };
                read(sample, pos)
            };
            let (mut l, mut r) = at(v);
            if let Some((w, earlier)) = blend {
                let (el, er) = at(earlier);
                l = l * (1.0 - w) + el * w;
                r = r * (1.0 - w) + er * w;
            }
            let env = match params.mode {
                Mode::Classic => params.amp_env.level(i, held, sr),
                Mode::OneShot { gate, fade_out } => {
                    let fade_in = (i as f64 / (0.002 * sr)).min(1.0);
                    if gate && i >= held {
                        fade_in * (1.0 - (i - held) as f64 / (fade_out * sr).max(1.0)).max(0.0)
                    } else {
                        fade_in
                    }
                }
                Mode::Slicing { .. } => (i as f64 / (0.002 * sr)).min(1.0),
            };
            if let Some((kind, cutoff, reso)) = params.filter {
                let pick = |(lo, band, hi): (f64, f64, f64)| match kind {
                    0 => lo,
                    1 => hi,
                    2 => band,
                    _ => lo + hi,
                };
                l = pick(svf[0].tick(l, cutoff, reso, sr));
                r = pick(svf[1].tick(r, cutoff, reso, sr));
            }
            let (kind, amount) = params.shaper;
            l = shape(kind, amount, l) * env * amp;
            r = shape(kind, amount, r) * env * amp;
            mix.left[out] += l as f32 * pan_l * gains[0];
            mix.right[out] += r as f32 * pan_r * gains[1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44_100;

    fn values(spec: &[f32], over: &[(usize, f32)]) -> Vec<f32> {
        let mut v = spec.to_vec();
        for &(i, x) in over {
            v[i] = x;
        }
        v
    }

    fn simpler_defaults() -> Vec<f32> {
        ableton_devices::SIMPLER_PARAMS
            .iter()
            .map(|p| p.default)
            .collect()
    }

    fn sampler_defaults() -> Vec<f32> {
        ableton_devices::SAMPLER_PARAMS
            .iter()
            .map(|p| p.default)
            .collect()
    }

    /// A 0.5 s mono sine at `hz`.
    fn sine(hz: f64) -> Mixdown {
        let n = SR as usize / 2;
        let s: Vec<f32> = (0..n)
            .map(|i| (std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() as f32 * 0.5)
            .collect();
        Mixdown {
            sample_rate: SR,
            left: s.clone(),
            right: s,
        }
    }

    fn play(p: &SampleParams, sample: &Mixdown, pitch: u8, dur: f64, secs: f64) -> Mixdown {
        let n = (secs * SR as f64) as usize;
        let mut mix = Mixdown {
            sample_rate: SR,
            left: vec![0.0; n],
            right: vec![0.0; n],
        };
        let note = NoteEvent {
            start: 0.0,
            duration: dur,
            pitch,
            velocity: 127,
        };
        render(p, sample, &[note], &mut mix, [1.0, 1.0]);
        mix
    }

    fn crossings(s: &[f32]) -> usize {
        s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    fn last_sound(s: &[f32]) -> usize {
        s.iter().rposition(|x| x.abs() > 1e-4).unwrap_or(0)
    }

    #[test]
    fn the_catalog_tables_match_the_engine() {
        assert_eq!(ableton_devices::SIMPLER_PARAMS.len(), SIMPLER_PARAM_COUNT);
        assert_eq!(ableton_devices::SAMPLER_PARAMS.len(), SAMPLER_PARAM_COUNT);
    }

    #[test]
    fn notes_transpose_from_the_root_key() {
        let p = SampleParams::simpler(|i| simpler_defaults()[i]);
        let src = sine(200.0);
        let root = play(&p, &src, 60, 0.2, 0.2);
        let octave = play(&p, &src, 72, 0.2, 0.2);
        let (a, b) = (crossings(&root.left), crossings(&octave.left));
        assert!((b as f64 / a as f64 - 2.0).abs() < 0.1, "{a} vs {b}");
    }

    #[test]
    fn classic_stops_at_the_region_end_unless_it_loops() {
        let src = sine(200.0);
        // End at 20%: 0.1 s of audio, held for 1 s.
        let plain = SampleParams::simpler(|i| values(&simpler_defaults(), &[(1, 20.0)])[i]);
        let out = play(&plain, &src, 60, 1.0, 1.2);
        assert!(last_sound(&out.left) < (0.11 * SR as f64) as usize);
        let looped =
            SampleParams::simpler(|i| values(&simpler_defaults(), &[(1, 20.0), (4, 1.0)])[i]);
        let out = play(&looped, &src, 60, 1.0, 1.2);
        let end = last_sound(&out.left) as f64 / SR as f64;
        assert!(
            end > 1.0,
            "loop should sustain through the hold, ended {end}"
        );
    }

    #[test]
    fn one_shot_ignores_key_up_and_gate_fades_out() {
        let src = sine(200.0);
        let trigger = SampleParams::simpler(|i| values(&simpler_defaults(), &[(3, 1.0)])[i]);
        let out = play(&trigger, &src, 60, 0.05, 0.6);
        assert!(last_sound(&out.left) > (0.45 * SR as f64) as usize);
        let gate = SampleParams::simpler(|i| {
            values(&simpler_defaults(), &[(3, 1.0), (18, 1.0), (19, 50.0)])[i]
        });
        let out = play(&gate, &src, 60, 0.05, 0.6);
        assert!(last_sound(&out.left) < (0.11 * SR as f64) as usize);
    }

    #[test]
    fn slicing_plays_one_slice_per_note_from_c1() {
        // Four slices of a sample whose slices differ in pitch.
        let mut src = sine(100.0);
        let quarter = src.left.len() / 4;
        let hi = sine(800.0);
        src.left[quarter * 3..].copy_from_slice(&hi.left[quarter * 3..]);
        src.right = src.left.clone();
        let p = SampleParams::simpler(|i| values(&simpler_defaults(), &[(3, 2.0), (17, 4.0)])[i]);
        let first = play(&p, &src, 36, 1.0, 0.5);
        let last = play(&p, &src, 39, 1.0, 0.5);
        assert!(crossings(&last.left) > crossings(&first.left) * 4);
        assert!(last_sound(&first.left) < quarter + 10);
        assert_eq!(last_sound(&play(&p, &src, 40, 1.0, 0.5).left), 0);
    }

    #[test]
    fn sampler_zones_reverse_and_ping_pong() {
        let src = sine(200.0);
        let zoned =
            SampleParams::sampler(|i| values(&sampler_defaults(), &[(21, 60.0), (22, 64.0)])[i]);
        assert!(play(&zoned, &src, 62, 0.1, 0.1).peak() > 0.1);
        assert_eq!(play(&zoned, &src, 70, 0.1, 0.1).peak(), 0.0);
        // Reverse starts from the region's end: a fade-in ramp plays backward.
        let mut ramp = sine(200.0);
        for (i, x) in ramp.left.iter_mut().enumerate() {
            *x = i as f32 / 22_050.0;
        }
        ramp.right = ramp.left.clone();
        let rev = SampleParams::sampler(|i| values(&sampler_defaults(), &[(4, 0.0), (10, 1.0)])[i]);
        let out = play(&rev, &ramp, 60, 0.3, 0.3);
        assert!(out.left[2_000] > out.left[8_000]);
        // Back-and-forth keeps sounding through a long hold.
        let pp = SampleParams::sampler(|i| values(&sampler_defaults(), &[(4, 2.0)])[i]);
        let out = play(&pp, &src, 60, 2.0, 2.0);
        assert!(out.left[(1.9 * SR as f64) as usize..]
            .iter()
            .any(|x| x.abs() > 0.1));
    }

    #[test]
    fn the_filter_and_shaper_change_the_tone() {
        let src = sine(3_000.0);
        let open = SampleParams::sampler(|i| sampler_defaults()[i]);
        let closed = SampleParams::sampler(|i| {
            values(&sampler_defaults(), &[(15, 1.0), (16, 0.0), (17, 200.0)])[i]
        });
        assert!(
            play(&closed, &src, 60, 0.2, 0.2).peak() < play(&open, &src, 60, 0.2, 0.2).peak() * 0.2
        );
        let soft = sine(200.0);
        let hard =
            SampleParams::sampler(|i| values(&sampler_defaults(), &[(19, 2.0), (20, 100.0)])[i]);
        let rough = |m: &Mixdown| m.left.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>();
        assert!(
            rough(&play(&hard, &soft, 60, 0.2, 0.2)) > rough(&play(&open, &soft, 60, 0.2, 0.2))
        );
    }
}
