//! The ten M5 audio effects, built from their catalogs (`docs/live12/devices.md` §2c–§2l).
//!
//! Every parameter index here is the index in the device's `ParamSpec` table. The first
//! indices of each table are the v1 parameters and keep their meaning, so older Sets load.
//! Ranges, curves and voicing are our own (unknown 16).

use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

fn on(x: f32) -> bool {
    x > 0.5
}

fn choice(x: f32, count: usize) -> usize {
    (x.round().max(0.0) as usize).min(count - 1)
}

/// Topology-preserving state-variable filter (one channel).
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// Returns (low, band, high) for cutoff `fc` and damping `k = 1/Q`.
    fn tick(&mut self, x: f32, fc: f32, k: f32, sr: f32) -> (f32, f32, f32) {
        let g = (PI * fc.clamp(10.0, sr * 0.49) / sr).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        if !self.ic1.is_finite() || !self.ic2.is_finite() {
            *self = Self::default();
        }
        (v2, v1, x - k * v1 - v2)
    }
}

/// Direct-form-I biquad (one channel).
#[derive(Clone, Copy, Default)]
struct Biquad {
    c: [f32; 5],
    z: [f32; 4],
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.c = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    }

    fn tick(&mut self, x: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = self.c;
        let y = b0 * x + b1 * self.z[0] + b2 * self.z[1] - a1 * self.z[2] - a2 * self.z[3];
        self.z = [x, self.z[0], y, self.z[2]];
        if !y.is_finite() {
            self.z = [0.0; 4];
            return 0.0;
        }
        y
    }
}

/// Fractional read from a mono ring buffer `delay` samples behind `write`.
fn read(buf: &[f32], write: usize, delay: f32) -> f32 {
    let len = buf.len();
    let d = delay.clamp(1.0, (len - 2) as f32);
    let pos = write as f32 + len as f32 - d;
    let i = pos.floor() as usize;
    let frac = pos - pos.floor();
    let a = buf[i % len];
    let b = buf[(i + 1) % len];
    a + (b - a) * frac
}

/// Shared LFO shapes. `wave`: 0 sine, 1 triangle, 2 saw, 3 square, 4 ramp up, 5 ramp down,
/// 6 wander, 7 sample and hold. `phase` is in cycles. Returns -1..1.
fn lfo(wave: usize, phase: f32, morph: f32, rand: &mut Rand) -> f32 {
    let p = phase.rem_euclid(1.0);
    // Morph skews the cycle: the first half of the shape takes `m` of the period.
    let m = (0.5 + (morph - 0.5) * 0.9).clamp(0.05, 0.95);
    let p = if p < m {
        p / m * 0.5
    } else {
        0.5 + (p - m) / (1.0 - m) * 0.5
    };
    match wave {
        0 => (TAU * p).sin(),
        1 => 1.0 - 4.0 * (p - 0.5).abs(),
        2 | 5 => 1.0 - 2.0 * p,
        3 => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        4 => 2.0 * p - 1.0,
        6 => rand.wander(phase),
        _ => rand.hold(phase),
    }
}

/// Deterministic noise for the wander and sample-and-hold shapes.
#[derive(Clone, Copy)]
struct Rand {
    seed: u32,
    cycle: i64,
    last: f32,
    next: f32,
}

impl Default for Rand {
    fn default() -> Self {
        Self {
            seed: 0x9E37_79B9,
            cycle: -1,
            last: 0.0,
            next: 0.0,
        }
    }
}

impl Rand {
    fn draw(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn advance(&mut self, phase: f32) {
        let cycle = phase.floor() as i64;
        if cycle != self.cycle {
            self.cycle = cycle;
            self.last = self.next;
            self.next = self.draw();
        }
    }

    fn hold(&mut self, phase: f32) -> f32 {
        self.advance(phase);
        self.next
    }

    fn wander(&mut self, phase: f32) -> f32 {
        self.advance(phase);
        let t = phase.rem_euclid(1.0);
        let s = t * t * (3.0 - 2.0 * t);
        self.last + (self.next - self.last) * s
    }
}

/// Per-device running state. One `Fx` lives in each processor of these ten devices.
#[derive(Default)]
pub(crate) struct Fx {
    sr: f32,
    svf: [Svf; 8],
    bq: Vec<Biquad>,
    env: [f32; 4],
    gain: [f32; 2],
    lines: Vec<Vec<f32>>,
    write: usize,
    phase: f32,
    rand: Rand,
    delay_now: [f32; 2],
    delay_old: [f32; 2],
    fade: f32,
    hold: [f32; 2],
    hold_count: f32,
    look: Vec<[f32; 2]>,
    poles: [f32; 16],
    size_now: f32,
}

impl Fx {
    fn prepare(&mut self, sr: f32, lines: usize, seconds: f32) {
        let len = (seconds * sr) as usize + 4;
        if self.sr != sr || self.lines.len() != lines || self.lines[0].len() != len {
            self.sr = sr;
            self.lines = vec![vec![0.0; len]; lines];
            self.write = 0;
        }
    }

    pub(crate) fn process(
        &mut self,
        id: &str,
        v: &[f32],
        tempo: f32,
        left: &mut [f32],
        right: &mut [f32],
        sample_rate: u32,
    ) {
        let sr = sample_rate as f32;
        let frames = left.len().min(right.len());
        let (left, right) = (&mut left[..frames], &mut right[..frames]);
        match id {
            "utility" => self.utility(v, left, right, sr),
            "eq8" => self.eq8(v, left, right, sr),
            "compressor" => self.compressor(v, left, right, sr),
            "glue" => self.glue(v, left, right, sr),
            "limiter" => self.limiter(v, left, right, sr),
            "saturator" => self.saturator(v, left, right, sr),
            "autofilter" => self.autofilter(v, left, right, sr),
            "delay" => self.delay(v, tempo, left, right, sr),
            "chorus" => self.chorus(v, left, right, sr),
            "reverb" => self.reverb(v, left, right, sr),
            _ => {}
        }
    }

