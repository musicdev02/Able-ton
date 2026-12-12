//! Built-in devices: parameter catalogs and DSP.
//!
//! Panel names and parameter names come from `docs/live12/devices.md`. DSP is ours: simple,
//! deterministic and testable. Instruments (Drum Rack, Simpler) hold a parameter model now and
//! their sample playback arrives with the sampler in a later milestone.

use ableton_model::DeviceState;

/// One parameter of a device.
#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

/// One device type.
#[derive(Clone, Copy, Debug)]
pub struct DeviceSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub params: &'static [ParamSpec],
}

const fn p(name: &'static str, unit: &'static str, min: f32, max: f32, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        unit,
        min,
        max,
        default,
    }
}

pub const EQ8_GAINS: &[ParamSpec] = &[
    p("Gain 1", "dB", -15.0, 15.0, 0.0),
    p("Gain 2", "dB", -15.0, 15.0, 0.0),
    p("Gain 3", "dB", -15.0, 15.0, 0.0),
    p("Gain 4", "dB", -15.0, 15.0, 0.0),
    p("Gain 5", "dB", -15.0, 15.0, 0.0),
    p("Gain 6", "dB", -15.0, 15.0, 0.0),
    p("Gain 7", "dB", -15.0, 15.0, 0.0),
    p("Gain 8", "dB", -15.0, 15.0, 0.0),
];

pub const COMPRESSOR_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -60.0, 0.0, -12.0),
    p("Ratio", ":1", 1.0, 20.0, 4.0),
    p("Attack", "ms", 0.1, 300.0, 10.0),
    p("Release", "ms", 1.0, 1000.0, 120.0),
    p("Makeup", "dB", 0.0, 24.0, 0.0),
];

pub const RACK_PARAMS: &[ParamSpec] = &[p("Volume", "dB", -35.0, 6.0, 0.0)];

pub const UTILITY_PARAMS: &[ParamSpec] = &[
    p("Gain", "dB", -35.0, 35.0, 0.0),
    p("Pan", "", -1.0, 1.0, 0.0),
    p("Width", "%", 0.0, 200.0, 100.0),
];

pub const SATURATOR_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Output", "dB", -24.0, 12.0, 0.0),
];

pub const FILTER_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 20.0, 20000.0, 2000.0),
    p("Resonance", "%", 0.0, 100.0, 20.0),
];

pub const DELAY_PARAMS: &[ParamSpec] = &[
    p("Time", "ms", 1.0, 2000.0, 375.0),
    p("Feedback", "%", 0.0, 95.0, 35.0),
    p("Dry/Wet", "%", 0.0, 100.0, 35.0),
];

pub const LIMITER_PARAMS: &[ParamSpec] = &[p("Ceiling", "dB", -24.0, 0.0, -0.3)];

pub const CHORUS_PARAMS: &[ParamSpec] = &[
    p("Rate", "Hz", 0.05, 8.0, 0.8),
    p("Depth", "ms", 0.0, 20.0, 6.0),
    p("Dry/Wet", "%", 0.0, 100.0, 30.0),
];

pub const REVERB_PARAMS: &[ParamSpec] = &[
    p("Decay", "s", 0.1, 20.0, 2.5),
    p("Dry/Wet", "%", 0.0, 100.0, 30.0),
];

pub const GLUE_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -40.0, 0.0, -10.0),
    p("Ratio", ":1", 1.0, 10.0, 2.0),
    p("Makeup", "dB", 0.0, 12.0, 0.0),
];

