//! Tension: a string model built from `docs/live12/devices.md` §1l.
//!
//! A waveguide string (a fractional delay loop with a damping low-pass, a loop
//! gain from Decay and an all-pass for Inharm) is set moving by an exciter at its
//! Position: Plectrum (an initial pluck shape), Hammer and Hammer (bouncing)
//! (force pulses), or Bow (friction drive while the key is held). A gated damper
//! shortens the ring on key-up; Ratio shortens release against onset decay; the
//! termination (finger and fret) darkens and damps the loop. A pickup reads the
//! string at its Position (a comb), vibrato modulates the loop length, and a
//! filter (LP, BP, notch, HP, formant) and a body resonance (type, size, decay,
//! Str/Body mix, low and high cut) colour the result. Keyboard: Octave, Semi,
//! Detune, Stretch, Error. Indices 0 and 1 keep their v1 slots (0 is the exciter
//! Position; 1 Volume). Ranges and models are ours (unknown 14).

use crate::analog::Svf;
use std::f64::consts::{PI, TAU};

/// Number of parameters in `ableton_devices::TENSION_PARAMS`.
pub const PARAM_COUNT: usize = 47;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TensionParams {
    pub gain: f32,
    pub position: f64,
    /// None: exciter off. Some((type 0 Bow, 1 Hammer, 2 Hammer bouncing, 3 Plectrum,
    /// force or mass, friction or stiffness, velocity, damping)).
    pub exciter: Option<(u8, f64, f64, f64, f64)>,
    /// (mass, stiffness, gated, position, damping).
    pub damper: Option<(f64, f64, bool, f64, f64)>,
    pub decay: f64,
    pub ratio: f64,
    pub inharm: f64,
    pub damping: f64,
    pub decay_key: f64,
    /// (delay s, attack s, rate Hz, amount 0..=1, error 0..=1).
    pub vibrato: Option<(f64, f64, f64, f64, f64)>,
    /// (finger mass, finger stiffness, fret stiffness).
    pub termination: Option<(f64, f64, f64)>,
    pub pickup: Option<f64>,
    /// (type, size 0..=4, decay, str/body, low cut Hz, high cut Hz).
    pub body: Option<(u8, u8, f64, f64, f64, f64)>,
    /// (type 0 LP, 1 BP, 2 notch, 3 HP, 4 formant; freq; res).
    pub filter: Option<(u8, f64, f64)>,
    pub semis: f64,
    pub stretch: f64,
    pub error: f64,
}

impl TensionParams {
    /// 0 Exciter Position, 1 Volume; 2..=7 Exciter (On, Type, Force/Mass,
    /// Friction/Stiffness, Velocity, Damping); 8..=13 Damper (On, Mass, Stiffness,
    /// Gated, Position, Damping); 14..=18 String (Decay, Ratio, Inharm, Damping,
    /// Decay < Key); 19..=24 Vibrato (On, Delay, Attack, Rate, Amount, Error);
    /// 25..=28 Termination (On, Finger Mass, Finger Stiff, Fret Stiff); 29..=30
    /// Pickup (On, Position); 31..=37 Body (On, Type, Size, Decay, Str/Body, Low Cut,
    /// High Cut); 38..=41 Filter (On, Type, Freq, Res); 42..=46 Keyboard (Octave,
    /// Semi, Detune, Stretch, Error).
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let on = |i: usize| value(i) >= 0.5;
        let pct = |i: usize| value(i).clamp(0.0, 100.0) as f64 / 100.0;
        let ms = |i: usize| value(i).clamp(0.0, 20_000.0) as f64 / 1000.0;
        Self {
            gain: 10f32.powf(value(1).clamp(-70.0, 24.0) / 20.0),
            position: pct(0).clamp(0.02, 0.98),
            exciter: on(2).then(|| {
                (
                    value(3).round().clamp(0.0, 3.0) as u8,
                    pct(4),
                    pct(5),
                    pct(6),
                    pct(7),
                )
            }),
            damper: on(8).then(|| (pct(9), pct(10), on(11), pct(12).clamp(0.02, 0.98), pct(13))),
            decay: ms(14).max(0.05),
            ratio: pct(15),
            inharm: pct(16),
            damping: pct(17),
            decay_key: value(18).clamp(-100.0, 100.0) as f64 / 100.0,
            vibrato: on(19).then(|| {
                (
                    ms(20),
                    ms(21),
                    value(22).clamp(0.1, 20.0) as f64,
                    pct(23),
                    pct(24),
                )
            }),
            termination: on(25).then(|| (pct(26), pct(27), pct(28))),
            pickup: on(29).then(|| pct(30).clamp(0.02, 0.98)),
            body: on(31).then(|| {
                (
                    value(32).round().clamp(0.0, 4.0) as u8,
                    value(33).round().clamp(0.0, 4.0) as u8,
                    pct(34),
                    pct(35),
                    value(36).clamp(20.0, 2000.0) as f64,
                    value(37).clamp(500.0, 20_000.0) as f64,
                )
            }),
            filter: on(38).then(|| {
                (
                    value(39).round().clamp(0.0, 4.0) as u8,
                    value(40).clamp(30.0, 18_000.0) as f64,
                    pct(41),
                )
            }),
            semis: value(42).round().clamp(-3.0, 3.0) as f64 * 12.0
                + value(43).round().clamp(-12.0, 12.0) as f64
                + value(44).clamp(-50.0, 50.0) as f64 / 100.0,
            stretch: value(45).clamp(-100.0, 100.0) as f64 / 100.0,
            error: pct(46),
        }
    }

    /// Decay to -60 dB after key-up.
    fn release_decay(&self) -> f64 {
        let mut t = self.decay * (1.0 - 0.95 * self.ratio);
        if let Some((mass, _, gated, _, damping)) = self.damper {
            if gated {
                t *= 1.0 - 0.95 * (0.5 * mass + 0.5 * damping);
            }
        }
        t.max(0.01)
    }

    pub fn release_frames(&self, sr: f64) -> usize {
        ((self.release_decay() * sr).round() as usize).min(sr as usize * 10)
    }
}

