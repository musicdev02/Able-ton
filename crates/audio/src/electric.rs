//! Electric: an electric-piano voice built from `docs/live12/devices.md` §1j.
//!
//! A hammer (stiffness, force, impact noise) strikes a fork: a tine with four
//! inharmonic modal partials whose balance follows Color, coupled to a tone bar
//! at the fundamental. A pickup (R electro-dynamic or W electro-static) reads the
//! fork with drive set by Input and Distance and even-harmonic colour set by
//! Symmetry. Key-up applies the damper: the fork decays over Release and the
//! damper adds a short noise at attack, release or both (Att/Rel). Global tuning:
//! Semi, Detune and Stretch. Parameter 0 keeps its v1 meaning (Volume). Ranges are
//! our own where the catalog states none (unknown 14).

use crate::analog::Svf;

/// Number of parameters in `ableton_devices::ELECTRIC_PARAMS`.
pub const PARAM_COUNT: usize = 22;

/// Tine partial ratios (a clamped-free bar, our own values) and their decay scale.
const TINE: [(f64, f64); 4] = [(1.0, 1.0), (4.2, 0.45), (10.3, 0.2), (17.9, 0.1)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElectricParams {
    pub gain: f32,
    pub stiffness: f64,
    pub force: f64,
    pub noise: f64,
    pub noise_pitch: f64,
    pub noise_decay: f64,
    pub color: f64,
    pub tine_decay: f64,
    pub tone: f64,
    pub tone_decay: f64,
    pub release: f64,
    pub symmetry: f64,
    pub distance: f64,
    /// false R (electro-dynamic), true W (electro-static).
    pub electrostatic: bool,
    pub input: f64,
    pub output: f64,
    pub damper_tone: f64,
    pub damper_level: f64,
    /// -1 attack only ..= 1 release only.
    pub att_rel: f64,
    pub semis: f64,
    /// Stretch tuning, -1..=1 (1 = 30 cents per octave from C3).
    pub stretch: f64,
}

fn db_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl ElectricParams {
    /// 0 Volume, 1 Stiffness, 2 Force, 3 Noise, 4 Noise Pitch, 5 Noise Decay,
    /// 6 Tine Color, 7 Tine Decay, 8 Tone, 9 Tone Decay, 10 Release, 11 Symmetry,
    /// 12 Distance, 13 Pickup Type, 14 Input, 15 Output, 16 Damper Tone,
    /// 17 Damper Level, 18 Att/Rel, 19 Semi, 20 Detune, 21 Stretch.
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let pct = |i: usize| value(i).clamp(0.0, 100.0) as f64 / 100.0;
        let secs = |i: usize| value(i).clamp(1.0, 20_000.0) as f64 / 1000.0;
        Self {
            gain: db_gain(value(0).clamp(-70.0, 24.0)),
            stiffness: pct(1),
            force: pct(2),
            noise: pct(3),
            noise_pitch: value(4).clamp(100.0, 15_000.0) as f64,
            noise_decay: secs(5),
            color: pct(6),
            tine_decay: secs(7),
            tone: pct(8),
            tone_decay: secs(9),
            release: secs(10),
            symmetry: pct(11),
            distance: pct(12),
            electrostatic: value(13) >= 0.5,
            input: pct(14),
            output: db_gain(value(15).clamp(-24.0, 24.0)) as f64,
            damper_tone: pct(16),
            damper_level: pct(17),
            att_rel: value(18).clamp(-100.0, 100.0) as f64 / 100.0,
            semis: value(19).round().clamp(-48.0, 48.0) as f64
                + value(20).clamp(-50.0, 50.0) as f64 / 100.0,
            stretch: value(21).clamp(-100.0, 100.0) as f64 / 100.0,
        }
    }

    pub fn release_frames(&self, sr: f64) -> usize {
        (self.release * 4.0 * sr).round() as usize
    }
}

/// Per-note state of one Electric voice.
#[derive(Clone, Debug)]
pub struct ElectricNote {
    seed: u64,
    noise_bp: Svf,
    damper_lp: Svf,
}