    /// §2l. 0 Gain, 1 Balance, 2 Width, 3 DC, 4 Phase R, 5 Phase L, 6 Channel Mode,
    /// 7 Mute, 8 Mono, 9 Bass Mono, 10 Bass Freq.
    fn utility(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let gain = if on(v[7]) { 0.0 } else { db(v[0]) };
        let pan = v[1].clamp(-1.0, 1.0);
        let (gl, gr) = if pan < 0.0 {
            (1.0, 1.0 + pan)
        } else {
            (1.0 - pan, 1.0)
        };
        let mode = choice(v[6], 4);
        // Width acts only on a stereo source (catalog: disabled for one channel).
        let width = if on(v[8]) {
            0.0
        } else {
            (v[2] / 100.0).max(0.0)
        };
        let dc_coeff = (-TAU * 5.0 / sr).exp();
        for i in 0..left.len() {
            let (mut l, mut r) = match mode {
                1 => (left[i], left[i]),
                2 => (right[i], right[i]),
                3 => (right[i], left[i]),
                _ => (left[i], right[i]),
            };
            if on(v[5]) {
                l = -l;
            }
            if on(v[4]) {
                r = -r;
            }
            if on(v[3]) {
                // One-pole DC blocker per channel.
                let yl = l - self.env[0] + dc_coeff * self.env[1];
                self.env[0] = l;
                self.env[1] = yl;
                let yr = r - self.env[2] + dc_coeff * self.env[3];
                self.env[2] = r;
                self.env[3] = yr;
                l = yl;
                r = yr;
            }
            let mid = (l + r) * 0.5;
            let mut side = (l - r) * 0.5 * width;
            if on(v[9]) {
                // Bass Mono: remove the side signal below Bass Freq.
                let (low, _, _) = self.svf[0].tick(side, v[10], 1.414, sr);
                let (low2, _, _) = self.svf[1].tick(low, v[10], 1.414, sr);
                side -= low2;
            }
            left[i] = (mid + side) * gain * gl;
            right[i] = (mid - side) * gain * gr;
        }
    }

    /// §2g. 0–7 Gain, 8–15 Freq, 16–23 Q, 24–31 Type, 32–39 On, 40 Adaptive Q, 41 Scale,
    /// 42 Output. Types: 0 Low cut 48, 1 Low cut 12, 2 Low shelf, 3 Peak, 4 Notch,
    /// 5 High shelf, 6 High cut 12, 7 High cut 48.
    fn eq8(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        if self.bq.len() != 64 {
            self.bq = vec![Biquad::default(); 64];
        }
        let scale = v[41] / 100.0;
        for band in 0..8 {
            if !on(v[32 + band]) {
                continue;
            }
            let kind = choice(v[24 + band], 8);
            let gain_db = v[band] * scale;
            if matches!(kind, 2 | 3 | 5) && gain_db.abs() < 1e-4 {
                continue;
            }
            let mut q = v[16 + band].max(0.1);
            if on(v[40]) && matches!(kind, 2 | 3 | 5) {
                q *= 1.0 + gain_db.abs() / 6.0;
            }
            let freq = v[8 + band].clamp(10.0, sr * 0.45);
            let w = TAU * freq / sr;
            let (sin, cos) = w.sin_cos();
            let alpha = sin / (2.0 * q);
            let a = 10f32.powf(gain_db / 40.0);
            let stages = if matches!(kind, 0 | 7) { 4 } else { 1 };
            for stage in 0..stages {
                // Fourth-order cuts cascade four sections; only the first takes the Q.
                let qa = if stage == 0 {
                    alpha
                } else {
                    sin * std::f32::consts::FRAC_1_SQRT_2
                };
                let coeffs = match kind {
                    0 | 1 => [
                        (1.0 + cos) / 2.0,
                        -(1.0 + cos),
                        (1.0 + cos) / 2.0,
                        1.0 + qa,
                        -2.0 * cos,
                        1.0 - qa,
                    ],
                    6 | 7 => [
                        (1.0 - cos) / 2.0,
                        1.0 - cos,
                        (1.0 - cos) / 2.0,
                        1.0 + qa,
                        -2.0 * cos,
                        1.0 - qa,
                    ],
                    4 => [1.0, -2.0 * cos, 1.0, 1.0 + qa, -2.0 * cos, 1.0 - qa],
                    2 | 5 => {
                        let sa = 2.0 * a.sqrt() * alpha;
                        let s = if kind == 2 { -1.0 } else { 1.0 };
                        [
                            a * ((a + 1.0) + s * (a - 1.0) * cos + sa),
                            -2.0 * s * a * ((a - 1.0) + s * (a + 1.0) * cos),
                            a * ((a + 1.0) + s * (a - 1.0) * cos - sa),
                            (a + 1.0) - s * (a - 1.0) * cos + sa,
                            2.0 * s * ((a - 1.0) - s * (a + 1.0) * cos),
                            (a + 1.0) - s * (a - 1.0) * cos - sa,
                        ]
                    }
                    _ => [
                        1.0 + alpha * a,
                        -2.0 * cos,
                        1.0 - alpha * a,
                        1.0 + alpha / a,
                        -2.0 * cos,
                        1.0 - alpha / a,
                    ],
                };
                for ch in 0..2 {
                    let [b0, b1, b2, a0, a1, a2] = coeffs;
                    let f = &mut self.bq[(band * 4 + stage) * 2 + ch];
                    f.set(b0, b1, b2, a0, a1, a2);
                    let buf: &mut [f32] = if ch == 0 { left } else { right };
                    for s in buf.iter_mut() {
                        *s = f.tick(*s);
                    }
                }
            }
        }
        let out = db(v[42]);
        for s in left.iter_mut().chain(right.iter_mut()) {
            *s *= out;
        }
    }

