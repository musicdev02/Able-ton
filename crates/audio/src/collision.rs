//! Collision: a modal physical model built from `docs/live12/devices.md` §1i.
//!
//! Two excitors, a Mallet (a raised-cosine strike whose width follows Stiffness,
//! plus coloured impact noise) and Noise (filtered white noise shaped by an ADSR
//! that also sweeps its cutoff), drive two resonators. Each resonator is a bank of
//! driven two-pole modes whose frequency ratios come from its Resonance Type
//! (Beam, Marimba, String, Membrane, Plate, Pipe, Tube; our own tables), with
//! Quality setting the mode count, Decay and Material the per-mode decay, Ratio the
//! Membrane/Plate aspect, Brightness the partial tilt, Inharm the partial stretch,
//! Hit the strike point, Opening the Pipe end and Note Off the key-up damping.
//! Structure runs the resonators in series ("1 > 2") or parallel ("1 + 2"); each
//! has Tune, Fine, Gain and Pan, and Bleed mixes the dry excitation in. One LFO
//! modulates volume, noise cutoff or pitch. Indices 0 and 1 keep their v1 slots
//! (0 is now Resonator 1 Hit; 1 Volume). Ranges and tables are ours (unknown 14).

use crate::analog::{Adsr, Svf};
use std::f64::consts::{PI, TAU};

/// Number of parameters in `ableton_devices::COLLISION_PARAMS`.
pub const PARAM_COUNT: usize = 53;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resonator {
    pub on: bool,
    /// 0 Beam, 1 Marimba, 2 String, 3 Membrane, 4 Plate, 5 Pipe, 6 Tube.
    pub kind: u8,
    /// Mode count: 8, 16 or 32.
    pub modes: usize,
    /// Fundamental decay to -60 dB, seconds.
    pub decay: f64,
    /// 0 (lows ring) ..= 1 (highs ring).
    pub material: f64,
    pub ratio: f64,
    pub brightness: f64,
    /// -1..=1.
    pub inharm: f64,
    pub opening: f64,
    pub hit: f64,
    pub note_off: f64,
    pub semis: f64,
    pub gain: f64,
    pub pan: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionParams {
    pub gain: f32,
    pub mallet: Option<(f64, f64, f64, f64)>,
    /// (type 0 LP, 1 HP, 2 BP, 3 LP+HP; cutoff; resonance; volume; env amount).
    pub noise: Option<(u8, f64, f64, f64, f64)>,
    pub noise_env: Adsr,
    pub res: [Resonator; 2],
    pub serial: bool,
    /// (wave 0 sine, 1 square, 2 triangle, 3 saw up, 4 saw down, 5 stepped noise,
    /// 6 smooth noise; rate Hz; amount 0..=1; destination 0 volume, 1 noise cutoff, 2 pitch).
    pub lfo: Option<(u8, f64, f64, u8)>,
    pub bleed: f64,
}

fn db(x: f32) -> f64 {
    10f64.powf(x as f64 / 20.0)
}

impl CollisionParams {
    /// 0 Res 1 Hit, 1 Volume; 2..=6 Mallet (On, Volume, Stiffness, Noise, Color);
    /// 7..=16 Noise (On, Type, Freq, Res, Volume, Env Amt, A, D, S, R);
    /// 17..=30 Resonator 1 (On, Type, Quality, Decay, Material, Ratio, Brightness,
    /// Inharm, Opening, Note Off, Tune, Fine, Gain, Pan); 31..=45 Resonator 2 (the
    /// same, then Hit); 46 Structure; 47..=51 LFO (On, Wave, Rate, Amount,
    /// Destination); 52 Bleed.
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let on = |i: usize| value(i) >= 0.5;
        let pct = |i: usize| value(i).clamp(0.0, 100.0) as f64 / 100.0;
        let res = |b: usize, hit: usize| Resonator {
            on: on(b),
            kind: value(b + 1).round().clamp(0.0, 6.0) as u8,
            modes: [8, 16, 32][value(b + 2).round().clamp(0.0, 2.0) as usize],
            decay: 0.05 * 10f64.powf(pct(b + 3) * 2.3),
            material: pct(b + 4),
            ratio: pct(b + 5),
            brightness: pct(b + 6),
            inharm: value(b + 7).clamp(-100.0, 100.0) as f64 / 100.0,
            opening: pct(b + 8),
            hit: pct(hit),
            note_off: pct(b + 9),
            semis: value(b + 10).round().clamp(-48.0, 48.0) as f64
                + value(b + 11).clamp(-50.0, 50.0) as f64 / 100.0,
            gain: db(value(b + 12).clamp(-70.0, 24.0)),
            pan: value(b + 13).clamp(-50.0, 50.0) as f64 / 50.0,
        };
        Self {
            gain: db(value(1).clamp(-70.0, 24.0)) as f32,
            mallet: on(2).then(|| (pct(3), pct(4), pct(5), pct(6))),
            noise: on(7).then(|| {
                (
                    value(8).round().clamp(0.0, 3.0) as u8,
                    value(9).clamp(30.0, 18_000.0) as f64,
                    pct(10),
                    pct(11),
                    value(12).clamp(-100.0, 100.0) as f64 / 100.0,
                )
            }),
            noise_env: Adsr {
                attack: value(13).clamp(0.0, 20_000.0) as f64 / 1000.0,
                decay: value(14).clamp(1.0, 20_000.0) as f64 / 1000.0,
                sustain: pct(15),
                release: value(16).clamp(1.0, 20_000.0) as f64 / 1000.0,
            },
            res: [res(17, 0), res(31, 45)],
            serial: value(46) < 0.5,
            lfo: on(47).then(|| {
                (
                    value(48).round().clamp(0.0, 6.0) as u8,
                    value(49).clamp(0.01, 30.0) as f64,
                    pct(50),
                    value(51).round().clamp(0.0, 2.0) as u8,
                )
            }),
            bleed: pct(52),
        }
    }

    pub fn release_frames(&self, sr: f64) -> usize {
        let ring = self
            .res
            .iter()
            .filter(|r| r.on)
            .map(|r| r.decay * (1.0 - 0.98 * r.note_off))
            .fold(0.0, f64::max);
        ((ring.max(self.noise_env.release) * sr).round() as usize).min(sr as usize * 12)
    }
}