impl ElectricNote {
    pub fn new(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            noise_bp: Svf::default(),
            damper_lp: Svf::default(),
        }
    }

    fn white(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// Frame `i` of a note on `pitch` held for `held` frames, velocity 0..=1.
    pub fn sample(
        &mut self,
        p: &ElectricParams,
        pitch: u8,
        velocity: f64,
        i: usize,
        held: usize,
        sr: f64,
    ) -> f32 {
        let t = i as f64 / sr;
        let octaves = (pitch as f64 - 60.0) / 12.0;
        let cents = p.stretch * 30.0 * octaves;
        let f = 440.0 * 2f64.powf((pitch as f64 - 69.0 + p.semis + cents / 100.0) / 12.0);
        let strike = p.force * (0.4 + 0.6 * velocity);
        let hard = p.stiffness * (0.5 + 0.5 * velocity);
        // After key-up every part of the fork fades over Release.
        let damp = if i < held {
            1.0
        } else {
            (-((i - held) as f64) / (p.release * sr).max(1.0)).exp()
        };
        let mut fork = 0.0;
        for (k, &(ratio, decay)) in TINE.iter().enumerate() {
            let fk = f * ratio;
            if fk >= sr * 0.45 {
                break;
            }
            let level = if k == 0 {
                1.0
            } else {
                (0.15 + 0.85 * p.color).powi(k as i32) * (0.2 + hard)
            };
            let env = (-t / (p.tine_decay * decay).max(1e-3)).exp();
            fork += level * env * (std::f64::consts::TAU * fk * t).sin();
        }
        let bar =
            p.tone * (-t / p.tone_decay.max(1e-3)).exp() * (std::f64::consts::TAU * f * t).sin();
        let mut x = (fork * 0.6 + bar) * strike * damp;
        // Hammer impact noise around Noise Pitch.
        if p.noise > 0.0 && t < p.noise_decay * 6.0 {
            let n = self.white();
            let (_, band, _) = self.noise_bp.tick(n, p.noise_pitch, 0.5, sr);
            x += band * p.noise * strike * (-t / p.noise_decay).exp() * 0.5;
        }
        // Damper noise at attack and/or release.
        if p.damper_level > 0.0 {
            let since = if i >= held { Some(i - held) } else { None };
            let att_w = ((1.0 - p.att_rel) * 0.5).clamp(0.0, 1.0) * 2.0;
            let rel_w = ((1.0 + p.att_rel) * 0.5).clamp(0.0, 1.0) * 2.0;
            let burst = |frames: usize| (-(frames as f64) / (0.02 * sr)).exp();
            let w = att_w.min(1.0) * burst(i) + since.map_or(0.0, |d| rel_w.min(1.0) * burst(d));
            if w > 1e-4 {
                let n = self.white();
                let cutoff = 300.0 + 6_000.0 * p.damper_tone;
                let (low, _, _) = self.damper_lp.tick(n, cutoff, 0.1, sr);
                x += low * w * p.damper_level * 0.05;
            }
        }
        // Pickup: closer and hotter drives harder; Symmetry off-centre adds even harmonics.
        let drive = 1.0 + 6.0 * p.input * (1.0 - 0.8 * p.distance);
        let asym = (p.symmetry - 0.5) * 2.0;
        let y = if p.electrostatic {
            let s = x * drive;
            (s + 0.3 * asym * s * s.abs()).tanh()
        } else {
            let s = x * drive + 0.5 * asym * (x * drive).powi(2);
            s.tanh()
        };
        (y / drive.sqrt() * p.output) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 44_100.0;

    fn defaults() -> Vec<f32> {
        ableton_devices::ELECTRIC_PARAMS
            .iter()
            .map(|p| p.default)
            .collect()
    }

    fn render(over: &[(usize, f32)], pitch: u8, held: f64, secs: f64) -> Vec<f32> {
        let mut v = defaults();
        for &(i, x) in over {
            v[i] = x;
        }
        let p = ElectricParams::from_values(|i| v[i]);
        let mut note = ElectricNote::new(7);
        let held = (held * SR) as usize;
        (0..(secs * SR) as usize)
            .map(|i| note.sample(&p, pitch, 1.0, i, held, SR))
            .collect()
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len().max(1) as f32).sqrt()
    }

    /// High-frequency weight: RMS of the first difference over the RMS.
    fn rough(s: &[f32]) -> f32 {
        let d: Vec<f32> = s.windows(2).map(|w| w[1] - w[0]).collect();
        rms(&d) / rms(s)
    }

    #[test]
    fn the_catalog_table_matches_the_engine() {
        assert_eq!(ableton_devices::ELECTRIC_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn it_sounds_at_pitch_and_the_release_damps_it() {
        // Pure tine fundamental: no colour, no impact noise, no damper noise.
        let pure = [(6, 0.0), (1, 0.0), (3, 0.0), (17, 0.0), (8, 0.0)];
        let tone = render(&pure, 69, 0.3, 1.0);
        let cross = tone[..(0.2 * SR) as usize]
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        assert!((cross as f64 - 88.0).abs() < 3.0, "{cross}");
        let out = render(&[], 69, 0.3, 1.0);
        let held = render(&[], 69, 1.0, 1.0);
        let late = (0.8 * SR) as usize;
        assert!(rms(&out[late..]) < rms(&held[late..]) * 0.1);
    }

    #[test]
    fn color_stiffness_and_pickup_drive_brighten() {
        let dull = render(&[(6, 0.0), (1, 0.0)], 60, 0.5, 0.3);
        let bright = render(&[(6, 100.0), (1, 100.0)], 60, 0.5, 0.3);
        assert!(rough(&bright) > rough(&dull) * 1.3);
        let clean = render(&[(14, 0.0)], 60, 0.5, 0.3);
        let hot = render(&[(14, 100.0), (12, 0.0)], 60, 0.5, 0.3);
        assert!(rough(&hot) > rough(&clean));
    }

    #[test]
    fn damper_noise_lands_at_release_when_asked() {
        let quiet = render(&[(17, 100.0), (18, 100.0), (10, 5000.0)], 60, 0.3, 0.6);
        let none = render(&[(17, 0.0), (10, 5000.0)], 60, 0.3, 0.6);
        let at = (0.3 * SR) as usize..(0.33 * SR) as usize;
        let diff: f32 = quiet[at.clone()]
            .iter()
            .zip(&none[at])
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff > 0.01, "{diff}");
    }
}