    /// Static gain computer in dB with a soft knee. Returns the gain change (≤ 0 dB).
    fn curve(level_db: f32, threshold: f32, ratio: f32, knee: f32, expand: bool) -> f32 {
        let over = level_db - threshold;
        let slope = if expand {
            // Downward expansion below the threshold.
            -(ratio - 1.0)
        } else {
            1.0 / ratio - 1.0
        };
        let x = if expand { -over } else { over };
        let change = if knee > 0.0 && x.abs() <= knee / 2.0 {
            slope * (x + knee / 2.0).powi(2) / (2.0 * knee)
        } else if x > knee / 2.0 {
            slope * x
        } else {
            0.0
        };
        if expand {
            change.max(-120.0)
        } else {
            change
        }
    }

    /// §2e. 0 Threshold, 1 Ratio, 2 Attack, 3 Release, 4 Output, 5 Knee, 6 Auto Release,
    /// 7 Lookahead (0/1/10 ms), 8 Mode (Peak, RMS, Expand), 9 Envelope (Lin, Log),
    /// 10 Makeup, 11 Dry/Wet.
    fn compressor(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let threshold = v[0];
        let ratio = v[1].max(1.0);
        let knee = v[5].max(0.0);
        let mode = choice(v[8], 3);
        let log = choice(v[9], 2) == 1;
        let look = [0.0, 0.001, 0.010][choice(v[7], 3)];
        let look_n = (look * sr) as usize;
        self.prepare(sr, 2, 0.011);
        let len = self.lines[0].len();
        let attack = (-1.0 / (sr * v[2].max(0.01) / 1000.0)).exp();
        let rms_coeff = (-1.0 / (sr * 0.01)).exp();
        let makeup = if on(v[10]) && mode != 2 {
            -Self::curve(0.0, threshold, ratio, knee, false) * 0.5
        } else {
            0.0
        };
        let out = db(v[4] + makeup);
        let mix = (v[11] / 100.0).clamp(0.0, 1.0);
        for i in 0..left.len() {
            self.lines[0][self.write] = left[i];
            self.lines[1][self.write] = right[i];
            let (dl, dr) = (
                self.lines[0][(self.write + len - look_n) % len],
                self.lines[1][(self.write + len - look_n) % len],
            );
            self.write = (self.write + 1) % len;
            let peak = left[i].abs().max(right[i].abs());
            let level = if mode == 1 {
                let sq = (left[i] * left[i] + right[i] * right[i]) * 0.5;
                self.env[1] = rms_coeff * self.env[1] + (1.0 - rms_coeff) * sq;
                self.env[1].sqrt()
            } else {
                peak
            };
            let release_ms = if on(v[6]) {
                // Program-dependent: deeper reduction recovers more slowly.
                (40.0 + self.gain[0].abs() * 60.0).min(1200.0)
            } else {
                v[3].max(1.0)
            };
            let release = (-1.0 / (sr * release_ms / 1000.0)).exp();
            let change = if log {
                let target = Self::curve(
                    20.0 * level.max(1e-9).log10(),
                    threshold,
                    ratio,
                    knee,
                    mode == 2,
                );
                let c = if target < self.gain[0] {
                    attack
                } else {
                    release
                };
                self.gain[0] = c * self.gain[0] + (1.0 - c) * target;
                self.gain[0]
            } else {
                let c = if level > self.env[0] { attack } else { release };
                self.env[0] = c * self.env[0] + (1.0 - c) * level;
                let change = Self::curve(
                    20.0 * self.env[0].max(1e-9).log10(),
                    threshold,
                    ratio,
                    knee,
                    mode == 2,
                );
                self.gain[0] = change;
                change
            };
            let g = db(change) * out;
            left[i] = dl * (1.0 - mix) + dl * g * mix;
            right[i] = dr * (1.0 - mix) + dr * g * mix;
        }
    }

    /// §2h. 0 Threshold, 1 Ratio, 2 Makeup, 3 Attack, 4 Release (0 = Auto), 5 Range,
    /// 6 Soft clip, 7 Dry/Wet.
    fn glue(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let threshold = v[0];
        let ratio = v[1].max(1.0);
        // The knee is fixed and hardens as the ratio rises.
        let knee = 12.0 / ratio;
        let range = v[5].min(0.0);
        let attack = (-1.0 / (sr * v[3].max(0.01) / 1000.0)).exp();
        let auto = v[4] <= 0.0;
        let makeup = db(v[2]);
        let mix = (v[7] / 100.0).clamp(0.0, 1.0);
        let clip = on(v[6]);
        let ceiling = db(-0.5);
        for i in 0..left.len() {
            let level = left[i].abs().max(right[i].abs());
            let target = Self::curve(
                20.0 * level.max(1e-9).log10(),
                threshold,
                ratio,
                knee,
                false,
            )
            .max(range);
            let release_s = if auto {
                // Slow base release that speeds up after short transients.
                if self.env[0] > target + 3.0 {
                    0.1
                } else {
                    0.6
                }
            } else {
                v[4]
            };
            let release = (-1.0 / (sr * release_s)).exp();
            let c = if target < self.gain[0] {
                attack
            } else {
                release
            };
            self.gain[0] = c * self.gain[0] + (1.0 - c) * target;
            self.env[0] = target;
            let g = db(self.gain[0]) * makeup;
            for buf in [&mut left[i], &mut right[i]] {
                let mut y = *buf * (1.0 - mix) + *buf * g * mix;
                if clip {
                    y = ceiling * (y / ceiling).tanh();
                }
                *buf = y;
            }
        }
    }