/// Mode frequency ratios for a resonator (sorted, first = 1).
fn ratios(r: &Resonator) -> Vec<f64> {
    let n = if r.kind >= 5 { 16 } else { r.modes };
    let mut out: Vec<f64> = match r.kind {
        // Free-free bar: roughly (2k+1)^2 / 9.
        0 => (1..=n)
            .map(|k| ((2 * k + 1) as f64).powi(2) / 9.0)
            .collect(),
        // Marimba: the bar retuned to 1 : 4 : 10, then the bar's spacing.
        1 => (1..=n)
            .map(|k| match k {
                1 => 1.0,
                2 => 4.0,
                3 => 10.0,
                _ => 10.0 * ((2 * k + 1) as f64 / 7.0).powi(2),
            })
            .collect(),
        2 | 6 => (1..=n).map(|k| k as f64).collect(),
        3 | 4 => {
            let aspect = 0.5 + r.ratio;
            let mut grid = Vec::new();
            for m in 1..=8 {
                for k in 1..=8 {
                    let (m, k) = (m as f64, k as f64);
                    grid.push(if r.kind == 3 {
                        (m * m + (k / aspect).powi(2)).sqrt()
                    } else {
                        m * m + (k * aspect).powi(2)
                    });
                }
            }
            grid.sort_by(f64::total_cmp);
            let base = grid[0];
            grid.iter().take(n).map(|g| g / base).collect()
        }
        // Pipe: odd harmonics closed at one end, all harmonics fully open.
        _ => (1..=n)
            .map(|k| (2 * k - 1) as f64 * (1.0 - r.opening) + k as f64 * r.opening)
            .collect(),
    };
    let stretch = 1.0 + 0.15 * r.inharm;
    for x in &mut out {
        *x = x.powf(stretch);
    }
    out
}

