//! Analog: a subtractive synth voice built from `docs/live12/devices.md` §1c.
//!
//! Two band-limited oscillators (sine, saw, rectangle with width, noise) with
//! octave/semitone/cent tuning, a sub-oscillator or hard sync on oscillator 1,
//! a coloured noise source, two state-variable filters (Filter 2 in series
//! after Filter 1) with resonance, envelope and LFO cutoff modulation and a
//! drive stage, ADSR amp and filter envelopes that release after key-up, one
//! LFO (pitch, cutoff and level), vibrato and a 2- or 4-voice unison stack.
//! Parameter indices 0..=2 keep their v1 meaning (Wave, Detune, Volume).

use std::f64::consts::{PI, TAU};

/// Number of parameters in `ableton_devices::ANALOG_PARAMS`.
pub const PARAM_COUNT: usize = 52;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Osc {
    pub on: bool,
    /// 0 sine, 1 saw, 2 rectangle, 3 white noise.
    pub shape: u8,
    pub level: f32,
    /// Transposition in semitones (octave * 12 + semi) plus cents / 100.
    pub semis: f64,
    /// Rectangle duty cycle, 0.005..=0.5 (0.5 is a square).
    pub duty: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub on: bool,
    /// 0 LP12, 1 LP24, 2 BP12, 3 BP24, 4 notch, 5 HP12, 6 HP24.
    pub kind: u8,
    pub freq: f64,
    pub reso: f64,
    /// Envelope cutoff depth, -1..=1 (1 = +6 octaves at full envelope).
    pub env: f64,
    /// LFO cutoff depth, -1..=1 (1 = ±3 octaves).
    pub lfo: f64,
    /// 0 off, 1..=3 symmetric, 4..=6 asymmetric.
    pub drive: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl Adsr {
    /// Level at frame `i` of a note held for `held` frames.
    pub(crate) fn level(&self, i: usize, held: usize, sr: f64) -> f64 {
        let held_level = |t: f64| {
            let a = self.attack * sr;
            let d = self.decay * sr;
            if t < a {
                t / a.max(1.0)
            } else if t < a + d {
                1.0 - (1.0 - self.sustain) * (t - a) / d.max(1.0)
            } else {
                self.sustain
            }
        };
        if i < held {
            held_level(i as f64)
        } else {
            let from = held_level(held as f64);
            let r = (self.release * sr).max(1.0);
            (from * (1.0 - (i - held) as f64 / r)).max(0.0)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalogParams {
    pub osc: [Osc; 2],
    /// 0 off, 1 sub-oscillator, 2 hard sync (oscillator 1 only).
    pub sub_sync: u8,
    /// Sub level or sync ratio, 0..=1.
    pub sub_sync_amount: f64,
    pub noise_on: bool,
    pub noise_level: f32,
    /// Noise low-pass cutoff in Hz.
    pub noise_color: f64,
    pub filters: [Filter; 2],
    pub filter_env: Adsr,
    pub amp_env: Adsr,
    pub lfo_on: bool,
    /// 0 sine, 1 triangle, 2 rectangle, 3 stepped noise, 4 smooth noise.
    pub lfo_wave: u8,
    pub lfo_rate: f64,
    /// LFO pitch depth in semitones.
    pub lfo_pitch: f64,
    /// LFO level depth, 0..=1.
    pub lfo_level: f64,
    pub unison: usize,
    /// Unison spread in cents (outer voices).
    pub unison_cents: f64,
    /// Vibrato depth in semitones (0 = off) and rate in Hz.
    pub vibrato: f64,
    pub vibrato_rate: f64,
    pub gain: f32,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl AnalogParams {
    /// Build from the device's parameter values; missing values take their defaults.
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let on = |i: usize| value(i) >= 0.5;
        let osc =
            |shape: usize, level: usize, oct: usize, semi: usize, cents: usize, width: usize| Osc {
                on: true,
                shape: value(shape).round().clamp(0.0, 3.0) as u8,
                level: value(level).clamp(0.0, 100.0) / 100.0,
                semis: value(oct).round().clamp(-3.0, 3.0) as f64 * 12.0
                    + value(semi).round().clamp(-12.0, 12.0) as f64
                    + value(cents).clamp(-300.0, 300.0) as f64 / 100.0,
                duty: (value(width).clamp(1.0, 100.0) as f64 / 200.0).max(0.005),
            };
        let mut osc1 = osc(0, 3, 4, 5, 1, 6);
        // v1 Wave: 0 sine, 1 saw, 2 square; noise is the new value 3.
        osc1.on = true;
        let mut osc2 = osc(8, 9, 10, 11, 12, 13);
        osc2.on = on(7);
        let filter = |base: usize| Filter {
            on: on(base),
            kind: value(base + 1).round().clamp(0.0, 6.0) as u8,
            freq: value(base + 2).clamp(30.0, 18_000.0) as f64,
            reso: value(base + 3).clamp(0.0, 100.0) as f64 / 100.0,
            env: value(base + 4).clamp(-100.0, 100.0) as f64 / 100.0,
            lfo: value(base + 5).clamp(-100.0, 100.0) as f64 / 100.0,
            drive: value(base + 6).round().clamp(0.0, 6.0) as u8,
        };
        let adsr = |base: usize| Adsr {
            attack: value(base).clamp(0.0, 20_000.0) as f64 / 1000.0,
            decay: value(base + 1).clamp(1.0, 20_000.0) as f64 / 1000.0,
            sustain: value(base + 2).clamp(0.0, 100.0) as f64 / 100.0,
            release: value(base + 3).clamp(1.0, 20_000.0) as f64 / 1000.0,
        };
        Self {
            osc: [osc1, osc2],
            sub_sync: value(14).round().clamp(0.0, 2.0) as u8,
            sub_sync_amount: value(15).clamp(0.0, 100.0) as f64 / 100.0,
            noise_on: on(16),
            noise_level: value(17).clamp(0.0, 100.0) / 100.0,
            noise_color: 200.0 * 90f64.powf(value(18).clamp(0.0, 100.0) as f64 / 100.0),
            filters: [filter(19), filter(40)],
            filter_env: adsr(26),
            amp_env: adsr(30),
            lfo_on: on(34),
            lfo_wave: value(35).round().clamp(0.0, 4.0) as u8,
            lfo_rate: value(36).clamp(0.01, 30.0) as f64,
            lfo_pitch: value(37).clamp(0.0, 100.0) as f64 / 100.0 * 12.0,
            lfo_level: value(38).clamp(0.0, 100.0) as f64 / 100.0,
            unison: if on(39) {
                if value(47) >= 3.0 {
                    4
                } else {
                    2
                }
            } else {
                1
            },
            unison_cents: value(48).clamp(0.0, 100.0) as f64 / 100.0 * 50.0,
            vibrato: if on(49) {
                value(50).clamp(0.0, 100.0) as f64 / 100.0
            } else {
                0.0
            },
            vibrato_rate: value(51).clamp(0.5, 20.0) as f64,
            gain: db_gain(value(2)),
        }
    }

    /// Frames a note rings past its key-up.
    pub fn release_frames(&self, sr: f64) -> usize {
        (self.amp_env.release * sr).round() as usize
    }
}

/// Topology-preserving state-variable filter (two integrator states).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Svf {
    ic1: f64,
    ic2: f64,
}

impl Svf {
    /// One step; returns (low, band, high).
    pub(crate) fn tick(&mut self, x: f64, cutoff: f64, reso: f64, sr: f64) -> (f64, f64, f64) {
        let g = (PI * cutoff.clamp(20.0, sr * 0.45) / sr).tan();
        let k = 2.0 - 1.96 * reso.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + g * a1 * v3;
        let v2 = self.ic2 + g * v1;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        let high = x - k * v1 - v2;
        (v2, v1, high)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct FilterState {
    stages: [Svf; 2],
}

impl FilterState {
    fn run(&mut self, f: &Filter, x: f64, cutoff: f64, sr: f64) -> f64 {
        let pick = |kind: u8, (l, b, h): (f64, f64, f64)| match kind {
            0 | 1 => l,
            2 | 3 => b,
            4 => l + h,
            _ => h,
        };
        let first = pick(f.kind, self.stages[0].tick(x, cutoff, f.reso, sr));
        let y = if matches!(f.kind, 1 | 3 | 6) {
            pick(f.kind, self.stages[1].tick(first, cutoff, f.reso * 0.5, sr))
        } else {
            first
        };
        drive(f.drive, y)
    }
}

fn drive(kind: u8, x: f64) -> f64 {
    match kind {
        0 => x,
        1..=3 => {
            let g = 1.0 + kind as f64 * 1.5;
            (x * g).tanh() / g.tanh()
        }
        _ => {
            let g = 1.0 + (kind - 3) as f64 * 1.5;
            let bias = 0.2;
            ((x * g + bias).tanh() - bias.tanh()) / g.tanh()
        }
    }
}

/// PolyBLEP residual for a discontinuity at phase 0 with increment `dt`.
fn blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

fn wave(shape: u8, phase: f64, dt: f64, duty: f64, noise: f64) -> f64 {
    match shape {
        0 => (TAU * phase).sin(),
        1 => 2.0 * phase - 1.0 - blep(phase, dt),
        2 => {
            let hi = if phase < duty { 1.0 } else { -1.0 };
            // Centre the pulse so narrow widths do not add DC.
            hi + blep(phase, dt) - blep((phase - duty).rem_euclid(1.0), dt) - (2.0 * duty - 1.0)
        }
        _ => noise,
    }
}

/// Per-note state of one Analog voice.
#[derive(Clone, Debug)]
pub struct AnalogNote {
    phase: [[f64; 4]; 2],
    sub_phase: [f64; 4],
    master_phase: [f64; 4],
    filters: [FilterState; 2],
    noise_lp: f64,
    lfo_phase: f64,
    lfo_hold: [f64; 2],
    rng: u64,
}

impl AnalogNote {
    pub fn new(seed: u64) -> Self {
        Self {
            phase: [[0.0; 4]; 2],
            sub_phase: [0.0; 4],
            master_phase: [0.0; 4],
            filters: [FilterState::default(); 2],
            noise_lp: 0.0,
            lfo_phase: 0.0,
            lfo_hold: [0.0; 2],
            rng: seed | 1,
        }
    }

    fn noise(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    fn lfo(&mut self, p: &AnalogParams, sr: f64) -> f64 {
        let ph = self.lfo_phase;
        let next = ph + p.lfo_rate / sr;
        if next >= 1.0 {
            self.lfo_hold[0] = self.lfo_hold[1];
            self.lfo_hold[1] = self.noise();
        }
        self.lfo_phase = next.fract();
        match p.lfo_wave {
            0 => (TAU * ph).sin(),
            1 => 1.0 - 4.0 * (ph - 0.5).abs(),
            2 => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            3 => self.lfo_hold[1],
            _ => self.lfo_hold[0] + (self.lfo_hold[1] - self.lfo_hold[0]) * ph,
        }
    }

    /// Frame `i` of a note at `freq` Hz held for `held` frames. Includes the amp envelope.
    pub fn sample(&mut self, p: &AnalogParams, freq: f64, i: usize, held: usize, sr: f64) -> f32 {
        let t = i as f64 / sr;
        let lfo = if p.lfo_on { self.lfo(p, sr) } else { 0.0 };
        let vib = p.vibrato * (TAU * p.vibrato_rate * t).sin();
        let pitch_mod = lfo * p.lfo_pitch + vib;
        let voices = p.unison.max(1);
        let mut src = 0.0;
        for v in 0..voices {
            let spread = if voices == 1 {
                0.0
            } else {
                (v as f64 / (voices - 1) as f64 * 2.0 - 1.0) * p.unison_cents / 100.0
            };
            for (o, osc) in p.osc.iter().enumerate() {
                if !osc.on || osc.level <= 0.0 {
                    continue;
                }
                let f = freq * 2f64.powf((osc.semis + pitch_mod + spread) / 12.0);
                let n = if osc.shape == 3 { self.noise() } else { 0.0 };
                if o == 0 && p.sub_sync == 2 {
                    // Hard sync: the audible phase restarts with a master at `f`.
                    let ratio = 1.0 + 3.0 * p.sub_sync_amount;
                    let dt = (f * ratio / sr).min(0.5);
                    let ph = self.phase[o][v];
                    src += wave(osc.shape, ph, dt, osc.duty, n) * osc.level as f64;
                    self.master_phase[v] += f / sr;
                    if self.master_phase[v] >= 1.0 {
                        self.master_phase[v] -= 1.0;
                        self.phase[o][v] = 0.0;
                    } else {
                        self.phase[o][v] = (ph + dt).fract();
                    }
                    continue;
                }
                let dt = (f / sr).min(0.5);
                let ph = self.phase[o][v];
                src += wave(osc.shape, ph, dt, osc.duty, n) * osc.level as f64;
                self.phase[o][v] = (ph + dt).fract();
                if o == 0 && p.sub_sync == 1 && osc.shape != 3 {
                    let sdt = dt * 0.5;
                    let sp = self.sub_phase[v];
                    let sub = if osc.shape == 0 {
                        (TAU * sp).sin()
                    } else {
                        wave(2, sp, sdt, 0.5, 0.0)
                    };
                    src += sub * p.sub_sync_amount * osc.level as f64;
                    self.sub_phase[v] = (sp + sdt).fract();
                }
            }
        }
        src /= (voices as f64).sqrt();
        if p.noise_on && p.noise_level > 0.0 {
            let a = 1.0 - (-TAU * p.noise_color / sr).exp();
            let n = self.noise();
            self.noise_lp += a * (n - self.noise_lp);
            src += self.noise_lp * p.noise_level as f64;
        }
        let fenv = p.filter_env.level(i, held, sr);
        let mut y = src;
        for k in 0..2 {
            let f = p.filters[k];
            if !f.on {
                continue;
            }
            let cutoff = f.freq * 2f64.powf(f.env * fenv * 6.0 + f.lfo * lfo * 3.0);
            y = self.filters[k].run(&f, y, cutoff, sr);
        }
        let level = 1.0 - p.lfo_level * 0.5 * (1.0 - lfo);
        (y * p.amp_env.level(i, held, sr) * level) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(set: &[(usize, f32)]) -> AnalogParams {
        let spec = ableton_devices::ANALOG_PARAMS;
        AnalogParams::from_values(|i| {
            set.iter()
                .find(|(k, _)| *k == i)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| spec.get(i).map(|s| s.default).unwrap_or(0.0))
        })
    }

    fn render(p: &AnalogParams, freq: f64, held: usize) -> Vec<f32> {
        let mut note = AnalogNote::new(7);
        (0..held + p.release_frames(44_100.0))
            .map(|i| note.sample(p, freq, i, held, 44_100.0))
            .collect()
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    }

    /// Mean absolute first difference: a cheap brightness measure.
    fn roughness(x: &[f32]) -> f64 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs() as f64)
            .sum::<f64>()
            / x.len() as f64
    }

    #[test]
    fn the_param_table_matches_the_engine() {
        assert_eq!(ableton_devices::ANALOG_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn a_low_pass_darkens_and_resonance_rings() {
        let open = render(&params(&[]), 220.0, 22_050);
        let closed = render(&params(&[(19, 1.0), (21, 400.0)]), 220.0, 22_050);
        assert!(roughness(&closed) < roughness(&open) * 0.5);
        let reso = render(
            &params(&[(19, 1.0), (21, 400.0), (22, 95.0)]),
            220.0,
            22_050,
        );
        assert!(rms(&reso) > rms(&closed));
    }

    #[test]
    fn the_filter_envelope_opens_the_cutoff_then_closes() {
        let p = params(&[(19, 1.0), (21, 200.0), (23, 100.0), (27, 200.0), (28, 0.0)]);
        let out = render(&p, 110.0, 44_100);
        assert!(roughness(&out[500..3000]) > 2.0 * roughness(&out[30_000..40_000]));
    }

    #[test]
    fn the_amp_release_rings_after_key_up_and_ends_silent() {
        let p = params(&[(33, 300.0)]);
        let out = render(&p, 220.0, 11_025);
        let tail = &out[11_025 + 2_000..11_025 + 6_000];
        assert!(rms(tail) > 0.05, "release tail {}", rms(tail));
        assert!(out.last().unwrap().abs() < 1e-3);
    }

    #[test]
    fn osc2_an_octave_up_and_sub_add_energy_and_unison_beats() {
        let base = render(&params(&[(0, 0.0)]), 220.0, 22_050);
        let both = render(
            &params(&[(0, 0.0), (7, 1.0), (8, 0.0), (10, 1.0)]),
            220.0,
            22_050,
        );
        assert!(rms(&both) > rms(&base) * 1.2);
        let sub = render(&params(&[(0, 1.0), (14, 1.0), (15, 100.0)]), 220.0, 22_050);
        let saw = render(&params(&[(0, 1.0)]), 220.0, 22_050);
        assert!(rms(&sub) > rms(&saw));
        // Unison: detuned copies beat, so short-window RMS varies more over time.
        let uni = render(&params(&[(0, 0.0), (39, 1.0), (48, 100.0)]), 220.0, 44_100);
        let windows = |x: &[f32]| -> f64 {
            let r: Vec<f64> = x.chunks(2205).map(rms).collect();
            r.iter().cloned().fold(0.0, f64::max) - r.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(windows(&uni[..44_100]) > windows(&base[..22_050]) + 0.05);
    }

    #[test]
    fn hard_sync_and_narrow_pulses_brighten() {
        let plain = render(&params(&[(0, 1.0)]), 110.0, 22_050);
        let synced = render(&params(&[(0, 1.0), (14, 2.0), (15, 80.0)]), 110.0, 22_050);
        assert!(roughness(&synced) > roughness(&plain) * 1.5);
        let square = render(&params(&[(0, 2.0)]), 110.0, 22_050);
        let narrow = render(&params(&[(0, 2.0), (6, 10.0)]), 110.0, 22_050);
        assert!(rms(&narrow) < rms(&square));
    }

    #[test]
    fn noise_color_and_lfo_level_behave() {
        let dark = render(&params(&[(3, 0.0), (16, 1.0), (18, 0.0)]), 220.0, 22_050);
        let bright = render(&params(&[(3, 0.0), (16, 1.0), (18, 100.0)]), 220.0, 22_050);
        assert!(roughness(&bright) > roughness(&dark) * 3.0);
        let trem = render(
            &params(&[(0, 0.0), (34, 1.0), (36, 4.0), (38, 100.0)]),
            220.0,
            44_100,
        );
        let r: Vec<f64> = trem[..44_100].chunks(1102).map(rms).collect();
        let (lo, hi) = r
            .iter()
            .fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(hi > lo * 3.0, "tremolo {lo} .. {hi}");
    }
}