    /// §2i. 0 Ceiling, 1 Gain, 2 Maximize, 3 Release, 4 Auto, 5 Lookahead (1.5/3/6 ms),
    /// 6 Ceiling Mode (Standard, Soft Clip, True Peak), 7 Routing (L/R, M/S), 8 Link.
    fn limiter(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let maximize = on(v[2]);
        let (pre_db, ceiling_db) = if maximize {
            // Ceiling acts as Threshold and Gain as Output.
            (v[1].min(0.0) - v[0], v[1].min(0.0))
        } else {
            (v[1], v[0])
        };
        let ceiling = db(ceiling_db).min(1.0);
        let pre = db(pre_db);
        let look_n = (([0.0015, 0.003, 0.006][choice(v[5], 3)]) * sr).max(1.0) as usize;
        if self.look.len() != look_n + 1 {
            self.look = vec![[1.0; 2]; look_n + 1];
            self.lines = vec![vec![0.0; look_n + 1]; 2];
            self.write = 0;
            self.gain = [1.0; 2];
        }
        let mode = choice(v[6], 3);
        let ms = choice(v[7], 2) == 1;
        let link = (v[8] / 100.0).clamp(0.0, 1.0);
        let len = look_n + 1;
        for i in 0..left.len() {
            let (mut a, mut b) = (left[i] * pre, right[i] * pre);
            if ms {
                (a, b) = ((a + b) * 0.5, (a - b) * 0.5);
            }
            let prev = [
                self.lines[0][(self.write + len - 1) % len],
                self.lines[1][(self.write + len - 1) % len],
            ];
            let mut need = [1.0f32; 2];
            for (ch, x) in [a, b].into_iter().enumerate() {
                let mut peak = x.abs();
                if mode == 2 {
                    // True Peak: also bound the value between this sample and the last.
                    peak = peak.max(((x + prev[ch]) * 0.5).abs() * 1.2);
                }
                let bound = if ms { ceiling * 0.5 } else { ceiling };
                need[ch] = if peak > bound { bound / peak } else { 1.0 };
            }
            let shared = need[0].min(need[1]);
            for n in &mut need {
                *n = link * shared + (1.0 - link) * *n;
            }
            self.look[self.write] = need;
            self.lines[0][self.write] = a;
            self.lines[1][self.write] = b;
            self.write = (self.write + 1) % len;
            let out_a = self.lines[0][self.write];
            let out_b = self.lines[1][self.write];
            let mut ys = [out_a, out_b];
            for ch in 0..2 {
                let target = self.look.iter().map(|n| n[ch]).fold(1.0f32, f32::min);
                let release_ms = if on(v[4]) {
                    20.0 + (1.0 - self.gain[ch]) * 400.0
                } else {
                    v[3].max(1.0)
                };
                let release = (-1.0 / (sr * release_ms / 1000.0)).exp();
                self.gain[ch] = if target < self.gain[ch] {
                    target
                } else {
                    release * self.gain[ch] + (1.0 - release) * target
                };
                ys[ch] *= self.gain[ch];
            }
            if ms {
                ys = [ys[0] + ys[1], ys[0] - ys[1]];
            }
            for (slot, y) in [&mut left[i], &mut right[i]].into_iter().zip(ys) {
                *slot = if mode == 1 {
                    ceiling * (y / ceiling).tanh()
                } else {
                    y.clamp(-ceiling, ceiling)
                };
            }
        }
    }

    /// §2k. 0 Drive, 1 Output, 2 Type, 3 Base, 4 Color, 5 Amt Lo, 6 Amt Hi, 7 Frequency,
    /// 8 Width, 9 WS Drive, 10 Curve, 11 Depth, 12 Linear, 13 Damp, 14 Period,
    /// 15 Soft Clip (off, soft, hard), 16 Dry/Wet.
    fn saturator(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let drive = db(v[0]);
        let norm = 1.0 / drive.sqrt().max(1.0);
        let out = db(v[1]);
        let kind = choice(v[2], 8);
        let base = db(v[3]).max(1e-3);
        let color = on(v[4]);
        let lo = v[5] / 100.0;
        let hi = v[6] / 100.0;
        let ws = [v[9], v[10], v[11], v[12], v[13], v[14]].map(|x| x / 100.0);
        let clip = choice(v[15], 3);
        let mix = (v[16] / 100.0).clamp(0.0, 1.0);
        let shape = |x: f32| -> f32 {
            match kind {
                1 => (x.clamp(-1.0, 1.0) * FRAC_PI_2).sin(),
                2 => {
                    x / (1.0 + x.abs() / (base * 4.0 + 0.25))
                        * (1.0 + 1.0 / (base * 4.0 + 0.25))
                        * 0.5
                }
                3 => x / (1.0 + x.abs()) * 1.5,
                4 => x / (1.0 + x.powi(4)).powf(0.25),
                5 => (x * FRAC_PI_2).sin(),
                6 => x.clamp(-1.0, 1.0),
                7 => {
                    let [d, curve, depth, linear, damp, period] = ws;
                    let x = x * (1.0 + d * 4.0);
                    let mut y = (1.0 - linear * 0.5) * x
                        + curve * x.powi(3) * 0.3
                        + depth * (x * PI * (1.0 + period * 8.0)).sin() * 0.5;
                    if damp > 0.0 && x.abs() < damp * 0.5 {
                        y *= x.abs() / (damp * 0.5);
                    }
                    y / (1.0 + y * y).sqrt()
                }
                _ => x.tanh(),
            }
        };
        for (ch, buf) in [left, right].into_iter().enumerate() {
            for s in buf.iter_mut() {
                let dry = *s;
                let mut x = dry;
                if color {
                    // Pre-shaper colour: low shelf below 300 Hz and a band at Frequency.
                    let (low, _, _) = self.svf[ch].tick(x, 300.0, 1.414, sr);
                    let k = 1.0 / (0.2 + v[8] / 100.0 * 4.0);
                    let (_, band, _) = self.svf[2 + ch].tick(x, v[7], k, sr);
                    x += low * lo + band * k * hi;
                }
                let mut y = shape(x * drive) * norm * out;
                y = match clip {
                    1 => y.tanh(),
                    2 => y.clamp(-1.0, 1.0),
                    _ => y,
                };
                *s = dry * (1.0 - mix) + y * mix;
            }
        }
    }

