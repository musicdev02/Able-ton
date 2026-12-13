//! Impulse: an eight-slot drum sampler built from `docs/live12/devices.md` §1k.
//!
//! Each slot plays its own sample file on one key: slot 1 on C3, then the white
//! keys up to C4 (our reading of the catalog, unknown 15). Per slot: Start (ms into
//! the file), Transp, Stretch (time scaled without changing pitch by overlapped
//! Hann grains), a filter (LP, HP, BP, notch) with Frequency and Resonance, a
//! saturator Drive, a Decay envelope in Trigger mode (decays from the note start)
//! or Gate mode (holds until key-up, then decays), Pan and Volume. Global Volume,
//! Transp and Time (scales every stretch and decay); Link makes slots 7 and 8 cut
//! each other. A slot with no sample is silent.

use crate::analog::Svf;
use crate::sampler::NoteEvent;
use crate::Mixdown;

/// Number of parameters in `ableton_devices::IMPULSE_PARAMS`.
pub const PARAM_COUNT: usize = 94;
/// The first per-slot parameter and the parameters per slot.
pub const SLOT_BASE: usize = 6;
pub const SLOT_PARAMS: usize = 11;
/// The key of each slot.
pub const SLOT_KEYS: [u8; 8] = [60, 62, 64, 65, 67, 69, 71, 72];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub start: f64,
    pub transpose: f64,
    /// Time factor: 1 plays as recorded, 2 twice as long.
    pub stretch: f64,
    /// (type 0 LP, 1 HP, 2 BP, 3 notch; frequency; resonance), None when fully open.
    pub filter: Option<(u8, f64, f64)>,
    pub drive: f64,
    pub decay: f64,
    pub gate: bool,
    pub pan: f64,
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpulseParams {
    pub gain: f64,
    pub slots: [Slot; 8],
    pub link: bool,
}

fn db(x: f32) -> f64 {
    10f64.powf(x as f64 / 20.0)
}

impl ImpulseParams {
    /// 0 Start, 1 Length (the v1 fallback voice), 2 Volume, 3 Transp, 4 Time,
    /// 5 Link; then per slot from 6, 11 each: Start, Transp, Stretch, Filter Type,
    /// Frequency, Resonance, Drive, Decay, Gate, Pan, Volume.
    pub fn from_values(value: impl Fn(usize) -> f32) -> Self {
        let transp = value(3).round().clamp(-48.0, 48.0) as f64;
        let time = 2f64.powf(value(4).clamp(-100.0, 100.0) as f64 / 50.0);
        let slot = |k: usize| {
            let v = |i: usize| value(SLOT_BASE + k * SLOT_PARAMS + i);
            let freq = v(4).clamp(30.0, 18_000.0) as f64;
            let kind = v(3).round().clamp(0.0, 3.0) as u8;
            Slot {
                start: v(0).clamp(0.0, 100.0) as f64 / 1000.0,
                transpose: v(1).round().clamp(-48.0, 48.0) as f64 + transp,
                stretch: 2f64.powf(v(2).clamp(-100.0, 100.0) as f64 / 100.0) * time,
                filter: (!(kind == 0 && freq >= 18_000.0)).then_some((
                    kind,
                    freq,
                    v(5).clamp(0.0, 100.0) as f64 / 100.0,
                )),
                drive: v(6).clamp(0.0, 100.0) as f64 / 100.0,
                decay: (v(7).clamp(1.0, 10_000.0) as f64 / 1000.0) * time,
                gate: v(8) >= 0.5,
                pan: v(9).clamp(-50.0, 50.0) as f64 / 50.0,
                gain: db(v(10).clamp(-70.0, 24.0)),
            }
        };
        Self {
            gain: db(value(2).clamp(-70.0, 24.0)),
            slots: std::array::from_fn(slot),
            link: value(5) >= 0.5,
        }
    }
}

fn read(sample: &Mixdown, pos: f64) -> (f64, f64) {
    let n = sample.left.len();
    if pos < 0.0 || n == 0 {
        return (0.0, 0.0);
    }
    let i = pos.floor() as usize;
    if i + 1 >= n {
        return (0.0, 0.0);
    }
    let f = pos - i as f64;
    let lerp = |c: &[f32]| c[i] as f64 * (1.0 - f) + c[i + 1] as f64 * f;
    (lerp(&sample.left), lerp(&sample.right))
}