struct Bank {
    ratios: Vec<f64>,
    amps: Vec<f64>,
    held_r: Vec<f64>,
    rel_r: Vec<f64>,
    y: Vec<[f64; 2]>,
}

impl Bank {
    fn new(r: &Resonator, f0: f64, sr: f64) -> Self {
        let ratios: Vec<f64> = ratios(r)
            .into_iter()
            .filter(|x| f0 * x < sr * 0.45)
            .collect();
        let tube = r.kind >= 5;
        // Strike point and Brightness tilt (flat at full Brightness), with the sum
        // held to at most 2 so many modes cannot pile up.
        let weights: Vec<f64> = ratios
            .iter()
            .enumerate()
            .map(|(k, &x)| {
                let place = if tube {
                    1.0
                } else {
                    (PI * (k + 1) as f64 * (0.5 - 0.45 * r.hit))
                        .sin()
                        .abs()
                        .max(0.05)
                };
                place * x.powf(r.brightness * 2.0 - 2.0)
            })
            .collect();
        let norm = (weights.iter().sum::<f64>() / 2.0).max(1.0);
        let amps = weights
            .iter()
            .zip(&ratios)
            .map(|(w, &x)| w / norm * (TAU * f0 * x / sr).sin())
            .collect();
        let pole = |t60: f64| (-6.91 / (t60.max(1e-3) * sr)).exp();
        let tilt = (r.material - 0.5) * 1.2;
        let held_r = ratios
            .iter()
            .map(|x| pole(r.decay * x.powf(tilt)))
            .collect();
        let rel_r = ratios
            .iter()
            .map(|x| pole(r.decay * x.powf(tilt) * (1.0 - 0.98 * r.note_off)))
            .collect();
        Self {
            y: vec![[0.0; 2]; ratios.len()],
            ratios,
            amps,
            held_r,
            rel_r,
        }
    }

    fn tick(&mut self, x: f64, f0: f64, released: bool, sr: f64) -> f64 {
        let mut out = 0.0;
        for k in 0..self.ratios.len() {
            let r = if released {
                self.rel_r[k]
            } else {
                self.held_r[k]
            };
            let c = 2.0 * r * (TAU * f0 * self.ratios[k] / sr).cos();
            let [y1, y2] = self.y[k];
            let y = c * y1 - r * r * y2 + self.amps[k] * x;
            self.y[k] = [y, y1];
            out += y;
        }
        out
    }
}

/// Per-note state of one Collision voice.
pub struct CollisionNote {
    seed: u64,
    banks: Option<[Bank; 2]>,
    noise_f: [Svf; 2],
    color_f: Svf,
    held_value: f64,
}

