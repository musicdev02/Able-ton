//! Drift: a two-oscillator subtractive voice built from `docs/live12/devices.md` §1d.
//!
//! Oscillator 1 (seven waveforms with a Shape morph), oscillator 2 (five
//! waveforms, octave and semitone offset) and noise, each switchable through
//! or around the filter; a low-pass (12 or 24 dB) with resonance and key
//! tracking and a high-pass; Envelope 1 on level and Envelope 2 (ADSR or
//! cycling) as a modulation source; an LFO; a pitch-mod slot; three free
//! modulation slots; per-voice random drift; and Poly/Mono/Stereo/Unison
//! voicing. Indices 0 and 1 keep their v1 meaning (Cutoff, Volume).

use std::f64::consts::TAU;

use crate::analog::{Adsr, Svf};

pub const PARAM_COUNT: usize = 44;

/// Modulation sources: 0 Env 1, 1 Env 2/Cyc, 2 LFO, 3 Key, 4 Velocity.
const SOURCES: usize = 5;

/// Modulation destinations (index into the matrix slot's destination).
mod dest {
    pub const OSC1_GAIN: u8 = 1;
    pub const OSC1_SHAPE: u8 = 2;
    pub const OSC2_GAIN: u8 = 3;
    pub const OSC2_DETUNE: u8 = 4;
    pub const NOISE_GAIN: u8 = 5;
    pub const LP_FREQ: u8 = 6;
    pub const LP_RES: u8 = 7;
    pub const HP_FREQ: u8 = 8;
    pub const LFO_RATE: u8 = 9;
    pub const VOLUME: u8 = 10;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftParams {
    /// 0 Sine, 1 Triangle, 2 Shark Tooth, 3 Saturated, 4 Saw, 5 Pulse, 6 Rectangle.
    pub osc1_wave: u8,
    pub osc1_oct: f64,
    pub osc1_shape: f64,
    /// 0 Sine, 1 Triangle, 2 Saturated, 3 Saw, 4 Rectangle.
    pub osc2_wave: u8,
    pub osc2_semis: f64,
    pub gains: [f64; 3],
    /// Whether osc 1, osc 2 and noise pass through the filters.
    pub filtered: [bool; 3],
    pub lp_24: bool,
    pub lp_freq: f64,
    pub lp_res: f64,
    pub key_track: f64,
    pub hp_freq: f64,
    pub env1: Adsr,
    pub env2: Adsr,
    pub env2_cycling: bool,
    pub cyc_rate: f64,
    /// 0 sine, 1 triangle, 2 saw up, 3 saw down, 4 square, 5 sample and hold, 6 wander.
    pub lfo_wave: u8,
    pub lfo_rate: f64,
    pub lfo_amount: f64,
    /// (source, destination, amount -1..=1) for the three slots.
    pub slots: [(u8, u8, f64); 3],
    pub pitch_mod: (u8, f64),
    pub drift: f64,
    /// 0 Poly, 1 Mono (thick), 2 Stereo, 3 Unison.
    pub mode: u8,
    pub mode_amount: f64,
    pub gain: f32,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl DriftParams {
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let pct = |i: usize| value(i).clamp(0.0, 100.0) as f64 / 100.0;
        let bip = |i: usize| value(i).clamp(-100.0, 100.0) as f64 / 100.0;
        let adsr = |b: usize| Adsr {
            attack: value(b).clamp(0.0, 20_000.0) as f64 / 1000.0,
            decay: value(b + 1).clamp(1.0, 20_000.0) as f64 / 1000.0,
            sustain: pct(b + 2),
            release: value(b + 3).clamp(1.0, 20_000.0) as f64 / 1000.0,
        };
        let slot = |b: usize| {
            (
                value(b).round().clamp(0.0, (SOURCES - 1) as f32) as u8,
                value(b + 1).round().clamp(0.0, 10.0) as u8,
                bip(b + 2),
            )
        };
        Self {
            lp_freq: value(0).clamp(30.0, 18_000.0) as f64,
            gain: db_gain(value(1)),
            osc1_wave: value(2).round().clamp(0.0, 6.0) as u8,
            osc1_oct: value(3).round().clamp(-3.0, 3.0) as f64,
            osc1_shape: pct(4),
            osc2_wave: value(5).round().clamp(0.0, 4.0) as u8,
            osc2_semis: value(6).round().clamp(-3.0, 3.0) as f64 * 12.0
                + value(7).clamp(-12.0, 12.0) as f64,
            gains: [pct(8), pct(9), pct(10)],
            filtered: [value(43) >= 0.5, value(42) >= 0.5, true],
            lp_24: value(11) >= 0.5,
            lp_res: pct(12),
            key_track: value(13).clamp(0.0, 1.0) as f64,
            hp_freq: value(14).clamp(10.0, 10_000.0) as f64,
            env1: adsr(15),
            env2: adsr(19),
            env2_cycling: value(23) >= 0.5,
            cyc_rate: value(24).clamp(0.05, 40.0) as f64,
            lfo_wave: value(25).round().clamp(0.0, 6.0) as u8,
            lfo_rate: value(26).clamp(0.01, 40.0) as f64,
            lfo_amount: pct(27),
            slots: [slot(28), slot(31), slot(34)],
            drift: pct(37),
            mode: value(38).round().clamp(0.0, 3.0) as u8,
            mode_amount: pct(39),
            pitch_mod: (value(40).round().clamp(0.0, 4.0) as u8, bip(41)),
        }
    }

    pub fn release_frames(&self, sr: f64) -> usize {
        (self.env1.release * sr).round() as usize
    }
}

fn skew_tri(x: f64, peak: f64) -> f64 {
    if x < peak {
        2.0 * x / peak - 1.0
    } else {
        1.0 - 2.0 * (x - peak) / (1.0 - peak)
    }
}

/// Oscillator 1 waveforms with Shape `s` (0..=1).
fn osc1(wave: u8, x: f64, s: f64) -> f64 {
    match wave {
        0 => {
            let y = (TAU * x).sin();
            // Shape folds the sine back on itself.
            (y * (1.0 + 3.0 * s) * std::f64::consts::FRAC_PI_2).sin()
        }
        1 => skew_tri(x, 0.5 - 0.45 * s),
        2 => skew_tri(x, 0.12 + 0.3 * s),
        3 => ((TAU * x).sin() * (2.0 + 6.0 * s)).tanh(),
        4 => {
            // Shape blends in a second saw an octave up (brighter, thinner).
            let a = 2.0 * x - 1.0;
            let b = 2.0 * (2.0 * x).fract() - 1.0;
            a * (1.0 - 0.5 * s) + b * 0.5 * s
        }
        5 => {
            let duty = 0.5 - 0.45 * s;
            // Zero-mean narrow pulse.
            if x < duty {
                2.0 * (1.0 - duty)
            } else {
                -2.0 * duty
            }
        }
        _ => {
            let duty = 0.5 + 0.45 * s;
            if x < duty {
                1.0
            } else {
                -1.0
            }
        }
    }
}

fn osc2(wave: u8, x: f64) -> f64 {
    match wave {
        0 => (TAU * x).sin(),
        1 => skew_tri(x, 0.5),
        2 => ((TAU * x).sin() * 3.0).tanh(),
        3 => 2.0 * x - 1.0,
        _ => {
            if x < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
    }
}

/// Per-note state of one Drift voice.
#[derive(Clone, Debug)]
pub struct DriftNote {
    phase: [[f64; 4]; 2],
    lfo_phase: f64,
    cyc_phase: f64,
    hold: [f64; 2],
    lp: [[Svf; 2]; 2],
    hp: [Svf; 2],
    rng: u64,
    /// Per-voice random offsets: pitch in semitones and cutoff in octaves.
    offsets: [(f64, f64); 4],
}

impl DriftNote {
    pub fn new(seed: u64) -> Self {
        let mut note = Self {
            phase: [[0.0; 4]; 2],
            lfo_phase: 0.0,
            cyc_phase: 0.0,
            hold: [0.0; 2],
            lp: [[Svf::default(); 2]; 2],
            hp: [Svf::default(); 2],
            rng: seed | 1,
            offsets: [(0.0, 0.0); 4],
        };
        for v in 0..4 {
            note.offsets[v] = (note.noise(), note.noise());
        }
        note
    }

    fn noise(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    fn lfo(&mut self, p: &DriftParams, rate: f64, sr: f64) -> f64 {
        let ph = self.lfo_phase;
        let next = ph + rate / sr;
        if next >= 1.0 {
            self.hold[0] = self.hold[1];
            self.hold[1] = self.noise();
        }
        self.lfo_phase = next.fract();
        let y = match p.lfo_wave {
            0 => (TAU * ph).sin(),
            1 => skew_tri(ph, 0.5),
            2 => 2.0 * ph - 1.0,
            3 => 1.0 - 2.0 * ph,
            4 => {
                if ph < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            5 => self.hold[1],
            _ => {
                // Wander: S-curve between random points.
                let t = ph * ph * (3.0 - 2.0 * ph);
                self.hold[0] + (self.hold[1] - self.hold[0]) * t
            }
        };
        y * p.lfo_amount
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sample(
        &mut self,
        p: &DriftParams,
        freq: f64,
        pitch: u8,
        velocity: f64,
        i: usize,
        held: usize,
        sr: f64,
    ) -> [f32; 2] {
        let env1 = p.env1.level(i, held, sr);
        let env2 = if p.env2_cycling {
            let ph = self.cyc_phase;
            self.cyc_phase = (ph + p.cyc_rate / sr).fract();
            1.0 - (2.0 * ph - 1.0).abs()
        } else {
            p.env2.level(i, held, sr)
        };
        let key = (pitch as f64 - 60.0) / 60.0;
        // The LFO rate itself can be a destination; use last sample's sources.
        let mut src = [env1, env2, 0.0, key, velocity];
        let mut amount = [0.0f64; 11];
        let rate_mod: f64 = p
            .slots
            .iter()
            .filter(|s| s.1 == dest::LFO_RATE)
            .map(|s| src[s.0 as usize] * s.2)
            .sum();
        src[2] = self.lfo(p, p.lfo_rate * 4f64.powf(rate_mod), sr);
        for (s, d, a) in p.slots {
            amount[d as usize] += src[s as usize] * a;
        }
        let pitch_semis = src[p.pitch_mod.0 as usize] * p.pitch_mod.1 * 12.0;
        let shape = (p.osc1_shape + amount[dest::OSC1_SHAPE as usize]).clamp(0.0, 1.0);
        let g1 = (p.gains[0] * (1.0 + amount[dest::OSC1_GAIN as usize])).max(0.0);
        let g2 = (p.gains[1] * (1.0 + amount[dest::OSC2_GAIN as usize])).max(0.0);
        let gn = (p.gains[2] * (1.0 + amount[dest::NOISE_GAIN as usize])).max(0.0);
        let detune2 = amount[dest::OSC2_DETUNE as usize] * 12.0;
        let voices = match p.mode {
            1 | 3 => 4,
            2 => 2,
            _ => 1,
        };
        let mut out = [0.0f64; 2];
        let lp_cut_base = p.lp_freq
            * 2f64.powf(
                p.key_track * (pitch as f64 - 60.0) / 12.0 + amount[dest::LP_FREQ as usize] * 6.0,
            );
        let res = (p.lp_res + amount[dest::LP_RES as usize]).clamp(0.0, 1.0);
        for v in 0..voices {
            let (drift_pitch, drift_cut) = self.offsets[v];
            let (spread, level, pan) = match p.mode {
                1 => (0.0, if v == 0 { 1.0 } else { p.mode_amount }, 0.0),
                2 => (
                    0.08 * p.mode_amount * if v == 0 { -1.0 } else { 1.0 },
                    1.0,
                    if v == 0 {
                        -p.mode_amount
                    } else {
                        p.mode_amount
                    },
                ),
                3 => (
                    (v as f64 / 3.0 * 2.0 - 1.0) * 0.3 * p.mode_amount,
                    1.0,
                    (v as f64 / 3.0 * 2.0 - 1.0) * 0.5,
                ),
                _ => (0.0, 1.0, 0.0),
            };
            if level <= 0.0 {
                continue;
            }
            let semis = pitch_semis + spread + drift_pitch * p.drift * 0.3;
            let f1 = freq * 2f64.powf((p.osc1_oct * 12.0 + semis) / 12.0);
            let f2 = freq * 2f64.powf((p.osc2_semis + detune2 + semis) / 12.0);
            let a = osc1(p.osc1_wave, self.phase[0][v], shape) * g1;
            let b = osc2(p.osc2_wave, self.phase[1][v]) * g2;
            self.phase[0][v] = (self.phase[0][v] + f1 / sr).fract();
            self.phase[1][v] = (self.phase[1][v] + f2 / sr).fract();
            let n = if gn > 0.0 { self.noise() * gn } else { 0.0 };
            let parts = [a, b, n];
            let wet: f64 = (0..3).filter(|k| p.filtered[*k]).map(|k| parts[k]).sum();
            let dry: f64 = (0..3).filter(|k| !p.filtered[*k]).map(|k| parts[k]).sum();
            let ch = v.min(1);
            let cut = lp_cut_base * 2f64.powf(drift_cut * p.drift * 0.5);
            let mut y = self.lp[ch][0].tick(wet, cut, res, sr).0;
            if p.lp_24 {
                y = self.lp[ch][1].tick(y, cut, res * 0.5, sr).0;
            }
            let hp = p.hp_freq * 2f64.powf(amount[dest::HP_FREQ as usize] * 6.0);
            if hp > 12.0 {
                y = self.hp[ch].tick(y, hp, 0.0, sr).2;
            }
            let s = (y + dry) * level / 1.5;
            out[0] += s * (1.0 - pan).min(1.0);
            out[1] += s * (1.0 + pan).min(1.0);
        }
        let vol = env1 * (1.0 + amount[dest::VOLUME as usize]).max(0.0) / (voices as f64).sqrt();
        [(out[0] * vol) as f32, (out[1] * vol) as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(set: &[(usize, f32)]) -> DriftParams {
        let spec = ableton_devices::DRIFT_PARAMS;
        DriftParams::from_values(|i| {
            set.iter()
                .find(|(k, _)| *k == i)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| spec.get(i).map(|s| s.default).unwrap_or(0.0))
        })
    }

    fn render(p: &DriftParams, held: usize) -> Vec<[f32; 2]> {
        let mut note = DriftNote::new(11);
        (0..held + p.release_frames(44_100.0))
            .map(|i| note.sample(p, 220.0, 57, 1.0, i, held, 44_100.0))
            .collect()
    }

    fn left(x: &[[f32; 2]]) -> Vec<f32> {
        x.iter().map(|s| s[0]).collect()
    }

    fn roughness(x: &[f32]) -> f64 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs() as f64)
            .sum::<f64>()
            / x.len() as f64
    }

    #[test]
    fn the_param_table_matches_the_engine() {
        assert_eq!(ableton_devices::DRIFT_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn cutoff_darkens_and_env2_on_cutoff_opens_it() {
        let bright = left(&render(&params(&[(0, 12_000.0)]), 22_050));
        let dark = left(&render(&params(&[(0, 300.0)]), 22_050));
        assert!(roughness(&dark) < roughness(&bright) * 0.5);
        // Slot 1: Env 2 (source 1) -> LP Freq (6) at +100%.
        let swept = left(&render(
            &params(&[(0, 300.0), (28, 1.0), (29, 6.0), (30, 100.0)]),
            44_100,
        ));
        assert!(roughness(&swept[..3_000]) > roughness(&swept[30_000..33_000]) * 1.5);
    }

    #[test]
    fn stereo_mode_spreads_the_channels() {
        let mono = render(&params(&[]), 22_050);
        assert!(mono.iter().all(|s| (s[0] - s[1]).abs() < 1e-6));
        let wide = render(&params(&[(38, 2.0), (39, 100.0)]), 22_050);
        assert!(wide.iter().any(|s| (s[0] - s[1]).abs() > 0.01));
    }

    #[test]
    fn drift_detunes_unison_voices_differently() {
        let a = left(&render(&params(&[(38, 3.0), (39, 0.0), (37, 0.0)]), 22_050));
        let b = left(&render(
            &params(&[(38, 3.0), (39, 0.0), (37, 100.0)]),
            22_050,
        ));
        let diff: f64 = a.iter().zip(&b).map(|(x, y)| (x - y).abs() as f64).sum();
        assert!(diff > 100.0);
    }

    #[test]
    fn shape_and_waves_change_the_tone_and_release_rings() {
        let plain = left(&render(
            &params(&[(0, 12_000.0), (2, 0.0), (9, 0.0)]),
            22_050,
        ));
        let folded = left(&render(
            &params(&[(0, 12_000.0), (2, 0.0), (4, 100.0), (9, 0.0)]),
            22_050,
        ));
        assert!(roughness(&folded) > roughness(&plain) * 1.5);
        let out = left(&render(&params(&[(18, 300.0)]), 11_025));
        let tail: f64 = out[13_000..17_000].iter().map(|v| v.abs() as f64).sum();
        assert!(tail > 10.0);
        assert!(out.last().unwrap().abs() < 1e-3);
    }
}