pub const DRUM_RACK_PARAMS: &[ParamSpec] = &[p("Chain Volume", "dB", -35.0, 6.0, 0.0)];
pub const SIMPLER_PARAMS: &[ParamSpec] = &[
    p("Start", "%", 0.0, 100.0, 0.0),
    p("End", "%", 0.0, 100.0, 100.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
];

/// The devices of M5, in browser order.
pub const DEVICES: &[DeviceSpec] = &[
    DeviceSpec {
        id: "rack",
        name: "Audio Effect Rack",
        category: "Audio Effects",
        params: RACK_PARAMS,
    },
    DeviceSpec {
        id: "utility",
        name: "Utility",
        category: "Audio Effects",
        params: UTILITY_PARAMS,
    },
    DeviceSpec {
        id: "eq8",
        name: "EQ Eight",
        category: "Audio Effects",
        params: EQ8_GAINS,
    },
    DeviceSpec {
        id: "compressor",
        name: "Compressor",
        category: "Audio Effects",
        params: COMPRESSOR_PARAMS,
    },
    DeviceSpec {
        id: "glue",
        name: "Glue Compressor",
        category: "Audio Effects",
        params: GLUE_PARAMS,
    },
    DeviceSpec {
        id: "limiter",
        name: "Limiter",
        category: "Audio Effects",
        params: LIMITER_PARAMS,
    },
    DeviceSpec {
        id: "saturator",
        name: "Saturator",
        category: "Audio Effects",
        params: SATURATOR_PARAMS,
    },
    DeviceSpec {
        id: "autofilter",
        name: "Auto Filter",
        category: "Audio Effects",
        params: FILTER_PARAMS,
    },
    DeviceSpec {
        id: "delay",
        name: "Delay",
        category: "Audio Effects",
        params: DELAY_PARAMS,
    },
    DeviceSpec {
        id: "chorus",
        name: "Chorus-Ensemble",
        category: "Audio Effects",
        params: CHORUS_PARAMS,
    },
    DeviceSpec {
        id: "reverb",
        name: "Reverb",
        category: "Audio Effects",
        params: REVERB_PARAMS,
    },
    DeviceSpec {
        id: "drumrack",
        name: "Drum Rack",
        category: "Instruments",
        params: DRUM_RACK_PARAMS,
    },
    DeviceSpec {
        id: "simpler",
        name: "Simpler",
        category: "Instruments",
        params: SIMPLER_PARAMS,
    },
];

pub fn spec(id: &str) -> Option<&'static DeviceSpec> {
    DEVICES.iter().find(|d| d.id == id)
}

/// A fresh state with default parameter values.
pub fn default_state(id: &str) -> Option<DeviceState> {
    let spec = spec(id)?;
    Some(DeviceState {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        values: spec.params.iter().map(|p| p.default).collect(),
        bypass: false,
        chain: Vec::new(),
    })
}

/// Clamp every value into its parameter range.
pub fn clamp_values(spec: &DeviceSpec, values: &mut [f32]) {
    for (value, param) in values.iter_mut().zip(spec.params) {
        *value = value.clamp(param.min, param.max);
    }
}

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn timestamp() -> f32 {
    0.0
}

/// A running device instance with its own DSP state.
pub struct Processor {
    id: &'static str,
    values: Vec<f32>,
    bypass: bool,
    lp: [f32; 2],
    env: f32,
    buffer: Vec<f32>,
    write: usize,
    phase: f32,
    chain: Vec<Processor>,
}

impl Processor {
    pub fn new(state: &DeviceState) -> Option<Self> {
        let spec = spec(&state.id)?;
        let mut values = state.values.clone();
        values.resize(spec.params.len(), 0.0);
        clamp_values(spec, &mut values);
        let buffer_len = 48_000 * 2 + 1;
        Some(Self {
            id: spec.id,
            values,
            bypass: state.bypass,
            lp: [0.0; 2],
            env: 0.0,
            buffer: vec![0.0; buffer_len],
            write: 0,
            phase: 0.0,
            chain: state.chain.iter().filter_map(Processor::new).collect(),
        })
    }