    /// §2c. 0 Freq, 1 Res, 2 Type, 3 Slope (6/12/24/48 dB), 4 Morph, 5 Drive, 6 Circuit,
    /// 7 Env Attack, 8 Env Release, 9 Envelope, 10 LFO Amt, 11 LFO Rate, 12 LFO Wave,
    /// 13 LFO Phase, 14 LFO Morph, 15 Clip, 16 Output, 17 Dry/Wet.
    /// Types: 0 Low-pass, 1 High-pass, 2 Band-pass, 3 Notch, 4 Morph, 5 DJ, 6 Comb,
    /// 7 Resampling, 8 Notch + LP, 9 Vowel. Circuits: 0 SVF, 1 DFM, 2 MS2, 3 PRD.
    fn autofilter(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let res = (v[1] / 100.0).clamp(0.0, 1.0);
        let k = 1.0 / (0.75 * 16f32.powf(res));
        let kind = choice(v[2], 10);
        let slope = choice(v[3], 4);
        let stages = match (kind, slope) {
            (4, 0) => 0,
            (4, 3) => 4,
            (_, 0 | 1) => 1,
            (4, _) => 2,
            _ => 2,
        };
        let stages = if slope == 1 { 1 } else { stages };
        let morph = (v[4] / 100.0).clamp(0.0, 1.0);
        let drive = db(v[5] / 100.0 * 24.0);
        let circuit = choice(v[6], 4);
        let attack = (-1.0 / (sr * v[7].max(0.1) / 1000.0)).exp();
        let release = (-1.0 / (sr * v[8].max(1.0) / 1000.0)).exp();
        let env_oct = v[9] / 100.0 * 4.0;
        let lfo_oct = v[10] / 100.0 * 3.0;
        let lfo_step = v[11].max(0.0) / sr;
        let wave = choice(v[12], 8);
        let lfo_offset = v[13] / 360.0;
        let lfo_morph = v[14] / 100.0;
        let out = db(v[16]);
        let mix = (v[17] / 100.0).clamp(0.0, 1.0);
        self.prepare(sr, 2, 0.06);
        let len = self.lines[0].len();
        for i in 0..left.len() {
            let level = left[i].abs().max(right[i].abs());
            let c = if level > self.env[0] { attack } else { release };
            self.env[0] = c * self.env[0] + (1.0 - c) * level;
            let env = self.env[0].min(1.0);
            let mut lfos = [0.0; 2];
            if lfo_oct != 0.0 {
                let mut r = self.rand;
                lfos[0] = lfo(wave, self.phase, lfo_morph, &mut self.rand);
                lfos[1] = lfo(wave, self.phase + lfo_offset, lfo_morph, &mut r);
            }
            self.phase += lfo_step;
            if self.phase > 1e6 {
                self.phase -= 1e6;
            }
            for (ch, lfo_now) in lfos.into_iter().enumerate() {
                let dry = if ch == 0 { left[i] } else { right[i] };
                let fc =
                    (v[0] * 2f32.powf(env_oct * env + lfo_oct * lfo_now)).clamp(20.0, sr * 0.45);
                let mut x = dry * drive;
                if circuit == 1 {
                    x = x.tanh();
                }
                let svf = &mut self.svf[ch * 4..ch * 4 + 4];
                let y = match kind {
                    5 => {
                        // DJ: below the middle of the dial a low-pass closes, above it a
                        // high-pass opens.
                        let t = ((fc / 20.0).ln() / 1000f32.ln()).clamp(0.0, 1.0);
                        if t < 0.5 {
                            let f = 20.0 * 1000f32.powf(t * 2.0);
                            let (lo, _, _) = svf[0].tick(x, f, k, sr);
                            svf[1].tick(lo, f, k, sr).0
                        } else {
                            let f = 20.0 * 1000f32.powf((t - 0.5) * 2.0);
                            let (_, _, hi) = svf[0].tick(x, f, k, sr);
                            svf[1].tick(hi, f, k, sr).2
                        }
                    }
                    6 => {
                        // Comb: feedback at the period of Freq; Morph sets the polarity.
                        let d = sr / fc;
                        let buf = &mut self.lines[ch];
                        let fb =
                            read(buf, self.write, d) * (morph * 2.0 - 1.0) * (0.5 + res * 0.45);
                        let y = x + fb;
                        buf[self.write] = y;
                        y * 0.5
                    }
                    7 => {
                        // Resampling: sample and hold at twice Freq.
                        self.hold_count += 1.0;
                        if self.hold_count >= sr / (fc * 2.0) {
                            self.hold_count = 0.0;
                            self.hold = [left[i] * drive, right[i] * drive];
                        }
                        self.hold[ch]
                    }
                    9 => {
                        // Vowel: three formant band-passes; Morph walks a-e-i-o-u, Freq shifts.
                        const F: [[f32; 3]; 5] = [
                            [800.0, 1150.0, 2900.0],
                            [400.0, 1600.0, 2700.0],
                            [350.0, 1700.0, 2700.0],
                            [450.0, 800.0, 2830.0],
                            [325.0, 700.0, 2700.0],
                        ];
                        let pos = morph * 4.0;
                        let a = (pos.floor() as usize).min(3);
                        let t = pos - a as f32;
                        let shift = (fc / 1000.0).clamp(0.25, 4.0).sqrt();
                        let q = 0.1 + (1.0 - res) * 0.15;
                        (0..3)
                            .map(|n| {
                                let f = (F[a][n] + (F[a + 1][n] - F[a][n]) * t) * shift;
                                svf[n].tick(x, f, q, sr).1 * q
                            })
                            .sum::<f32>()
                            * 2.0
                    }
                    _ => {
                        let mut y = x;
                        let pick = |svf: &mut Svf, x: f32| {
                            let (lo, band, hi) = svf.tick(x, fc, k, sr);
                            let notch = lo + hi;
                            match kind {
                                1 => hi,
                                2 => band * k,
                                3 | 8 => notch,
                                4 => {
                                    let m = morph * 3.0;
                                    let outs = [lo, band * k, hi, notch];
                                    let a = (m.floor() as usize).min(2);
                                    outs[a] + (outs[a + 1] - outs[a]) * (m - a as f32)
                                }
                                _ => lo,
                            }
                        };
                        if stages == 0 {
                            // 6 dB/oct one-pole for Morph at its gentlest slope.
                            let g = 1.0 - (-TAU * fc / sr).exp();
                            self.env[2 + ch] += g * (y - self.env[2 + ch]);
                            y = self.env[2 + ch];
                        }
                        for s in svf.iter_mut().take(stages) {
                            y = pick(s, y);
                            if circuit == 2 {
                                y = y / (1.0 + y.abs() * 0.3);
                            }
                        }
                        if kind == 8 {
                            // Notch + LP: a low-pass above the notch, placed by Morph.
                            let f = (fc * 2f32.powf(1.0 + morph * 4.0)).min(sr * 0.45);
                            y = svf[3].tick(y, f, 1.414, sr).0;
                        }
                        y
                    }
                };
                let mut y = if circuit == 3 { y.clamp(-1.0, 1.0) } else { y };
                y /= drive.sqrt();
                if on(v[15]) {
                    y = y.tanh();
                }
                let y = y * out;
                let o = dry * (1.0 - mix) + y * mix;
                if ch == 0 {
                    left[i] = o;
                } else {
                    right[i] = o;
                }
            }
            self.write = (self.write + 1) % len;
        }
    }

