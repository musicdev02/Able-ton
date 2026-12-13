//! Wavetable: a two-oscillator wavetable voice built from `docs/live12/devices.md` §1f.
//!
//! Wavetables are our own, generated additively (no shipped tables): Basic
//! (sine to 1/k harmonic stack, the v1 sound), Harmonic sweep, Formant
//! vowels, Pulse width and Digital. Each oscillator reads a table at a
//! position with optional FM, pulse-width or fold effect; a sub oscillator; two
//! filters routed serial, parallel or split; amp and modulation envelopes; an
//! LFO to position and cutoff; and unison (Classic, Shimmer, Position
//! Spread). Indices 0 and 1 keep their v1 meaning (Position, Volume).

use std::f64::consts::TAU;
use std::sync::OnceLock;

use crate::analog::{Adsr, Svf};

pub const PARAM_COUNT: usize = 45;

const TABLES: usize = 5;
const FRAMES: usize = 16;
const LEN: usize = 2048;

/// Harmonic amplitude of table `t` at frame position `pos` (0..=1).
fn harmonic(t: usize, pos: f64, k: usize) -> f64 {
    let kf = k as f64;
    match t {
        // Basic: the v1 morph, sine at 0 to an 8-harmonic 1/k stack at 1.
        0 => {
            if k > 8 {
                0.0
            } else {
                (1.0 - pos) * if k == 1 { 1.0 } else { 0.0 } + pos / kf
            }
        }
        // Harmonic sweep: a band of harmonics moving upward.
        1 => {
            let centre = 1.0 + pos * 30.0;
            (-((kf - centre) / 3.0).powi(2)).exp() + if k == 1 { 0.3 } else { 0.0 }
        }
        // Formant: two resonant peaks gliding through vowel-like positions.
        2 => {
            let f1 = 3.0 + pos * 5.0;
            let f2 = 10.0 + (1.0 - pos) * 12.0;
            ((-((kf - f1) / 1.5).powi(2)).exp() + 0.6 * (-((kf - f2) / 2.0).powi(2)).exp())
                / kf.sqrt()
        }
        // Pulse width: a pulse narrowing from square to thin.
        3 => {
            let duty = 0.5 - 0.45 * pos;
            (2.0 / (std::f64::consts::PI * kf)) * (std::f64::consts::PI * kf * duty).sin()
        }
        // Digital: odd harmonics with a stepped comb that changes with position.
        _ => {
            let step = 2 + (pos * 6.0) as usize;
            if k % step == 1 || k == 1 {
                1.0 / kf.powf(0.7)
            } else {
                0.0
            }
        }
    }
}

/// The generated table bank: `[table][frame][sample]`, each frame peak-normalised.
fn bank() -> &'static Vec<Vec<Vec<f32>>> {
    static BANK: OnceLock<Vec<Vec<Vec<f32>>>> = OnceLock::new();
    BANK.get_or_init(|| {
        (0..TABLES)
            .map(|t| {
                (0..FRAMES)
                    .map(|f| {
                        let pos = f as f64 / (FRAMES - 1) as f64;
                        let amps: Vec<f64> = (1..=32).map(|k| harmonic(t, pos, k)).collect();
                        let mut frame: Vec<f64> = (0..LEN)
                            .map(|n| {
                                let x = n as f64 / LEN as f64;
                                amps.iter()
                                    .enumerate()
                                    .map(|(i, a)| a * (TAU * (i + 1) as f64 * x).sin())
                                    .sum()
                            })
                            .collect();
                        let peak = frame.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
                        // Table 0 keeps the v1 loudness (sum-of-amplitudes normalisation).
                        let norm = if t == 0 {
                            amps.iter().sum::<f64>().max(1e-9)
                        } else {
                            peak
                        };
                        frame.iter_mut().for_each(|v| *v /= norm);
                        frame.into_iter().map(|v| v as f32).collect()
                    })
                    .collect()
            })
            .collect()
    })
}