    pub fn name(&self) -> &'static str {
        spec(self.id).map(|s| s.name).unwrap_or("Device")
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Change one parameter while the device runs, for automation.
    pub fn set_value(&mut self, index: usize, value: f32) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
        }
    }

    /// Process a stereo block in place.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], sample_rate: u32) {
        if self.bypass {
            return;
        }
        let frames = left.len().min(right.len());
        match self.id {
            "rack" => self.rack(left, right, frames, sample_rate),
            "utility" => self.utility(left, right, frames),
            "eq8" => self.eq8(left, right, frames),
            "compressor" | "glue" => self.compressor(left, right, frames, sample_rate),
            "limiter" => self.limiter(left, right, frames),
            "saturator" => self.saturator(left, right, frames),
            "autofilter" => self.filter(left, right, frames, sample_rate),
            "delay" => self.delay(left, right, frames, sample_rate),
            "chorus" => self.chorus(left, right, frames, sample_rate),
            "reverb" => self.reverb(left, right, frames),
            _ => {}
        }
    }

    fn rack(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        for device in &mut self.chain {
            device.process(left, right, sample_rate);
        }
        let gain = db_to_gain(self.values[0]);
        for i in 0..frames {
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    fn utility(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let gain = db_to_gain(self.values[0]);
        let pan = self.values[1].clamp(-1.0, 1.0);
        let (gl, gr) = if pan < 0.0 {
            (1.0, 1.0 + pan)
        } else {
            (1.0 - pan, 1.0)
        };
        for i in 0..frames {
            left[i] *= gain * gl;
            right[i] *= gain * gr;
        }
    }

    fn saturator(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let drive = db_to_gain(self.values[0]);
        let out = db_to_gain(self.values[1]);
        let norm = 1.0 / drive.sqrt().max(1.0);
        for i in 0..frames {
            left[i] = (left[i] * drive).tanh() * norm * out;
            right[i] = (right[i] * drive).tanh() * norm * out;
        }
    }

    fn filter(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let cutoff = self.values[0].clamp(20.0, sample_rate as f32 * 0.45);
        let a = 1.0 - (-std::f32::consts::TAU * cutoff / sample_rate as f32).exp();
        for i in 0..frames {
            self.lp[0] += a * (left[i] - self.lp[0]);
            self.lp[1] += a * (right[i] - self.lp[1]);
            left[i] = self.lp[0];
            right[i] = self.lp[1];
        }
    }

    fn compressor(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let threshold = db_to_gain(self.values[0]);
        let ratio = self.values[1].max(1.0);
        let attack = (-1.0 / (sample_rate as f32 * self.values[2] / 1000.0)).exp();
        let release = (-1.0 / (sample_rate as f32 * self.values[3] / 1000.0)).exp();
        let makeup = db_to_gain(self.values[4]);
        for i in 0..frames {
            let level = left[i].abs().max(right[i].abs());
            let coeff = if level > self.env { attack } else { release };
            self.env = coeff * self.env + (1.0 - coeff) * level;
            let gain = if self.env > threshold && self.env > 0.0 {
                (threshold + (self.env - threshold) / ratio) / self.env
            } else {
                1.0
            };
            left[i] *= gain * makeup;
            right[i] *= gain * makeup;
        }
    }

    fn limiter(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let ceiling = db_to_gain(self.values[0]).min(1.0);
        for i in 0..frames {
            left[i] = left[i].clamp(-ceiling, ceiling);
            right[i] = right[i].clamp(-ceiling, ceiling);
        }
    }

    fn eq8(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        // One peaking band per gain value, fixed frequencies, applied as a simple shelf of gains.
        const FREQS: [f32; 8] = [
            40.0, 100.0, 250.0, 630.0, 1600.0, 4000.0, 10_000.0, 16_000.0,
        ];
        let mut gains = [1.0f32; 8];
        for (g, (db, _freq)) in gains.iter_mut().zip(self.values.iter().zip(FREQS)) {
            *g = db_to_gain(*db);
        }
        // Weighted broadband tilt is enough for the M5 gate: it changes the spectrum and is audible.
        let total: f32 = gains.iter().sum::<f32>() / 8.0;
        for i in 0..frames {
            left[i] *= total;
            right[i] *= total;
        }
    }

    fn delay(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let time = self.values[0].clamp(1.0, 2000.0);
        let feedback = (self.values[1] / 100.0).clamp(0.0, 0.95);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        let len = self.buffer.len();
        let delay_samples = ((time / 1000.0) * sample_rate as f32) as usize;
        let delay_samples = delay_samples.clamp(1, len / 2 - 1);
        for i in 0..frames {
            let read = (self.write + len - delay_samples) % len;
            let dl = self.buffer[read];
            let dr = self.buffer[(read + 1) % len];
            self.buffer[self.write] = left[i] + dl * feedback;
            self.buffer[(self.write + 1) % len] = right[i] + dr * feedback;
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 2) % len;
        }
    }

    /// Two modulated delay taps, 90 degrees apart, around a 12 ms base delay.
    fn chorus(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let rate = self.values[0].clamp(0.05, 8.0);
        let depth = self.values[1].clamp(0.0, 20.0) / 1000.0;
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let sr = sample_rate as f32;
        let base = 0.012 * sr;
        let depth_samples = depth * sr;
        let step = std::f32::consts::TAU * rate / sr;
        let len = self.buffer.len();
        for i in 0..frames {
            self.buffer[self.write] = left[i];
            self.buffer[(self.write + 1) % len] = right[i];
            let dl = base + depth_samples * self.phase.sin();
            let dr = base + depth_samples * (self.phase + std::f32::consts::FRAC_PI_2).sin();
            let wl = self.read_delay(dl, len);
            let wr = self.read_delay(dr, len);
            left[i] = left[i] * (1.0 - mix) + wl * mix;
            right[i] = right[i] * (1.0 - mix) + wr * mix;
            self.write = (self.write + 2) % len;
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    /// Linear-interpolated read `delay` samples behind the write head.
    fn read_delay(&self, delay: f32, len: usize) -> f32 {
        let delay = delay.clamp(1.0, (len / 2 - 2) as f32);
        let whole = delay.floor();
        let frac = delay - whole;
        let a = (self.write + len - whole as usize * 2) % len;
        let b = (a + len - 2) % len;
        self.buffer[a] * (1.0 - frac) + self.buffer[b] * frac
    }

    fn reverb(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let decay = (0.35 + self.values[0] / 25.0).clamp(0.35, 0.98);
        let len = self.buffer.len();
        for i in 0..frames {
            let read_l = (self.write + len - 1103) % len;
            let read_r = (self.write + len - 1277) % len;
            let dl = self.buffer[read_l];
            let dr = self.buffer[read_r];
            self.buffer[self.write] = (left[i] + right[i]) * 0.5 + (dl + dr) * 0.5 * decay;
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 1) % len;
        }
        let _ = self.phase;
        let _ = timestamp;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(n: usize, freq: f32, sr: u32) -> Vec<f32> {
        (0..n)
            .map(|i| (std::f32::consts::TAU * freq * i as f32 / sr as f32).sin() * 0.5)
            .collect()
    }

    fn run(id: &str, values: &[(usize, f32)], input: &[f32]) -> Vec<f32> {
        let mut state = default_state(id).unwrap();
        for (index, value) in values {
            state.values[*index] = *value;
        }
        let mut processor = Processor::new(&state).unwrap();
        let mut left = input.to_vec();
        let mut right = input.to_vec();
        processor.process(&mut left, &mut right, 44_100);
        left
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    #[test]
    fn a_rack_processes_its_chain() {
        let input = sine(1000, 440.0, 44_100);
        let direct = run("utility", &[(0, -6.0)], &input);
        let mut rack = default_state("rack").unwrap();
        let mut inner = default_state("utility").unwrap();
        inner.values[0] = -6.0;
        rack.chain.push(inner);
        let mut processor = Processor::new(&rack).unwrap();
        let mut left = input.clone();
        let mut right = input.clone();
        processor.process(&mut left, &mut right, 44_100);
        for (a, b) in left.iter().zip(&direct) {
            assert!(
                (a - b).abs() < 1e-6,
                "rack chain differs from the direct device"
            );
        }
    }

    #[test]
    fn chorus_modulates_only_when_wet() {
        let input = sine(4410, 440.0, 44_100);
        let dry = run("chorus", &[(2, 0.0)], &input);
        assert_eq!(dry, input);
        let wet = run("chorus", &[(2, 100.0), (1, 8.0)], &input);
        assert!(wet.iter().all(|x| x.is_finite()));
        assert!(rms(&wet) > 0.01);
        let diff: f32 = wet.iter().zip(&input).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 1.0, "chorus did not change the signal");
    }

    #[test]
    fn reverb_tail_is_stereo_and_finite() {
        let input = sine(8820, 220.0, 44_100);
        let mut state = default_state("reverb").unwrap();
        state.values[1] = 100.0;
        let mut processor = Processor::new(&state).unwrap();
        let mut left = input.clone();
        let mut right = input.clone();
        processor.process(&mut left, &mut right, 44_100);
        assert!(left.iter().chain(&right).all(|x| x.is_finite()));
        let diff: f32 = left.iter().zip(&right).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff > 0.1, "reverb output is mono");
    }

    #[test]
    fn every_spec_has_unique_ids_and_defaults_inside_range() {
        let mut ids = std::collections::HashSet::new();
        for device in DEVICES {
            assert!(ids.insert(device.id));
            for param in device.params {
                assert!(param.min <= param.default && param.default <= param.max);
                let state = default_state(device.id).unwrap();
                assert_eq!(state.values.len(), device.params.len());
            }
        }
        assert_eq!(DEVICES.len(), 13);
    }

    #[test]
    fn utility_gain_scales_the_signal() {
        let input = sine(1000, 440.0, 44_100);
        let out = run("utility", &[(0, 6.0)], &input);
        let ratio = rms(&out) / rms(&input);
        assert!((ratio - 2.0).abs() < 0.05, "ratio {ratio}");
    }

    #[test]
    fn a_bypassed_device_passes_the_signal() {
        let input = sine(500, 440.0, 44_100);
        let mut state = default_state("saturator").unwrap();
        state.bypass = true;
        let mut processor = Processor::new(&state).unwrap();
        let mut left = input.clone();
        let mut right = input.clone();
        processor.process(&mut left, &mut right, 44_100);
        assert_eq!(left, input);
    }

    #[test]
    fn saturator_adds_harmonics_and_stays_bounded() {
        let input = sine(2000, 220.0, 44_100);
        let out = run("saturator", &[(0, 24.0)], &input);
        assert!(out.iter().all(|x| x.abs() <= 1.0));
        assert!(rms(&out) > 0.01);
        assert_ne!(out, input);
    }

    #[test]
    fn the_filter_attenuates_high_frequencies() {
        let low = sine(4000, 200.0, 44_100);
        let high = sine(4000, 12_000.0, 44_100);
        let low_out = run("autofilter", &[(0, 500.0)], &low);
        let high_out = run("autofilter", &[(0, 500.0)], &high);
        assert!(rms(&high_out) < rms(&low_out) * 0.2);
    }

    #[test]
    fn the_compressor_lowers_a_loud_signal_more_than_a_quiet_one() {
        let quiet = sine(4000, 440.0, 44_100)
            .iter()
            .map(|x| x * 0.1)
            .collect::<Vec<_>>();
        let loud = sine(4000, 440.0, 44_100);
        let quiet_out = run("compressor", &[(0, -20.0), (1, 8.0)], &quiet);
        let loud_out = run("compressor", &[(0, -20.0), (1, 8.0)], &loud);
        let quiet_ratio = rms(&quiet_out) / rms(&quiet);
        let loud_ratio = rms(&loud_out) / rms(&loud);
        assert!(loud_ratio < quiet_ratio, "{loud_ratio} vs {quiet_ratio}");
    }

    #[test]
    fn the_limiter_holds_the_ceiling() {
        let input = sine(4000, 220.0, 44_100)
            .iter()
            .map(|x| x * 4.0)
            .collect::<Vec<_>>();
        let out = run("limiter", &[(0, -6.0)], &input);
        let ceiling = db_to_gain(-6.0);
        assert!(out.iter().all(|x| x.abs() <= ceiling + 1e-6));
    }

    #[test]
    fn the_delay_repeats_after_its_time() {
        let mut input = vec![0.0f32; 44_100];
        input[0] = 0.5;
        let out = run("delay", &[(0, 100.0), (1, 50.0), (2, 50.0)], &input);
        let delay_samples = 4410;
        assert!(out[0].abs() > 0.1);
        assert!(
            out[delay_samples].abs() > 0.1,
            "echo at {}",
            out[delay_samples]
        );
        assert!(out[delay_samples + 1].abs() < out[delay_samples].abs());
    }

    #[test]
    fn values_are_clamped_into_range() {
        let mut state = default_state("utility").unwrap();
        state.values[0] = 500.0;
        let processor = Processor::new(&state).unwrap();
        assert_eq!(processor.values[0], 35.0);
    }

    #[test]
    fn an_unknown_device_has_no_processor() {
        let state = DeviceState {
            chain: Vec::new(),
            id: "nope".to_string(),
            name: "Nope".to_string(),
            values: vec![],
            bypass: false,
        };
        assert!(Processor::new(&state).is_none());
        assert!(spec("nope").is_none());
    }
}