    /// §2f. 0 Time (L), 1 Feedback, 2 Dry/Wet, 3 Sync, 4 Beat L, 5 Beat R, 6 Offset L,
    /// 7 Offset R, 8 Time R, 9 Link, 10 Freeze, 11 Ping Pong, 12 Filter, 13 Filter Freq,
    /// 14 Filter Width, 15 LFO Delay, 16 LFO Filter, 17 LFO Rate, 18 LFO Wave, 19 LFO Morph,
    /// 20 Smoothing (Repitch, Fade, Jump).
    fn delay(&mut self, v: &[f32], tempo: f32, left: &mut [f32], right: &mut [f32], sr: f32) {
        self.prepare(sr, 2, 5.1);
        let len = self.lines[0].len();
        let link = on(v[9]);
        let sixteenth = 60.0 / tempo.max(1.0) / 4.0;
        let target = |ch: usize| -> f32 {
            let src = if link { 0 } else { ch };
            let seconds = if on(v[3]) {
                v[4 + src].round().max(1.0) * sixteenth
            } else {
                v[[0, 8][src]] / 1000.0
            };
            (seconds * (1.0 + v[6 + ch] / 100.0) * sr).clamp(1.0, 5.0 * sr)
        };
        let targets = [target(0), target(1)];
        let feedback = (v[1] / 100.0).clamp(0.0, 0.95);
        let mix = (v[2] / 100.0).clamp(0.0, 1.0);
        let freeze = on(v[10]);
        let ping = on(v[11]);
        let filter = on(v[12]);
        let bw = v[14].clamp(0.5, 9.0);
        let k = 2.0 * (std::f32::consts::LN_2 / 2.0 * bw).sinh();
        let smoothing = choice(v[20], 3);
        let glide = 1.0 - (-1.0 / (0.05 * sr)).exp();
        let lfo_step = v[17].max(0.0) / sr;
        let wave = choice(v[18], 7);
        let wave = [0, 1, 4, 5, 3, 7, 6][wave];
        let fade_step = 1.0 / (0.05 * sr);
        if self.delay_now[0] == 0.0 {
            self.delay_now = targets;
            self.delay_old = targets;
            self.fade = 1.0;
        }
        for i in 0..left.len() {
            let mod_ = lfo(wave, self.phase, v[19] / 100.0, &mut self.rand);
            self.phase += lfo_step;
            if self.phase > 1e6 {
                self.phase -= 1e6;
            }
            if smoothing == 1 && self.fade >= 1.0 && targets != self.delay_now {
                self.delay_old = self.delay_now;
                self.delay_now = targets;
                self.fade = 0.0;
            }
            let mut taps = [0.0f32; 2];
            for ch in 0..2 {
                match smoothing {
                    0 => self.delay_now[ch] += (targets[ch] - self.delay_now[ch]) * glide,
                    2 => self.delay_now[ch] = targets[ch],
                    _ => {}
                }
                let wobble = 1.0 + mod_ * v[15] / 100.0 * 0.05;
                let now = read(&self.lines[ch], self.write, self.delay_now[ch] * wobble);
                taps[ch] = if smoothing == 1 && self.fade < 1.0 {
                    let old = read(&self.lines[ch], self.write, self.delay_old[ch] * wobble);
                    old + (now - old) * self.fade
                } else {
                    now
                };
                if filter {
                    let fc = v[13] * 2f32.powf(mod_ * v[16] / 100.0 * 3.0);
                    taps[ch] = self.svf[ch].tick(taps[ch], fc, k, sr).1 * k;
                }
            }
            self.fade = (self.fade + fade_step).min(1.0);
            let (in_l, in_r) = if ping {
                ((left[i] + right[i]) * 0.5, 0.0)
            } else {
                (left[i], right[i])
            };
            let (fb_l, fb_r) = if ping {
                (taps[1], taps[0])
            } else {
                (taps[0], taps[1])
            };
            if freeze {
                self.lines[0][self.write] = fb_l;
                self.lines[1][self.write] = fb_r;
            } else {
                self.lines[0][self.write] = in_l + fb_l * feedback;
                self.lines[1][self.write] = in_r + fb_r * feedback;
            }
            self.write = (self.write + 1) % len;
            left[i] = left[i] * (1.0 - mix) + taps[0] * mix;
            right[i] = right[i] * (1.0 - mix) + taps[1] * mix;
        }
    }