/// Play `notes` through the slots holding `samples` into `mix` with `gains`.
pub fn render(
    params: &ImpulseParams,
    samples: &[Option<Mixdown>],
    notes: &[NoteEvent],
    mix: &mut Mixdown,
    gains: [f32; 2],
) {
    let sr = mix.sample_rate as f64;
    let frames = mix.left.len();
    let slot_of = |pitch: u8| SLOT_KEYS.iter().position(|&k| k == pitch);
    for (index, note) in notes.iter().enumerate() {
        let Some(k) = slot_of(note.pitch) else {
            continue;
        };
        let Some(sample) = samples.get(k).and_then(Option::as_ref) else {
            continue;
        };
        let slot = &params.slots[k];
        // Link: slots 7 and 8 cut each other at the other's next note.
        let cut = if params.link && k >= 6 {
            notes
                .iter()
                .skip(index + 1)
                .filter(|n| slot_of(n.pitch).is_some_and(|o| o >= 6))
                .map(|n| n.start)
                .find(|&s| s > note.start)
        } else {
            None
        };
        let rate = 2f64.powf(slot.transpose / 12.0) * sample.sample_rate as f64 / sr;
        let begin = slot.start * sample.sample_rate as f64;
        let source_len = (sample.left.len() as f64 - begin).max(0.0);
        let mut length = (source_len / rate * slot.stretch).ceil() as usize;
        if let Some(c) = cut {
            length = length.min(((c - note.start).max(0.0) * sr) as usize);
        }
        let held = (note.duration.max(0.0) * sr) as usize;
        let start = (note.start.max(0.0) * sr).round() as usize;
        let amp = slot.gain * params.gain * note.velocity as f64 / 127.0;
        let (pl, pr) = ((1.0 - slot.pan).min(1.0), (1.0 + slot.pan).min(1.0));
        let grain = (0.04 * sr) as usize;
        let hop = grain / 2;
        let mut svf = [Svf::default(); 2];
        for i in 0..length {
            let out = start + i;
            if out >= frames {
                break;
            }
            // Source position: straight when unstretched, else two overlapped grains
            // that each read at the pitch rate from where the stretched time points.
            let (mut l, mut r) = if (slot.stretch - 1.0).abs() < 1e-6 {
                read(sample, begin + i as f64 * rate)
            } else {
                let mut acc = (0.0, 0.0);
                let g0 = i / hop;
                for g in g0.saturating_sub(1)..=g0 {
                    let g_start = g * hop;
                    let offset = i - g_start;
                    if offset >= grain {
                        continue;
                    }
                    let w =
                        0.5 - 0.5 * (std::f64::consts::TAU * offset as f64 / grain as f64).cos();
                    let pos = begin + g_start as f64 * rate / slot.stretch + offset as f64 * rate;
                    let (a, b) = read(sample, pos);
                    acc.0 += a * w;
                    acc.1 += b * w;
                }
                acc
            };
            if let Some((kind, freq, res)) = slot.filter {
                let pick = |(lo, band, hi): (f64, f64, f64)| match kind {
                    0 => lo,
                    1 => hi,
                    2 => band,
                    _ => lo + hi,
                };
                l = pick(svf[0].tick(l, freq, res, sr));
                r = pick(svf[1].tick(r, freq, res, sr));
            }
            if slot.drive > 0.0 {
                let d = 1.0 + 9.0 * slot.drive;
                l = (l * d).tanh() / d.sqrt();
                r = (r * d).tanh() / d.sqrt();
            }
            let since = if slot.gate { i.saturating_sub(held) } else { i };
            // Decay is the time to -60 dB.
            let env = (-(since as f64) / (slot.decay * sr).max(1.0) * 6.91).exp();
            let fade_in = (i as f64 / (0.001 * sr)).min(1.0);
            let g = amp * env * fade_in;
            mix.left[out] += (l * g * pl) as f32 * gains[0];
            mix.right[out] += (r * g * pr) as f32 * gains[1];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44_100;

    fn params(over: &[(usize, f32)]) -> ImpulseParams {
        let mut v: Vec<f32> = ableton_devices::IMPULSE_PARAMS
            .iter()
            .map(|p| p.default)
            .collect();
        for &(i, x) in over {
            v[i] = x;
        }
        ImpulseParams::from_values(|i| v[i])
    }

    fn slot(k: usize, i: usize) -> usize {
        SLOT_BASE + k * SLOT_PARAMS + i
    }

    fn tone(hz: f64, secs: f64) -> Mixdown {
        let s: Vec<f32> = (0..(secs * SR as f64) as usize)
            .map(|i| (std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() as f32 * 0.5)
            .collect();
        Mixdown {
            sample_rate: SR,
            left: s.clone(),
            right: s,
        }
    }

    fn play(
        p: &ImpulseParams,
        samples: &[Option<Mixdown>],
        notes: &[(u8, f64, f64)],
        secs: f64,
    ) -> Mixdown {
        let n = (secs * SR as f64) as usize;
        let mut mix = Mixdown {
            sample_rate: SR,
            left: vec![0.0; n],
            right: vec![0.0; n],
        };
        let events: Vec<NoteEvent> = notes
            .iter()
            .map(|&(pitch, start, duration)| NoteEvent {
                start,
                duration,
                pitch,
                velocity: 127,
            })
            .collect();
        render(p, samples, &events, &mut mix, [1.0, 1.0]);
        mix
    }

    fn last_sound(s: &[f32]) -> usize {
        s.iter().rposition(|x| x.abs() > 1e-3).unwrap_or(0)
    }

    fn crossings(s: &[f32]) -> usize {
        s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn the_catalog_table_matches_the_engine() {
        assert_eq!(ableton_devices::IMPULSE_PARAMS.len(), PARAM_COUNT);
    }

    #[test]
    fn each_slot_answers_its_key_only() {
        let mut samples = vec![None; 8];
        samples[2] = Some(tone(300.0, 0.3));
        let p = params(&[(slot(2, 7), 10_000.0)]);
        assert!(play(&p, &samples, &[(64, 0.0, 0.1)], 0.3).peak() > 0.3);
        assert_eq!(play(&p, &samples, &[(60, 0.0, 0.1)], 0.3).peak(), 0.0);
        assert_eq!(play(&p, &samples, &[(63, 0.0, 0.1)], 0.3).peak(), 0.0);
    }

    #[test]
    fn transpose_and_stretch_act_separately() {
        let samples = vec![Some(tone(200.0, 0.4)); 8];
        let open = [(slot(0, 7), 10_000.0)];
        let plain = play(&params(&open), &samples, &[(60, 0.0, 1.0)], 1.0);
        let up = play(
            &params(&[open[0], (slot(0, 1), 12.0)]),
            &samples,
            &[(60, 0.0, 1.0)],
            1.0,
        );
        let long = play(
            &params(&[open[0], (slot(0, 2), 100.0)]),
            &samples,
            &[(60, 0.0, 1.0)],
            1.0,
        );
        let n = (0.15 * SR as f64) as usize;
        // An octave up plays twice the cycles for half as long.
        assert!(
            (crossings(&up.left[..n]) as f64 / crossings(&plain.left[..n]) as f64 - 2.0).abs()
                < 0.15
        );
        assert!(last_sound(&up.left) < last_sound(&plain.left) * 6 / 10);
        // Stretch doubles the length and keeps the pitch.
        assert!(last_sound(&long.left) > last_sound(&plain.left) * 17 / 10);
        let c = crossings(&long.left[..n]) as f64 / crossings(&plain.left[..n]) as f64;
        assert!((c - 1.0).abs() < 0.15, "{c}");
    }

    #[test]
    fn gate_holds_and_trigger_decays() {
        let samples = vec![Some(tone(200.0, 1.0)); 8];
        let trig = play(
            &params(&[(slot(0, 7), 100.0)]),
            &samples,
            &[(60, 0.0, 0.6)],
            1.0,
        );
        let gate = play(
            &params(&[(slot(0, 7), 100.0), (slot(0, 8), 1.0)]),
            &samples,
            &[(60, 0.0, 0.6)],
            1.0,
        );
        let at = (0.5 * SR as f64) as usize;
        assert!(trig.left[at..at + 400].iter().all(|x| x.abs() < 1e-3));
        assert!(gate.left[at..at + 400].iter().any(|x| x.abs() > 0.2));
        assert!(last_sound(&gate.left) < (0.75 * SR as f64) as usize);
    }

    #[test]
    fn link_cuts_slot_seven_with_slot_eight() {
        let samples = vec![Some(tone(200.0, 1.0)); 8];
        let open = (slot(6, 7), 10_000.0);
        let free = play(
            &params(&[open]),
            &samples,
            &[(71, 0.0, 0.1), (72, 0.3, 0.05)],
            1.0,
        );
        let linked = play(
            &params(&[open, (5, 1.0)]),
            &samples,
            &[(71, 0.0, 0.1), (72, 0.3, 0.05)],
            1.0,
        );
        let late = (0.6 * SR as f64) as usize;
        let peak = |m: &Mixdown| m.left[late..].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(
            peak(&free) > peak(&linked) * 1.5,
            "{} vs {}",
            peak(&free),
            peak(&linked)
        );
    }

    #[test]
    fn filter_drive_and_pan_shape_a_slot() {
        let samples = vec![Some(tone(4_000.0, 0.3)); 8];
        let open = (slot(0, 7), 10_000.0);
        let plain = play(&params(&[open]), &samples, &[(60, 0.0, 0.2)], 0.3);
        let low = play(
            &params(&[open, (slot(0, 4), 300.0)]),
            &samples,
            &[(60, 0.0, 0.2)],
            0.3,
        );
        assert!(low.peak() < plain.peak() * 0.2);
        let right = play(
            &params(&[open, (slot(0, 9), 50.0)]),
            &samples,
            &[(60, 0.0, 0.2)],
            0.3,
        );
        assert!(right.left.iter().all(|x| x.abs() < 1e-6) && right.peak() > 0.3);
    }
}