impl CollisionNote {
    pub fn new(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            banks: None,
            noise_f: [Svf::default(); 2],
            color_f: Svf::default(),
            held_value: 0.0,
        }
    }

    fn white(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// Stereo frame `i` of a note at `freq` held for `held` frames, velocity 0..=1.
    pub fn sample(
        &mut self,
        p: &CollisionParams,
        freq: f64,
        velocity: f64,
        i: usize,
        held: usize,
        sr: f64,
    ) -> [f32; 2] {
        let f0 = |r: &Resonator| freq * 2f64.powf(r.semis / 12.0);
        if self.banks.is_none() {
            self.banks = Some([
                Bank::new(&p.res[0], f0(&p.res[0]), sr),
                Bank::new(&p.res[1], f0(&p.res[1]), sr),
            ]);
        }
        let t = i as f64 / sr;
        let released = i >= held;
        // LFO.
        let (mut lfo_vol, mut lfo_cut, mut lfo_pitch) = (1.0, 1.0, 1.0);
        if let Some((wave, rate, amount, dest)) = p.lfo {
            let ph = (rate * t).fract();
            let v = match wave {
                0 => (TAU * ph).sin(),
                1 => {
                    if ph < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                2 => 1.0 - 4.0 * (ph - 0.5).abs(),
                3 => 2.0 * ph - 1.0,
                4 => 1.0 - 2.0 * ph,
                _ => {
                    if i == 0 || (rate * t).floor() != (rate * (t - 1.0 / sr)).floor() {
                        self.held_value = self.white();
                    }
                    self.held_value
                }
            };
            match dest {
                0 => lfo_vol = 1.0 - amount * (1.0 - v) * 0.5,
                1 => lfo_cut = 2f64.powf(2.0 * amount * v),
                _ => lfo_pitch = 2f64.powf(amount * v / 12.0),
            }
        }
        // Excitation.
        let mut x = 0.0;
        if let Some((volume, stiffness, noise, color)) = p.mallet {
            let width = 0.0005 + (1.0 - stiffness) * 0.004;
            if t < width {
                // Unit area: the modes see an impulse whatever the width.
                let area = width * sr * 0.5;
                x += volume * velocity * 0.5 * (1.0 - (TAU * t / width).cos()) / area;
            }
            if noise > 0.0 && t < 0.03 {
                let n = self.white();
                let (_, _, high) = self.color_f.tick(n, 200.0 + 8000.0 * color, 0.1, sr);
                x += high * noise * volume * velocity * (-t / 0.006).exp() / (0.006 * sr).sqrt();
            }
        }
        if let Some((kind, cutoff, reso, volume, env_amt)) = p.noise {
            let env = p.noise_env.level(i, held, sr);
            if env > 0.0 {
                let n = self.white();
                let fc = (cutoff * 2f64.powf(4.0 * env_amt * env) * lfo_cut).clamp(30.0, sr * 0.45);
                let (lo, band, hi) = self.noise_f[0].tick(n, fc, reso, sr);
                let y = match kind {
                    0 => lo,
                    1 => hi,
                    2 => band,
                    _ => {
                        let (lo2, _, _) =
                            self.noise_f[1].tick(hi, fc * (1.0 + 4.0 * (1.0 - reso)), 0.0, sr);
                        lo2
                    }
                };
                // Sustained noise builds up in a mode by 1/(1-r): scale by its square root.
                let one_minus_r = 6.91 / (p.res[0].decay.max(p.res[1].decay) * sr);
                x += y * volume * velocity * env * one_minus_r.sqrt() * 2.0;
            }
        }
        let banks = self.banks.as_mut().expect("set above");
        let (r1, r2) = (&p.res[0], &p.res[1]);
        let out1 = if r1.on {
            banks[0].tick(x, f0(r1) * lfo_pitch, released, sr)
        } else {
            0.0
        };
        // In series, a mode of Resonator 2 driven at its own frequency gains 1/(2(1-r)).
        let in2 = if p.serial {
            out1 * 2.0 * 6.91 / (r2.decay * sr)
        } else {
            x
        };
        let out2 = if r2.on {
            banks[1].tick(in2, f0(r2) * lfo_pitch, released, sr)
        } else {
            0.0
        };
        let mut lr = [0.0f64; 2];
        for (out, r) in [(out1, r1), (out2, r2)] {
            if r.on {
                lr[0] += out * r.gain * (1.0 - r.pan).min(1.0);
                lr[1] += out * r.gain * (1.0 + r.pan).min(1.0);
            }
        }
        let dry = x * p.bleed;
        let g = lfo_vol * 2.0;
        [((lr[0] + dry) * g) as f32, ((lr[1] + dry) * g) as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    fn render(over: &[(usize, f32)], freq: f64, held: f64, secs: f64) -> Vec<[f32; 2]> {
        let mut v: Vec<f32> = ableton_devices::COLLISION_PARAMS
            .iter()
            .map(|p| p.default)
            .collect();
        for &(i, x) in over {
            v[i] = x;
        }
        let p = CollisionParams::from_values(|i| v[i]);
        let mut note = CollisionNote::new(3);
        let held = (held * SR) as usize;
        (0..(secs * SR) as usize)
            .map(|i| note.sample(&p, freq, 1.0, i, held, SR))
            .collect()
    }

    fn mono(s: &[[f32; 2]]) -> Vec<f32> {
        s.iter().map(|[l, r]| (l + r) * 0.5).collect()
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    #[test]
    fn the_catalog_table_matches_the_engine() {
        assert_eq!(ableton_devices::COLLISION_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn a_mallet_rings_the_resonator_at_its_pitch() {
        // A string resonator alone, struck: the fundamental dominates late.
        let out = mono(&render(&[(18, 2.0), (31, 0.0)], 220.0, 1.0, 1.0));
        assert!(rms(&out) > 0.001, "{}", rms(&out));
        let late = &out[(0.5 * SR) as usize..];
        let cross = late
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        assert!((cross as f64 - 110.0).abs() < 12.0, "{cross}");
    }

    #[test]
    fn decay_and_note_off_shape_the_ring() {
        let base = [(18, 2.0), (31, 0.0)];
        let long = mono(&render(
            &[base[0], base[1], (20, 90.0), (26, 0.0)],
            220.0,
            0.2,
            1.5,
        ));
        let short = mono(&render(
            &[base[0], base[1], (20, 20.0), (26, 0.0)],
            220.0,
            0.2,
            1.5,
        ));
        let tail = (1.0 * SR) as usize..;
        assert!(rms(&long[tail.clone()]) > rms(&short[tail.clone()]) * 5.0);
        let muted = mono(&render(
            &[base[0], base[1], (20, 90.0), (26, 100.0)],
            220.0,
            0.2,
            1.5,
        ));
        assert!(rms(&muted[tail.clone()]) < rms(&long[tail]) * 0.01);
    }

    #[test]
    fn types_structure_and_pan_change_the_sound() {
        let beam = mono(&render(&[(18, 0.0), (31, 0.0)], 220.0, 1.0, 0.4));
        let pipe = mono(&render(&[(18, 5.0), (31, 0.0)], 220.0, 1.0, 0.4));
        let diff: f32 = beam.iter().zip(&pipe).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 1.0, "{diff}");
        let serial = mono(&render(&[(46, 0.0)], 220.0, 1.0, 0.4));
        let parallel = mono(&render(&[(46, 1.0)], 220.0, 1.0, 0.4));
        assert!((rms(&serial) - rms(&parallel)).abs() > 1e-4);
        let left = render(&[(31, 0.0), (30, -50.0)], 220.0, 1.0, 0.3);
        assert!(left.iter().all(|[_, r]| r.abs() < 1e-9));
        assert!(left.iter().any(|[l, _]| l.abs() > 1e-4));
    }

    #[test]
    fn extreme_settings_stay_finite_and_bounded() {
        for kind in 0..7 {
            let over = [
                (18, kind as f32),
                (32, kind as f32),
                (19, 2.0),
                (20, 100.0),
                (34, 100.0),
                (21, 100.0),
                (23, 100.0),
                (7, 1.0),
                (15, 100.0),
                (11, 100.0),
                (47, 1.0),
                (50, 100.0),
                (51, 2.0),
            ];
            let out = mono(&render(&over, 110.0, 1.0, 1.5));
            let peak = out.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(peak.is_finite() && peak < 20.0, "type {kind}: {peak}");
        }
    }

    #[test]
    fn noise_excitor_sustains_while_held() {
        let out = mono(&render(&[(2, 0.0), (7, 1.0), (15, 100.0)], 220.0, 1.0, 1.0));
        assert!(rms(&out[(0.8 * SR) as usize..]) > 1e-4);
        let none = mono(&render(&[(2, 0.0), (7, 0.0)], 220.0, 1.0, 1.0));
        assert_eq!(rms(&none), 0.0);
    }
}