    /// §2d. 0 Rate, 1 Amount, 2 Dry/Wet, 3 Mode (Chorus, Ensemble, Vibrato), 4 Shape,
    /// 5 Offset, 6 Delay (0 = Auto), 7 Taps, 8 Feedback, 9 Invert, 10 High-Pass,
    /// 11 HP Freq, 12 Width, 13 Warmth, 14 Output.
    fn chorus(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        let mode = choice(v[3], 3);
        let mix = if mode == 2 {
            1.0
        } else {
            (v[2] / 100.0).clamp(0.0, 1.0)
        };
        if mix <= 0.0 {
            return;
        }
        self.prepare(sr, 2, 0.08);
        let len = self.lines[0].len();
        let depth = v[1].max(0.0) / 1000.0 * sr;
        let step = v[0].max(0.0) / sr;
        let shape = (v[4] / 100.0).clamp(0.0, 1.0);
        let base_ms = if v[6] <= 0.0 { 12.0 } else { v[6] };
        let base = base_ms / 1000.0 * sr;
        let feedback = if mode == 2 {
            0.0
        } else {
            (v[8] / 100.0).clamp(0.0, 0.95) * if on(v[9]) { -1.0 } else { 1.0 }
        };
        let width = if mode == 2 { 1.0 } else { v[12] / 100.0 };
        let warmth = v[13] / 100.0;
        let out = db(v[14]);
        // Tap phases (in cycles) and base delays per mode, per channel.
        let taps: Vec<(f32, f32)> = match mode {
            1 => (0..3)
                .map(|n| (n as f32 / 3.0, base * (0.7 + 0.3 * n as f32)))
                .collect(),
            2 => vec![(0.0, base)],
            _ => {
                let mut t = vec![(0.0, base)];
                if v[7].round() >= 2.0 {
                    t.push((0.5, if v[6] <= 0.0 { base * 1.6 } else { base }));
                }
                t
            }
        };
        let gain = 1.0 / taps.len() as f32;
        let channel_offset = match mode {
            2 => v[5] / 360.0,
            1 => 1.0 / 6.0,
            _ => 0.25,
        };
        for i in 0..left.len() {
            let mut wet = [0.0f32; 2];
            for (ch, w) in wet.iter_mut().enumerate() {
                for &(phase, base) in &taps {
                    let p = self.phase + phase + channel_offset * ch as f32;
                    let sine = (TAU * p).sin();
                    let tri = 1.0 - 4.0 * (p.rem_euclid(1.0) - 0.5).abs();
                    let m = if mode == 2 {
                        sine + (tri - sine) * shape
                    } else {
                        sine
                    };
                    *w += read(
                        &self.lines[ch],
                        self.write,
                        base + depth * (1.0 + m) * 0.5 + 1.0,
                    ) * gain;
                }
            }
            for (ch, input) in [left[i], right[i]].into_iter().enumerate() {
                let mut x = input;
                if on(v[10]) {
                    x = self.svf[ch].tick(x, v[11], 1.414, sr).2;
                }
                self.lines[ch][self.write] = x + wet[ch] * feedback;
            }
            self.write = (self.write + 1) % len;
            let mid = (wet[0] + wet[1]) * 0.5;
            let side = (wet[0] - wet[1]) * 0.5 * width;
            let mut w = [mid + side, mid - side];
            if warmth > 0.0 {
                for (ch, s) in w.iter_mut().enumerate() {
                    let d = 1.0 + warmth * 2.0;
                    let sat = (*s * d).tanh() / d;
                    let (lo, _, _) = self.svf[2 + ch].tick(sat, 9000.0, 1.414, sr);
                    *s += (lo - *s) * warmth;
                }
            }
            left[i] = left[i] * (1.0 - mix) + w[0] * out * mix;
            right[i] = right[i] * (1.0 - mix) + w[1] * out * mix;
            self.phase = (self.phase + step).rem_euclid(1.0);
        }
    }