/// Per-note state of one Tension voice.
pub struct TensionNote {
    seed: u64,
    line: Vec<f64>,
    write: usize,
    lp: f64,
    ap: (f64, f64),
    dc: (f64, f64),
    filter: [Svf; 2],
    body: [Svf; 4],
    tone_error: (f64, f64),
}

impl TensionNote {
    pub fn new(seed: u64) -> Self {
        let mut note = Self {
            seed: seed | 1,
            line: Vec::new(),
            write: 0,
            lp: 0.0,
            ap: (0.0, 0.0),
            dc: (0.0, 0.0),
            filter: [Svf::default(); 2],
            body: [Svf::default(); 4],
            tone_error: (0.0, 0.0),
        };
        note.tone_error = (note.white(), note.white());
        note
    }

    fn white(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    fn read(&self, back: f64) -> f64 {
        let n = self.line.len();
        let pos = self.write as f64 - back;
        let pos = pos.rem_euclid(n as f64);
        let i = pos.floor() as usize % n;
        let frac = pos - pos.floor();
        self.line[i] * (1.0 - frac) + self.line[(i + 1) % n] * frac
    }

    /// Spread `force` over the string around `at` (0..=1 of the length), `width` wide.
    fn strike(&mut self, period: f64, at: f64, width: f64, force: f64) {
        let n = self.line.len();
        let centre = at * period;
        let half = (width * period).max(1.0);
        let mut k = -half;
        while k <= half {
            // A velocity kick: one period of a sine across the width, so no net offset.
            let w = (PI * k / half).sin();
            let idx = (self.write as f64 - centre + k).rem_euclid(n as f64) as usize % n;
            self.line[idx] += force * w;
            k += 1.0;
        }
    }

    /// Frame `i` of a note on `pitch` held for `held` frames, velocity 0..=1.
    pub fn sample(
        &mut self,
        p: &TensionParams,
        pitch: u8,
        velocity: f64,
        i: usize,
        held: usize,
        sr: f64,
    ) -> f32 {
        let t = i as f64 / sr;
        let octaves = (pitch as f64 - 60.0) / 12.0;
        let cents = p.stretch * 30.0 * octaves + p.error * 25.0 * self.tone_error.0;
        let mut f = 440.0 * 2f64.powf((pitch as f64 - 69.0 + p.semis + cents / 100.0) / 12.0);
        if let Some((delay, attack, rate, amount, error)) = p.vibrato {
            if t > delay {
                let ramp = ((t - delay) / attack.max(1e-3)).min(1.0);
                let rate = rate * (1.0 + 0.3 * error * self.tone_error.1);
                f *= 2f64.powf(amount * ramp * 0.5 * (TAU * rate * (t - delay)).sin() / 12.0);
            }
        }
        f = f.clamp(20.0, sr * 0.25);
        // Damping low-pass (one pole) and termination darken the loop.
        let mut damping = p.damping;
        let mut extra_loss = 1.0;
        if let Some((mass, finger, fret)) = p.termination {
            damping *= 0.6 + 0.4 * fret;
            extra_loss = 1.0 - 0.002 * mass * (1.0 - finger);
        }
        let a = 0.7 * (1.0 - damping);
        let period = sr / f - a / (1.0 - a) - 0.5;
        let period = period.max(2.0);
        if self.line.is_empty() {
            self.line = vec![0.0; period.ceil() as usize + 8];
            if let Some((3, _, stiffness, vel, _)) = p.exciter {
                // Plectrum: a triangle peaked at Position, softened when the pick is soft.
                let amp = (0.3 + 0.7 * vel) * velocity;
                let n = self.line.len();
                let len = period as usize;
                let shape: Vec<f64> = (0..len)
                    .map(|k| {
                        let x = k as f64 / period;
                        let tri = if x < p.position {
                            x / p.position
                        } else {
                            (1.0 - x) / (1.0 - p.position)
                        };
                        tri.powf(1.0 + 2.0 * (1.0 - stiffness))
                    })
                    .collect();
                let mean = shape.iter().sum::<f64>() / len.max(1) as f64;
                for (k, v) in shape.iter().enumerate() {
                    let idx = (self.write as f64 - k as f64).rem_euclid(n as f64) as usize;
                    self.line[idx] = amp * (v - mean);
                }
            }
        }
        let released = i >= held;
        let decay_t = if released {
            p.release_decay()
        } else {
            p.decay * 2f64.powf(-p.decay_key * octaves)
        };
        let g = 10f64.powf(-3.0 / (f * decay_t)) * extra_loss;
        // Hammer strikes and the bow drive.
        match p.exciter {
            Some((1 | 2, mass, stiffness, vel, damp)) if i == 0 => {
                let width = 0.02 + 0.15 * (1.0 - stiffness);
                let force = (0.3 + 0.7 * vel) * velocity * (0.4 + 0.6 * mass) * (0.5 + damp);
                self.strike(period, p.position, width, force);
            }
            Some((2, mass, stiffness, vel, damp)) if i == (0.012 * (1.0 + mass) * sr) as usize => {
                let width = 0.02 + 0.15 * (1.0 - stiffness);
                let force = 0.4 * (0.3 + 0.7 * vel) * velocity * (0.4 + 0.6 * mass) * (0.5 + damp);
                self.strike(period, p.position, width, force);
            }
            Some((0, force, friction, vel, _)) if !released => {
                let saw = 2.0 * (f * t).fract() - 1.0;
                let grit = self.white() * (1.0 - friction) * (0.3 + 0.7 * force);
                let attack = (t / (0.01 + 0.2 * (1.0 - friction))).min(1.0);
                let drive = (saw + grit) * force * (0.3 + 0.7 * vel) * velocity * attack * 0.02;
                self.strike(period, p.position, 0.02, drive);
            }
            _ => {}
        }
        // The loop: read one period back, low-pass, all-pass dispersion, loss.
        let x = self.read(period);
        self.lp = (1.0 - a) * x + a * self.lp;
        let c = -0.6 * p.inharm;
        let y = c * self.lp + self.ap.0 - c * self.ap.1;
        self.ap = (self.lp, y);
        let n = self.line.len();
        self.line[self.write] = y * g;
        self.write = (self.write + 1) % n;
        // Pickup: the string read at its Position (a comb), else straight.
        let mut out = match p.pickup {
            Some(at) => self.read(1.0) - self.read(1.0 + at * period),
            None => self.read(1.0),
        };
        if let Some((kind, freq, res)) = p.filter {
            out = if kind == 4 {
                // Formant: two band-passes sweeping from "a" to "u" with Res.
                let (f1, f2) = (800.0 - 450.0 * res, 1200.0 - 400.0 * res);
                let (_, b1, _) = self.filter[0].tick(out, f1 * freq / 1000.0, 0.8, sr);
                let (_, b2, _) = self.filter[1].tick(out, f2 * freq / 1000.0, 0.8, sr);
                (b1 + b2) * 2.0
            } else {
                let (lo, band, hi) = self.filter[0].tick(out, freq, res * 0.9, sr);
                match kind {
                    0 => lo,
                    1 => band,
                    2 => lo + hi,
                    _ => hi,
                }
            };
        }
        if let Some((kind, size, decay, mix, low_cut, high_cut)) = p.body {
            let base =
                [420.0, 300.0, 220.0, 160.0, 110.0][size as usize] * (1.0 + 0.15 * kind as f64);
            let q = 0.5 + 0.45 * decay;
            let (_, b1, _) = self.body[0].tick(out, base, q, sr);
            let (_, b2, _) = self.body[1].tick(out, base * 2.3, q, sr);
            let (_, _, hp) = self.body[2].tick(b1 + 0.6 * b2, low_cut, 0.0, sr);
            let (lp, _, _) = self.body[3].tick(hp, high_cut, 0.0, sr);
            out = out * (1.0 - mix) + lp * mix * 2.0;
        }
        // DC blocker.
        let blocked = out - self.dc.0 + 0.995 * self.dc.1;
        self.dc = (out, blocked);
        (blocked * 1.5) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    fn render(over: &[(usize, f32)], pitch: u8, held: f64, secs: f64) -> Vec<f32> {
        let mut v: Vec<f32> = ableton_devices::TENSION_PARAMS
            .iter()
            .map(|p| p.default)
            .collect();
        for &(i, x) in over {
            v[i] = x;
        }
        let p = TensionParams::from_values(|i| v[i]);
        let mut note = TensionNote::new(9);
        let held = (held * SR) as usize;
        (0..(secs * SR) as usize)
            .map(|i| note.sample(&p, pitch, 1.0, i, held, SR))
            .collect()
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    fn crossings(s: &[f32]) -> usize {
        s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn the_catalog_table_matches_the_engine() {
        assert_eq!(ableton_devices::TENSION_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn every_exciter_sounds_at_pitch() {
        // Pickup, body and filter off so the string alone is measured.
        for kind in 0..4 {
            let over = [
                (3, kind as f32),
                (29, 0.0),
                (31, 0.0),
                (38, 0.0),
                (17, 30.0),
            ];
            let out = render(&over, 57, 1.0, 1.0);
            let part = &out[(0.3 * SR) as usize..(0.8 * SR) as usize];
            assert!(rms(part) > 1e-3, "type {kind} silent");
            let c = crossings(part) as f64;
            assert!((c - 110.0).abs() < 8.0, "type {kind}: {c} crossings");
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 4.0));
        }
    }

    #[test]
    fn the_damper_and_ratio_shorten_the_release() {
        let free = render(&[(8, 0.0), (15, 0.0)], 57, 0.2, 1.2);
        let damped = render(&[(8, 1.0), (11, 1.0), (13, 90.0), (9, 90.0)], 57, 0.2, 1.2);
        let tail = (0.6 * SR) as usize..;
        assert!(rms(&damped[tail.clone()]) < rms(&free[tail]) * 0.1);
    }

    #[test]
    fn a_bow_sustains_and_a_pluck_decays() {
        let bow = render(&[(3, 0.0), (14, 800.0)], 57, 2.0, 2.0);
        let pluck = render(&[(3, 3.0), (14, 800.0)], 57, 2.0, 2.0);
        let late = (1.6 * SR) as usize..;
        assert!(rms(&bow[late.clone()]) > rms(&pluck[late]) * 3.0);
    }

    #[test]
    fn body_filter_and_vibrato_change_the_sound() {
        let plain = render(&[(31, 0.0), (38, 0.0), (19, 0.0)], 57, 1.0, 0.6);
        for over in [
            vec![(31, 1.0), (35, 100.0), (38, 0.0), (19, 0.0)],
            vec![(31, 0.0), (38, 1.0), (40, 300.0), (19, 0.0)],
            vec![(31, 0.0), (38, 0.0), (19, 1.0), (20, 0.0), (23, 100.0)],
        ] {
            let out = render(&over, 57, 1.0, 0.6);
            let diff: f32 = out.iter().zip(&plain).map(|(a, b)| (a - b).abs()).sum();
            assert!(diff > 1.0, "{over:?}: {diff}");
        }
    }
}
