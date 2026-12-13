//! Operator: a four-operator FM voice built from `docs/live12/devices.md` §1e.
//!
//! Operators A–D each have a frequency ratio (or a fixed frequency), a
//! level, a waveform, self-feedback and an ADSR envelope that releases after
//! key-up. One of 11 algorithms decides which operators modulate which; the
//! algorithm shapes are our own (the manual shows them only as pictures,
//! unknowns.md). A filter, an LFO (pitch and cutoff), a decaying pitch
//! envelope and a global envelope time scale follow. Indices 0..=2 keep
//! their v1 meaning: B ratio, B level (modulation index) and Volume.

use std::f64::consts::TAU;

use crate::analog::{Adsr, Svf};

pub const PARAM_COUNT: usize = 58;

/// For each algorithm: `mods[target]` lists the operators (0 = A .. 3 = D)
/// modulating `target`, and `carriers` the ones heard. Every edge runs from a
/// later letter to an earlier one, so operators are computed D, C, B, A.
struct Algorithm {
    mods: [&'static [usize]; 4],
    carriers: &'static [usize],
}

const ALGORITHMS: [Algorithm; 11] = [
    // 0: D -> C -> B -> A
    Algorithm {
        mods: [&[1], &[2], &[3], &[]],
        carriers: &[0],
    },
    // 1: C and D -> B -> A
    Algorithm {
        mods: [&[1], &[2, 3], &[], &[]],
        carriers: &[0],
    },
    // 2: B and (D -> C) -> A
    Algorithm {
        mods: [&[1, 2], &[], &[3], &[]],
        carriers: &[0],
    },
    // 3: B, C and D -> A
    Algorithm {
        mods: [&[1, 2, 3], &[], &[], &[]],
        carriers: &[0],
    },
    // 4: C -> B -> A, D alone
    Algorithm {
        mods: [&[1], &[2], &[], &[]],
        carriers: &[0, 3],
    },
    // 5: B -> A, D -> C
    Algorithm {
        mods: [&[1], &[], &[3], &[]],
        carriers: &[0, 2],
    },
    // 6: D -> A, B and C
    Algorithm {
        mods: [&[3], &[3], &[3], &[]],
        carriers: &[0, 1, 2],
    },
    // 7: B -> A, C and D alone
    Algorithm {
        mods: [&[1], &[], &[], &[]],
        carriers: &[0, 2, 3],
    },
    // 8: B -> A and C, D alone
    Algorithm {
        mods: [&[1], &[], &[1], &[]],
        carriers: &[0, 2, 3],
    },
    // 9: D -> C -> A and B
    Algorithm {
        mods: [&[2], &[2], &[3], &[]],
        carriers: &[0, 1],
    },
    // 10: four carriers (additive)
    Algorithm {
        mods: [&[], &[], &[], &[]],
        carriers: &[0, 1, 2, 3],
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Op {
    pub on: bool,
    pub ratio: f64,
    /// Modulation index in radians as a modulator; level / 10 as a carrier.
    pub level: f64,
    /// 0 sine, 1 saw, 2 square, 3 triangle, 4 noise.
    pub wave: u8,
    pub feedback: f64,
    /// Fixed frequency in Hz, or `None` to follow the note.
    pub fixed: Option<f64>,
    pub env: Adsr,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OperatorParams {
    pub ops: [Op; 4],
    pub algorithm: usize,
    pub filter_on: bool,
    /// 0 LP, 1 HP, 2 BP, 3 notch.
    pub filter_kind: u8,
    pub filter_freq: f64,
    pub filter_reso: f64,
    pub lfo_on: bool,
    /// 0 sine, 1 triangle, 2 square, 3 saw, 4 sample and hold.
    pub lfo_wave: u8,
    pub lfo_rate: f64,
    /// Pitch depth in semitones.
    pub lfo_pitch: f64,
    /// Cutoff depth in octaves.
    pub lfo_filter: f64,
    /// Pitch envelope start offset in semitones, decaying to 0.
    pub pitch_env: f64,
    pub pitch_env_decay: f64,
    pub gain: f32,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl OperatorParams {
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let on = |i: usize| value(i) >= 0.5;
        let time = value(4).clamp(10.0, 400.0) as f64 / 100.0;
        let env = |b: usize| Adsr {
            attack: value(b).clamp(0.0, 20_000.0) as f64 / 1000.0 * time,
            decay: value(b + 1).clamp(1.0, 20_000.0) as f64 / 1000.0 * time,
            sustain: value(b + 2).clamp(0.0, 100.0) as f64 / 100.0,
            release: value(b + 3).clamp(1.0, 20_000.0) as f64 / 1000.0 * time,
        };
        let fixed =
            |flag: usize, freq: usize| on(flag).then(|| value(freq).clamp(0.1, 20_000.0) as f64);
        // A, C and D: On, Ratio, Level, Wave, Feedback, Fixed, Freq, A, D, S, R.
        let full = |b: usize| Op {
            on: on(b),
            ratio: value(b + 1).clamp(0.1, 32.0) as f64,
            level: value(b + 2).clamp(0.0, 10.0) as f64,
            wave: value(b + 3).round().clamp(0.0, 4.0) as u8,
            feedback: value(b + 4).clamp(0.0, 100.0) as f64 / 100.0,
            fixed: fixed(b + 5, b + 6),
            env: env(b + 7),
        };
        // B keeps v1 ratio (0) and index (1); its other fields start at 16.
        let b = Op {
            on: on(16),
            ratio: value(0).clamp(0.1, 32.0) as f64,
            level: value(1).clamp(0.0, 10.0) as f64,
            wave: value(17).round().clamp(0.0, 4.0) as u8,
            feedback: value(18).clamp(0.0, 100.0) as f64 / 100.0,
            fixed: fixed(19, 20),
            env: env(21),
        };
        Self {
            ops: [full(5), b, full(25), full(36)],
            algorithm: value(3).round().clamp(0.0, 10.0) as usize,
            filter_on: on(47),
            filter_kind: value(48).round().clamp(0.0, 3.0) as u8,
            filter_freq: value(49).clamp(30.0, 18_000.0) as f64,
            filter_reso: value(50).clamp(0.0, 100.0) as f64 / 100.0,
            lfo_on: on(51),
            lfo_wave: value(52).round().clamp(0.0, 4.0) as u8,
            lfo_rate: value(53).clamp(0.02, 30.0) as f64,
            lfo_pitch: value(54).clamp(0.0, 100.0) as f64 / 100.0 * 12.0,
            lfo_filter: value(55).clamp(-100.0, 100.0) as f64 / 100.0 * 3.0,
            pitch_env: value(56).clamp(-48.0, 48.0) as f64,
            pitch_env_decay: value(57).clamp(1.0, 10_000.0) as f64 / 1000.0,
            gain: db_gain(value(2)),
        }
    }

    /// Frames a note rings past key-up: the longest carrier release.
    pub fn release_frames(&self, sr: f64) -> usize {
        ALGORITHMS[self.algorithm]
            .carriers
            .iter()
            .filter(|c| self.ops[**c].on)
            .map(|c| (self.ops[*c].env.release * sr).round() as usize)
            .max()
            .unwrap_or(0)
    }
}

/// Per-note state of one Operator voice.
#[derive(Clone, Debug)]
pub struct OperatorNote {
    phase: [f64; 4],
    last: [f64; 4],
    lfo_phase: f64,
    lfo_hold: f64,
    filter: [Svf; 2],
    rng: u64,
}

impl OperatorNote {
    pub fn new(seed: u64) -> Self {
        Self {
            phase: [0.0; 4],
            last: [0.0; 4],
            lfo_phase: 0.0,
            lfo_hold: 0.0,
            filter: [Svf::default(); 2],
            rng: seed | 1,
        }
    }

    fn noise(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    pub fn sample(&mut self, p: &OperatorParams, freq: f64, i: usize, held: usize, sr: f64) -> f32 {
        let t = i as f64 / sr;
        let lfo = if p.lfo_on {
            let ph = self.lfo_phase;
            let next = ph + p.lfo_rate / sr;
            if next >= 1.0 {
                self.lfo_hold = self.noise();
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
                3 => 2.0 * ph - 1.0,
                _ => self.lfo_hold,
            }
        } else {
            0.0
        };
        let semis = lfo * p.lfo_pitch + p.pitch_env * (-t / p.pitch_env_decay).exp();
        let note_freq = freq * 2f64.powf(semis / 12.0);
        let algo = &ALGORITHMS[p.algorithm];
        let mut out = [0.0f64; 4];
        for k in (0..4).rev() {
            let op = p.ops[k];
            if !op.on {
                continue;
            }
            let modulation: f64 = algo.mods[k].iter().map(|m| out[*m]).sum();
            let ph = self.phase[k];
            let x = (ph + (modulation + op.feedback * self.last[k] * 2.0) / TAU).rem_euclid(1.0);
            let raw = match op.wave {
                0 => (TAU * x).sin(),
                1 => 2.0 * x - 1.0,
                2 => {
                    if x < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                3 => 1.0 - 4.0 * (x - 0.5).abs(),
                _ => self.noise(),
            };
            self.last[k] = raw;
            let env = op.env.level(i, held, sr);
            let is_carrier = algo.carriers.contains(&k);
            out[k] = raw
                * env
                * if is_carrier {
                    op.level / 10.0
                } else {
                    op.level
                };
            let f = op.fixed.unwrap_or(note_freq * op.ratio);
            self.phase[k] = (ph + f / sr).fract();
        }
        let mut y: f64 = algo
            .carriers
            .iter()
            .filter(|c| p.ops[**c].on)
            .map(|c| out[*c])
            .sum::<f64>()
            / (algo.carriers.len() as f64).sqrt();
        if p.filter_on {
            let cutoff = p.filter_freq * 2f64.powf(lfo * p.lfo_filter);
            let (l, b, h) = self.filter[0].tick(y, cutoff, p.filter_reso, sr);
            y = match p.filter_kind {
                0 => l,
                1 => h,
                2 => b,
                _ => l + h,
            };
        }
        y as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(set: &[(usize, f32)]) -> OperatorParams {
        let spec = ableton_devices::OPERATOR_PARAMS;
        OperatorParams::from_values(|i| {
            set.iter()
                .find(|(k, _)| *k == i)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| spec.get(i).map(|s| s.default).unwrap_or(0.0))
        })
    }

    fn render(p: &OperatorParams, held: usize) -> Vec<f32> {
        let mut note = OperatorNote::new(3);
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

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
    }

    #[test]
    fn the_param_table_matches_the_engine() {
        assert_eq!(ableton_devices::OPERATOR_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn the_v1_defaults_still_frequency_modulate() {
        let fm = render(&params(&[]), 22_050);
        let plain = render(&params(&[(1, 0.0)]), 22_050);
        assert!(roughness(&fm) > roughness(&plain) * 1.5);
    }

    #[test]
    fn a_serial_chain_is_brighter_than_four_carriers() {
        let on = [(26, 0.0), (37, 0.0)].map(|(k, _)| (k - 1, 1.0));
        let mut serial = on.to_vec();
        serial.push((3, 0.0));
        let mut additive = on.to_vec();
        additive.push((3, 10.0));
        let s = render(&params(&serial), 22_050);
        let a = render(&params(&additive), 22_050);
        assert!(roughness(&s) > roughness(&a));
    }

    #[test]
    fn feedback_and_modulator_envelopes_shape_the_tone() {
        let plain = render(&params(&[(1, 0.0)]), 22_050);
        let fb = render(&params(&[(1, 0.0), (9, 100.0)]), 22_050);
        assert!(roughness(&fb) > roughness(&plain) * 1.3);
        // B decays to nothing: the FM brightness fades over the note.
        let fading = render(&params(&[(1, 8.0), (22, 100.0), (23, 0.0)]), 44_100);
        assert!(roughness(&fading[..4_000]) > roughness(&fading[30_000..34_000]) * 1.5);
    }

    #[test]
    fn carrier_release_rings_after_key_up() {
        let out = render(&params(&[(15, 400.0)]), 11_025);
        assert!(rms(&out[11_025 + 2_000..11_025 + 6_000]) > 0.05);
        assert!(out.last().unwrap().abs() < 1e-3);
    }

    #[test]
    fn filter_and_pitch_envelope_act() {
        let open = render(&params(&[(1, 6.0)]), 22_050);
        let closed = render(&params(&[(1, 6.0), (47, 1.0), (49, 300.0)]), 22_050);
        assert!(roughness(&closed) < roughness(&open) * 0.5);
        // A +24 st pitch envelope makes the attack faster-moving than the tail.
        let drop = render(&params(&[(1, 0.0), (56, 24.0), (57, 50.0)]), 22_050);
        assert!(roughness(&drop[..1_000]) > roughness(&drop[10_000..11_000]) * 2.0);
    }
}