    /// §2j. 0 Decay, 1 Dry/Wet, 2 Predelay, 3 Size, 4 Lo Cut, 5 Lo Cut Freq, 6 Hi Cut,
    /// 7 Hi Cut Freq, 8 Spin, 9 Spin Amount, 10 Spin Rate, 11 Shape, 12 Hi Shelf,
    /// 13 Hi Shelf Freq, 14 Hi Shelf Gain, 15 Lo Shelf, 16 Lo Shelf Freq, 17 Lo Shelf Gain,
    /// 18 Diffusion, 19 Scale, 20 Chorus, 21 Chorus Amount, 22 Chorus Rate, 23 Smooth,
    /// 24 Freeze, 25 Flat, 26 Cut, 27 Stereo, 28 Density, 29 Reflect, 30 Diffuse.
    fn reverb(&mut self, v: &[f32], left: &mut [f32], right: &mut [f32], sr: f32) {
        // Lines: 0 predelay, 1..=4 input diffusers, 5..=12 the eight-line feedback network.
        const BASE: [f32; 8] = [
            0.0297, 0.0371, 0.0411, 0.0437, 0.0503, 0.0571, 0.0617, 0.0683,
        ];
        const DIFF: [f32; 4] = [0.0047, 0.0036, 0.0127, 0.0093];
        const EARLY: [f32; 6] = [0.0043, 0.0089, 0.0131, 0.0187, 0.0233, 0.0297];
        self.prepare(sr, 13, 1.1);
        let len = self.lines[0].len();
        let target_size = (v[3] / 100.0).clamp(0.0022, 5.0).sqrt();
        let smooth = [0.0, 1.0, 0.1][choice(v[23], 3)];
        if self.size_now == 0.0 || smooth == 0.0 {
            self.size_now = target_size;
        }
        let size_glide = if smooth > 0.0 {
            1.0 - (-1.0 / (smooth * sr)).exp()
        } else {
            1.0
        };
        let freeze = on(v[24]);
        let flat = freeze && on(v[25]);
        let cut = freeze && on(v[26]);
        let decay = v[0].max(0.1);
        let predelay = (v[2] / 1000.0 * sr).max(1.0);
        let shape = (v[11] / 100.0).clamp(0.0, 1.0);
        let diffusion = (v[18] / 100.0).clamp(0.0, 1.0) * 0.7;
        let scale = 0.3 + (v[19] / 100.0).clamp(0.0, 1.0) * 1.4;
        let density = choice(v[28], 4) + 1;
        let width = (v[27] / 120.0).clamp(0.0, 1.0);
        let reflect = db(v[29]);
        let diffuse = db(v[30]);
        let mix = (v[1] / 100.0).clamp(0.0, 1.0);
        let spin_depth = if on(v[8]) {
            v[9] / 100.0 * 0.002 * sr
        } else {
            0.0
        };
        let spin_step = v[10].max(0.0) / sr;
        let chorus_depth = if on(v[20]) {
            v[21] / 100.0 * 0.001 * sr
        } else {
            0.0
        };
        let chorus_step = v[22].max(0.0) / sr;
        let hi_gain = if on(v[12]) && !flat {
            v[14].clamp(0.05, 1.0)
        } else {
            1.0
        };
        let lo_gain = if on(v[15]) && !flat {
            v[17].clamp(0.05, 1.0)
        } else {
            1.0
        };
        let hi_coeff = 1.0 - (-TAU * v[13].max(20.0) / sr).exp();
        let lo_coeff = 1.0 - (-TAU * v[16].max(20.0) / sr).exp();
        for i in 0..left.len() {
            self.size_now += (target_size - self.size_now) * size_glide;
            let size = self.size_now;
            let mut x = if cut { 0.0 } else { (left[i] + right[i]) * 0.5 };
            if on(v[4]) {
                x = self.svf[0].tick(x, v[5], 1.414, sr).2;
            }
            if on(v[6]) {
                x = self.svf[1].tick(x, v[7], 1.414, sr).0;
            }
            self.lines[0][self.write] = x;
            // Early reflections: six taps after the predelay, alternating sides.
            let spin = (TAU * self.phase).sin() * spin_depth;
            let mut early = [0.0f32; 2];
            for (n, t) in EARLY.iter().enumerate() {
                let d = predelay + t * size * sr + spin * if n % 2 == 0 { 1.0 } else { -1.0 };
                let w = (-(n as f32) * (0.2 + shape * 0.8)).exp() * 0.4;
                early[n % 2] += read(&self.lines[0], self.write, d) * w;
            }
            // Diffusion: series all-passes on the delayed input, as many as Density asks.
            let mut d_in = read(&self.lines[0], self.write, predelay + EARLY[5] * size * sr);
            for (n, t) in DIFF.iter().enumerate().take(density) {
                let line = 1 + n;
                let delayed = read(&self.lines[line], self.write, t * scale * sr);
                let y = -diffusion * d_in + delayed;
                self.lines[line][self.write] = d_in + diffusion * y;
                d_in = y;
            }
            // Feedback network: Householder mixing of eight lines.
            let chorus = (TAU * self.hold_count).sin() * chorus_depth;
            let mut outs = [0.0f32; 8];
            for (n, t) in BASE.iter().enumerate() {
                let d = t * size * sr + chorus * if n % 2 == 0 { 1.0 } else { -1.0 };
                outs[n] = read(&self.lines[5 + n], self.write, d.min((len - 4) as f32));
            }
            let sum: f32 = outs.iter().sum::<f32>() * 0.25;
            for n in 0..8 {
                let d_samples = BASE[n] * size * sr;
                let g = if freeze {
                    1.0
                } else {
                    10f32.powf(-3.0 * d_samples / (decay * sr))
                };
                let mut y = outs[n] - sum;
                // Shelves scale how much of the highs and lows survive each pass.
                let lp = &mut self.poles[n];
                *lp += hi_coeff * (y - *lp);
                let low_part = *lp;
                y = low_part + (y - low_part) * hi_gain;
                let lo = &mut self.poles[8 + n];
                *lo += lo_coeff * (y - *lo);
                y = (y - *lo) + *lo * lo_gain;
                self.lines[5 + n][self.write] = d_in * 0.35 + y * g;
            }
            self.write = (self.write + 1) % len;
            self.phase = (self.phase + spin_step).rem_euclid(1.0);
            self.hold_count = (self.hold_count + chorus_step).rem_euclid(1.0);
            let tail_l = (outs[0] + outs[2] + outs[4] + outs[6]) * 0.35;
            let tail_r = (outs[1] + outs[3] + outs[5] + outs[7]) * 0.35;
            let wl = early[0] * reflect + tail_l * diffuse;
            let wr = early[1] * reflect + tail_r * diffuse;
            let mid = (wl + wr) * 0.5;
            let side = (wl - wr) * 0.5 * width;
            left[i] = left[i] * (1.0 - mix) + (mid + side) * mix;
            right[i] = right[i] * (1.0 - mix) + (mid - side) * mix;
        }
    }
}