/// Read table `t` at position `pos` and phase `x`, interpolating frames and samples.
fn read(t: usize, pos: f64, x: f64) -> f64 {
    let b = &bank()[t.min(TABLES - 1)];
    let fp = pos.clamp(0.0, 1.0) * (FRAMES - 1) as f64;
    let f0 = fp.floor() as usize;
    let f1 = (f0 + 1).min(FRAMES - 1);
    let ff = fp - f0 as f64;
    let sp = x.rem_euclid(1.0) * LEN as f64;
    let s0 = sp.floor() as usize % LEN;
    let s1 = (s0 + 1) % LEN;
    let sf = sp - sp.floor();
    let at = |f: usize| b[f][s0] as f64 * (1.0 - sf) + b[f][s1] as f64 * sf;
    at(f0) * (1.0 - ff) + at(f1) * ff
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WtOsc {
    pub on: bool,
    pub table: usize,
    pub position: f64,
    pub gain: f64,
    pub semis: f64,
    /// 0 none, 1 FM, 2 pulse width (Classic), 3 fold (Modern).
    pub effect: u8,
    pub effect_amount: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WtFilter {
    pub on: bool,
    /// 0 LP, 1 HP, 2 BP, 3 notch.
    pub kind: u8,
    pub steep: bool,
    pub freq: f64,
    pub reso: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WavetableParams {
    pub osc: [WtOsc; 2],
    pub sub_on: bool,
    pub sub_gain: f64,
    pub sub_tone: f64,
    pub sub_octaves: f64,
    pub filters: [WtFilter; 2],
    /// 0 serial, 1 parallel, 2 split.
    pub routing: u8,
    pub amp_env: Adsr,
    pub env2: Adsr,
    pub env2_position: f64,
    pub env2_cutoff: f64,
    /// 0 sine, 1 saw, 2 triangle, 3 square, 4 random.
    pub lfo_wave: u8,
    pub lfo_rate: f64,
    pub lfo_position: f64,
    pub lfo_cutoff: f64,
    /// 0 none, 1 classic (detune), 2 shimmer (light detune plus position jitter), 3 position spread.
    pub unison: u8,
    pub unison_voices: usize,
    pub unison_amount: f64,
    pub gain: f32,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl WavetableParams {
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let pct = |i: usize| value(i).clamp(0.0, 100.0) as f64 / 100.0;
        let bip = |i: usize| value(i).clamp(-100.0, 100.0) as f64 / 100.0;
        let adsr = |b: usize| Adsr {
            attack: value(b).clamp(0.0, 20_000.0) as f64 / 1000.0,
            decay: value(b + 1).clamp(1.0, 20_000.0) as f64 / 1000.0,
            sustain: pct(b + 2),
            release: value(b + 3).clamp(1.0, 20_000.0) as f64 / 1000.0,
        };
        let semis = |s: usize, c: usize| {
            value(s).round().clamp(-48.0, 48.0) as f64
                + value(c).clamp(-100.0, 100.0) as f64 / 100.0
        };
        let filter = |b: usize, kind_default_hp: bool| WtFilter {
            on: value(b) >= 0.5,
            kind: value(b + 1).round().clamp(0.0, 3.0) as u8,
            steep: !kind_default_hp && value(20) >= 0.5,
            freq: value(b + if kind_default_hp { 2 } else { 3 }).clamp(30.0, 18_000.0) as f64,
            reso: pct(b + if kind_default_hp { 3 } else { 4 }),
        };
        Self {
            osc: [
                WtOsc {
                    on: true,
                    table: value(2).round().clamp(0.0, (TABLES - 1) as f32) as usize,
                    position: pct(0),
                    gain: pct(3),
                    semis: semis(4, 5),
                    effect: value(6).round().clamp(0.0, 3.0) as u8,
                    effect_amount: pct(7),
                },
                WtOsc {
                    on: value(8) >= 0.5,
                    table: value(9).round().clamp(0.0, (TABLES - 1) as f32) as usize,
                    position: pct(10),
                    gain: pct(11),
                    semis: semis(12, 13),
                    effect: 0,
                    effect_amount: 0.0,
                },
            ],
            sub_on: value(14) >= 0.5,
            sub_gain: pct(15),
            sub_tone: pct(16),
            sub_octaves: if value(17) <= -1.5 { 2.0 } else { 1.0 },
            filters: [filter(18, false), filter(23, true)],
            routing: value(27).round().clamp(0.0, 2.0) as u8,
            amp_env: adsr(28),
            env2: adsr(32),
            env2_position: bip(36),
            env2_cutoff: bip(37),
            lfo_wave: value(38).round().clamp(0.0, 4.0) as u8,
            lfo_rate: value(39).clamp(0.01, 40.0) as f64,
            lfo_position: bip(40),
            lfo_cutoff: bip(41),
            unison: value(42).round().clamp(0.0, 3.0) as u8,
            unison_voices: value(43).round().clamp(2.0, 8.0) as usize,
            unison_amount: pct(44),
            gain: db_gain(value(1)),
        }
    }

    pub fn release_frames(&self, sr: f64) -> usize {
        (self.amp_env.release * sr).round() as usize
    }
}

/// Per-note state of one Wavetable voice.
#[derive(Clone, Debug)]
pub struct WavetableNote {
    phase: [[f64; 8]; 2],
    sub_phase: f64,
    lfo_phase: f64,
    lfo_hold: f64,
    filters: [[Svf; 2]; 2],
    rng: u64,
}

impl WavetableNote {
    pub fn new(seed: u64) -> Self {
        let mut note = Self {
            phase: [[0.0; 8]; 2],
            sub_phase: 0.0,
            lfo_phase: 0.0,
            lfo_hold: 0.0,
            filters: [[Svf::default(); 2]; 2],
            rng: seed | 1,
        };
        // Unison copies start at spread phases so they do not sum as one.
        for v in 1..8 {
            let r = note.noise() * 0.5 + 0.5;
            note.phase[0][v] = r;
            note.phase[1][v] = r;
        }
        note
    }

    fn noise(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    fn filter(&mut self, k: usize, f: &WtFilter, x: f64, cutoff: f64, sr: f64) -> f64 {
        if !f.on {
            return x;
        }
        let pick = |(l, b, h): (f64, f64, f64)| match f.kind {
            0 => l,
            1 => h,
            2 => b,
            _ => l + h,
        };
        let y = pick(self.filters[k][0].tick(x, cutoff, f.reso, sr));
        if f.steep {
            pick(self.filters[k][1].tick(y, cutoff, f.reso * 0.5, sr))
        } else {
            y
        }
    }

    pub fn sample(
        &mut self,
        p: &WavetableParams,
        freq: f64,
        i: usize,
        held: usize,
        sr: f64,
    ) -> f32 {
        let env2 = p.env2.level(i, held, sr);
        let ph = self.lfo_phase;
        let next = ph + p.lfo_rate / sr;
        if next >= 1.0 {
            self.lfo_hold = self.noise();
        }
        self.lfo_phase = next.fract();
        let lfo = match p.lfo_wave {
            0 => (TAU * ph).sin(),
            1 => 2.0 * ph - 1.0,
            2 => 1.0 - 4.0 * (ph - 0.5).abs(),
            3 => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => self.lfo_hold,
        };
        let voices = if p.unison == 0 { 1 } else { p.unison_voices };
        let mut osc_out = [0.0f64; 2];
        for (o, osc) in p.osc.iter().enumerate() {
            if !osc.on || osc.gain <= 0.0 {
                continue;
            }
            let base_pos = osc.position
                + if o == 0 {
                    env2 * p.env2_position + lfo * p.lfo_position
                } else {
                    0.0
                };
            let mut sum = 0.0;
            for v in 0..voices {
                let spread = if voices == 1 {
                    0.0
                } else {
                    v as f64 / (voices - 1) as f64 * 2.0 - 1.0
                };
                let (cents, pos) = match p.unison {
                    1 => (spread * 30.0 * p.unison_amount, base_pos),
                    2 => (
                        spread * 8.0 * p.unison_amount,
                        base_pos + 0.05 * spread * p.unison_amount,
                    ),
                    3 => (
                        spread * 5.0 * p.unison_amount,
                        base_pos + 0.4 * spread * p.unison_amount,
                    ),
                    _ => (0.0, base_pos),
                };
                let f = freq * 2f64.powf((osc.semis + cents / 100.0) / 12.0);
                let x = self.phase[o][v];
                let y = match osc.effect {
                    1 => {
                        let m = (TAU * x * 2.0).sin() * osc.effect_amount * 2.0;
                        read(osc.table, pos, x + m / TAU)
                    }
                    2 => {
                        // Pulse width: squeeze the first half of the cycle.
                        let w = 0.5 - 0.45 * osc.effect_amount;
                        let warped = if x < w {
                            x / w * 0.5
                        } else {
                            0.5 + (x - w) / (1.0 - w) * 0.5
                        };
                        read(osc.table, pos, warped)
                    }
                    3 => {
                        let y = read(osc.table, pos, x) * (1.0 + 4.0 * osc.effect_amount);
                        (y * std::f64::consts::FRAC_PI_2).sin()
                    }
                    _ => read(osc.table, pos, x),
                };
                sum += y;
                self.phase[o][v] = (x + f / sr).fract();
            }
            osc_out[o] = sum * osc.gain / (voices as f64).sqrt();
        }
        let mut sub = 0.0;
        if p.sub_on {
            let s = (TAU * self.sub_phase).sin();
            sub = (s * (1.0 + 6.0 * p.sub_tone)).tanh() * p.sub_gain;
            self.sub_phase = (self.sub_phase + freq / 2f64.powf(p.sub_octaves) / sr).fract();
        }
        let cut1 =
            p.filters[0].freq * 2f64.powf(env2 * p.env2_cutoff * 6.0 + lfo * p.lfo_cutoff * 3.0);
        let cut2 = p.filters[1].freq;
        let (f1, f2) = (p.filters[0], p.filters[1]);
        let y = match p.routing {
            0 => {
                let a = self.filter(0, &f1, osc_out[0] + osc_out[1] + sub, cut1, sr);
                self.filter(1, &f2, a, cut2, sr)
            }
            1 => {
                let a = self.filter(0, &f1, osc_out[0] + sub * 0.5, cut1, sr);
                a + self.filter(1, &f2, osc_out[1] + sub * 0.5, cut2, sr)
            }
            _ => {
                let a = self.filter(0, &f1, osc_out[0] + sub * 0.5, cut1, sr);
                a + self.filter(1, &f2, osc_out[1] + sub * 0.5, cut2, sr)
            }
        };
        (y * p.amp_env.level(i, held, sr)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(set: &[(usize, f32)]) -> WavetableParams {
        let spec = ableton_devices::WAVETABLE_PARAMS;
        WavetableParams::from_values(|i| {
            set.iter()
                .find(|(k, _)| *k == i)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| spec.get(i).map(|s| s.default).unwrap_or(0.0))
        })
    }

    fn render(p: &WavetableParams, held: usize) -> Vec<f32> {
        let mut note = WavetableNote::new(5);
        (0..held + p.release_frames(44_100.0))
            .map(|i| note.sample(p, 220.0, i, held, 44_100.0))
            .collect()
    }

    fn roughness(x: &[f32]) -> f64 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs() as f64)
            .sum::<f64>()
            / x.len() as f64
    }

    #[test]
    fn the_param_table_matches_the_engine() {
        assert_eq!(ableton_devices::WAVETABLE_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn position_morphs_every_table() {
        for t in 0..TABLES {
            let a = render(&params(&[(2, t as f32), (0, 0.0)]), 11_025);
            let b = render(&params(&[(2, t as f32), (0, 100.0)]), 11_025);
            let diff: f64 = a.iter().zip(&b).map(|(x, y)| (x - y).abs() as f64).sum();
            assert!(diff > 50.0, "table {t} does not morph ({diff})");
        }
        // Basic table at 0 is a sine: smooth; at 100 a harmonic stack: rougher.
        // Brightness relative to level: table 0 keeps v1's sum normalisation,
        // so the full stack is quieter than the sine.
        let bright = |x: &[f32]| {
            let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
            roughness(x) / rms
        };
        let sine = render(&params(&[(0, 0.0)]), 11_025);
        let stack = render(&params(&[(0, 100.0)]), 11_025);
        assert!(
            bright(&stack) > bright(&sine) * 1.3,
            "{} vs {}",
            bright(&stack),
            bright(&sine)
        );
    }

    #[test]
    fn lfo_sweeps_position_and_filter_closes() {
        let still = render(&params(&[(2, 1.0)]), 44_100);
        let swept = render(&params(&[(2, 1.0), (39, 2.0), (40, 100.0)]), 44_100);
        let r = |x: &[f32]| -> Vec<f64> { x.chunks(4_410).take(10).map(roughness).collect() };
        let spread = |v: Vec<f64>| {
            v.iter().cloned().fold(0.0, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(spread(r(&swept)) > spread(r(&still)) * 3.0);
        let open = render(&params(&[(0, 100.0)]), 22_050);
        let shut = render(&params(&[(0, 100.0), (18, 1.0), (21, 300.0)]), 22_050);
        assert!(roughness(&shut) < roughness(&open) * 0.5);
    }

    #[test]
    fn sub_unison_and_effects_change_the_sound() {
        let base = render(&params(&[(0, 50.0)]), 22_050);
        let sub = render(&params(&[(0, 50.0), (14, 1.0), (15, 100.0)]), 22_050);
        let e = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        assert!(e(&sub) > e(&base) * 1.2);
        let uni = render(&params(&[(0, 50.0), (42, 1.0), (44, 100.0)]), 22_050);
        let diff: f64 = uni
            .iter()
            .zip(&base)
            .map(|(x, y)| (x - y).abs() as f64)
            .sum();
        assert!(diff > 100.0);
        let fm = render(&params(&[(0, 0.0), (6, 1.0), (7, 100.0)]), 22_050);
        let sine = render(&params(&[(0, 0.0)]), 22_050);
        assert!(roughness(&fm) > roughness(&sine) * 1.5);
    }
}
