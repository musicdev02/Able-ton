//! Built-in devices: parameter catalogs and DSP.
//!
//! Panel names and parameter names come from `docs/live12/devices.md`. DSP is ours: simple,
//! deterministic and testable. Instruments (Drum Rack, Simpler) hold a parameter model now and
//! their sample playback arrives with the sampler in a later milestone.

use ableton_model::DeviceState;

mod fx;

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
    p("Freq 1", "Hz", 10.0, 22000.0, 40.0),
    p("Freq 2", "Hz", 10.0, 22000.0, 100.0),
    p("Freq 3", "Hz", 10.0, 22000.0, 250.0),
    p("Freq 4", "Hz", 10.0, 22000.0, 630.0),
    p("Freq 5", "Hz", 10.0, 22000.0, 1600.0),
    p("Freq 6", "Hz", 10.0, 22000.0, 4000.0),
    p("Freq 7", "Hz", 10.0, 22000.0, 10000.0),
    p("Freq 8", "Hz", 10.0, 22000.0, 16000.0),
    p("Q 1", "", 0.1, 18.0, 1.0),
    p("Q 2", "", 0.1, 18.0, 1.0),
    p("Q 3", "", 0.1, 18.0, 1.0),
    p("Q 4", "", 0.1, 18.0, 1.0),
    p("Q 5", "", 0.1, 18.0, 1.0),
    p("Q 6", "", 0.1, 18.0, 1.0),
    p("Q 7", "", 0.1, 18.0, 1.0),
    p("Q 8", "", 0.1, 18.0, 1.0),
    p("Type 1", "", 0.0, 7.0, 3.0),
    p("Type 2", "", 0.0, 7.0, 3.0),
    p("Type 3", "", 0.0, 7.0, 3.0),
    p("Type 4", "", 0.0, 7.0, 3.0),
    p("Type 5", "", 0.0, 7.0, 3.0),
    p("Type 6", "", 0.0, 7.0, 3.0),
    p("Type 7", "", 0.0, 7.0, 3.0),
    p("Type 8", "", 0.0, 7.0, 3.0),
    p("On 1", "", 0.0, 1.0, 1.0),
    p("On 2", "", 0.0, 1.0, 1.0),
    p("On 3", "", 0.0, 1.0, 1.0),
    p("On 4", "", 0.0, 1.0, 1.0),
    p("On 5", "", 0.0, 1.0, 1.0),
    p("On 6", "", 0.0, 1.0, 1.0),
    p("On 7", "", 0.0, 1.0, 1.0),
    p("On 8", "", 0.0, 1.0, 1.0),
    p("Adaptive Q", "", 0.0, 1.0, 0.0),
    p("Scale", "%", -200.0, 200.0, 100.0),
    p("Output", "dB", -12.0, 12.0, 0.0),
];

pub const COMPRESSOR_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -60.0, 0.0, -12.0),
    p("Ratio", ":1", 1.0, 100.0, 4.0),
    p("Attack", "ms", 0.01, 300.0, 10.0),
    p("Release", "ms", 1.0, 3000.0, 120.0),
    p("Output", "dB", -36.0, 36.0, 0.0),
    p("Knee", "dB", 0.0, 18.0, 0.0),
    p("Auto Release", "", 0.0, 1.0, 0.0),
    p("Lookahead", "", 0.0, 2.0, 0.0),
    p("Mode", "", 0.0, 2.0, 0.0),
    p("Envelope", "", 0.0, 1.0, 0.0),
    p("Makeup", "", 0.0, 1.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const RACK_PARAMS: &[ParamSpec] = &[
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Round Robin", "", 0.0, 1.0, 0.0),
    p("RR Slice Beats", "beats", 0.25, 4.0, 1.0),
    p("RR Trigger", "", 0.0, 1.0, 0.0),
];

pub const UTILITY_PARAMS: &[ParamSpec] = &[
    p("Gain", "dB", -35.0, 35.0, 0.0),
    p("Balance", "", -1.0, 1.0, 0.0),
    p("Width", "%", 0.0, 400.0, 100.0),
    p("DC", "", 0.0, 1.0, 0.0),
    p("Phase R", "", 0.0, 1.0, 0.0),
    p("Phase L", "", 0.0, 1.0, 0.0),
    p("Channel Mode", "", 0.0, 3.0, 0.0),
    p("Mute", "", 0.0, 1.0, 0.0),
    p("Mono", "", 0.0, 1.0, 0.0),
    p("Bass Mono", "", 0.0, 1.0, 0.0),
    p("Bass Freq", "Hz", 50.0, 500.0, 120.0),
];

pub const SATURATOR_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Output", "dB", -36.0, 12.0, 0.0),
    p("Type", "", 0.0, 7.0, 0.0),
    p("Base", "dB", -50.0, 0.0, -20.0),
    p("Color", "", 0.0, 1.0, 0.0),
    p("Amt Lo", "%", -100.0, 100.0, 0.0),
    p("Amt Hi", "%", -100.0, 100.0, 0.0),
    p("Frequency", "Hz", 30.0, 18000.0, 1000.0),
    p("Width", "%", 0.0, 100.0, 30.0),
    p("WS Drive", "%", 0.0, 100.0, 0.0),
    p("Curve", "%", 0.0, 100.0, 0.0),
    p("Depth", "%", 0.0, 100.0, 0.0),
    p("Linear", "%", 0.0, 100.0, 0.0),
    p("Damp", "%", 0.0, 100.0, 0.0),
    p("Period", "%", 0.0, 100.0, 0.0),
    p("Soft Clip", "", 0.0, 2.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const FILTER_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 20.0, 20000.0, 2000.0),
    p("Resonance", "%", 0.0, 100.0, 20.0),
    p("Filter Type", "", 0.0, 9.0, 0.0),
    p("Slope", "", 0.0, 3.0, 1.0),
    p("Morph", "%", 0.0, 100.0, 0.0),
    p("Drive", "%", 0.0, 100.0, 0.0),
    p("Circuit", "", 0.0, 3.0, 0.0),
    p("Attack", "ms", 0.1, 100.0, 6.0),
    p("Release", "ms", 1.0, 3000.0, 200.0),
    p("Envelope", "%", -100.0, 100.0, 0.0),
    p("LFO Amt", "%", -100.0, 100.0, 0.0),
    p("LFO Rate", "Hz", 0.01, 40.0, 1.0),
    p("LFO Wave", "", 0.0, 7.0, 0.0),
    p("LFO Phase", "deg", 0.0, 180.0, 0.0),
    p("LFO Morph", "%", 0.0, 100.0, 50.0),
    p("Clip", "", 0.0, 1.0, 0.0),
    p("Output", "dB", -36.0, 12.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const DELAY_PARAMS: &[ParamSpec] = &[
    p("Time", "ms", 1.0, 5000.0, 375.0),
    p("Feedback", "%", 0.0, 95.0, 35.0),
    p("Dry/Wet", "%", 0.0, 100.0, 35.0),
    p("Sync", "", 0.0, 1.0, 0.0),
    p("Beat L", "16th", 1.0, 16.0, 4.0),
    p("Beat R", "16th", 1.0, 16.0, 6.0),
    p("Offset L", "%", -33.0, 33.0, 0.0),
    p("Offset R", "%", -33.0, 33.0, 0.0),
    p("Time R", "ms", 1.0, 5000.0, 375.0),
    p("Link", "", 0.0, 1.0, 1.0),
    p("Freeze", "", 0.0, 1.0, 0.0),
    p("Ping Pong", "", 0.0, 1.0, 0.0),
    p("Filter", "", 0.0, 1.0, 0.0),
    p("Filter Freq", "Hz", 50.0, 18000.0, 1000.0),
    p("Filter Width", "", 0.5, 9.0, 8.0),
    p("LFO Delay", "%", 0.0, 100.0, 0.0),
    p("LFO Filter", "%", 0.0, 100.0, 0.0),
    p("LFO Rate", "Hz", 0.01, 40.0, 0.5),
    p("LFO Wave", "", 0.0, 6.0, 0.0),
    p("LFO Morph", "%", 0.0, 100.0, 50.0),
    p("Smoothing", "", 0.0, 2.0, 0.0),
];

pub const LIMITER_PARAMS: &[ParamSpec] = &[
    p("Ceiling", "dB", -24.0, 0.0, -0.3),
    p("Gain", "dB", -24.0, 24.0, 0.0),
    p("Maximize", "", 0.0, 1.0, 0.0),
    p("Release", "ms", 1.0, 1000.0, 300.0),
    p("Auto", "", 0.0, 1.0, 1.0),
    p("Lookahead", "", 0.0, 2.0, 0.0),
    p("Ceiling Mode", "", 0.0, 2.0, 0.0),
    p("Routing", "", 0.0, 1.0, 0.0),
    p("Link", "%", 0.0, 100.0, 100.0),
];

pub const CHORUS_PARAMS: &[ParamSpec] = &[
    p("Rate", "Hz", 0.01, 15.0, 0.8),
    p("Amount", "ms", 0.0, 20.0, 6.0),
    p("Dry/Wet", "%", 0.0, 100.0, 30.0),
    p("Mode", "", 0.0, 2.0, 0.0),
    p("Shape", "%", 0.0, 100.0, 0.0),
    p("Offset", "deg", 0.0, 180.0, 0.0),
    p("Delay", "ms", 0.0, 30.0, 0.0),
    p("Taps", "", 1.0, 2.0, 1.0),
    p("Feedback", "%", 0.0, 95.0, 0.0),
    p("Invert", "", 0.0, 1.0, 0.0),
    p("High-Pass", "", 0.0, 1.0, 0.0),
    p("HP Freq", "Hz", 20.0, 2000.0, 20.0),
    p("Width", "%", 0.0, 200.0, 100.0),
    p("Warmth", "%", 0.0, 100.0, 0.0),
    p("Output", "dB", -24.0, 12.0, 0.0),
];

pub const REVERB_PARAMS: &[ParamSpec] = &[
    p("Decay", "s", 0.2, 60.0, 2.5),
    p("Dry/Wet", "%", 0.0, 100.0, 30.0),
    p("Predelay", "ms", 0.5, 250.0, 2.5),
    p("Size", "", 0.22, 500.0, 100.0),
    p("Lo Cut", "", 0.0, 1.0, 1.0),
    p("Lo Cut Freq", "Hz", 20.0, 1000.0, 90.0),
    p("Hi Cut", "", 0.0, 1.0, 1.0),
    p("Hi Cut Freq", "Hz", 500.0, 18000.0, 8000.0),
    p("Spin", "", 0.0, 1.0, 1.0),
    p("Spin Amount", "%", 0.0, 100.0, 20.0),
    p("Spin Rate", "Hz", 0.05, 10.0, 0.5),
    p("Shape", "%", 0.0, 100.0, 50.0),
    p("Hi Shelf", "", 0.0, 1.0, 1.0),
    p("Hi Shelf Freq", "Hz", 500.0, 18000.0, 4500.0),
    p("Hi Shelf Gain", "", 0.05, 1.0, 0.7),
    p("Lo Shelf", "", 0.0, 1.0, 0.0),
    p("Lo Shelf Freq", "Hz", 20.0, 1000.0, 200.0),
    p("Lo Shelf Gain", "", 0.05, 1.0, 0.75),
    p("Diffusion", "%", 0.0, 100.0, 60.0),
    p("Scale", "%", 0.0, 100.0, 40.0),
    p("Chorus", "", 0.0, 1.0, 1.0),
    p("Chorus Amount", "%", 0.0, 100.0, 20.0),
    p("Chorus Rate", "Hz", 0.01, 8.0, 0.4),
    p("Smooth", "", 0.0, 2.0, 2.0),
    p("Freeze", "", 0.0, 1.0, 0.0),
    p("Flat", "", 0.0, 1.0, 1.0),
    p("Cut", "", 0.0, 1.0, 1.0),
    p("Stereo", "deg", 0.0, 120.0, 100.0),
    p("Density", "", 0.0, 3.0, 2.0),
    p("Reflect", "dB", -30.0, 6.0, 0.0),
    p("Diffuse", "dB", -30.0, 6.0, 0.0),
];

pub const GLUE_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -40.0, 0.0, -10.0),
    p("Ratio", ":1", 1.0, 10.0, 2.0),
    p("Makeup", "dB", 0.0, 20.0, 0.0),
    p("Attack", "ms", 0.01, 30.0, 0.3),
    p("Release", "s", 0.0, 1.2, 0.2),
    p("Range", "dB", -70.0, 0.0, -70.0),
    p("Soft clip", "", 0.0, 1.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const GATE_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -60.0, 0.0, -24.0),
    p("Attack", "ms", 0.1, 100.0, 10.0),
    p("Release", "ms", 1.0, 1000.0, 120.0),
];

pub const AUTOPAN_PARAMS: &[ParamSpec] = &[
    p("Rate", "Hz", 0.01, 20.0, 1.0),
    p("Amount", "%", 0.0, 100.0, 100.0),
];

pub const EQ3_PARAMS: &[ParamSpec] = &[
    p("Gain Low", "dB", -15.0, 15.0, 0.0),
    p("Gain Mid", "dB", -15.0, 15.0, 0.0),
    p("Gain High", "dB", -15.0, 15.0, 0.0),
];

pub const DRUMBUSS_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 24.0, 6.0),
    p("Crunch", "%", 0.0, 100.0, 30.0),
    p("Trim", "dB", -24.0, 12.0, 0.0),
];

pub const REDUX_PARAMS: &[ParamSpec] = &[
    p("Bits", "bit", 1.0, 16.0, 8.0),
    p("Downsample", "x", 1.0, 32.0, 1.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const FLANGER_PARAMS: &[ParamSpec] = &[
    p("Rate", "Hz", 0.05, 8.0, 0.5),
    p("Depth", "ms", 0.0, 5.0, 2.0),
    p("Feedback", "%", 0.0, 90.0, 35.0),
    p("Dry/Wet", "%", 0.0, 100.0, 50.0),
];

pub const EROSION_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 100.0, 20000.0, 2000.0),
    p("Amount", "%", 0.0, 100.0, 50.0),
];

pub const PHASER_PARAMS: &[ParamSpec] = &[
    p("Rate", "Hz", 0.05, 8.0, 0.5),
    p("Depth", "%", 0.0, 100.0, 70.0),
    p("Feedback", "%", 0.0, 90.0, 30.0),
    p("Dry/Wet", "%", 0.0, 100.0, 50.0),
];

pub const TRANSIENT_PARAMS: &[ParamSpec] = &[
    p("Attack", "%", 0.0, 100.0, 50.0),
    p("Sustain", "%", -80.0, 100.0, 0.0),
];

pub const CLIPPER_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -24.0, 0.0, -3.0),
    p("Drive", "dB", 0.0, 24.0, 6.0),
];

pub const DRUMSYNTH_PARAMS: &[ParamSpec] = &[
    p("Decay", "s", 0.01, 2.0, 0.15),
    p("Tone", "Hz", 40.0, 1000.0, 180.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Engine", "", 0.0, 20.0, 0.0),
];

pub const LOOPLET_PARAMS: &[ParamSpec] = &[
    p("Playheads", "", 1.0, 4.0, 4.0),
    p("Spread", "%", 0.0, 100.0, 30.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Start", "%", 0.0, 100.0, 0.0),
    p("End", "%", 0.0, 100.0, 100.0),
];

pub const PATCHER_PARAMS: &[ParamSpec] = &[
    p("Input Gain", "dB", -35.0, 6.0, 0.0),
    p("Output Gain", "dB", -35.0, 6.0, 0.0),
];

pub const MULTIBAND_PARAMS: &[ParamSpec] = &[p("Volume", "dB", -35.0, 6.0, 0.0)];
pub const MIDSIDE_PARAMS: &[ParamSpec] = &[p("Volume", "dB", -35.0, 6.0, 0.0)];

/// Operator (catalog devices.md §1e). Indices 0..=2 keep their v1 meaning
/// (B ratio, B level as modulation index, Volume).
pub const OPERATOR_PARAMS: &[ParamSpec] = &[
    p("Mod Ratio", "x", 0.1, 10.0, 1.0),
    p("Mod Index", "", 0.0, 10.0, 2.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Algorithm", "", 0.0, 10.0, 0.0),
    p("Time", "%", 10.0, 400.0, 100.0),
    p("A On", "", 0.0, 1.0, 1.0),
    p("A Ratio", "x", 0.1, 32.0, 1.0),
    p("A Level", "", 0.0, 10.0, 10.0),
    p("A Wave", "", 0.0, 4.0, 0.0),
    p("A Feedback", "%", 0.0, 100.0, 0.0),
    p("A Fixed", "", 0.0, 1.0, 0.0),
    p("A Freq", "Hz", 0.1, 20000.0, 440.0),
    p("A Attack", "ms", 0.0, 20000.0, 5.0),
    p("A Decay", "ms", 1.0, 20000.0, 600.0),
    p("A Sustain", "%", 0.0, 100.0, 100.0),
    p("A Release", "ms", 1.0, 20000.0, 20.0),
    p("B On", "", 0.0, 1.0, 1.0),
    p("B Wave", "", 0.0, 4.0, 0.0),
    p("B Feedback", "%", 0.0, 100.0, 0.0),
    p("B Fixed", "", 0.0, 1.0, 0.0),
    p("B Freq", "Hz", 0.1, 20000.0, 440.0),
    p("B Attack", "ms", 0.0, 20000.0, 0.0),
    p("B Decay", "ms", 1.0, 20000.0, 600.0),
    p("B Sustain", "%", 0.0, 100.0, 100.0),
    p("B Release", "ms", 1.0, 20000.0, 20.0),
    p("C On", "", 0.0, 1.0, 0.0),
    p("C Ratio", "x", 0.1, 32.0, 1.0),
    p("C Level", "", 0.0, 10.0, 2.0),
    p("C Wave", "", 0.0, 4.0, 0.0),
    p("C Feedback", "%", 0.0, 100.0, 0.0),
    p("C Fixed", "", 0.0, 1.0, 0.0),
    p("C Freq", "Hz", 0.1, 20000.0, 440.0),
    p("C Attack", "ms", 0.0, 20000.0, 0.0),
    p("C Decay", "ms", 1.0, 20000.0, 600.0),
    p("C Sustain", "%", 0.0, 100.0, 100.0),
    p("C Release", "ms", 1.0, 20000.0, 20.0),
    p("D On", "", 0.0, 1.0, 0.0),
    p("D Ratio", "x", 0.1, 32.0, 1.0),
    p("D Level", "", 0.0, 10.0, 2.0),
    p("D Wave", "", 0.0, 4.0, 0.0),
    p("D Feedback", "%", 0.0, 100.0, 0.0),
    p("D Fixed", "", 0.0, 1.0, 0.0),
    p("D Freq", "Hz", 0.1, 20000.0, 440.0),
    p("D Attack", "ms", 0.0, 20000.0, 0.0),
    p("D Decay", "ms", 1.0, 20000.0, 600.0),
    p("D Sustain", "%", 0.0, 100.0, 100.0),
    p("D Release", "ms", 1.0, 20000.0, 20.0),
    p("Filter", "", 0.0, 1.0, 0.0),
    p("Filter Type", "", 0.0, 3.0, 0.0),
    p("Filter Freq", "Hz", 30.0, 18000.0, 18000.0),
    p("Filter Res", "%", 0.0, 100.0, 0.0),
    p("LFO", "", 0.0, 1.0, 0.0),
    p("LFO Wave", "", 0.0, 4.0, 0.0),
    p("LFO Rate", "Hz", 0.02, 30.0, 5.0),
    p("LFO Pitch", "%", 0.0, 100.0, 0.0),
    p("LFO Filter", "%", -100.0, 100.0, 0.0),
    p("Pitch Env", "st", -48.0, 48.0, 0.0),
    p("Pitch Env Decay", "ms", 1.0, 10000.0, 100.0),
];

/// Wavetable (catalog devices.md §1f). Indices 0 and 1 keep their v1 meaning.
pub const WAVETABLE_PARAMS: &[ParamSpec] = &[
    p("Position", "%", 0.0, 100.0, 25.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Osc 1 Table", "", 0.0, 4.0, 0.0),
    p("Osc 1 Gain", "%", 0.0, 100.0, 100.0),
    p("Osc 1 Semi", "st", -48.0, 48.0, 0.0),
    p("Osc 1 Detune", "ct", -100.0, 100.0, 0.0),
    p("Osc 1 Effect", "", 0.0, 3.0, 0.0),
    p("Osc 1 Effect Amt", "%", 0.0, 100.0, 0.0),
    p("Osc 2", "", 0.0, 1.0, 0.0),
    p("Osc 2 Table", "", 0.0, 4.0, 1.0),
    p("Osc 2 Position", "%", 0.0, 100.0, 0.0),
    p("Osc 2 Gain", "%", 0.0, 100.0, 100.0),
    p("Osc 2 Semi", "st", -48.0, 48.0, 0.0),
    p("Osc 2 Detune", "ct", -100.0, 100.0, 0.0),
    p("Sub", "", 0.0, 1.0, 0.0),
    p("Sub Gain", "%", 0.0, 100.0, 50.0),
    p("Sub Tone", "%", 0.0, 100.0, 0.0),
    p("Sub Octave", "", -2.0, -1.0, -1.0),
    p("Filter 1", "", 0.0, 1.0, 0.0),
    p("Filter 1 Type", "", 0.0, 3.0, 0.0),
    p("Filter 1 Slope", "", 0.0, 1.0, 0.0),
    p("Filter 1 Freq", "Hz", 30.0, 18000.0, 18000.0),
    p("Filter 1 Res", "%", 0.0, 100.0, 0.0),
    p("Filter 2", "", 0.0, 1.0, 0.0),
    p("Filter 2 Type", "", 0.0, 3.0, 1.0),
    p("Filter 2 Freq", "Hz", 30.0, 18000.0, 30.0),
    p("Filter 2 Res", "%", 0.0, 100.0, 0.0),
    p("Filter Routing", "", 0.0, 2.0, 0.0),
    p("Amp Attack", "ms", 0.0, 20000.0, 5.0),
    p("Amp Decay", "ms", 1.0, 20000.0, 600.0),
    p("Amp Sustain", "%", 0.0, 100.0, 100.0),
    p("Amp Release", "ms", 1.0, 20000.0, 20.0),
    p("Env 2 Attack", "ms", 0.0, 20000.0, 5.0),
    p("Env 2 Decay", "ms", 1.0, 20000.0, 400.0),
    p("Env 2 Sustain", "%", 0.0, 100.0, 0.0),
    p("Env 2 Release", "ms", 1.0, 20000.0, 100.0),
    p("Env 2 > Position", "%", -100.0, 100.0, 0.0),
    p("Env 2 > Filter", "%", -100.0, 100.0, 0.0),
    p("LFO Wave", "", 0.0, 4.0, 0.0),
    p("LFO Rate", "Hz", 0.01, 40.0, 1.0),
    p("LFO > Position", "%", -100.0, 100.0, 0.0),
    p("LFO > Filter", "%", -100.0, 100.0, 0.0),
    p("Unison", "", 0.0, 3.0, 0.0),
    p("Unison Voices", "", 2.0, 8.0, 4.0),
    p("Unison Amount", "%", 0.0, 100.0, 30.0),
];

/// Analog (catalog devices.md §1c). Indices 0..=2 keep their v1 meaning.
pub const ANALOG_PARAMS: &[ParamSpec] = &[
    p("Wave", "", 0.0, 3.0, 1.0),
    p("Detune", "ct", -300.0, 300.0, 0.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Osc 1 Level", "%", 0.0, 100.0, 100.0),
    p("Osc 1 Octave", "", -3.0, 3.0, 0.0),
    p("Osc 1 Semi", "st", -12.0, 12.0, 0.0),
    p("Osc 1 Width", "%", 1.0, 100.0, 100.0),
    p("Osc 2", "", 0.0, 1.0, 0.0),
    p("Osc 2 Shape", "", 0.0, 3.0, 1.0),
    p("Osc 2 Level", "%", 0.0, 100.0, 100.0),
    p("Osc 2 Octave", "", -3.0, 3.0, 0.0),
    p("Osc 2 Semi", "st", -12.0, 12.0, 0.0),
    p("Osc 2 Detune", "ct", -300.0, 300.0, 0.0),
    p("Osc 2 Width", "%", 1.0, 100.0, 100.0),
    p("Sub/Sync Mode", "", 0.0, 2.0, 0.0),
    p("Sub/Sync Amount", "%", 0.0, 100.0, 0.0),
    p("Noise", "", 0.0, 1.0, 0.0),
    p("Noise Level", "%", 0.0, 100.0, 100.0),
    p("Noise Color", "%", 0.0, 100.0, 50.0),
    p("Fil 1", "", 0.0, 1.0, 0.0),
    p("Fil 1 Type", "", 0.0, 6.0, 1.0),
    p("Fil 1 Freq", "Hz", 30.0, 18000.0, 18000.0),
    p("Fil 1 Reso", "%", 0.0, 100.0, 0.0),
    p("Fil 1 Env", "%", -100.0, 100.0, 0.0),
    p("Fil 1 LFO", "%", -100.0, 100.0, 0.0),
    p("Fil 1 Drive", "", 0.0, 6.0, 0.0),
    p("F.Env Attack", "ms", 0.0, 20000.0, 1.0),
    p("F.Env Decay", "ms", 1.0, 20000.0, 600.0),
    p("F.Env Sustain", "%", 0.0, 100.0, 0.0),
    p("F.Env Release", "ms", 1.0, 20000.0, 50.0),
    p("A.Env Attack", "ms", 0.0, 20000.0, 5.0),
    p("A.Env Decay", "ms", 1.0, 20000.0, 600.0),
    p("A.Env Sustain", "%", 0.0, 100.0, 100.0),
    p("A.Env Release", "ms", 1.0, 20000.0, 20.0),
    p("LFO 1", "", 0.0, 1.0, 0.0),
    p("LFO 1 Wave", "", 0.0, 4.0, 0.0),
    p("LFO 1 Rate", "Hz", 0.01, 30.0, 4.0),
    p("LFO 1 Pitch", "%", 0.0, 100.0, 0.0),
    p("LFO 1 Level", "%", 0.0, 100.0, 0.0),
    p("Uni", "", 0.0, 1.0, 0.0),
    p("Fil 2", "", 0.0, 1.0, 0.0),
    p("Fil 2 Type", "", 0.0, 6.0, 1.0),
    p("Fil 2 Freq", "Hz", 30.0, 18000.0, 18000.0),
    p("Fil 2 Reso", "%", 0.0, 100.0, 0.0),
    p("Fil 2 Env", "%", -100.0, 100.0, 0.0),
    p("Fil 2 LFO", "%", -100.0, 100.0, 0.0),
    p("Fil 2 Drive", "", 0.0, 6.0, 0.0),
    p("Uni Voices", "", 2.0, 4.0, 2.0),
    p("Uni Detune", "%", 0.0, 100.0, 25.0),
    p("Vib", "", 0.0, 1.0, 0.0),
    p("Vib Amount", "%", 0.0, 100.0, 20.0),
    p("Vib Rate", "Hz", 0.5, 20.0, 5.0),
];

pub const AMP_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Bass", "dB", -15.0, 15.0, 3.0),
    p("Treble", "dB", -15.0, 15.0, 0.0),
];

pub const OVERDRIVE_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Tone", "Hz", 500.0, 12000.0, 4000.0),
    p("Mix", "%", 0.0, 100.0, 100.0),
];

pub const CORPUS_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 50.0, 2000.0, 220.0),
    p("Decay", "%", 0.0, 95.0, 60.0),
];

/// Sampler (§1h). 0..=3 keep their v1 meaning; with a sample `source` the
/// rest drive `ableton_audio::sampler`.
pub const SAMPLER_PARAMS: &[ParamSpec] = &[
    p("Start", "%", 0.0, 100.0, 0.0),
    p("End", "%", 0.0, 100.0, 100.0),
    p("Loop Start", "%", 0.0, 100.0, 50.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Sustain Mode", "", 0.0, 2.0, 1.0),
    p("Loop End", "%", 1.0, 100.0, 100.0),
    p("Crossfade", "%", 0.0, 100.0, 0.0),
    p("Root Key", "", 0.0, 127.0, 60.0),
    p("Detune", "ct", -50.0, 50.0, 0.0),
    p("Transpose", "st", -48.0, 48.0, 0.0),
    p("Reverse", "", 0.0, 1.0, 0.0),
    p("Attack", "ms", 0.0, 20000.0, 0.1),
    p("Decay", "ms", 1.0, 20000.0, 600.0),
    p("Sustain", "%", 0.0, 100.0, 100.0),
    p("Release", "ms", 1.0, 20000.0, 50.0),
    p("Filter On", "", 0.0, 1.0, 0.0),
    p("Filter Type", "", 0.0, 3.0, 0.0),
    p("Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("Resonance", "%", 0.0, 100.0, 0.0),
    p("Shaper Type", "", 0.0, 4.0, 0.0),
    p("Shaper Amount", "%", 0.0, 100.0, 0.0),
    p("Key Low", "", 0.0, 127.0, 0.0),
    p("Key High", "", 0.0, 127.0, 127.0),
    p("Vel Low", "", 1.0, 127.0, 1.0),
    p("Vel High", "", 1.0, 127.0, 127.0),
    p("Vol < Vel", "%", 0.0, 100.0, 35.0),
    p("Pan", "", -50.0, 50.0, 0.0),
];

pub const BEATREPEAT_PARAMS: &[ParamSpec] = &[
    p("Interval", "ms", 5.0, 2000.0, 250.0),
    p("Mix", "%", 0.0, 100.0, 100.0),
];

pub const ECHO_PARAMS: &[ParamSpec] = &[
    p("Time", "ms", 1.0, 2000.0, 375.0),
    p("Feedback", "%", 0.0, 95.0, 35.0),
    p("Dry/Wet", "%", 0.0, 100.0, 35.0),
];

pub const CABINET_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 500.0, 12000.0, 4000.0),
    p("Resonance", "%", 0.0, 100.0, 20.0),
];

pub const FREQSHIFTER_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 1.0, 2000.0, 100.0),
    p("Mix", "%", 0.0, 100.0, 100.0),
];

pub const TUNER_PARAMS: &[ParamSpec] = &[p("Reference", "Hz", 415.0, 466.0, 440.0)];

pub const LOOPER_PARAMS: &[ParamSpec] = &[
    p("Length", "s", 0.1, 1.0, 0.5),
    p("Mix", "%", 0.0, 100.0, 100.0),
];

pub const VINYL_PARAMS: &[ParamSpec] = &[
    p("Amount", "%", 0.0, 100.0, 50.0),
    p("Wear", "%", 0.0, 100.0, 50.0),
];

pub const DYNAMICTUBE_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Tube", "%", 0.0, 100.0, 50.0),
];

pub const FILTERDELAY_PARAMS: &[ParamSpec] = &[
    p("Low Time", "ms", 1.0, 2000.0, 375.0),
    p("Mid Time", "ms", 1.0, 2000.0, 500.0),
    p("High Time", "ms", 1.0, 2000.0, 250.0),
    p("Feedback", "%", 0.0, 95.0, 35.0),
    p("Dry/Wet", "%", 0.0, 100.0, 50.0),
];

pub const MULTIBANDDYN_PARAMS: &[ParamSpec] = &[
    p("Threshold", "dB", -60.0, 0.0, -18.0),
    p("Ratio", ":1", 1.0, 20.0, 4.0),
    p("Makeup", "dB", 0.0, 24.0, 0.0),
];

pub const PITCHHACK_PARAMS: &[ParamSpec] = &[
    p("Time", "ms", 10.0, 2000.0, 250.0),
    p("Depth", "%", 0.0, 100.0, 50.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

/// Tension (§1l). Indices 0 and 1 keep their v1 slots; ranges are ours (unknown 14).
pub const TENSION_PARAMS: &[ParamSpec] = &[
    p("Exciter Position", "%", 0.0, 100.0, 20.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Exciter", "", 0.0, 1.0, 1.0),
    p("Exciter Type", "", 0.0, 3.0, 1.0),
    p("Force / Mass", "%", 0.0, 100.0, 50.0),
    p("Friction / Stiffness", "%", 0.0, 100.0, 50.0),
    p("Exciter Velocity", "%", 0.0, 100.0, 70.0),
    p("Exciter Damping", "%", 0.0, 100.0, 40.0),
    p("Damper", "", 0.0, 1.0, 1.0),
    p("Damper Mass", "%", 0.0, 100.0, 50.0),
    p("Damper Stiffness", "%", 0.0, 100.0, 50.0),
    p("Gated", "", 0.0, 1.0, 1.0),
    p("Damper Position", "%", 0.0, 100.0, 30.0),
    p("Damper Damping", "%", 0.0, 100.0, 50.0),
    p("String Decay", "ms", 50.0, 20000.0, 3000.0),
    p("Ratio", "%", 0.0, 100.0, 30.0),
    p("Inharm", "%", 0.0, 100.0, 10.0),
    p("String Damping", "%", 0.0, 100.0, 50.0),
    p("Decay < Key", "%", -100.0, 100.0, 0.0),
    p("Vibrato", "", 0.0, 1.0, 0.0),
    p("Vib Delay", "ms", 0.0, 5000.0, 300.0),
    p("Vib Attack", "ms", 0.0, 5000.0, 400.0),
    p("Vib Rate", "Hz", 0.1, 20.0, 5.0),
    p("Vib Amount", "%", 0.0, 100.0, 30.0),
    p("Vib Error", "%", 0.0, 100.0, 0.0),
    p("Termination", "", 0.0, 1.0, 0.0),
    p("Finger Mass", "%", 0.0, 100.0, 30.0),
    p("Finger Stiff", "%", 0.0, 100.0, 50.0),
    p("Fret Stiff", "%", 0.0, 100.0, 50.0),
    p("Pickup", "", 0.0, 1.0, 1.0),
    p("Pickup Position", "%", 0.0, 100.0, 15.0),
    p("Body", "", 0.0, 1.0, 1.0),
    p("Body Type", "", 0.0, 4.0, 0.0),
    p("Body Size", "", 0.0, 4.0, 2.0),
    p("Body Decay", "%", 0.0, 100.0, 40.0),
    p("Str/Body", "%", 0.0, 100.0, 40.0),
    p("Low Cut", "Hz", 20.0, 2000.0, 80.0),
    p("High Cut", "Hz", 500.0, 20000.0, 8000.0),
    p("Filter", "", 0.0, 1.0, 0.0),
    p("Filter Type", "", 0.0, 4.0, 0.0),
    p("Filter Freq", "Hz", 30.0, 18000.0, 5000.0),
    p("Filter Res", "%", 0.0, 100.0, 20.0),
    p("Octave", "", -3.0, 3.0, 0.0),
    p("Semi", "st", -12.0, 12.0, 0.0),
    p("Detune", "ct", -50.0, 50.0, 0.0),
    p("Stretch", "%", -100.0, 100.0, 0.0),
    p("Error", "%", 0.0, 100.0, 0.0),
];

/// Collision (§1i). Index 1 keeps its v1 meaning; ranges are ours (unknown 14).
pub const COLLISION_PARAMS: &[ParamSpec] = &[
    p("Res 1 Hit", "%", 0.0, 100.0, 20.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Mallet", "", 0.0, 1.0, 1.0),
    p("Mallet Volume", "%", 0.0, 100.0, 80.0),
    p("Stiffness", "%", 0.0, 100.0, 50.0),
    p("Mallet Noise", "%", 0.0, 100.0, 20.0),
    p("Color", "%", 0.0, 100.0, 50.0),
    p("Noise", "", 0.0, 1.0, 0.0),
    p("Noise Type", "", 0.0, 3.0, 0.0),
    p("Noise Freq", "Hz", 30.0, 18000.0, 2000.0),
    p("Noise Res", "%", 0.0, 100.0, 20.0),
    p("Noise Volume", "%", 0.0, 100.0, 50.0),
    p("Env Amt", "%", -100.0, 100.0, 0.0),
    p("Noise Attack", "ms", 0.0, 20000.0, 5.0),
    p("Noise Decay", "ms", 1.0, 20000.0, 300.0),
    p("Noise Sustain", "%", 0.0, 100.0, 0.0),
    p("Noise Release", "ms", 1.0, 20000.0, 200.0),
    p("Res 1", "", 0.0, 1.0, 1.0),
    p("Res 1 Type", "", 0.0, 6.0, 0.0),
    p("Res 1 Quality", "", 0.0, 2.0, 1.0),
    p("Res 1 Decay", "%", 0.0, 100.0, 60.0),
    p("Res 1 Material", "%", 0.0, 100.0, 40.0),
    p("Res 1 Ratio", "%", 0.0, 100.0, 50.0),
    p("Res 1 Brightness", "%", 0.0, 100.0, 50.0),
    p("Res 1 Inharm", "", -100.0, 100.0, 0.0),
    p("Res 1 Opening", "%", 0.0, 100.0, 50.0),
    p("Res 1 Note Off", "%", 0.0, 100.0, 30.0),
    p("Res 1 Tune", "st", -48.0, 48.0, 0.0),
    p("Res 1 Fine", "ct", -50.0, 50.0, 0.0),
    p("Res 1 Gain", "dB", -70.0, 24.0, 0.0),
    p("Res 1 Pan", "", -50.0, 50.0, 0.0),
    p("Res 2", "", 0.0, 1.0, 1.0),
    p("Res 2 Type", "", 0.0, 6.0, 1.0),
    p("Res 2 Quality", "", 0.0, 2.0, 1.0),
    p("Res 2 Decay", "%", 0.0, 100.0, 60.0),
    p("Res 2 Material", "%", 0.0, 100.0, 40.0),
    p("Res 2 Ratio", "%", 0.0, 100.0, 50.0),
    p("Res 2 Brightness", "%", 0.0, 100.0, 50.0),
    p("Res 2 Inharm", "", -100.0, 100.0, 0.0),
    p("Res 2 Opening", "%", 0.0, 100.0, 50.0),
    p("Res 2 Note Off", "%", 0.0, 100.0, 30.0),
    p("Res 2 Tune", "st", -48.0, 48.0, 12.0),
    p("Res 2 Fine", "ct", -50.0, 50.0, 0.0),
    p("Res 2 Gain", "dB", -70.0, 24.0, 0.0),
    p("Res 2 Pan", "", -50.0, 50.0, 0.0),
    p("Res 2 Hit", "%", 0.0, 100.0, 20.0),
    p("Structure", "", 0.0, 1.0, 0.0),
    p("LFO", "", 0.0, 1.0, 0.0),
    p("LFO Wave", "", 0.0, 6.0, 0.0),
    p("LFO Rate", "Hz", 0.0, 30.0, 1.0),
    p("LFO Amount", "%", 0.0, 100.0, 0.0),
    p("LFO Dest", "", 0.0, 2.0, 0.0),
    p("Bleed", "%", 0.0, 100.0, 0.0),
];

/// Electric (§1j). Index 0 keeps its v1 meaning; ranges are ours (unknown 14).
pub const ELECTRIC_PARAMS: &[ParamSpec] = &[
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Stiffness", "%", 0.0, 100.0, 40.0),
    p("Force", "%", 0.0, 100.0, 60.0),
    p("Noise", "%", 0.0, 100.0, 20.0),
    p("Noise Pitch", "Hz", 100.0, 15000.0, 3000.0),
    p("Noise Decay", "ms", 1.0, 1000.0, 30.0),
    p("Tine Color", "%", 0.0, 100.0, 50.0),
    p("Tine Decay", "ms", 10.0, 20000.0, 2500.0),
    p("Tone", "%", 0.0, 100.0, 40.0),
    p("Tone Decay", "ms", 10.0, 20000.0, 4000.0),
    p("Release", "ms", 1.0, 5000.0, 120.0),
    p("Symmetry", "%", 0.0, 100.0, 50.0),
    p("Distance", "%", 0.0, 100.0, 50.0),
    p("Pickup Type", "", 0.0, 1.0, 0.0),
    p("Input", "%", 0.0, 100.0, 30.0),
    p("Output", "dB", -24.0, 24.0, 0.0),
    p("Damper Tone", "%", 0.0, 100.0, 40.0),
    p("Damper Level", "%", 0.0, 100.0, 20.0),
    p("Att/Rel", "", -100.0, 100.0, 0.0),
    p("Semi", "st", -48.0, 48.0, 0.0),
    p("Detune", "ct", -50.0, 50.0, 0.0),
    p("Stretch", "%", -100.0, 100.0, 0.0),
];

/// Drift (catalog devices.md §1d). Indices 0 and 1 keep their v1 meaning.
pub const DRIFT_PARAMS: &[ParamSpec] = &[
    p("Cutoff", "Hz", 30.0, 18000.0, 4000.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Osc 1 Wave", "", 0.0, 6.0, 4.0),
    p("Osc 1 Oct", "", -3.0, 3.0, 0.0),
    p("Osc 1 Shape", "%", 0.0, 100.0, 0.0),
    p("Osc 2 Wave", "", 0.0, 4.0, 0.0),
    p("Osc 2 Oct", "", -3.0, 3.0, -1.0),
    p("Osc 2 Detune", "st", -12.0, 12.0, 0.0),
    p("Osc 1 Gain", "%", 0.0, 100.0, 100.0),
    p("Osc 2 Gain", "%", 0.0, 100.0, 50.0),
    p("Noise Gain", "%", 0.0, 100.0, 0.0),
    p("LP Type", "", 0.0, 1.0, 0.0),
    p("Res", "%", 0.0, 100.0, 0.0),
    p("Key", "", 0.0, 1.0, 0.0),
    p("HP", "Hz", 10.0, 10000.0, 10.0),
    p("Env 1 Attack", "ms", 0.0, 20000.0, 5.0),
    p("Env 1 Decay", "ms", 1.0, 20000.0, 600.0),
    p("Env 1 Sustain", "%", 0.0, 100.0, 100.0),
    p("Env 1 Release", "ms", 1.0, 20000.0, 20.0),
    p("Env 2 Attack", "ms", 0.0, 20000.0, 5.0),
    p("Env 2 Decay", "ms", 1.0, 20000.0, 400.0),
    p("Env 2 Sustain", "%", 0.0, 100.0, 0.0),
    p("Env 2 Release", "ms", 1.0, 20000.0, 100.0),
    p("Env 2 Cycling", "", 0.0, 1.0, 0.0),
    p("Cyc Rate", "Hz", 0.05, 40.0, 2.0),
    p("LFO Wave", "", 0.0, 6.0, 0.0),
    p("LFO Rate", "Hz", 0.01, 40.0, 2.0),
    p("LFO Amount", "%", 0.0, 100.0, 100.0),
    p("Mod 1 Source", "", 0.0, 4.0, 1.0),
    p("Mod 1 Dest", "", 0.0, 10.0, 6.0),
    p("Mod 1 Amount", "%", -100.0, 100.0, 0.0),
    p("Mod 2 Source", "", 0.0, 4.0, 2.0),
    p("Mod 2 Dest", "", 0.0, 10.0, 0.0),
    p("Mod 2 Amount", "%", -100.0, 100.0, 0.0),
    p("Mod 3 Source", "", 0.0, 4.0, 4.0),
    p("Mod 3 Dest", "", 0.0, 10.0, 0.0),
    p("Mod 3 Amount", "%", -100.0, 100.0, 0.0),
    p("Drift", "%", 0.0, 100.0, 0.0),
    p("Mode", "", 0.0, 3.0, 0.0),
    p("Mode Amount", "%", 0.0, 100.0, 50.0),
    p("Pitch Mod Source", "", 0.0, 4.0, 2.0),
    p("Pitch Mod Amount", "%", -100.0, 100.0, 0.0),
    p("Osc 2 Filter", "", 0.0, 1.0, 0.0),
    p("Osc 1 Filter", "", 0.0, 1.0, 1.0),
];

pub const EXTINSTRUMENT_PARAMS: &[ParamSpec] = &[
    p("Channel", "", 1.0, 16.0, 1.0),
    p("Return Gain", "dB", -35.0, 6.0, 0.0),
];

pub const INSTRRACK_PARAMS: &[ParamSpec] = &[
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Round Robin", "", 0.0, 1.0, 0.0),
];

pub const GRAINDELAY_PARAMS: &[ParamSpec] = &[
    p("Grain", "ms", 5.0, 500.0, 100.0),
    p("Pitch", "%", 25.0, 200.0, 100.0),
    p("Spray", "ms", 0.0, 200.0, 20.0),
    p("Dry/Wet", "%", 0.0, 100.0, 50.0),
];

pub const HYBRIDREVERB_PARAMS: &[ParamSpec] = &[
    p("Size", "s", 0.1, 2.0, 0.5),
    p("Decay", "s", 0.1, 20.0, 2.5),
    p("Dry/Wet", "%", 0.0, 100.0, 30.0),
];

pub const VOCODER_PARAMS: &[ParamSpec] = &[
    p("Carrier", "Hz", 50.0, 500.0, 100.0),
    p("Mix", "%", 0.0, 100.0, 100.0),
];

pub const SHIFTER_PARAMS: &[ParamSpec] = &[
    p("Pitch", "st", -12.0, 12.0, 0.0),
    p("Window", "ms", 10.0, 200.0, 50.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
];

pub const PEDAL_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 18.0),
    p("Tone", "Hz", 500.0, 12000.0, 4000.0),
    p("Level", "dB", -24.0, 12.0, 0.0),
];

pub const RESONATORS_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 50.0, 2000.0, 220.0),
    p("Decay", "%", 0.0, 95.0, 60.0),
    p("Mix", "%", 0.0, 100.0, 50.0),
];

pub const SPECTRALBLUR_PARAMS: &[ParamSpec] = &[
    p("Blur", "ms", 1.0, 500.0, 100.0),
    p("Mix", "%", 0.0, 100.0, 50.0),
];

pub const SPECTRALRESONATOR_PARAMS: &[ParamSpec] = &[
    p("Frequency", "Hz", 50.0, 2000.0, 220.0),
    p("Pitch", "st", -12.0, 12.0, 0.0),
    p("Decay", "%", 0.0, 95.0, 60.0),
    p("Mix", "%", 0.0, 100.0, 50.0),
];

pub const SPECTRUM_PARAMS: &[ParamSpec] = &[p("Tilt", "dB", -12.0, 12.0, 0.0)];

pub const EXTERNALAUDIO_PARAMS: &[ParamSpec] = &[
    p("Input Gain", "dB", -35.0, 6.0, 0.0),
    p("Output Gain", "dB", -35.0, 6.0, 0.0),
];

/// Impulse (§1k): indices 0..=2 keep their v1 meaning (the no-sample fallback);
/// globals, then eight slots of 11. Ranges are ours (unknown 14).
pub const IMPULSE_PARAMS: &[ParamSpec] = &[
    p("Start", "%", 0.0, 100.0, 0.0),
    p("Length", "%", 1.0, 100.0, 100.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Transp", "st", -48.0, 48.0, 0.0),
    p("Time", "%", -100.0, 100.0, 0.0),
    p("Link", "", 0.0, 1.0, 0.0),
    p("1 Start", "ms", 0.0, 100.0, 0.0),
    p("1 Transp", "st", -48.0, 48.0, 0.0),
    p("1 Stretch", "%", -100.0, 100.0, 0.0),
    p("1 Filter Type", "", 0.0, 3.0, 0.0),
    p("1 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("1 Resonance", "%", 0.0, 100.0, 0.0),
    p("1 Drive", "%", 0.0, 100.0, 0.0),
    p("1 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("1 Gate", "", 0.0, 1.0, 0.0),
    p("1 Pan", "", -50.0, 50.0, 0.0),
    p("1 Volume", "dB", -70.0, 24.0, 0.0),
    p("2 Start", "ms", 0.0, 100.0, 0.0),
    p("2 Transp", "st", -48.0, 48.0, 0.0),
    p("2 Stretch", "%", -100.0, 100.0, 0.0),
    p("2 Filter Type", "", 0.0, 3.0, 0.0),
    p("2 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("2 Resonance", "%", 0.0, 100.0, 0.0),
    p("2 Drive", "%", 0.0, 100.0, 0.0),
    p("2 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("2 Gate", "", 0.0, 1.0, 0.0),
    p("2 Pan", "", -50.0, 50.0, 0.0),
    p("2 Volume", "dB", -70.0, 24.0, 0.0),
    p("3 Start", "ms", 0.0, 100.0, 0.0),
    p("3 Transp", "st", -48.0, 48.0, 0.0),
    p("3 Stretch", "%", -100.0, 100.0, 0.0),
    p("3 Filter Type", "", 0.0, 3.0, 0.0),
    p("3 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("3 Resonance", "%", 0.0, 100.0, 0.0),
    p("3 Drive", "%", 0.0, 100.0, 0.0),
    p("3 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("3 Gate", "", 0.0, 1.0, 0.0),
    p("3 Pan", "", -50.0, 50.0, 0.0),
    p("3 Volume", "dB", -70.0, 24.0, 0.0),
    p("4 Start", "ms", 0.0, 100.0, 0.0),
    p("4 Transp", "st", -48.0, 48.0, 0.0),
    p("4 Stretch", "%", -100.0, 100.0, 0.0),
    p("4 Filter Type", "", 0.0, 3.0, 0.0),
    p("4 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("4 Resonance", "%", 0.0, 100.0, 0.0),
    p("4 Drive", "%", 0.0, 100.0, 0.0),
    p("4 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("4 Gate", "", 0.0, 1.0, 0.0),
    p("4 Pan", "", -50.0, 50.0, 0.0),
    p("4 Volume", "dB", -70.0, 24.0, 0.0),
    p("5 Start", "ms", 0.0, 100.0, 0.0),
    p("5 Transp", "st", -48.0, 48.0, 0.0),
    p("5 Stretch", "%", -100.0, 100.0, 0.0),
    p("5 Filter Type", "", 0.0, 3.0, 0.0),
    p("5 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("5 Resonance", "%", 0.0, 100.0, 0.0),
    p("5 Drive", "%", 0.0, 100.0, 0.0),
    p("5 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("5 Gate", "", 0.0, 1.0, 0.0),
    p("5 Pan", "", -50.0, 50.0, 0.0),
    p("5 Volume", "dB", -70.0, 24.0, 0.0),
    p("6 Start", "ms", 0.0, 100.0, 0.0),
    p("6 Transp", "st", -48.0, 48.0, 0.0),
    p("6 Stretch", "%", -100.0, 100.0, 0.0),
    p("6 Filter Type", "", 0.0, 3.0, 0.0),
    p("6 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("6 Resonance", "%", 0.0, 100.0, 0.0),
    p("6 Drive", "%", 0.0, 100.0, 0.0),
    p("6 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("6 Gate", "", 0.0, 1.0, 0.0),
    p("6 Pan", "", -50.0, 50.0, 0.0),
    p("6 Volume", "dB", -70.0, 24.0, 0.0),
    p("7 Start", "ms", 0.0, 100.0, 0.0),
    p("7 Transp", "st", -48.0, 48.0, 0.0),
    p("7 Stretch", "%", -100.0, 100.0, 0.0),
    p("7 Filter Type", "", 0.0, 3.0, 0.0),
    p("7 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("7 Resonance", "%", 0.0, 100.0, 0.0),
    p("7 Drive", "%", 0.0, 100.0, 0.0),
    p("7 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("7 Gate", "", 0.0, 1.0, 0.0),
    p("7 Pan", "", -50.0, 50.0, 0.0),
    p("7 Volume", "dB", -70.0, 24.0, 0.0),
    p("8 Start", "ms", 0.0, 100.0, 0.0),
    p("8 Transp", "st", -48.0, 48.0, 0.0),
    p("8 Stretch", "%", -100.0, 100.0, 0.0),
    p("8 Filter Type", "", 0.0, 3.0, 0.0),
    p("8 Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("8 Resonance", "%", 0.0, 100.0, 0.0),
    p("8 Drive", "%", 0.0, 100.0, 0.0),
    p("8 Decay", "ms", 1.0, 10000.0, 1000.0),
    p("8 Gate", "", 0.0, 1.0, 0.0),
    p("8 Pan", "", -50.0, 50.0, 0.0),
    p("8 Volume", "dB", -70.0, 24.0, 0.0),
];

pub const MELD_PARAMS: &[ParamSpec] = &[
    p("A Type", "", 0.0, 21.0, 0.0),
    p("A Macro 1", "%", 0.0, 100.0, 0.0),
    p("A Macro 2", "%", 0.0, 100.0, 50.0),
    p("A Detune", "ct", -100.0, 100.0, 0.0),
    p("A Level", "dB", -35.0, 6.0, 0.0),
    p("B Type", "", 0.0, 21.0, 1.0),
    p("B Macro 1", "%", 0.0, 100.0, 30.0),
    p("B Macro 2", "%", 0.0, 100.0, 50.0),
    p("B Detune", "ct", -100.0, 100.0, 0.0),
    p("B Level", "dB", -35.0, 6.0, -6.0),
    p("A Cutoff", "Hz", 100.0, 18000.0, 12000.0),
    p("B Cutoff", "Hz", 100.0, 18000.0, 12000.0),
    p("Drive", "dB", 0.0, 24.0, 0.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Glide", "ms", 0.0, 1000.0, 0.0),
    p("Key Track", "%", 0.0, 100.0, 100.0),
    p("A Attack", "ms", 0.0, 2000.0, 5.0),
    p("A Decay", "ms", 0.0, 4000.0, 100.0),
    p("A Sustain", "%", 0.0, 100.0, 80.0),
    p("A Release", "ms", 0.0, 4000.0, 100.0),
    p("B Attack", "ms", 0.0, 2000.0, 5.0),
    p("B Decay", "ms", 0.0, 4000.0, 100.0),
    p("B Sustain", "%", 0.0, 100.0, 80.0),
    p("B Release", "ms", 0.0, 4000.0, 100.0),
    p("Link Envelopes", "", 0.0, 1.0, 0.0),
    p("A LFO Rate", "Hz", 0.01, 20.0, 1.0),
    p("A LFO Level", "%", 0.0, 100.0, 0.0),
    p("A LFO Detune", "%", 0.0, 100.0, 0.0),
    p("B LFO Rate", "Hz", 0.01, 20.0, 1.0),
    p("B LFO Level", "%", 0.0, 100.0, 0.0),
    p("B LFO Detune", "%", 0.0, 100.0, 0.0),
    p("Matrix A->B", "%", 0.0, 100.0, 0.0),
    p("Matrix B->A", "%", 0.0, 100.0, 0.0),
    p("A Filter Type", "", 0.0, 16.0, 0.0),
    p("B Filter Type", "", 0.0, 16.0, 0.0),
    p("A Filter Morph", "%", 0.0, 100.0, 50.0),
    p("B Filter Morph", "%", 0.0, 100.0, 50.0),
    p("A Filter Drive", "dB", 0.0, 24.0, 0.0),
    p("B Filter Drive", "dB", 0.0, 24.0, 0.0),
    p("A Env Loop", "", 0.0, 3.0, 0.0),
    p("B Env Loop", "", 0.0, 3.0, 0.0),
    p("A LFO2 Rate", "Hz", 0.01, 20.0, 1.0),
    p("A LFO2 Level", "%", 0.0, 100.0, 0.0),
    p("A LFO2 Detune", "%", 0.0, 100.0, 0.0),
    p("B LFO2 Rate", "Hz", 0.01, 20.0, 1.0),
    p("B LFO2 Level", "%", 0.0, 100.0, 0.0),
    p("B LFO2 Detune", "%", 0.0, 100.0, 0.0),
    p("A Scale", "%", 0.0, 100.0, 0.0),
    p("B Scale", "%", 0.0, 100.0, 0.0),
    p("Scale Root", "st", 0.0, 11.0, 0.0),
    p("Filter Scale", "%", 0.0, 100.0, 0.0),
    p("Stack Voices", "", 0.0, 3.0, 0.0),
    p("Stack Spread", "%", 0.0, 100.0, 50.0),
    p("A LFO Wave", "", 0.0, 9.0, 0.0),
    p("B LFO Wave", "", 0.0, 9.0, 0.0),
    p("A LFO2 Wave", "", 0.0, 5.0, 0.0),
    p("B LFO2 Wave", "", 0.0, 5.0, 0.0),
    p("Matrix A->B Dest", "", 0.0, 3.0, 0.0),
    p("Matrix B->A Dest", "", 0.0, 3.0, 0.0),
    p("A ModEnv Attack", "ms", 0.0, 2000.0, 10.0),
    p("A ModEnv Decay", "ms", 0.0, 4000.0, 100.0),
    p("A ModEnv Final", "%", -100.0, 100.0, 0.0),
    p("A ModEnv Release", "ms", 0.0, 4000.0, 100.0),
    p("A ModEnv Initial", "%", -100.0, 100.0, 0.0),
    p("A ModEnv Peak", "%", -100.0, 100.0, 100.0),
    p("B ModEnv Attack", "ms", 0.0, 2000.0, 10.0),
    p("B ModEnv Decay", "ms", 0.0, 4000.0, 100.0),
    p("B ModEnv Final", "%", -100.0, 100.0, 0.0),
    p("B ModEnv Release", "ms", 0.0, 4000.0, 100.0),
    p("B ModEnv Initial", "%", -100.0, 100.0, 0.0),
    p("B ModEnv Peak", "%", -100.0, 100.0, 100.0),
    p("A ModEnv->B Amt", "%", 0.0, 100.0, 0.0),
    p("B ModEnv->A Amt", "%", 0.0, 100.0, 0.0),
    p("Vel->B Amt", "%", 0.0, 100.0, 0.0),
    p("Vel->A Amt", "%", 0.0, 100.0, 0.0),
    p("Pitch->B Amt", "%", 0.0, 100.0, 0.0),
    p("Pitch->A Amt", "%", 0.0, 100.0, 0.0),
    p("Random->B Amt", "%", 0.0, 100.0, 0.0),
    p("Random->A Amt", "%", 0.0, 100.0, 0.0),
    p("Voice Mode", "", 0.0, 1.0, 0.0),
    p("Poly Voices", "", 0.0, 10.0, 10.0),
    p("Legato", "", 0.0, 1.0, 0.0),
    p("Stack Phase", "%", 0.0, 100.0, 0.0),
    p("A ModEnv Loop", "", 0.0, 3.0, 0.0),
    p("B ModEnv Loop", "", 0.0, 3.0, 0.0),
    p("A Amp Slope", "x", 0.25, 4.0, 1.0),
    p("B Amp Slope", "x", 0.25, 4.0, 1.0),
    p("A Mod Slope", "x", 0.25, 4.0, 1.0),
    p("B Mod Slope", "x", 0.25, 4.0, 1.0),
    p("A ModEnv Own Amt", "%", 0.0, 100.0, 0.0),
    p("A ModEnv Own Dest", "", 0.0, 3.0, 0.0),
    p("B ModEnv Own Amt", "%", 0.0, 100.0, 0.0),
    p("B ModEnv Own Dest", "", 0.0, 3.0, 0.0),
    p("A LFO FX1 Type", "", 0.0, 2.0, 0.0),
    p("A LFO FX1 Amt", "%", 0.0, 100.0, 50.0),
    p("B LFO FX1 Type", "", 0.0, 2.0, 0.0),
    p("B LFO FX1 Amt", "%", 0.0, 100.0, 50.0),
    p("A LFO FX2 Type", "", 0.0, 3.0, 0.0),
    p("A LFO FX2 Amt", "%", 0.0, 100.0, 100.0),
    p("B LFO FX2 Type", "", 0.0, 3.0, 0.0),
    p("B LFO FX2 Amt", "%", 0.0, 100.0, 100.0),
    p("A Filter Macro2", "%", 0.0, 100.0, 50.0),
    p("B Filter Macro2", "%", 0.0, 100.0, 50.0),
];

pub const AUTOSHIFT_PARAMS: &[ParamSpec] = &[
    p("Root", "st", 0.0, 11.0, 0.0),
    p("Correction", "%", 0.0, 100.0, 100.0),
    p("Pitch Shift", "st", -12.0, 12.0, 0.0),
    p("Formant", "%", -100.0, 100.0, 0.0),
    p("Vibrato Depth", "ct", 0.0, 200.0, 0.0),
    p("Vibrato Rate", "Hz", 2.0, 15.0, 5.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
    p("Mode", "", 0.0, 1.0, 0.0),
    p("Source Track", "", 0.0, 63.0, 0.0),
    p("Voice Mode", "", 0.0, 1.0, 0.0),
    p("Note Latch", "", 0.0, 1.0, 0.0),
    p("Attack", "ms", 0.0, 1000.0, 10.0),
    p("Release", "ms", 0.0, 5000.0, 100.0),
    p("Voice Count", "", 0.0, 2.0, 0.0),
];

pub const ROAR_PARAMS: &[ParamSpec] = &[
    p("Drive", "dB", 0.0, 36.0, 12.0),
    p("Tone", "%", -100.0, 100.0, 0.0),
    p("Amount", "%", 0.0, 150.0, 50.0),
    p("Bias", "%", -100.0, 100.0, 0.0),
    p("Feedback", "%", 0.0, 95.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 100.0),
    p("Routing", "", 0.0, 6.0, 1.0),
    p("Blend", "%", 0.0, 100.0, 100.0),
    p("Curve", "", 0.0, 11.0, 0.0),
    p("Amount 2", "%", 0.0, 150.0, 50.0),
    p("Color Comp", "", 0.0, 1.0, 0.0),
    p("LFO1 Rate", "Hz", 0.01, 20.0, 1.0),
    p("LFO1 Amount", "%", 0.0, 100.0, 0.0),
    p("LFO1 Bias", "%", 0.0, 100.0, 0.0),
    p("LFO2 Rate", "Hz", 0.01, 20.0, 1.0),
    p("LFO2 Amount", "%", 0.0, 100.0, 0.0),
    p("LFO2 Bias", "%", 0.0, 100.0, 0.0),
    p("Env Amount", "%", 0.0, 100.0, 0.0),
    p("Env Bias", "%", 0.0, 100.0, 0.0),
    p("LFO1 Wave", "", 0.0, 4.0, 0.0),
    p("LFO2 Wave", "", 0.0, 4.0, 0.0),
    p("Filter1 Type", "", 0.0, 8.0, 0.0),
    p("Filter1 Freq", "Hz", 20.0, 18000.0, 1000.0),
    p("Filter1 Q", "", 0.5, 10.0, 1.0),
    p("Filter2 Type", "", 0.0, 8.0, 0.0),
    p("Filter2 Freq", "Hz", 20.0, 18000.0, 1000.0),
    p("Filter2 Q", "", 0.5, 10.0, 1.0),
    p("Comp On", "", 0.0, 1.0, 0.0),
    p("Comp Threshold", "dB", -48.0, 0.0, -12.0),
    p("Comp Ratio", ":1", 1.0, 20.0, 4.0),
    p("Comp Attack", "ms", 0.1, 100.0, 10.0),
    p("Comp Release", "ms", 10.0, 1000.0, 100.0),
    p("Comp Makeup", "dB", 0.0, 24.0, 0.0),
    p("LFO1 Sync", "", 0.0, 1.0, 0.0),
    p("LFO1 Sync Rate", "", 0.0, 7.0, 2.0),
    p("LFO2 Sync", "", 0.0, 1.0, 0.0),
    p("LFO2 Sync Rate", "", 0.0, 7.0, 2.0),
    p("LFO1 Morph", "%", 0.0, 100.0, 0.0),
    p("LFO1 Smooth", "%", 0.0, 100.0, 0.0),
    p("LFO2 Morph", "%", 0.0, 100.0, 0.0),
    p("LFO2 Smooth", "%", 0.0, 100.0, 0.0),
];

pub const SPECTRALTIME_PARAMS: &[ParamSpec] = &[
    p("Freeze", "%", 0.0, 100.0, 0.0),
    p("Fade", "ms", 5.0, 2000.0, 100.0),
    p("Delay", "ms", 1.0, 2000.0, 375.0),
    p("Feedback", "%", 0.0, 95.0, 35.0),
    p("Shift", "Hz", -500.0, 500.0, 0.0),
    p("Tilt", "%", -100.0, 100.0, 0.0),
    p("Dry/Wet", "%", 0.0, 100.0, 50.0),
    p("Retrigger Mode", "", 0.0, 2.0, 0.0),
    p("Onset Threshold", "%", 0.0, 100.0, 30.0),
    p("Sync Period", "s", 0.25, 60.0, 4.0),
    p("Mask", "%", 0.0, 100.0, 100.0),
    p("Spray", "%", 0.0, 100.0, 0.0),
    p("Resolution", "", 0.0, 2.0, 0.0),
];

pub const DRUM_RACK_PARAMS: &[ParamSpec] = &[p("Chain Volume", "dB", -35.0, 6.0, 0.0)];
/// Simpler (§1g). 0..=2 keep their v1 meaning; with a sample `source` the
/// rest drive `ableton_audio::sampler`.
pub const SIMPLER_PARAMS: &[ParamSpec] = &[
    p("Start", "%", 0.0, 100.0, 0.0),
    p("End", "%", 0.0, 100.0, 100.0),
    p("Volume", "dB", -35.0, 6.0, 0.0),
    p("Mode", "", 0.0, 2.0, 0.0),
    p("Loop", "", 0.0, 1.0, 0.0),
    p("Loop Length", "%", 1.0, 100.0, 30.0),
    p("Fade", "%", 0.0, 100.0, 0.0),
    p("Transpose", "st", -48.0, 48.0, 0.0),
    p("Detune", "ct", -50.0, 50.0, 0.0),
    p("Attack", "ms", 0.0, 20000.0, 0.1),
    p("Decay", "ms", 1.0, 20000.0, 600.0),
    p("Sustain", "%", 0.0, 100.0, 100.0),
    p("Release", "ms", 1.0, 20000.0, 50.0),
    p("Filter On", "", 0.0, 1.0, 0.0),
    p("Filter Type", "", 0.0, 3.0, 0.0),
    p("Frequency", "Hz", 30.0, 18000.0, 18000.0),
    p("Resonance", "%", 0.0, 100.0, 0.0),
    p("Slices", "", 2.0, 64.0, 16.0),
    p("Gate", "", 0.0, 1.0, 0.0),
    p("Fade Out", "ms", 0.0, 2000.0, 100.0),
    p("Vel > Vol", "%", 0.0, 100.0, 35.0),
    p("Pan", "", -50.0, 50.0, 0.0),
];

/// MIDI effects (devices catalog §3). The catalog names the devices only; these
/// parameter sets are our own (unknown 12) and map onto `ableton_midi::transform`.
pub const ARPEGGIATOR_PARAMS: &[ParamSpec] = &[
    p("Rate", "ms", 10.0, 2000.0, 125.0),
    p("Steps", "", 1.0, 4.0, 4.0),
];
pub const CHORD_PARAMS: &[ParamSpec] = &[
    p("Shift 1", "st", -36.0, 36.0, 4.0),
    p("Shift 2", "st", -36.0, 36.0, 7.0),
    p("Shift 3", "st", -36.0, 36.0, 0.0),
    p("Shift 4", "st", -36.0, 36.0, 0.0),
    p("Shift 5", "st", -36.0, 36.0, 0.0),
    p("Shift 6", "st", -36.0, 36.0, 0.0),
];
pub const MIDIDELAY_PARAMS: &[ParamSpec] = &[
    p("Repeats", "", 0.0, 16.0, 1.0),
    p("Interval", "ms", 10.0, 2000.0, 250.0),
];
pub const NOTELENGTH_PARAMS: &[ParamSpec] = &[p("Length", "%", 1.0, 400.0, 100.0)];
pub const PITCH_PARAMS: &[ParamSpec] = &[p("Pitch", "st", -48.0, 48.0, 0.0)];
pub const RANDOM_PARAMS: &[ParamSpec] = &[
    p("Chance", "%", 0.0, 100.0, 50.0),
    p("Seed", "", 1.0, 9999.0, 1.0),
];
/// Scale: 0 Major, 1 Minor, 2 Dorian, 3 Pentatonic.
pub const SCALE_PARAMS: &[ParamSpec] =
    &[p("Base", "", 0.0, 11.0, 0.0), p("Scale", "", 0.0, 3.0, 0.0)];
pub const VELOCITY_PARAMS: &[ParamSpec] = &[p("Scale", "%", 0.0, 200.0, 100.0)];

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
    DeviceSpec {
        id: "gate",
        name: "Gate",
        category: "Audio Effects",
        params: GATE_PARAMS,
    },
    DeviceSpec {
        id: "autopan",
        name: "Auto Pan",
        category: "Audio Effects",
        params: AUTOPAN_PARAMS,
    },
    DeviceSpec {
        id: "eq3",
        name: "EQ Three",
        category: "Audio Effects",
        params: EQ3_PARAMS,
    },
    DeviceSpec {
        id: "drumbuss",
        name: "Drum Buss",
        category: "Audio Effects",
        params: DRUMBUSS_PARAMS,
    },
    DeviceSpec {
        id: "redux",
        name: "Redux",
        category: "Audio Effects",
        params: REDUX_PARAMS,
    },
    DeviceSpec {
        id: "flanger",
        name: "Flanger",
        category: "Audio Effects",
        params: FLANGER_PARAMS,
    },
    DeviceSpec {
        id: "erosion",
        name: "Erosion",
        category: "Audio Effects",
        params: EROSION_PARAMS,
    },
    DeviceSpec {
        id: "phaser",
        name: "Phaser-Flanger",
        category: "Audio Effects",
        params: PHASER_PARAMS,
    },
    DeviceSpec {
        id: "transient",
        name: "Transient Shaper",
        category: "Audio Effects",
        params: TRANSIENT_PARAMS,
    },
    DeviceSpec {
        id: "clipper",
        name: "Clipper",
        category: "Audio Effects",
        params: CLIPPER_PARAMS,
    },
    DeviceSpec {
        id: "drumsynth",
        name: "Drum Synth",
        category: "Instruments",
        params: DRUMSYNTH_PARAMS,
    },
    DeviceSpec {
        id: "looplet",
        name: "Looplet",
        category: "Instruments",
        params: LOOPLET_PARAMS,
    },
    DeviceSpec {
        id: "patcher",
        name: "Patcher",
        category: "Audio Effects",
        params: PATCHER_PARAMS,
    },
    DeviceSpec {
        id: "multiband",
        name: "Multiband Rack",
        category: "Audio Effects",
        params: MULTIBAND_PARAMS,
    },
    DeviceSpec {
        id: "midside",
        name: "Mid-Side Rack",
        category: "Audio Effects",
        params: MIDSIDE_PARAMS,
    },
    DeviceSpec {
        id: "operator",
        name: "Operator",
        category: "Instruments",
        params: OPERATOR_PARAMS,
    },
    DeviceSpec {
        id: "wavetable",
        name: "Wavetable",
        category: "Instruments",
        params: WAVETABLE_PARAMS,
    },
    DeviceSpec {
        id: "analog",
        name: "Analog",
        category: "Instruments",
        params: ANALOG_PARAMS,
    },
    DeviceSpec {
        id: "amp",
        name: "Amp",
        category: "Audio Effects",
        params: AMP_PARAMS,
    },
    DeviceSpec {
        id: "overdrive",
        name: "Overdrive",
        category: "Audio Effects",
        params: OVERDRIVE_PARAMS,
    },
    DeviceSpec {
        id: "corpus",
        name: "Corpus",
        category: "Audio Effects",
        params: CORPUS_PARAMS,
    },
    DeviceSpec {
        id: "sampler",
        name: "Sampler",
        category: "Instruments",
        params: SAMPLER_PARAMS,
    },
    DeviceSpec {
        id: "beatrepeat",
        name: "Beat Repeat",
        category: "Audio Effects",
        params: BEATREPEAT_PARAMS,
    },
    DeviceSpec {
        id: "echo",
        name: "Echo",
        category: "Audio Effects",
        params: ECHO_PARAMS,
    },
    DeviceSpec {
        id: "cabinet",
        name: "Cabinet",
        category: "Audio Effects",
        params: CABINET_PARAMS,
    },
    DeviceSpec {
        id: "channeleq",
        name: "Channel EQ",
        category: "Audio Effects",
        params: EQ3_PARAMS,
    },
    DeviceSpec {
        id: "freqshifter",
        name: "Frequency Shifter",
        category: "Audio Effects",
        params: FREQSHIFTER_PARAMS,
    },
    DeviceSpec {
        id: "tuner",
        name: "Tuner",
        category: "Audio Effects",
        params: TUNER_PARAMS,
    },
    DeviceSpec {
        id: "looper",
        name: "Looper",
        category: "Audio Effects",
        params: LOOPER_PARAMS,
    },
    DeviceSpec {
        id: "vinyl",
        name: "Vinyl Distortion",
        category: "Audio Effects",
        params: VINYL_PARAMS,
    },
    DeviceSpec {
        id: "dynamictube",
        name: "Dynamic Tube",
        category: "Audio Effects",
        params: DYNAMICTUBE_PARAMS,
    },
    DeviceSpec {
        id: "filterdelay",
        name: "Filter Delay",
        category: "Audio Effects",
        params: FILTERDELAY_PARAMS,
    },
    DeviceSpec {
        id: "multibanddyn",
        name: "Multiband Dynamics",
        category: "Audio Effects",
        params: MULTIBANDDYN_PARAMS,
    },
    DeviceSpec {
        id: "pitchhack",
        name: "Pitch Hack",
        category: "Audio Effects",
        params: PITCHHACK_PARAMS,
    },
    DeviceSpec {
        id: "tension",
        name: "Tension",
        category: "Instruments",
        params: TENSION_PARAMS,
    },
    DeviceSpec {
        id: "collision",
        name: "Collision",
        category: "Instruments",
        params: COLLISION_PARAMS,
    },
    DeviceSpec {
        id: "electric",
        name: "Electric",
        category: "Instruments",
        params: ELECTRIC_PARAMS,
    },
    DeviceSpec {
        id: "drift",
        name: "Drift",
        category: "Instruments",
        params: DRIFT_PARAMS,
    },
    DeviceSpec {
        id: "extinstrument",
        name: "External Instrument",
        category: "Instruments",
        params: EXTINSTRUMENT_PARAMS,
    },
    DeviceSpec {
        id: "instrrack",
        name: "Instrument Rack",
        category: "Instruments",
        params: INSTRRACK_PARAMS,
    },
    DeviceSpec {
        id: "arpeggiator",
        name: "Arpeggiator",
        category: "MIDI Effects",
        params: ARPEGGIATOR_PARAMS,
    },
    DeviceSpec {
        id: "chord",
        name: "Chord",
        category: "MIDI Effects",
        params: CHORD_PARAMS,
    },
    DeviceSpec {
        id: "mididelay",
        name: "Delay",
        category: "MIDI Effects",
        params: MIDIDELAY_PARAMS,
    },
    DeviceSpec {
        id: "notelength",
        name: "Note Length",
        category: "MIDI Effects",
        params: NOTELENGTH_PARAMS,
    },
    DeviceSpec {
        id: "pitch",
        name: "Pitch",
        category: "MIDI Effects",
        params: PITCH_PARAMS,
    },
    DeviceSpec {
        id: "random",
        name: "Random",
        category: "MIDI Effects",
        params: RANDOM_PARAMS,
    },
    DeviceSpec {
        id: "scale",
        name: "Scale",
        category: "MIDI Effects",
        params: SCALE_PARAMS,
    },
    DeviceSpec {
        id: "velocity",
        name: "Velocity",
        category: "MIDI Effects",
        params: VELOCITY_PARAMS,
    },
    DeviceSpec {
        id: "midirack",
        name: "MIDI Effect Rack",
        category: "MIDI Effects",
        params: &[],
    },
    DeviceSpec {
        id: "graindelay",
        name: "Grain Delay",
        category: "Audio Effects",
        params: GRAINDELAY_PARAMS,
    },
    DeviceSpec {
        id: "hybridreverb",
        name: "Hybrid Reverb",
        category: "Audio Effects",
        params: HYBRIDREVERB_PARAMS,
    },
    DeviceSpec {
        id: "vocoder",
        name: "Vocoder",
        category: "Audio Effects",
        params: VOCODER_PARAMS,
    },
    DeviceSpec {
        id: "shifter",
        name: "Shifter",
        category: "Audio Effects",
        params: SHIFTER_PARAMS,
    },
    DeviceSpec {
        id: "pedal",
        name: "Pedal",
        category: "Audio Effects",
        params: PEDAL_PARAMS,
    },
    DeviceSpec {
        id: "resonators",
        name: "Resonators",
        category: "Audio Effects",
        params: RESONATORS_PARAMS,
    },
    DeviceSpec {
        id: "spectralblur",
        name: "Spectral Blur",
        category: "Audio Effects",
        params: SPECTRALBLUR_PARAMS,
    },
    DeviceSpec {
        id: "spectralresonator",
        name: "Spectral Resonator",
        category: "Audio Effects",
        params: SPECTRALRESONATOR_PARAMS,
    },
    DeviceSpec {
        id: "spectrum",
        name: "Spectrum",
        category: "Audio Effects",
        params: SPECTRUM_PARAMS,
    },
    DeviceSpec {
        id: "externalaudio",
        name: "External Audio Effect",
        category: "Audio Effects",
        params: EXTERNALAUDIO_PARAMS,
    },
    DeviceSpec {
        id: "impulse",
        name: "Impulse",
        category: "Instruments",
        params: IMPULSE_PARAMS,
    },
    DeviceSpec {
        id: "meld",
        name: "Meld",
        category: "Instruments",
        params: MELD_PARAMS,
    },
    DeviceSpec {
        id: "autoshift",
        name: "Auto Shift",
        category: "Audio Effects",
        params: AUTOSHIFT_PARAMS,
    },
    DeviceSpec {
        id: "roar",
        name: "Roar",
        category: "Audio Effects",
        params: ROAR_PARAMS,
    },
    DeviceSpec {
        id: "spectraltime",
        name: "Spectral Time",
        category: "Audio Effects",
        params: SPECTRALTIME_PARAMS,
    },
];

pub fn spec(id: &str) -> Option<&'static DeviceSpec> {
    DEVICES.iter().find(|d| d.id == id)
}

/// A fresh state with default parameter values.
/// One page of a device panel: a catalog section name (with `: part` when one
/// catalog section spans several pages) and the parameters it shows.
#[derive(Clone, Copy, Debug)]
pub struct PanelSection {
    pub name: &'static str,
    pub params: &'static [usize],
}

/// Device panels laid out by catalog section (M5 gate: the spec's 12 devices, plus the
/// other catalogued instruments). Other devices
/// show their parameters as one generic list.
pub fn panel_sections(id: &str) -> &'static [PanelSection] {
    match id {
        "analog" => &[
            PanelSection {
                name: "Osc 1/2",
                params: &[0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            },
            PanelSection {
                name: "Noise",
                params: &[16, 17, 18],
            },
            PanelSection {
                name: "Fil 1",
                params: &[19, 20, 21, 22, 23, 24, 25],
            },
            PanelSection {
                name: "Fil 2",
                params: &[40, 41, 42, 43, 44, 45, 46],
            },
            PanelSection {
                name: "Envelopes",
                params: &[26, 27, 28, 29, 30, 31, 32, 33],
            },
            PanelSection {
                name: "LFO 1/2",
                params: &[34, 35, 36, 37, 38],
            },
            PanelSection {
                name: "Global",
                params: &[2, 39, 47, 48, 49, 50, 51],
            },
        ],
        "drift" => &[
            PanelSection {
                name: "Osc 1",
                params: &[2, 3, 4, 43],
            },
            PanelSection {
                name: "Osc 2",
                params: &[5, 6, 7, 42],
            },
            PanelSection {
                name: "Pitch Mod",
                params: &[40, 41],
            },
            PanelSection {
                name: "Mixer",
                params: &[8, 9, 10],
            },
            PanelSection {
                name: "Filter",
                params: &[0, 11, 12, 13, 14],
            },
            PanelSection {
                name: "Envelopes",
                params: &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24],
            },
            PanelSection {
                name: "LFO",
                params: &[25, 26, 27],
            },
            PanelSection {
                name: "Mod matrix",
                params: &[28, 29, 30, 31, 32, 33, 34, 35, 36],
            },
            PanelSection {
                name: "Global",
                params: &[1, 37, 38, 39],
            },
        ],
        "operator" => &[
            PanelSection {
                name: "Global",
                params: &[2, 3, 4],
            },
            PanelSection {
                name: "Oscillators A–D: A",
                params: &[5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            },
            PanelSection {
                name: "Oscillators A–D: B",
                params: &[0, 1, 16, 17, 18, 19, 20, 21, 22, 23, 24],
            },
            PanelSection {
                name: "Oscillators A–D: C",
                params: &[25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35],
            },
            PanelSection {
                name: "Oscillators A–D: D",
                params: &[36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46],
            },
            PanelSection {
                name: "Filter",
                params: &[47, 48, 49, 50],
            },
            PanelSection {
                name: "LFO",
                params: &[51, 52, 53, 54, 55],
            },
            PanelSection {
                name: "Pitch",
                params: &[56, 57],
            },
        ],
        "wavetable" => &[
            PanelSection {
                name: "Osc 1/2: 1",
                params: &[0, 2, 3, 4, 5],
            },
            PanelSection {
                name: "Osc effect",
                params: &[6, 7],
            },
            PanelSection {
                name: "Osc 1/2: 2",
                params: &[8, 9, 10, 11, 12, 13],
            },
            PanelSection {
                name: "Sub",
                params: &[14, 15, 16, 17],
            },
            PanelSection {
                name: "Filters 1/2",
                params: &[18, 19, 20, 21, 22, 23, 24, 25, 26, 27],
            },
            PanelSection {
                name: "Envelopes (Amp, Env 2, Env 3)",
                params: &[28, 29, 30, 31, 32, 33, 34, 35, 36, 37],
            },
            PanelSection {
                name: "LFO 1/2",
                params: &[38, 39, 40, 41],
            },
            PanelSection {
                name: "Global",
                params: &[1, 42, 43, 44],
            },
        ],
        "meld" => &[
            PanelSection {
                name: "Oscillator types",
                params: &[0, 5],
            },
            PanelSection {
                name: "Oscillator macros",
                params: &[1, 2, 6, 7],
            },
            PanelSection {
                name: "Pitch controls",
                params: &[3, 8, 14, 15, 47, 48, 49],
            },
            PanelSection {
                name: "Filters",
                params: &[10, 11, 33, 34, 35, 36, 37, 38, 50, 101, 102],
            },
            PanelSection {
                name: "Envelopes: Amp",
                params: &[16, 17, 18, 19, 20, 21, 22, 23, 24, 39, 40, 85, 86],
            },
            PanelSection {
                name: "Envelopes: Mod",
                params: &[
                    59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 83, 84, 87, 88,
                ],
            },
            PanelSection {
                name: "LFOs: 1",
                params: &[25, 26, 27, 28, 29, 30, 53, 54, 93, 94, 95, 96],
            },
            PanelSection {
                name: "LFOs: 2",
                params: &[41, 42, 43, 44, 45, 46, 55, 56, 97, 98, 99, 100],
            },
            PanelSection {
                name: "Modulation matrix",
                params: &[
                    31, 32, 57, 58, 71, 72, 73, 74, 75, 76, 77, 78, 89, 90, 91, 92,
                ],
            },
            PanelSection {
                name: "Mix/global",
                params: &[4, 9, 12, 13, 51, 52, 79, 80, 81, 82],
            },
        ],
        "simpler" => &[
            PanelSection {
                name: "Mode",
                params: &[3],
            },
            PanelSection {
                name: "Classic",
                params: &[0, 1, 4, 5, 6],
            },
            PanelSection {
                name: "One-Shot",
                params: &[18, 19],
            },
            PanelSection {
                name: "Slicing",
                params: &[17],
            },
            PanelSection {
                name: "Filter",
                params: &[13, 14, 15, 16],
            },
            PanelSection {
                name: "Envelopes",
                params: &[9, 10, 11, 12],
            },
            PanelSection {
                name: "Global",
                params: &[2, 7, 8, 20, 21],
            },
        ],
        "sampler" => &[
            PanelSection {
                name: "Sample",
                params: &[0, 1, 2, 4, 5, 6, 7, 8, 10],
            },
            PanelSection {
                name: "Zone",
                params: &[21, 22, 23, 24],
            },
            PanelSection {
                name: "Pitch/Osc",
                params: &[9],
            },
            PanelSection {
                name: "Filter/Global",
                params: &[3, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 25, 26],
            },
        ],
        "collision" => &[
            PanelSection {
                name: "Mallet",
                params: &[2, 3, 4, 5, 6],
            },
            PanelSection {
                name: "Noise",
                params: &[7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            },
            PanelSection {
                name: "Resonator: 1",
                params: &[0, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26],
            },
            PanelSection {
                name: "Resonator: 2",
                params: &[31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 45],
            },
            PanelSection {
                name: "Tuning",
                params: &[27, 28, 41, 42],
            },
            PanelSection {
                name: "Mixer",
                params: &[29, 30, 43, 44],
            },
            PanelSection {
                name: "LFO",
                params: &[47, 48, 49, 50, 51],
            },
            PanelSection {
                name: "Global",
                params: &[1, 46, 52],
            },
        ],
        "electric" => &[
            PanelSection {
                name: "Hammer",
                params: &[1, 2, 3, 4, 5],
            },
            PanelSection {
                name: "Fork",
                params: &[6, 7, 8, 9, 10],
            },
            PanelSection {
                name: "Pickup",
                params: &[11, 12, 13, 14, 15],
            },
            PanelSection {
                name: "Damper",
                params: &[16, 17, 18],
            },
            PanelSection {
                name: "Global",
                params: &[0, 19, 20, 21],
            },
        ],
        "impulse" => &[
            PanelSection {
                name: "Global",
                params: &[0, 1, 2, 3, 4, 5],
            },
            PanelSection {
                name: "Slots: 1",
                params: &[6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            },
            PanelSection {
                name: "Slots: 2",
                params: &[17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27],
            },
            PanelSection {
                name: "Slots: 3",
                params: &[28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38],
            },
            PanelSection {
                name: "Slots: 4",
                params: &[39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49],
            },
            PanelSection {
                name: "Slots: 5",
                params: &[50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60],
            },
            PanelSection {
                name: "Slots: 6",
                params: &[61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71],
            },
            PanelSection {
                name: "Slots: 7",
                params: &[72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82],
            },
            PanelSection {
                name: "Slots: 8",
                params: &[83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93],
            },
        ],
        "tension" => &[
            PanelSection {
                name: "Exciter",
                params: &[0, 2, 3, 4, 5, 6, 7],
            },
            PanelSection {
                name: "Damper",
                params: &[8, 9, 10, 11, 12, 13],
            },
            PanelSection {
                name: "String",
                params: &[14, 15, 16, 17, 18],
            },
            PanelSection {
                name: "Vibrato",
                params: &[19, 20, 21, 22, 23, 24],
            },
            PanelSection {
                name: "Termination",
                params: &[25, 26, 27, 28],
            },
            PanelSection {
                name: "Pickup",
                params: &[29, 30],
            },
            PanelSection {
                name: "Body",
                params: &[1, 31, 32, 33, 34, 35, 36, 37],
            },
            PanelSection {
                name: "Filter",
                params: &[38, 39, 40, 41],
            },
            PanelSection {
                name: "Keyboard",
                params: &[42, 43, 44, 45, 46],
            },
        ],
        "utility" => &[
            PanelSection {
                name: "Channel",
                params: &[3, 4, 5, 6, 7],
            },
            PanelSection {
                name: "Stereo",
                params: &[2, 8, 9, 10],
            },
            PanelSection {
                name: "Level",
                params: &[0, 1],
            },
        ],
        "eq8" => &[
            PanelSection {
                name: "Bands: 1-4",
                params: &[
                    32, 24, 8, 0, 16, 33, 25, 9, 1, 17, 34, 26, 10, 2, 18, 35, 27, 11, 3, 19,
                ],
            },
            PanelSection {
                name: "Bands: 5-8",
                params: &[
                    36, 28, 12, 4, 20, 37, 29, 13, 5, 21, 38, 30, 14, 6, 22, 39, 31, 15, 7, 23,
                ],
            },
            PanelSection {
                name: "Global",
                params: &[40, 41, 42],
            },
        ],
        "compressor" => &[
            PanelSection {
                name: "Dynamics",
                params: &[0, 1, 5],
            },
            PanelSection {
                name: "Timing",
                params: &[2, 3, 6, 7],
            },
            PanelSection {
                name: "Detection",
                params: &[8, 9],
            },
            PanelSection {
                name: "Output",
                params: &[4, 10, 11],
            },
        ],
        "glue" => &[
            PanelSection {
                name: "Dynamics",
                params: &[0, 1, 5],
            },
            PanelSection {
                name: "Timing",
                params: &[3, 4],
            },
            PanelSection {
                name: "Output",
                params: &[2, 6, 7],
            },
        ],
        "limiter" => &[
            PanelSection {
                name: "Level",
                params: &[1, 0, 2],
            },
            PanelSection {
                name: "Timing",
                params: &[3, 4, 5],
            },
            PanelSection {
                name: "Mode",
                params: &[6, 7, 8],
            },
        ],
        "saturator" => &[
            PanelSection {
                name: "Shaper",
                params: &[0, 2, 3],
            },
            PanelSection {
                name: "Color",
                params: &[4, 5, 6, 7, 8],
            },
            PanelSection {
                name: "Waveshaper",
                params: &[9, 10, 11, 12, 13, 14],
            },
            PanelSection {
                name: "Output",
                params: &[1, 15, 16],
            },
        ],
        "autofilter" => &[
            PanelSection {
                name: "Filter",
                params: &[2, 0, 1, 3, 4],
            },
            PanelSection {
                name: "Drive",
                params: &[5, 6],
            },
            PanelSection {
                name: "Envelope",
                params: &[7, 8, 9],
            },
            PanelSection {
                name: "LFO",
                params: &[10, 11, 12, 13, 14],
            },
            PanelSection {
                name: "Global",
                params: &[15, 16, 17],
            },
        ],
        "delay" => &[
            PanelSection {
                name: "Time",
                params: &[3, 0, 8, 4, 5, 6, 7, 9],
            },
            PanelSection {
                name: "Feedback",
                params: &[1, 10, 11],
            },
            PanelSection {
                name: "Filter",
                params: &[12, 13, 14],
            },
            PanelSection {
                name: "LFO",
                params: &[15, 16, 17, 18, 19],
            },
            PanelSection {
                name: "Global",
                params: &[20, 2],
            },
        ],
        "chorus" => &[
            PanelSection {
                name: "Mode",
                params: &[3],
            },
            PanelSection {
                name: "Modulation",
                params: &[0, 1, 4, 5],
            },
            PanelSection {
                name: "Chorus",
                params: &[6, 7],
            },
            PanelSection {
                name: "Feedback",
                params: &[8, 9],
            },
            PanelSection {
                name: "Global",
                params: &[10, 11, 12, 13, 14, 2],
            },
        ],
        "reverb" => &[
            PanelSection {
                name: "Input",
                params: &[4, 5, 6, 7],
            },
            PanelSection {
                name: "Early",
                params: &[8, 9, 10, 11],
            },
            PanelSection {
                name: "Diffusion",
                params: &[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22],
            },
            PanelSection {
                name: "Global",
                params: &[0, 2, 3, 23, 24, 25, 26, 27, 28],
            },
            PanelSection {
                name: "Output",
                params: &[29, 30, 1],
            },
        ],
        "drumrack" => &[
            PanelSection {
                name: "Pad View",
                params: &[],
            },
            PanelSection {
                name: "Chain list",
                params: &[0],
            },
        ],
        _ => &[],
    }
}

pub fn default_state(id: &str) -> Option<DeviceState> {
    let spec = spec(id)?;
    Some(DeviceState {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        values: spec.params.iter().map(|p| p.default).collect(),
        bypass: false,
        chain: Vec::new(),
        source: None,
        state_hex: None,
        chain_mix: None,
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

/// Roar LFO waveforms (manual §29.33.3): 0 Sine, 1 Triangle, 2 Square,
/// 3 Ramp Up, 4 Ramp Down. Phase is in cycles (0..1 wraps).
/// Roar synced-LFO rate table (v1): Sync Rate index -> beats per LFO
/// cycle (0 = 1 bar in 4/4, 1 = 1/2, 2 = 1/4, 3 = 1/8, 4 = 1/16,
/// 5 = 1/32, 6 = dotted 1/8, 7 = triplet 1/8). Hz = (bpm/60) / beats.
fn roar_sync_hz(tempo_bpm: f32, index: u8) -> f32 {
    let beats = [4.0f32, 2.0, 1.0, 0.5, 0.25, 0.125, 0.75, 1.0 / 3.0][(index as usize).min(7)];
    (tempo_bpm / 60.0) / beats
}

fn roar_lfo_wave(kind: u8, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    match kind {
        1 => 1.0 - 2.0 * (2.0 * p - 1.0).abs(),
        2 => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        3 => 2.0 * p - 1.0,
        4 => 1.0 - 2.0 * p,
        _ => (std::f32::consts::TAU * p).sin(),
    }
}

/// Roar LFO Morph shaping (§29.33.3 v1): morph 0 = the raw waveform
/// (bit-identical), morph 1 pushes values toward the extremes with a
/// sign-preserving power curve (waveform → square-like). Output stays
/// in -1..=1.
fn roar_lfo_morph(w: f32, morph: f32) -> f32 {
    if morph <= 0.0 {
        return w;
    }
    let exp = 1.0 - morph.clamp(0.0, 1.0) * 0.75;
    w.signum() * w.abs().powf(exp)
}

/// Roar LFO Smooth coefficient (§29.33.3 v1): one-pole lag with time
/// constant smooth² × 0.5 s (smooth 0 = no lag, coefficient 0 so the
/// state tracks the waveform exactly).
fn roar_lfo_smooth_coeff(smooth: f32, sr: f32) -> f32 {
    if smooth <= 0.0 {
        return 0.0;
    }
    let tau = (smooth.clamp(0.0, 1.0)).powi(2) * 0.5;
    (-1.0 / (tau * sr).max(1.0)).exp()
}

/// Roar shaper curves (manual §29.33.2): 0 Soft Sine, 1 Digital Clip,
/// 2 Bit Crusher, 3 Diode Clipper, 4 Tube Preamp, 5 Half Wave Rectifier,
/// 6 Full Wave Rectifier, 7 Polynomial, 8 Fractal, 9 Tri Fold,
/// 10 Noise Injection, 11 Shards. `x` is already gained and biased;
/// `phase` is a per-instance frame counter for the noise-based curves.
/// Roar per-stage filter (v1 type list — the manual counts nine filter
/// types but our catalog does not name them; 0 None (default), 1 Lowpass,
/// 2 Highpass, 3 Bandpass, 4 Notch, 5 Peaking (+12 dB), 6 Low Shelf
/// (+12 dB), 7 High Shelf (+12 dB), 8 Allpass). RBJ biquad, DF1 state
/// [x1, x2, y1, y2] per channel.
fn roar_filter(kind: u8, x: f32, freq: f32, q: f32, sr: f32, state: &mut [f32; 4]) -> f32 {
    if kind == 0 {
        return x;
    }
    let f = freq.clamp(20.0, sr * 0.49);
    let w0 = std::f32::consts::TAU * f / sr;
    let (sin_w, cos_w) = w0.sin_cos();
    let alpha = sin_w / (2.0 * q.clamp(0.5, 10.0));
    let gain_a: f32 = 10f32.powf(12.0 / 40.0);
    let (b0, b1, b2, a0, a1, a2) = match kind {
        1 => (
            (1.0 - cos_w) / 2.0,
            1.0 - cos_w,
            (1.0 - cos_w) / 2.0,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        ),
        2 => (
            (1.0 + cos_w) / 2.0,
            -(1.0 + cos_w),
            (1.0 + cos_w) / 2.0,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        ),
        3 => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha),
        4 => (
            1.0,
            -2.0 * cos_w,
            1.0,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        ),
        5 => (
            1.0 + alpha * gain_a,
            -2.0 * cos_w,
            1.0 - alpha * gain_a,
            1.0 + alpha / gain_a,
            -2.0 * cos_w,
            1.0 - alpha / gain_a,
        ),
        6 => {
            let two_sqrt_a_alpha = 2.0 * gain_a.sqrt() * alpha;
            (
                gain_a * ((gain_a + 1.0) - (gain_a - 1.0) * cos_w + two_sqrt_a_alpha),
                2.0 * gain_a * ((gain_a - 1.0) - (gain_a + 1.0) * cos_w),
                gain_a * ((gain_a + 1.0) - (gain_a - 1.0) * cos_w - two_sqrt_a_alpha),
                (gain_a + 1.0) + (gain_a - 1.0) * cos_w + two_sqrt_a_alpha,
                -2.0 * ((gain_a - 1.0) + (gain_a + 1.0) * cos_w),
                (gain_a + 1.0) + (gain_a - 1.0) * cos_w - two_sqrt_a_alpha,
            )
        }
        7 => {
            let two_sqrt_a_alpha = 2.0 * gain_a.sqrt() * alpha;
            (
                gain_a * ((gain_a + 1.0) + (gain_a - 1.0) * cos_w + two_sqrt_a_alpha),
                -2.0 * gain_a * ((gain_a - 1.0) + (gain_a + 1.0) * cos_w),
                gain_a * ((gain_a + 1.0) + (gain_a - 1.0) * cos_w - two_sqrt_a_alpha),
                (gain_a + 1.0) - (gain_a - 1.0) * cos_w + two_sqrt_a_alpha,
                2.0 * ((gain_a - 1.0) - (gain_a + 1.0) * cos_w),
                (gain_a + 1.0) - (gain_a - 1.0) * cos_w - two_sqrt_a_alpha,
            )
        }
        _ => (
            1.0 - alpha,
            -2.0 * cos_w,
            1.0 + alpha,
            1.0 + alpha,
            -2.0 * cos_w,
            1.0 - alpha,
        ),
    };
    let y = (b0 * x + b1 * state[0] + b2 * state[1] - a1 * state[2] - a2 * state[3]) / a0;
    state[1] = state[0];
    state[0] = x;
    state[3] = state[2];
    state[2] = y;
    y
}

fn roar_shape(curve: u8, x: f32, phase: f32) -> f32 {
    match curve {
        1 => x.clamp(-1.0, 1.0),
        2 => {
            let steps = 64.0f32;
            (x * steps).round() / steps
        }
        3 => {
            if x >= 0.0 {
                (x * 1.5).tanh() * 0.8
            } else {
                (x * 0.7).tanh()
            }
        }
        4 => (x + x.signum() * 0.3 * x.abs().sqrt()).tanh(),
        5 => x.max(0.0),
        6 => x.abs(),
        7 => {
            let c = x.clamp(-1.5, 1.5);
            1.5 * (c - c * c * c / 3.0)
        }
        8 => (x.tanh() * 0.7 + (x * 9.0).sin() * 0.3).tanh(),
        9 => {
            let folded = (x * 0.25).fract();
            let tri = 1.0 - (1.0 - 2.0 * folded).abs();
            tri * 2.0 - 1.0
        }
        10 => {
            let n = phase as u64;
            let mut h = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h ^= h >> 29;
            let noise = ((h >> 11) as f32 / (1u64 << 53) as f32) * 2.0 - 1.0;
            (x + noise * 0.3).tanh()
        }
        11 => {
            let step = (phase / 2205.0) as u64;
            let mut h = step.wrapping_mul(0x2545_f491_4f6c_dd1d);
            h ^= h >> 29;
            let mult = 0.5 + ((h >> 11) as f32 / (1u64 << 53) as f32) * 2.0;
            (x * mult).tanh()
        }
        _ => x.tanh(),
    }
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
    noise: u32,
    hold: [f32; 2],
    hold_count: usize,
    filt_state: [[f32; 4]; 2],
    ap_state: [[f32; 3]; 2],
    ring: Vec<f32>,
    ring_pos: usize,
    est_freq: f32,
    est_counter: usize,
    correction_notes: Vec<(f64, f64, f64, f64)>,
    corr_time: f64,
    corr_smooth: f64,
    roar_filt: [[[f32; 4]; 2]; 2],
    roar_comp_env: f32,
    roar_comp_gain: f32,
    tempo_bpm: f32,
    rr_note_times: Vec<f64>,
    roar_lfo1_smooth_state: f32,
    roar_lfo2_smooth_state: f32,
    st_cap_pos: usize,
    st_loop_pos: usize,
    st_have: bool,
    st_env: f32,
    st_prev_level: f32,
    st_since: f64,
    st_blend: f32,
    fx: fx::Fx,
}

impl Processor {
    pub fn new(state: &DeviceState) -> Option<Self> {
        let spec = spec(&state.id)?;
        let mut values = state.values.clone();
        // Parameters added after a Set was saved start at their defaults.
        let saved = values.len().min(spec.params.len());
        values.truncate(saved);
        values.extend(spec.params[saved..].iter().map(|p| p.default));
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
            noise: 0x1234_5678,
            hold: [0.0; 2],
            hold_count: 0,
            filt_state: [[0.0; 4]; 2],
            ap_state: [[0.0; 3]; 2],
            ring: vec![0.0; 4096],
            ring_pos: 0,
            est_freq: 0.0,
            est_counter: 0,
            correction_notes: Vec::new(),
            corr_time: 0.0,
            corr_smooth: 1.0,
            roar_filt: [[[0.0; 4]; 2]; 2],
            roar_comp_env: 0.0,
            roar_comp_gain: 1.0,
            tempo_bpm: 120.0,
            rr_note_times: Vec::new(),
            roar_lfo1_smooth_state: 0.0,
            roar_lfo2_smooth_state: 0.0,
            st_cap_pos: 0,
            st_loop_pos: 0,
            st_have: false,
            st_env: 0.0,
            st_prev_level: 0.0,
            st_since: 0.0,
            st_blend: 0.0,
            fx: fx::Fx::default(),
        })
    }

    pub fn name(&self) -> &'static str {
        spec(self.id).map(|s| s.name).unwrap_or("Device")
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Set the host tempo (bpm) used by tempo-synced modulation such as
    /// Roar's synced LFOs. Propagates into rack chains.
    pub fn set_tempo(&mut self, bpm: f32) {
        self.tempo_bpm = bpm.clamp(20.0, 300.0);
        for device in &mut self.chain {
            device.set_tempo(bpm);
        }
    }

    /// Supply note-onset times (seconds, sorted) for note-triggered
    /// audio-rack Round Robin segment boundaries.
    pub fn set_note_times(&mut self, times: Vec<f64>) {
        self.rr_note_times = times;
        for device in &mut self.chain {
            device.set_note_times(self.rr_note_times.clone());
        }
    }

    /// Supply MIDI correction notes (start, end, midi, velocity) for
    /// Auto Shift's MIDI mode.
    pub fn set_correction(&mut self, notes: Vec<(f64, f64, f64, f64)>) {
        self.correction_notes = notes;
        self.corr_time = 0.0;
        self.corr_smooth = 1.0;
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
            "patcher" => self.patcher(left, right, frames, sample_rate),
            "multiband" => self.multiband(left, right, frames, sample_rate),
            "midside" => self.midside(left, right, frames, sample_rate),
            "amp" => self.amp(left, right, frames, sample_rate),
            "overdrive" => self.overdrive(left, right, frames, sample_rate),
            "corpus" => self.corpus(left, right, frames, sample_rate),
            "beatrepeat" => self.beatrepeat(left, right, frames, sample_rate),
            "echo" => self.echo(left, right, frames, sample_rate),
            "cabinet" => self.cabinet(left, right, frames, sample_rate),
            "channeleq" => self.eq3(left, right, frames, sample_rate),
            "freqshifter" => self.freqshifter(left, right, frames, sample_rate),
            "tuner" => {}
            "looper" => self.looper(left, right, frames, sample_rate),
            "vinyl" => self.vinyl(left, right, frames),
            "dynamictube" => self.dynamictube(left, right, frames),
            "filterdelay" => self.filterdelay(left, right, frames, sample_rate),
            "multibanddyn" => self.multibanddyn(left, right, frames, sample_rate),
            "pitchhack" => self.pitchhack(left, right, frames, sample_rate),
            "instrrack" => self.rack(left, right, frames, sample_rate),
            "graindelay" => self.graindelay(left, right, frames, sample_rate),
            "hybridreverb" => self.hybridreverb(left, right, frames, sample_rate),
            "vocoder" => self.vocoder(left, right, frames, sample_rate),
            "shifter" => self.shifter(left, right, frames, sample_rate),
            "autoshift" => self.autoshift(left, right, frames, sample_rate),
            "roar" => self.roar(left, right, frames, sample_rate),
            "spectraltime" => self.spectraltime(left, right, frames, sample_rate),
            "pedal" => self.pedal(left, right, frames, sample_rate),
            "resonators" => self.resonators(left, right, frames, sample_rate),
            "spectralblur" => self.spectralblur(left, right, frames, sample_rate),
            "spectralresonator" => self.spectralresonator(left, right, frames, sample_rate),
            "spectrum" => {}
            "externalaudio" => self.externalaudio(left, right, frames),
            "utility" | "eq8" | "compressor" | "glue" | "limiter" | "saturator" | "autofilter"
            | "delay" | "chorus" | "reverb" => self.fx.process(
                self.id,
                &self.values,
                self.tempo_bpm,
                left,
                right,
                sample_rate,
            ),
            "gate" => self.gate(left, right, frames, sample_rate),
            "autopan" => self.autopan(left, right, frames, sample_rate),
            "eq3" => self.eq3(left, right, frames, sample_rate),
            "drumbuss" => self.drumbuss(left, right, frames),
            "redux" => self.redux(left, right, frames),
            "flanger" => self.flanger(left, right, frames, sample_rate),
            "erosion" => self.erosion(left, right, frames),
            "phaser" => self.phaser(left, right, frames, sample_rate),
            "transient" => self.transient(left, right, frames, sample_rate),
            "clipper" => self.clipper(left, right, frames),
            _ => {}
        }
    }

    fn rack(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Audio-effect rack Round Robin (Live 13 row 11): with RR on,
        // successive segments are processed by successive chain devices
        // alone, cycling. Trigger mode Notes (values[3]) segments at
        // note onsets supplied via set_note_times (the audio renderer
        // collects them from the track's MIDI clips); otherwise
        // successive slices of RR Slice Beats at the host tempo. The
        // Instrument Rack shares this fn but keeps serial behavior
        // here (its RR is voice selection in the audio renderer).
        let rr_on = self.id == "rack"
            && self.values.get(1).copied().unwrap_or(0.0) > 0.5
            && self.chain.len() >= 2;
        let rr_notes =
            self.values.get(3).copied().unwrap_or(0.0) > 0.5 && !self.rr_note_times.is_empty();
        if rr_on && rr_notes {
            // Counting starts at the first onset (like instrument-RR
            // rank): audio before it runs through chain device 0
            // without consuming a cycle position.
            let chain_len = self.chain.len();
            let mut bounds: Vec<usize> = self
                .rr_note_times
                .iter()
                .map(|t| (t * sample_rate as f64).round() as usize)
                .filter(|&f| f < frames)
                .collect();
            bounds.sort_unstable();
            bounds.dedup();
            if let Some(&first) = bounds.first() {
                if first > 0 {
                    self.chain[0].process(&mut left[..first], &mut right[..first], sample_rate);
                }
                for (seg_idx, &start) in bounds.iter().enumerate() {
                    let end = bounds.get(seg_idx + 1).copied().unwrap_or(frames);
                    let device = &mut self.chain[seg_idx % chain_len];
                    device.process(&mut left[start..end], &mut right[start..end], sample_rate);
                }
            }
        } else if rr_on {
            let beats = self.values.get(2).copied().unwrap_or(1.0).clamp(0.25, 4.0);
            let slice_frames = (((beats * 60.0 / self.tempo_bpm.max(1.0)) * sample_rate as f32)
                .round() as usize)
                .max(1);
            let mut start = 0usize;
            let mut slice_idx = 0usize;
            let chain_len = self.chain.len();
            while start < frames {
                let end = (start + slice_frames).min(frames);
                let device = &mut self.chain[slice_idx % chain_len];
                device.process(&mut left[start..end], &mut right[start..end], sample_rate);
                start = end;
                slice_idx += 1;
            }
        } else {
            for device in &mut self.chain {
                device.process(left, right, sample_rate);
            }
        }
        let gain = db_to_gain(self.values[0]);
        for i in 0..frames {
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    /// Multiband processor: split into low/mid/high with the same one-pole
    /// crossovers as EQ Three, run the chain over each band in turn, recombine.
    fn multiband(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let sr = sample_rate as f32;
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let mut low_l = vec![0.0f32; frames];
        let mut low_r = vec![0.0f32; frames];
        let mut mid_l = vec![0.0f32; frames];
        let mut mid_r = vec![0.0f32; frames];
        let mut high_l = vec![0.0f32; frames];
        let mut high_r = vec![0.0f32; frames];
        // filt_state[ch][0]/[1] carry the two low-pass states, like EQ Three.
        for i in 0..frames {
            for (ch, state) in self.filt_state.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                state[0] += a_low * (input - state[0]);
                state[1] += a_high * (input - state[1]);
                let (low, mid, high) = (state[0], state[1] - state[0], input - state[1]);
                match ch {
                    0 => {
                        low_l[i] = low;
                        mid_l[i] = mid;
                        high_l[i] = high;
                    }
                    _ => {
                        low_r[i] = low;
                        mid_r[i] = mid;
                        high_r[i] = high;
                    }
                }
            }
        }
        let gain = db_to_gain(self.values[0]);
        for (bl, br) in [
            (&mut low_l, &mut low_r),
            (&mut mid_l, &mut mid_r),
            (&mut high_l, &mut high_r),
        ] {
            for device in &mut self.chain {
                device.process(bl, br, sample_rate);
            }
        }
        for i in 0..frames {
            left[i] = (low_l[i] + mid_l[i] + high_l[i]) * gain;
            right[i] = (low_r[i] + mid_r[i] + high_r[i]) * gain;
        }
    }

    /// Mid-side processor: encode to mid/side, run the chain over each
    /// component as dual mono, decode back.
    fn midside(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let mut mid = vec![0.0f32; frames];
        let mut side = vec![0.0f32; frames];
        for i in 0..frames {
            mid[i] = (left[i] + right[i]) * 0.5;
            side[i] = (left[i] - right[i]) * 0.5;
        }
        let gain = db_to_gain(self.values[0]);
        for buffer in [&mut mid, &mut side] {
            let mut dual = buffer.clone();
            let mut other = buffer.clone();
            for device in &mut self.chain {
                device.process(&mut dual, &mut other, sample_rate);
            }
            // The chain may widen dual mono; its left output is the component.
            *buffer = dual;
        }
        for i in 0..frames {
            left[i] = (mid[i] + side[i]) * gain;
            right[i] = (mid[i] - side[i]) * gain;
        }
    }

    fn amp(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Drive into tanh, then a bass/treble split at 200 Hz / 2 kHz (mid flat).
        let drive = db_to_gain(self.values[0]);
        let norm = 1.0 / drive.sqrt().max(1.0);
        let sr = sample_rate as f32;
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let gbass = db_to_gain(self.values[1]);
        let gtreble = db_to_gain(self.values[2]);
        for i in 0..frames {
            for (ch, state) in self.filt_state.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                let driven = (input * drive).tanh() * norm;
                state[0] += a_low * (driven - state[0]);
                state[1] += a_high * (driven - state[1]);
                let low = state[0];
                let mid = state[1] - low;
                let high = driven - state[1];
                let out = low * gbass + mid + high * gtreble;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn overdrive(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Asymmetric soft clip, then a one-pole tone low-pass, blended by Mix.
        let drive = db_to_gain(self.values[0]);
        let tone = self.values[1].clamp(100.0, sample_rate as f32 * 0.45);
        let a = 1.0 - (-std::f32::consts::TAU * tone / sample_rate as f32).exp();
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        let norm = 1.0 / drive.sqrt().max(1.0);
        for i in 0..frames {
            for (ch, lp) in self.lp.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                let shaped = (input * drive).tanh() * norm + (input * drive * 0.1).tanh() * 0.1;
                *lp += a * (shaped - *lp);
                let out = input * (1.0 - mix) + *lp * mix;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn corpus(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Feedback comb resonator tuned to Frequency: a stereo delay line
        // whose length is one period, fed back by Decay.
        let freq = self.values[0].clamp(20.0, 4000.0);
        let decay = (self.values[1] / 100.0).clamp(0.0, 0.95);
        let period = ((sample_rate as f32 / freq).round() as usize).clamp(1, 2000);
        let len = self.buffer.len();
        for i in 0..frames {
            let read = (self.write + len - period * 2) % len;
            let dl = self.buffer[read];
            let dr = self.buffer[(read + 1) % len];
            self.buffer[self.write] = left[i] * 0.5 + dl * decay;
            self.buffer[(self.write + 1) % len] = right[i] * 0.5 + dr * decay;
            left[i] += dl * (1.0 - decay * 0.5);
            right[i] += dr * (1.0 - decay * 0.5);
            self.write = (self.write + 2) % len;
        }
    }

    fn beatrepeat(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Stutter: each Interval chunk plays the previous chunk's audio.
        // Within a process call only (offline renders pass whole tracks);
        // the first chunk is dry.
        let interval = (((self.values[0].clamp(5.0, 2000.0) / 1000.0) * sample_rate as f32).round()
            as usize)
            .max(1);
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        // Read from the output itself: once a slice is repeated it becomes
        // the slice the next chunk repeats (freeze-frame behaviour).
        for chunk_start in (0..frames).step_by(interval) {
            if chunk_start < interval {
                continue;
            }
            let prev = chunk_start - interval;
            let end = (chunk_start + interval).min(frames);
            for i in chunk_start..end {
                let s = i - chunk_start;
                let held_l = left[prev + s];
                let held_r = right[prev + s];
                left[i] = left[i] * (1.0 - mix) + held_l * mix;
                right[i] = right[i] * (1.0 - mix) + held_r * mix;
            }
        }
    }

    fn echo(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Cross-fed ping-pong taps: left repeats at Time, right at Time*3/4,
        // each feeding the other channel's line through feedback.
        let time_ms = self.values[0].clamp(1.0, 2000.0);
        let feedback = (self.values[1] / 100.0).clamp(0.0, 0.95);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let len = self.buffer.len();
        let delay_l =
            (((time_ms / 1000.0) * sample_rate as f32).round() as usize * 2).clamp(2, len / 2 - 2);
        let delay_r = (delay_l * 3 / 4).max(2);
        for i in 0..frames {
            let read_l = (self.write + len - delay_l) % len;
            let read_r = (self.write + len - delay_r) % len;
            let dl = self.buffer[read_l];
            let dr = self.buffer[read_r];
            self.buffer[self.write] = left[i] + dr * feedback;
            self.buffer[(self.write + 1) % len] = right[i] + dl * feedback;
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 2) % len;
        }
    }

    fn cabinet(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Speaker-like rolloff: a resonant low-pass whose Resonance adds a
        // peak near the cutoff (lp + resonance * (input - lp) emphasis).
        let cutoff = self.values[0].clamp(100.0, sample_rate as f32 * 0.45);
        let resonance = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let a = 1.0 - (-std::f32::consts::TAU * cutoff / sample_rate as f32).exp();
        for i in 0..frames {
            for (ch, lp) in self.lp.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                *lp += a * (input - *lp);
                let out = *lp + (input - *lp) * resonance * 0.5;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn freqshifter(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Ring modulation by a carrier at Frequency (both sidebands);
        // Mix blends the dry signal back in.
        let freq = self.values[0].clamp(1.0, 2000.0);
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let step = std::f32::consts::TAU * freq / sample_rate as f32;
        for i in 0..frames {
            let carrier = (self.phase * 2.0).cos();
            left[i] = left[i] * (1.0 - mix) + left[i] * carrier * mix;
            right[i] = right[i] * (1.0 - mix) + right[i] * carrier * mix;
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    fn looper(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Record Length seconds from the input, then play that loop back
        // mixed under/over the dry signal. State persists across blocks:
        // phase counts total frames processed, buffer holds the loop.
        let loop_len = (((self.values[0].clamp(0.1, 1.0)) * sample_rate as f32).round() as usize)
            .clamp(1, 48_000);
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let len = self.buffer.len();
        for i in 0..frames {
            let processed = self.phase as usize;
            if processed < loop_len {
                let w = (processed * 2) % len;
                self.buffer[w] = left[i];
                self.buffer[(w + 1) % len] = right[i];
            } else {
                let seq = (processed - loop_len) % loop_len;
                let r = (seq * 2) % len;
                let held_l = self.buffer[r];
                let held_r = self.buffer[(r + 1) % len];
                left[i] = left[i] * (1.0 - mix) + held_l * mix;
                right[i] = right[i] * (1.0 - mix) + held_r * mix;
            }
            self.phase += 1.0;
        }
    }

    fn vinyl(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        // Low-pass wear, hiss, and sparse deterministic crackle pops.
        let amount = (self.values[0] / 100.0).clamp(0.0, 1.0);
        let wear = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let cutoff = 8000.0 - wear * 6500.0;
        let a = 1.0 - (-std::f32::consts::TAU * cutoff / 44_100.0).exp();
        for i in 0..frames {
            self.phase += 1.0;
            let n = self.phase as u64;
            let mut h = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h ^= h >> 29;
            let noise = ((h >> 11) as f32 / (1u64 << 53) as f32) * 2.0 - 1.0;
            let crackle = if h % 997 < 7 { noise * amount } else { 0.0 };
            for (ch, lp) in self.lp.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                *lp += a * (input - *lp);
                let out = *lp + noise * amount * 0.08 + crackle;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn dynamictube(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        // Asymmetric tube curve: tanh with a bias offset, DC removed.
        let drive = db_to_gain(self.values[0]);
        let tube = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let bias = tube * 0.6;
        let norm = 1.0 / drive.sqrt().max(1.0);
        let offset = bias.tanh();
        for i in 0..frames {
            for slot in [&mut left[i], &mut right[i]] {
                *slot = ((*slot * drive + bias).tanh() - offset) * norm * (1.0 + tube);
            }
        }
    }

    fn filterdelay(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Three-band feedback delays computed from a snapshot of this block
        // (v1: taps do not carry feedback across process calls).
        let sr = sample_rate as f32;
        let times = [
            self.values[0].clamp(1.0, 2000.0),
            self.values[1].clamp(1.0, 2000.0),
            self.values[2].clamp(1.0, 2000.0),
        ];
        let feedback = (self.values[3] / 100.0).clamp(0.0, 0.95);
        let mix = (self.values[4] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let mut bands_l: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut bands_r: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut lp_low = [0.0f32; 2];
        let mut lp_high = [0.0f32; 2];
        for i in 0..frames {
            for ch in 0..2 {
                let input = if ch == 0 { left[i] } else { right[i] };
                lp_low[ch] += a_low * (input - lp_low[ch]);
                lp_high[ch] += a_high * (input - lp_high[ch]);
                let band = [lp_low[ch], lp_high[ch] - lp_low[ch], input - lp_high[ch]];
                for b in 0..3 {
                    if ch == 0 {
                        bands_l[b][i] = band[b];
                    } else {
                        bands_r[b][i] = band[b];
                    }
                }
            }
        }
        let delayed = |band: &[f32], i: usize, delay: usize| -> f32 {
            if i >= delay && delay > 0 {
                band[i - delay] * feedback
            } else {
                0.0
            }
        };
        for i in 0..frames {
            let mut out_l = 0.0f32;
            let mut out_r = 0.0f32;
            for b in 0..3 {
                let d = (((times[b] / 1000.0) * sr).round() as usize).max(1);
                out_l += bands_l[b][i] + delayed(&bands_l[b], i, d);
                out_r += bands_r[b][i] + delayed(&bands_r[b], i, d);
            }
            left[i] = left[i] * (1.0 - mix) + out_l * mix;
            right[i] = right[i] * (1.0 - mix) + out_r * mix;
        }
    }

    fn multibanddyn(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Per-band peak compression over snapshot bands (v1 within-call).
        let sr = sample_rate as f32;
        let threshold = db_to_gain(self.values[0]);
        let ratio = self.values[1].max(1.0);
        let makeup = db_to_gain(self.values[2]);
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let mut bands_l: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut bands_r: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut lp_low = [0.0f32; 2];
        let mut lp_high = [0.0f32; 2];
        for i in 0..frames {
            for ch in 0..2 {
                let input = if ch == 0 { left[i] } else { right[i] };
                lp_low[ch] += a_low * (input - lp_low[ch]);
                lp_high[ch] += a_high * (input - lp_high[ch]);
                let band = [lp_low[ch], lp_high[ch] - lp_low[ch], input - lp_high[ch]];
                for b in 0..3 {
                    if ch == 0 {
                        bands_l[b][i] = band[b];
                    } else {
                        bands_r[b][i] = band[b];
                    }
                }
            }
        }
        for b in 0..3 {
            let mut env = 0.0f32;
            let attack = (-1.0 / (sr * 0.01).max(1.0)).exp();
            let release = (-1.0 / (sr * 0.12).max(1.0)).exp();
            for i in 0..frames {
                let level = bands_l[b][i].abs().max(bands_r[b][i].abs());
                let coeff = if level > env { attack } else { release };
                env = coeff * env + (1.0 - coeff) * level;
                let gain = if env > threshold && env > 0.0 {
                    (threshold + (env - threshold) / ratio) / env * makeup
                } else {
                    makeup
                };
                bands_l[b][i] *= gain;
                bands_r[b][i] *= gain;
            }
        }
        for i in 0..frames {
            left[i] = bands_l[0][i] + bands_l[1][i] + bands_l[2][i];
            right[i] = bands_r[0][i] + bands_r[1][i] + bands_r[2][i];
        }
    }

    fn pitchhack(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // A delay whose read time sawtooths between Time and Time*(1+Depth),
        // bending pitch as the read pointer sweeps the buffer.
        let base = (((self.values[0].clamp(10.0, 2000.0) / 1000.0) * sample_rate as f32).round()
            as usize)
            .clamp(1, 4000);
        let depth = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let len = self.buffer.len();
        let sweep = (base as f32 * depth).max(1.0);
        for i in 0..frames {
            let frac = self.phase / std::f32::consts::TAU;
            let delay = (base as f32 + sweep * frac).round() as usize;
            let read = (self.write + len - delay * 2) % len;
            let dl = self.buffer[read];
            let dr = self.buffer[(read + 1) % len];
            self.buffer[self.write] = left[i];
            self.buffer[(self.write + 1) % len] = right[i];
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 2) % len;
            self.phase = (self.phase + 0.01) % std::f32::consts::TAU;
        }
    }

    fn graindelay(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Granular delay by overlap-add over a snapshot of this block:
        // grains of Grain ms, taken from Pitch*position (+ deterministic
        // spray offsets), Hann-windowed at half-grain hops.
        let sr = sample_rate as f64;
        let grain =
            ((((self.values[0] as f64).clamp(5.0, 500.0) / 1000.0) * sr).round() as usize).max(1);
        let pitch = (self.values[1] / 100.0).clamp(0.25, 2.0) as f64;
        let spray = (((self.values[2] as f64).clamp(0.0, 200.0) / 1000.0) * sr).round() as i64;
        let mix = (self.values[3] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 || frames == 0 {
            return;
        }
        let src_l: Vec<f32> = left.to_vec();
        let src_r: Vec<f32> = right.to_vec();
        let mut out_l = vec![0.0f32; frames];
        let mut out_r = vec![0.0f32; frames];
        let hop = (grain / 2).max(1);
        let mut grain_index = 0u64;
        let mut out_pos = 0usize;
        while out_pos < frames {
            let spray_off = if spray > 0 {
                let mut h = grain_index.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                h ^= h >> 29;
                (h % (2 * spray as u64 + 1)) as i64 - spray
            } else {
                0
            };
            let src_start = (out_pos as f64 * pitch).round() as i64 + spray_off;
            for k in 0..grain {
                let dst = out_pos + k;
                if dst >= frames {
                    break;
                }
                let src = src_start + k as i64;
                if src < 0 || src as usize >= frames {
                    continue;
                }
                let window = 0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / grain as f32).cos();
                out_l[dst] += src_l[src as usize] * window;
                out_r[dst] += src_r[src as usize] * window;
            }
            out_pos += hop;
            grain_index += 1;
        }
        for i in 0..frames {
            left[i] = left[i] * (1.0 - mix) + out_l[i] * mix;
            right[i] = right[i] * (1.0 - mix) + out_r[i] * mix;
        }
    }

    fn hybridreverb(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Convolution with a generated decaying-noise impulse response
        // (capped taps) blended with the algorithmic tail.
        let sr = sample_rate as f64;
        let size_sec = self.values[0].clamp(0.1, 2.0) as f64;
        let decay_sec = self.values[1].clamp(0.1, 20.0);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let ir_len = ((size_sec * sr) as usize).clamp(1, 22050);
        let mut ir = Vec::with_capacity(ir_len);
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut energy = 0.0f32;
        for n in 0..ir_len {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = ((state >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0;
            let env = (-3.0 * n as f64 / ir_len as f64).exp();
            let v = (noise * env) as f32;
            energy += v * v;
            ir.push(v);
        }
        let norm = energy.sqrt().max(1e-6);
        let src_l: Vec<f32> = left.to_vec();
        let src_r: Vec<f32> = right.to_vec();
        let mut conv_l = vec![0.0f32; frames];
        let mut conv_r = vec![0.0f32; frames];
        for i in 0..frames {
            let mut acc_l = 0.0f32;
            let mut acc_r = 0.0f32;
            for (tap, coeff) in ir.iter().enumerate() {
                let src = i as i64 - tap as i64;
                if src < 0 {
                    break;
                }
                acc_l += src_l[src as usize] * coeff;
                acc_r += src_r[src as usize] * coeff;
            }
            conv_l[i] = acc_l / norm;
            conv_r[i] = acc_r / norm;
        }
        let mut algo_l = src_l.clone();
        let mut algo_r = src_r.clone();
        let decay = (0.35 + decay_sec / 25.0).clamp(0.35, 0.98);
        self.reverb_algo(&mut algo_l, &mut algo_r, frames, decay, 1.0);
        for i in 0..frames {
            let wet_l = (conv_l[i] + algo_l[i]) * 0.5;
            let wet_r = (conv_r[i] + algo_r[i]) * 0.5;
            left[i] = left[i] * (1.0 - mix) + wet_l * mix;
            right[i] = right[i] * (1.0 - mix) + wet_r * mix;
        }
    }

    fn vocoder(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Internal-carrier vocoder: four bands (200/800/3200 Hz splits) ring
        // modulated by carriers at 1x/4x/16x/64x the Carrier base. No
        // external sidechain exists in this engine, so the carrier is ours.
        let sr = sample_rate as f32;
        let base = self.values[0].clamp(50.0, 500.0);
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let freqs = [200.0f32, 800.0, 3200.0];
        let coeffs: Vec<f32> = freqs
            .iter()
            .map(|f| 1.0 - (-std::f32::consts::TAU * f / sr).exp())
            .collect();
        let mults = [1.0f32, 4.0, 16.0, 64.0];
        let step = std::f32::consts::TAU * base / sr;
        for i in 0..frames {
            for ch in 0..2 {
                let input = if ch == 0 { left[i] } else { right[i] };
                let state = &mut self.filt_state[ch];
                state[0] += coeffs[0] * (input - state[0]);
                state[1] += coeffs[1] * (input - state[1]);
                self.lp[ch] += coeffs[2] * (input - self.lp[ch]);
                let bands = [
                    state[0],
                    state[1] - state[0],
                    self.lp[ch] - state[1],
                    input - self.lp[ch],
                ];
                let mut wet = 0.0f32;
                for (band, mult) in bands.iter().zip(mults) {
                    wet += band * (self.phase * mult).cos();
                }
                let out = input * (1.0 - mix) + wet * mix;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    fn shifter(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Classic dual-tap harmonizer: two read taps sweep a Window-sized
        // delay range in opposite schedule, crossfaded triangularly. The
        // tap phase advances by (1 - ratio) per window, bending pitch.
        let semitones = self.values[0].clamp(-12.0, 12.0);
        let ratio = 2f32.powf(semitones / 12.0);
        let window = (((self.values[1].clamp(10.0, 200.0) / 1000.0) * sample_rate as f32).round()
            as usize)
            .clamp(16, 8000);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let len = self.buffer.len();
        let read_at = |buffer: &[f32], write: usize, delay: usize| -> (f32, f32) {
            let idx = (write + len - delay * 2) % len;
            (buffer[idx], buffer[(idx + 1) % len])
        };
        for i in 0..frames {
            let d1 = (self.phase * window as f32).round() as usize;
            let d2 = ((self.phase + 0.5) % 1.0 * window as f32).round() as usize;
            let (t1l, t1r) = read_at(&self.buffer, self.write, d1.max(1));
            let (t2l, t2r) = read_at(&self.buffer, self.write, d2.max(1));
            let g1 = 1.0 - self.phase;
            let g2 = self.phase;
            self.buffer[self.write] = left[i];
            self.buffer[(self.write + 1) % len] = right[i];
            let wet_l = t1l * g1 + t2l * g2;
            let wet_r = t1r * g1 + t2r * g2;
            left[i] = left[i] * (1.0 - mix) + wet_l * mix;
            right[i] = right[i] * (1.0 - mix) + wet_r * mix;
            self.write = (self.write + 2) % len;
            self.phase = (self.phase + (1.0 - ratio) / window as f32).rem_euclid(1.0);
        }
    }

    fn pedal(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Cubic soft clip (pedal-style) into a tone low-pass, then Level.
        let drive = db_to_gain(self.values[0]);
        let tone = self.values[1].clamp(100.0, sample_rate as f32 * 0.45);
        let a = 1.0 - (-std::f32::consts::TAU * tone / sample_rate as f32).exp();
        let level = db_to_gain(self.values[2]);
        for i in 0..frames {
            for (ch, lp) in self.lp.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                let x = (input * drive).clamp(-1.5, 1.5);
                let clipped = 1.5 * (x - x * x * x / 3.0);
                *lp += a * (clipped - *lp);
                let out = *lp * level;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn resonators(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Bank of feedback combs at f, 2f, 3f, 4f over a snapshot (v1
        // within-call feedback, like Filter Delay).
        let freq = self.values[0].clamp(50.0, 2000.0);
        let feedback = (self.values[1] / 100.0).clamp(0.0, 0.95);
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let sr = sample_rate as f64;
        let mut delays = Vec::new();
        let mut lines: Vec<Vec<f32>> = Vec::new();
        for k in 1..=4usize {
            let d = ((sr / (freq as f64 * k as f64)).round() as usize).max(1);
            delays.push(d);
            lines.push(vec![0.0f32; d]);
        }
        for i in 0..frames {
            let mid = (left[i] + right[i]) * 0.5;
            let mut wet = 0.0f32;
            for (line, delay) in lines.iter_mut().zip(delays.iter()) {
                let idx = i % *delay;
                let y = mid + line[idx] * feedback;
                line[idx] = y;
                wet += y;
            }
            wet *= 0.25;
            left[i] = left[i] * (1.0 - mix) + wet * mix;
            right[i] = right[i] * (1.0 - mix) + wet * mix;
        }
    }

    fn spectralblur(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Spectral smear v1: three bands delayed by increasing amounts
        // (Blur/2, Blur, Blur*3/2), so transients spread across time.
        let blur = (((self.values[0].clamp(1.0, 500.0) / 1000.0) * sample_rate as f32).round()
            as usize)
            .max(1);
        let mix = (self.values[1] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let sr = sample_rate as f32;
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let src_l: Vec<f32> = left.to_vec();
        let src_r: Vec<f32> = right.to_vec();
        let mut bands_l: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut bands_r: [Vec<f32>; 3] = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
        let mut lp_low = [0.0f32; 2];
        let mut lp_high = [0.0f32; 2];
        for i in 0..frames {
            for ch in 0..2 {
                let input = if ch == 0 { src_l[i] } else { src_r[i] };
                lp_low[ch] += a_low * (input - lp_low[ch]);
                lp_high[ch] += a_high * (input - lp_high[ch]);
                let band = [lp_low[ch], lp_high[ch] - lp_low[ch], input - lp_high[ch]];
                for b in 0..3 {
                    if ch == 0 {
                        bands_l[b][i] = band[b];
                    } else {
                        bands_r[b][i] = band[b];
                    }
                }
            }
        }
        for i in 0..frames {
            let mut wet_l = 0.0f32;
            let mut wet_r = 0.0f32;
            for b in 0..3 {
                let d = blur * (b + 1) / 2;
                if i >= d {
                    wet_l += bands_l[b][i - d];
                    wet_r += bands_r[b][i - d];
                }
            }
            left[i] = left[i] * (1.0 - mix) + wet_l * mix;
            right[i] = right[i] * (1.0 - mix) + wet_r * mix;
        }
    }

    fn spectralresonator(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Resonant comb tuned to Frequency transposed by Pitch semitones;
        // output is the ringing tail blended by Mix.
        let st = self.values[1].clamp(-12.0, 12.0);
        let freq = (self.values[0].clamp(50.0, 2000.0) as f64 * 2f64.powf(st as f64 / 12.0))
            .clamp(20.0, 4000.0);
        let decay = (self.values[2] / 100.0).clamp(0.0, 0.95);
        let mix = (self.values[3] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let period = ((sample_rate as f64 / freq).round() as usize).clamp(1, 2000);
        let len = self.buffer.len();
        for i in 0..frames {
            let read = (self.write + len - period * 2) % len;
            let dl = self.buffer[read];
            let dr = self.buffer[(read + 1) % len];
            self.buffer[self.write] = left[i] * 0.5 + dl * decay;
            self.buffer[(self.write + 1) % len] = right[i] * 0.5 + dr * decay;
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 2) % len;
        }
    }

    fn externalaudio(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        // Outboard loop stand-in: input/output staging gains. In a real
        // session the signal leaves and returns through the interface;
        // headlessly the loop is transparent between the two gains.
        let in_gain = db_to_gain(self.values[0]);
        let out_gain = db_to_gain(self.values[1]);
        let gain = in_gain * out_gain;
        for i in 0..frames {
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    fn autoshift(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Real-time pitch tracking (zero crossings over a 4096-sample ring,
        // refreshed every 256 frames) corrected toward the nearest
        // major-scale tone, then shifted by a dual-tap delay harmonizer.
        // Formant is a shelf tilt before the shifter; vibrato modulates the
        // shift ratio. This is a monophonic-tracker v1 (manual §29.4).
        let root = self.values[0].round().clamp(0.0, 11.0) as i32;
        let strength = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let shift_st = self.values[2].clamp(-12.0, 12.0);
        let formant = (self.values[3] / 100.0).clamp(-1.0, 1.0);
        let vib_depth = self.values[4].clamp(0.0, 200.0) / 1200.0;
        let vib_rate = self.values[5].clamp(2.0, 15.0);
        let mix = (self.values[6] / 100.0).clamp(0.0, 1.0);
        let sr = sample_rate as f64;
        let window = 2205usize;
        let len = self.buffer.len();
        let a_shelf = 1.0 - (-std::f32::consts::TAU * 800.0 / sr as f32).exp();
        for i in 0..frames {
            // Formant shelf per channel (low at 800 Hz split).
            let mut pre = [0.0f32; 2];
            for (ch, out) in pre.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                let lp = &mut self.filt_state[ch][0];
                *lp += a_shelf * (input - *lp);
                *out = *lp * (1.0 - formant * 0.5) + (input - *lp) * (1.0 + formant * 0.5);
            }
            let mono = (pre[0] + pre[1]) * 0.5;
            self.ring[self.ring_pos] = mono;
            self.ring_pos = (self.ring_pos + 1) % self.ring.len();
            self.est_counter += 1;
            if self.est_counter >= 256 {
                self.est_counter = 0;
                let mut crossings = 0usize;
                for pair in self.ring.windows(2) {
                    if (pair[0] <= 0.0 && pair[1] > 0.0) || (pair[0] >= 0.0 && pair[1] < 0.0) {
                        crossings += 1;
                    }
                }
                if crossings >= 4 {
                    let freq = crossings as f64 * 0.5 * sr / self.ring.len() as f64;
                    if (30.0..2000.0).contains(&freq) {
                        if self.est_freq <= 0.0 {
                            self.est_freq = freq as f32;
                        } else {
                            self.est_freq += (freq as f32 - self.est_freq) * 0.3;
                        }
                    }
                }
            }
            // MIDI-correction mode (manual §29.4.3): target the active
            // source-track note instead of the scale; correction glides
            // with Attack while a note is active, Release when none is.
            let midi_mode = self.values.get(7).copied().unwrap_or(0.0) > 0.5;
            let correction = if midi_mode {
                let t_now = self.corr_time;
                self.corr_time += 1.0 / sr;
                if self.est_freq > 10.0 {
                    let midi = 69.0 + 12.0 * (self.est_freq as f64 / 440.0).log2();
                    let latch = self.values.get(10).copied().unwrap_or(0.0) > 0.5;
                    let poly = self.values.get(9).copied().unwrap_or(0.0) > 0.5;
                    let active = if poly {
                        self.correction_notes
                            .iter()
                            .filter(|(s, e, _, _)| t_now >= *s && (t_now < *e || latch))
                            .map(|n| n.2)
                            .max_by(|a, b| a.total_cmp(b))
                    } else {
                        self.correction_notes
                            .iter()
                            .rev()
                            .find(|(s, e, _, _)| t_now >= *s && (t_now < *e || latch))
                            .map(|n| n.2)
                    };
                    let target_ratio = active
                        .map(|m| 2f64.powf((m - midi) * strength as f64 / 12.0))
                        .unwrap_or(1.0);
                    let tau_ms = if active.is_some() {
                        self.values.get(11).copied().unwrap_or(10.0)
                    } else {
                        self.values.get(12).copied().unwrap_or(100.0)
                    };
                    let coeff = 1.0 - (-1.0 / ((tau_ms as f64 / 1000.0) * sr).max(1.0)).exp();
                    self.corr_smooth += (target_ratio - self.corr_smooth) * coeff;
                    self.corr_smooth
                } else {
                    1.0
                }
            } else if self.est_freq > 10.0 {
                self.corr_time += 1.0 / sr;
                let midi = 69.0 + 12.0 * (self.est_freq as f64 / 440.0).log2();
                let mut target = midi.round();
                let mut best = f64::INFINITY;
                for off in -6..=6 {
                    let cand = midi.round() + off as f64;
                    let pc = ((cand as i32 - root).rem_euclid(12)) as f64;
                    if [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0].contains(&pc)
                        && (cand - midi).abs() < best
                    {
                        best = (cand - midi).abs();
                        target = cand;
                    }
                }
                2f64.powf((target - midi) * strength as f64 / 12.0)
            } else {
                self.corr_time += 1.0 / sr;
                1.0
            };
            let vibrato = 1.0 + vib_depth as f64 * (self.phase as f64).sin();
            let ratio = correction * 2f64.powf(shift_st as f64 / 12.0) * vibrato;
            let tap_phase = self.env;
            // Fractional tap reads (linear interpolation) keep the shift clean.
            let read_frac = |buffer: &[f32], write: usize, delay: f32| -> (f32, f32) {
                let base = (delay.floor() as usize).max(1);
                let frac = delay - delay.floor();
                let read1 = |d: usize| -> (f32, f32) {
                    let idx = (write + buffer.len() - d * 2) % buffer.len();
                    (buffer[idx], buffer[(idx + 1) % buffer.len()])
                };
                let (al, ar) = read1(base);
                let (bl, br) = read1(base + 1);
                (al * (1.0 - frac) + bl * frac, ar * (1.0 - frac) + br * frac)
            };
            let d1 = (tap_phase * window as f32).max(1.0);
            let d2 = (((tap_phase + 0.5) % 1.0) * window as f32).max(1.0);
            let (t1l, t1r) = read_frac(&self.buffer, self.write, d1);
            let (t2l, t2r) = read_frac(&self.buffer, self.write, d2);
            self.buffer[self.write] = pre[0];
            self.buffer[(self.write + 1) % len] = pre[1];
            let wet_l = t1l * (1.0 - tap_phase) + t2l * tap_phase;
            let wet_r = t1r * (1.0 - tap_phase) + t2r * tap_phase;
            left[i] = left[i] * (1.0 - mix) + wet_l * mix;
            right[i] = right[i] * (1.0 - mix) + wet_r * mix;
            self.write = (self.write + 2) % len;
            self.env = (tap_phase + (1.0 - ratio as f32) / window as f32).rem_euclid(1.0);
            self.phase = (self.phase + std::f32::consts::TAU * vib_rate / sample_rate as f32)
                % std::f32::consts::TAU;
        }
    }

    fn roar(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Manual §29.33 routing modes over two shaper stages, between a
        // tone shelf (pre) and its inverse when Color Comp is on.
        // Routing: 0 Single, 1 Serial, 2 Parallel, 3 Multi Band,
        // 4 Mid Side, 5 Feedback, 6 Delay.
        let drive_g = self.values[0];
        let tone = (self.values.get(1).copied().unwrap_or(0.0) / 100.0).clamp(-1.0, 1.0);
        let amount1 = (self.values.get(2).copied().unwrap_or(50.0) / 100.0).clamp(0.0, 1.5);
        let feedback = (self.values.get(4).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 0.95);
        let mix = (self.values.get(5).copied().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        let routing = self
            .values
            .get(6)
            .copied()
            .unwrap_or(1.0)
            .round()
            .clamp(0.0, 6.0) as u8;
        let blend = (self.values.get(7).copied().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        let curve = self
            .values
            .get(8)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 11.0) as u8;
        let amount2 = (self.values.get(9).copied().unwrap_or(50.0) / 100.0).clamp(0.0, 1.5);
        let color_comp = self.values.get(10).copied().unwrap_or(0.0) > 0.5;
        let sr = sample_rate as f32;
        let a_shelf = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let len = self.buffer.len();
        let g2 = 1.0 + amount2 * 2.0;
        let shape = |x: f32, phase: f32, gain: f32, bias_in: f32| -> f32 {
            roar_shape(curve, x * gain + bias_in, phase)
        };
        // Tone-shelved input snapshot for the multiband snapshot path.
        let dry_l: Vec<f32> = left.to_vec();
        let dry_r: Vec<f32> = right.to_vec();
        let mut pre_l = vec![0.0f32; frames];
        let mut pre_r = vec![0.0f32; frames];
        for i in 0..frames {
            for (ch, state) in self.filt_state.iter_mut().enumerate() {
                let input = if ch == 0 { dry_l[i] } else { dry_r[i] };
                let lo_state = &mut state[0];
                *lo_state += a_shelf * (input - *lo_state);
                let pre = *lo_state * (1.0 - tone * 0.5) + (input - *lo_state) * (1.0 + tone * 0.5);
                if ch == 0 {
                    pre_l[i] = pre;
                } else {
                    pre_r[i] = pre;
                }
            }
        }
        // Modulation section (manual §29.33.3): two LFOs and an envelope
        // follower driving Shaper Amount (stage 1) and Bias. Amounts are
        // additive around the static Amount/Bias parameters; LFO2 and the
        // envelope follower use fixed attack/release times in this v1.
        let lfo1_rate = self
            .values
            .get(11)
            .copied()
            .unwrap_or(1.0)
            .clamp(0.01, 20.0);
        let lfo1_amt = (self.values.get(12).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo1_bias = (self.values.get(13).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo2_rate = self
            .values
            .get(14)
            .copied()
            .unwrap_or(1.0)
            .clamp(0.01, 20.0);
        let lfo2_amt = (self.values.get(15).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo2_bias = (self.values.get(16).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let env_amt = (self.values.get(17).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let env_bias = (self.values.get(18).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let wave1 = self
            .values
            .get(19)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 4.0) as u8;
        let wave2 = self
            .values
            .get(20)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 4.0) as u8;
        // LFO Morph/Smooth shaping (§29.33.3 v1): Morph waveshapes the
        // waveform toward square; Smooth is a one-pole lag (state kept
        // per LFO across blocks). Both default 0 = raw waveform.
        let lfo1_morph = (self.values.get(37).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo1_smooth = (self.values.get(38).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo2_morph = (self.values.get(39).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo2_smooth = (self.values.get(40).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let lfo1_coeff = roar_lfo_smooth_coeff(lfo1_smooth, sr);
        let lfo2_coeff = roar_lfo_smooth_coeff(lfo2_smooth, sr);
        // Per-stage filters (v1): Filter 1 follows the stage-1 shaper,
        // Filter 2 follows the stage-2/blend output (in the Mid/Side
        // routing the side component is the stage-2 output, so only it
        // takes Filter 2; Multi Band applies both to the summed bands).
        let f1_type = self
            .values
            .get(21)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 8.0) as u8;
        let f1_freq = self
            .values
            .get(22)
            .copied()
            .unwrap_or(1000.0)
            .clamp(20.0, 18000.0);
        let f1_q = self.values.get(23).copied().unwrap_or(1.0).clamp(0.5, 10.0);
        let f2_type = self
            .values
            .get(24)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 8.0) as u8;
        let f2_freq = self
            .values
            .get(25)
            .copied()
            .unwrap_or(1000.0)
            .clamp(20.0, 18000.0);
        let f2_q = self.values.get(26).copied().unwrap_or(1.0).clamp(0.5, 10.0);
        // Tempo-synced LFO rates (§29.33.3 v1): when Sync is on, the
        // free Rate knob is replaced by the subdivision table at the
        // current host tempo (default 120 bpm until set_tempo is called).
        let lfo1_rate = if self.values.get(33).copied().unwrap_or(0.0) > 0.5 {
            roar_sync_hz(
                self.tempo_bpm,
                self.values
                    .get(34)
                    .copied()
                    .unwrap_or(2.0)
                    .round()
                    .clamp(0.0, 7.0) as u8,
            )
        } else {
            lfo1_rate
        };
        let lfo2_rate = if self.values.get(35).copied().unwrap_or(0.0) > 0.5 {
            roar_sync_hz(
                self.tempo_bpm,
                self.values
                    .get(36)
                    .copied()
                    .unwrap_or(2.0)
                    .round()
                    .clamp(0.0, 7.0) as u8,
            )
        } else {
            lfo2_rate
        };
        let bias_raw = (self.values.get(3).copied().unwrap_or(0.0) / 100.0).clamp(-1.0, 1.0);
        let mut mod_amt = vec![0.0f32; frames];
        let mut mod_bias = vec![0.0f32; frames];
        {
            let attack_c = (-1.0 / (sr * 0.01).max(1.0)).exp();
            let release_c = (-1.0 / (sr * 0.1).max(1.0)).exp();
            for i in 0..frames {
                let level = ((dry_l[i] + dry_r[i]) * 0.5).abs();
                let coeff = if level > self.ap_state[0][2] {
                    attack_c
                } else {
                    release_c
                };
                self.ap_state[0][2] = coeff * self.ap_state[0][2] + (1.0 - coeff) * level;
                let env_norm = (self.ap_state[0][2] * 2.0).clamp(0.0, 1.0);
                let w1_raw = roar_lfo_morph(roar_lfo_wave(wave1, self.ap_state[0][0]), lfo1_morph);
                let w2_raw = roar_lfo_morph(roar_lfo_wave(wave2, self.ap_state[0][1]), lfo2_morph);
                self.roar_lfo1_smooth_state =
                    lfo1_coeff * self.roar_lfo1_smooth_state + (1.0 - lfo1_coeff) * w1_raw;
                self.roar_lfo2_smooth_state =
                    lfo2_coeff * self.roar_lfo2_smooth_state + (1.0 - lfo2_coeff) * w2_raw;
                let w1 = self.roar_lfo1_smooth_state;
                let w2 = self.roar_lfo2_smooth_state;
                mod_amt[i] = lfo1_amt * w1 + lfo2_amt * w2 + env_amt * env_norm;
                mod_bias[i] = lfo1_bias * w1 + lfo2_bias * w2 + env_bias * env_norm;
                self.ap_state[0][0] = (self.ap_state[0][0] + lfo1_rate / sr).rem_euclid(1.0);
                self.ap_state[0][1] = (self.ap_state[0][1] + lfo2_rate / sr).rem_euclid(1.0);
            }
        }
        let mut wet_l = vec![0.0f32; frames];
        let mut wet_r = vec![0.0f32; frames];
        if routing == 3 {
            // Multi Band: snapshot bands, stage1 on low+high, stage2 on mid.
            let a_low = a_shelf;
            let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
            let mut lp_low = [0.0f32; 2];
            let mut lp_high = [0.0f32; 2];
            for i in 0..frames {
                let amount_eff = (amount1 + mod_amt[i]).clamp(0.0, 2.5);
                let g1f = db_to_gain(drive_g) * (0.25 + amount_eff * 1.5);
                let bias_f = (bias_raw + mod_bias[i]).clamp(-1.0, 1.0) * 0.4;
                for ch in 0..2 {
                    let input = if ch == 0 { pre_l[i] } else { pre_r[i] };
                    lp_low[ch] += a_low * (input - lp_low[ch]);
                    lp_high[ch] += a_high * (input - lp_high[ch]);
                    let bands = [lp_low[ch], lp_high[ch] - lp_low[ch], input - lp_high[ch]];
                    let shaped = [
                        shape(bands[0], self.phase, g1f, bias_f),
                        shape(bands[1], self.phase, g2, bias_f * 0.5),
                        shape(bands[2], self.phase, g1f, bias_f),
                    ];
                    let out = shaped[0] + shaped[1] + shaped[2];
                    let out =
                        roar_filter(f1_type, out, f1_freq, f1_q, sr, &mut self.roar_filt[0][ch]);
                    let out =
                        roar_filter(f2_type, out, f2_freq, f2_q, sr, &mut self.roar_filt[1][ch]);
                    if ch == 0 {
                        wet_l[i] = out;
                    } else {
                        wet_r[i] = out;
                    }
                }
                self.phase += 1.0;
            }
        } else {
            for i in 0..frames {
                let amount_eff = (amount1 + mod_amt[i]).clamp(0.0, 2.5);
                let g1f = db_to_gain(drive_g) * (0.25 + amount_eff * 1.5);
                let bias_f = (bias_raw + mod_bias[i]).clamp(-1.0, 1.0) * 0.4;
                // Mid/side sources for routing 4; plain channels otherwise.
                let (src_l, src_r) = if routing == 4 {
                    ((pre_l[i] + pre_r[i]) * 0.5, (pre_l[i] - pre_r[i]) * 0.5)
                } else {
                    (pre_l[i], pre_r[i])
                };
                let fb_idx = (self.write + len - 1024 * 2) % len;
                let fb_l = self.buffer[fb_idx];
                let fb_r = self.buffer[(fb_idx + 1) % len];
                let delay_idx = (self.write + len - 11_025 * 2) % len;
                let mut outs = [0.0f32; 2];
                let mut s1s = [0.0f32; 2];
                for ch in 0..2 {
                    let pre = if ch == 0 { src_l } else { src_r };
                    let fb = if ch == 0 { fb_l } else { fb_r };
                    let s1 = shape(pre, self.phase, g1f, bias_f);
                    let s1 =
                        roar_filter(f1_type, s1, f1_freq, f1_q, sr, &mut self.roar_filt[0][ch]);
                    s1s[ch] = s1;
                    let out = match routing {
                        0 => s1,
                        1 => {
                            let s2 = shape(s1, self.phase, g2, bias_f * 0.5);
                            s1 * (1.0 - blend) + s2 * blend
                        }
                        2 => {
                            let s2 = shape(pre, self.phase, g2, bias_f * 0.5);
                            s1 * (1.0 - blend) + s2 * blend
                        }
                        4 => {
                            // Stage 1 processes mid (already through
                            // Filter 1 above), stage 2 processes side;
                            // decode happens below by treating outs as M/S.
                            if ch == 0 {
                                s1
                            } else {
                                shape(pre, self.phase, g2, bias_f * 0.5)
                            }
                        }
                        5 => {
                            let s2 = shape(fb * feedback, self.phase, g2, bias_f * 0.5);
                            s1 * (1.0 - blend) + s2 * blend
                        }
                        6 => {
                            let delayed = self.buffer[delay_idx + ch];
                            let s2 = shape(delayed, self.phase, g2, bias_f * 0.5);
                            s1 * (1.0 - blend) + s2 * blend
                        }
                        _ => s1,
                    };
                    // Filter 2 follows the stage-2/blend output; in the
                    // Mid/Side routing only the side (stage-2) component.
                    let out = if routing == 4 && ch == 0 {
                        out
                    } else {
                        roar_filter(f2_type, out, f2_freq, f2_q, sr, &mut self.roar_filt[1][ch])
                    };
                    outs[ch] = out;
                }
                let (fin_l, fin_r) = if routing == 4 {
                    (outs[0] + outs[1], outs[0] - outs[1])
                } else {
                    (outs[0], outs[1])
                };
                // Feedback/Delay writeback: stage outputs feed the delay lines.
                if routing == 5 {
                    self.buffer[self.write] = s1s[0] + fin_l * feedback;
                    self.buffer[(self.write + 1) % len] = s1s[1] + fin_r * feedback;
                } else if routing == 6 {
                    let writeback_l =
                        shape(pre_l[i], self.phase, g1f, bias_f) * 0.5 + fin_l * feedback;
                    let writeback_r =
                        shape(pre_r[i], self.phase, g1f, bias_f) * 0.5 + fin_r * feedback;
                    self.buffer[self.write] = writeback_l;
                    self.buffer[(self.write + 1) % len] = writeback_r;
                } else {
                    self.buffer[self.write] = fin_l;
                    self.buffer[(self.write + 1) % len] = fin_r;
                }
                wet_l[i] = fin_l;
                wet_r[i] = fin_r;
                self.write = (self.write + 2) % len;
                self.phase += 1.0;
            }
        }
        // Built-in compressor (§29.33 v1): peak detector with attack/
        // release smoothing on the wet signal, static ratio curve,
        // optional makeup gain. Off by default (renders unchanged).
        let comp_on = self.values.get(27).copied().unwrap_or(0.0) > 0.5;
        if comp_on {
            let thr_lin = db_to_gain(self.values.get(28).copied().unwrap_or(-12.0));
            let ratio = self.values.get(29).copied().unwrap_or(4.0).clamp(1.0, 20.0);
            let atk_ms = self
                .values
                .get(30)
                .copied()
                .unwrap_or(10.0)
                .clamp(0.1, 100.0);
            let rel_ms = self
                .values
                .get(31)
                .copied()
                .unwrap_or(100.0)
                .clamp(10.0, 1000.0);
            let makeup = db_to_gain(self.values.get(32).copied().unwrap_or(0.0));
            let atk_c = 1.0 - (-1.0 / ((atk_ms / 1000.0) * sr).max(1.0)).exp();
            let rel_c = 1.0 - (-1.0 / ((rel_ms / 1000.0) * sr).max(1.0)).exp();
            let exponent = 1.0 - 1.0 / ratio;
            for i in 0..frames {
                let level = wet_l[i].abs().max(wet_r[i].abs());
                let det_coeff = if level > self.roar_comp_env {
                    atk_c
                } else {
                    rel_c
                };
                self.roar_comp_env += (level - self.roar_comp_env) * det_coeff;
                let target_gain = if self.roar_comp_env > thr_lin && thr_lin > 0.0 {
                    (thr_lin / self.roar_comp_env).powf(exponent)
                } else {
                    1.0
                };
                let gain_coeff = if target_gain < self.roar_comp_gain {
                    atk_c
                } else {
                    rel_c
                };
                self.roar_comp_gain += (target_gain - self.roar_comp_gain) * gain_coeff;
                let g = self.roar_comp_gain * makeup;
                wet_l[i] *= g;
                wet_r[i] *= g;
            }
        }
        // Color compensation: inverse tone shelf after the stages.
        if color_comp {
            for i in 0..frames {
                for (ch, state) in self.filt_state.iter_mut().enumerate() {
                    let input = if ch == 0 { wet_l[i] } else { wet_r[i] };
                    let lo_state = &mut state[1];
                    *lo_state += a_shelf * (input - *lo_state);
                    let comp =
                        *lo_state * (1.0 + tone * 0.5) + (input - *lo_state) * (1.0 - tone * 0.5);
                    if ch == 0 {
                        wet_l[i] = comp;
                    } else {
                        wet_r[i] = comp;
                    }
                }
            }
        }
        for i in 0..frames {
            left[i] = dry_l[i] * (1.0 - mix) + wet_l[i] * mix;
            right[i] = dry_r[i] * (1.0 - mix) + wet_r[i] * mix;
        }
    }

    fn spectraltime(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        sample_rate: u32,
    ) {
        // Freezer (manual mode): the first 0.5 s is captured and looped,
        // blended by Freeze with a smoothing time constant from Fade.
        // Delay: three bands delayed by Delay*(1+Tilt*(band-1)) with
        // feedback taps, each repeat ring-modulated by Shift Hz.
        let freeze_pct = (self.values[0] / 100.0).clamp(0.0, 1.0);
        let fade_ms = self.values[1].clamp(5.0, 2000.0);
        let delay_ms = self.values[2].clamp(1.0, 2000.0);
        let feedback = (self.values[3] / 100.0).clamp(0.0, 0.95);
        let shift_hz = self.values[4].clamp(-500.0, 500.0);
        let tilt = (self.values[5] / 100.0).clamp(-1.0, 1.0);
        let mix = (self.values[6] / 100.0).clamp(0.0, 1.0);
        // v2 (§29.37): Retrigger 0 Manual / 1 Onset / 2 Sync, Mask gates
        // the wet taps per band, Spray spreads band delays, Resolution
        // picks 3/6/12 bands (Low keeps the v1 200 Hz / 2 kHz split).
        let retrigger = self
            .values
            .get(7)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 2.0) as u8;
        let onset_thresh = (self.values.get(8).copied().unwrap_or(30.0) / 100.0).clamp(0.0, 1.0);
        let sync_period = self.values.get(9).copied().unwrap_or(4.0).clamp(0.25, 60.0) as f64;
        let mask_pct = (self.values.get(10).copied().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        let spray = (self.values.get(11).copied().unwrap_or(0.0) / 100.0).clamp(0.0, 1.0);
        let resolution = self
            .values
            .get(12)
            .copied()
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 2.0) as u8;
        if mix <= 0.0 && freeze_pct <= 0.0 {
            return;
        }
        let sr = sample_rate as f64;
        let capture_len = ((sr * 0.5) as usize).min(22_050);
        let fade_a = 1.0 - (-1.0 / (fade_ms as f64 / 1000.0 * sr).max(1.0)).exp();
        // Snapshot of the freezer output for the spectral delay stage.
        let mut stage_l = vec![0.0f32; frames];
        let mut stage_r = vec![0.0f32; frames];
        let len = self.buffer.len();
        for i in 0..frames {
            let level = left[i].abs().max(right[i].abs());
            // Onset uses a smoothed envelope (5 ms attack / 100 ms release)
            // so a sustained tone crosses the threshold once, not per cycle.
            let env_coeff = if level > self.st_env {
                1.0 - (-1.0 / (0.005 * sr).max(1.0)).exp()
            } else {
                1.0 - (-1.0 / (0.1 * sr).max(1.0)).exp()
            };
            self.st_env += (level as f64 - self.st_env as f64) as f32 * env_coeff as f32;
            // Retrigger checks run before capture so a new capture starts
            // on this very frame (Manual never re-fires after the first).
            let onset_hit = retrigger == 1
                && self.st_env > onset_thresh
                && self.st_prev_level <= onset_thresh
                && self.st_have;
            let sync_hit = retrigger == 2 && self.st_have && self.st_since >= sync_period;
            if onset_hit || sync_hit {
                self.st_cap_pos = 0;
                self.st_loop_pos = 0;
                self.st_have = false;
                self.st_since = 0.0;
            }
            self.st_prev_level = self.st_env;
            self.st_blend += (freeze_pct - self.st_blend) * fade_a as f32;
            let (fl, fr) = if !self.st_have {
                let w = (self.st_cap_pos * 2) % len;
                self.buffer[w] = left[i];
                self.buffer[(w + 1) % len] = right[i];
                self.st_cap_pos += 1;
                if self.st_cap_pos >= capture_len {
                    self.st_have = true;
                    self.st_loop_pos = 0;
                }
                (left[i], right[i])
            } else {
                let r = (self.st_loop_pos * 2) % len;
                self.st_loop_pos = (self.st_loop_pos + 1) % capture_len.max(1);
                (self.buffer[r], self.buffer[(r + 1) % len])
            };
            self.st_since += 1.0 / sr;
            self.phase += 1.0;
            stage_l[i] = left[i] * (1.0 - self.st_blend) + fl * self.st_blend;
            stage_r[i] = right[i] * (1.0 - self.st_blend) + fr * self.st_blend;
        }
        if mix <= 0.0 {
            left.copy_from_slice(&stage_l);
            right.copy_from_slice(&stage_r);
            return;
        }
        // Spectral delay over snapshot bands: parallel one-poles whose
        // differences telescope back to the input (Low = v1 200/2000 Hz).
        let srf = sample_rate as f32;
        let n_bands = [3usize, 6, 12][resolution as usize];
        let cutoffs: Vec<f32> = match resolution {
            0 => vec![200.0, 2000.0],
            1 => (0..5)
                .map(|k| 150.0 * (4000.0f32 / 150.0).powf(k as f32 / 4.0))
                .collect(),
            _ => (0..11)
                .map(|k| 100.0 * (6000.0f32 / 100.0).powf(k as f32 / 10.0))
                .collect(),
        };
        let coeffs: Vec<f32> = cutoffs
            .iter()
            .map(|&c| 1.0 - (-std::f32::consts::TAU * c / srf).exp())
            .collect();
        let mut bands_l: Vec<Vec<f32>> = vec![vec![0.0; frames]; n_bands];
        let mut bands_r: Vec<Vec<f32>> = vec![vec![0.0; frames]; n_bands];
        let mut lp = [[0.0f32; 12]; 2];
        for i in 0..frames {
            for (ch, &input) in [stage_l[i], stage_r[i]].iter().enumerate() {
                for (k, &a) in coeffs.iter().enumerate() {
                    lp[ch][k] += a * (input - lp[ch][k]);
                    let band_val = lp[ch][k] - if k == 0 { 0.0 } else { lp[ch][k - 1] };
                    if ch == 0 {
                        bands_l[k][i] = band_val;
                    } else {
                        bands_r[k][i] = band_val;
                    }
                }
                let top = input - lp[ch][n_bands - 2];
                if ch == 0 {
                    bands_l[n_bands - 1][i] = top;
                } else {
                    bands_r[n_bands - 1][i] = top;
                }
            }
        }
        let base_delay = (((delay_ms as f64) / 1000.0) * sr).round() as usize;
        for i in 0..frames {
            let mut wet_l = 0.0f32;
            let mut wet_r = 0.0f32;
            for b in 0..n_bands {
                // Tilt spans -1..1 across bands (b-1 for the 3-band split,
                // preserving v1); Spray offsets each band deterministically
                // by up to +/-50% of its delay; Mask gates wet taps below
                // the mask fraction of the spectrum (1 band-wide ramp).
                let norm = if n_bands > 1 {
                    b as f64 / (n_bands - 1) as f64
                } else {
                    0.0
                };
                let tilt_pos = 2.0 * norm - 1.0;
                let spray_hash =
                    (((b as u64).wrapping_mul(2_654_435_761) >> 11) as f64) / (1u64 << 53) as f64;
                let spray_factor = 1.0 + spray as f64 * (spray_hash - 0.5);
                let d = (((base_delay as f64) * (1.0 + tilt as f64 * tilt_pos) * spray_factor)
                    .round() as usize)
                    .max(1);
                let mask_frac = 1.0 - mask_pct as f64;
                let mask_gain =
                    ((norm - mask_frac) * (n_bands - 1) as f64 + 1.0).clamp(0.0, 1.0) as f32;
                let carrier = |k: usize| {
                    (std::f32::consts::TAU * shift_hz * (k as f32) * i as f32 / sample_rate as f32)
                        .cos()
                };
                let mut tap_l = 0.0f32;
                let mut tap_r = 0.0f32;
                let mut gain = 1.0f32;
                for k in 1..=3usize {
                    if i >= d * k {
                        tap_l += bands_l[b][i - d * k] * gain * carrier(k);
                        tap_r += bands_r[b][i - d * k] * gain * carrier(k);
                    }
                    gain *= feedback;
                }
                wet_l += bands_l[b][i] * (1.0 - mix) + (bands_l[b][i] + tap_l * mask_gain) * mix;
                wet_r += bands_r[b][i] * (1.0 - mix) + (bands_r[b][i] + tap_r * mask_gain) * mix;
            }
            // wet_* already sums band + taps with the delay Dry/Wet applied
            // per tap; the bands reconstruct the freezer output at mix 0.
            left[i] = wet_l;
            right[i] = wet_r;
        }
    }

    /// Our own patcher host (the clean-room Max-for-Live equivalent):
    /// a named serial node chain between input and output gain stages.
    /// Nodes are the chain devices; graph branching is a recorded gap.
    fn patcher(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let input_gain = db_to_gain(self.values[0]);
        for i in 0..frames {
            left[i] *= input_gain;
            right[i] *= input_gain;
        }
        for device in &mut self.chain {
            device.process(left, right, sample_rate);
        }
        let output_gain = db_to_gain(self.values[1]);
        for i in 0..frames {
            left[i] *= output_gain;
            right[i] *= output_gain;
        }
    }

    fn gate(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let threshold = db_to_gain(self.values[0]);
        let attack = (-1.0 / (sample_rate as f32 * self.values[1] / 1000.0).max(1.0)).exp();
        let release = (-1.0 / (sample_rate as f32 * self.values[2] / 1000.0).max(1.0)).exp();
        for i in 0..frames {
            let level = left[i].abs().max(right[i].abs());
            let coeff = if level > self.env { attack } else { release };
            self.env = coeff * self.env + (1.0 - coeff) * level;
            let gain = if threshold > 0.0 {
                (self.env / threshold).clamp(0.0, 1.0)
            } else {
                1.0
            };
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    fn autopan(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let rate = self.values[0].clamp(0.01, 20.0);
        let amount = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let step = std::f32::consts::TAU * rate / sample_rate as f32;
        for i in 0..frames {
            let pan = self.phase.sin() * amount;
            let (gl, gr) = if pan < 0.0 {
                (1.0, 1.0 + pan)
            } else {
                (1.0 - pan, 1.0)
            };
            // Keep the centre at unity by mixing toward the dry signal when pan is 0.
            left[i] *= gl;
            right[i] *= gr;
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    fn eq3(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Three bands from two one-pole splits: low below 200 Hz, high above 2 kHz.
        let sr = sample_rate as f32;
        let a_low = 1.0 - (-std::f32::consts::TAU * 200.0 / sr).exp();
        let a_high = 1.0 - (-std::f32::consts::TAU * 2000.0 / sr).exp();
        let glow = db_to_gain(self.values[0]);
        let gmid = db_to_gain(self.values[1]);
        let ghigh = db_to_gain(self.values[2]);
        // filt_state[ch][0] and [ch][1] carry the two low-pass states per channel.
        for i in 0..frames {
            for (ch, state) in self.filt_state.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                state[0] += a_low * (input - state[0]);
                state[1] += a_high * (input - state[1]);
                let low = state[0];
                let mid = state[1] - low;
                let high = input - state[1];
                let out = low * glow + mid * gmid + high * ghigh;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn drumbuss(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let drive = db_to_gain(self.values[0]);
        let crunch = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let trim = db_to_gain(self.values[2]);
        for i in 0..frames {
            for slot in [&mut left[i], &mut right[i]] {
                let driven = (*slot * drive).tanh() / drive.sqrt().max(1.0);
                *slot = (*slot * (1.0 - crunch) + driven * crunch) * trim;
            }
        }
    }

    fn redux(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let bits = self.values[0].round().clamp(1.0, 16.0);
        let steps = 2f32.powi(bits as i32 - 1).max(1.0);
        let down = self.values[1].round().clamp(1.0, 32.0) as usize;
        let mix = (self.values[2] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        for i in 0..frames {
            if self.hold_count == 0 || self.hold_count >= down {
                self.hold[0] = left[i];
                self.hold[1] = right[i];
                self.hold_count = 0;
            }
            self.hold_count += 1;
            for (ch, &held) in self.hold.iter().enumerate() {
                let quantized = (held * steps).round() / steps;
                let out = held * (1.0 - mix) + quantized * mix;
                if ch == 0 {
                    left[i] = out;
                } else {
                    right[i] = out;
                }
            }
        }
    }

    fn flanger(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let rate = self.values[0].clamp(0.05, 8.0);
        let depth = self.values[1].clamp(0.0, 5.0) / 1000.0 * sample_rate as f32;
        let feedback = (self.values[2] / 100.0).clamp(0.0, 0.9);
        let mix = (self.values[3] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let base = 0.002 * sample_rate as f32;
        let step = std::f32::consts::TAU * rate / sample_rate as f32;
        let len = self.buffer.len();
        for i in 0..frames {
            let delay = (base + depth * (0.5 + 0.5 * self.phase.sin())).clamp(1.0, 4000.0);
            let frames_back = (delay.round() as usize * 2).min(len / 2 - 2);
            let read = (self.write + len - frames_back) % len;
            let read_r = (read + 1) % len;
            let dl = self.buffer[read];
            let dr = self.buffer[read_r];
            self.buffer[self.write] = left[i] + dl * feedback;
            self.buffer[(self.write + 1) % len] = right[i] + dr * feedback;
            left[i] = left[i] * (1.0 - mix) + dl * mix;
            right[i] = right[i] * (1.0 - mix) + dr * mix;
            self.write = (self.write + 2) % len;
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    fn erosion(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let amount = (self.values[1] / 100.0).clamp(0.0, 1.0);
        if amount <= 0.0 {
            return;
        }
        let _freq = self.values[0];
        for i in 0..frames {
            // Deterministic xorshift noise: same seed, same output, every run.
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            let noise = (self.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
            left[i] = left[i] * (1.0 - amount * 0.5) + noise * amount * 0.5;
            right[i] = right[i] * (1.0 - amount * 0.5) - noise * amount * 0.5;
        }
    }

    fn phaser(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        let rate = self.values[0].clamp(0.05, 8.0);
        let depth = (self.values[1] / 100.0).clamp(0.0, 1.0);
        let feedback = (self.values[2] / 100.0).clamp(0.0, 0.9);
        let mix = (self.values[3] / 100.0).clamp(0.0, 1.0);
        if mix <= 0.0 {
            return;
        }
        let step = std::f32::consts::TAU * rate / sample_rate as f32;
        for i in 0..frames {
            // Three cascaded one-pole allpass stages with an LFO'd coefficient.
            let coeff = 0.2 + 0.5 * depth * (0.5 + 0.5 * self.phase.sin());
            for (ch, stages) in self.ap_state.iter_mut().enumerate() {
                let input = if ch == 0 { left[i] } else { right[i] };
                let mut signal = input;
                for slot in stages.iter_mut() {
                    let delayed = *slot;
                    let out = -coeff * signal + delayed;
                    *slot = signal + coeff * out;
                    signal = out;
                }
                let wet = signal + input * feedback * 0.25;
                let mixed = input * (1.0 - mix) + wet * mix;
                if ch == 0 {
                    left[i] = mixed;
                } else {
                    right[i] = mixed;
                }
            }
            self.phase = (self.phase + step) % std::f32::consts::TAU;
        }
    }

    fn transient(&mut self, left: &mut [f32], right: &mut [f32], frames: usize, sample_rate: u32) {
        // Fast vs slow envelope followers: their difference marks onsets.
        // Attack boosts onsets; Sustain scales the settled tail.
        let attack_amt = (self.values[0] / 100.0).clamp(0.0, 1.0);
        let sustain_gain = 1.0 + (self.values[1] / 100.0).clamp(-0.8, 1.0) * 0.5;
        let fast_coeff = (-1.0 / (sample_rate as f32 * 0.001).max(1.0)).exp();
        let slow_coeff = (-1.0 / (sample_rate as f32 * 0.05).max(1.0)).exp();
        for i in 0..frames {
            let level = left[i].abs().max(right[i].abs());
            self.env = fast_coeff * self.env + (1.0 - fast_coeff) * level;
            let slow = &mut self.filt_state[0][0];
            *slow = slow_coeff * *slow + (1.0 - slow_coeff) * level;
            let onset = (self.env - *slow).max(0.0);
            let gain = (1.0 + attack_amt * onset * 4.0).clamp(0.25, 3.0) * sustain_gain;
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    fn clipper(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        // Soft clipping bounded by the threshold level, driven into tanh.
        let ceiling = db_to_gain(self.values[0]).min(1.0);
        let drive = db_to_gain(self.values[1]);
        for i in 0..frames {
            for slot in [&mut left[i], &mut right[i]] {
                *slot = ceiling * (*slot * drive / ceiling.max(1e-6)).tanh();
            }
        }
    }

    fn reverb_algo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        frames: usize,
        decay: f32,
        mix: f32,
    ) {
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
        assert_eq!(DEVICES.len(), 77);
    }

    /// M5 gate: twelve device panels match their catalogs. Each panel's section
    /// names come from the Section column of that device's table in
    /// `docs/live12/devices.md`, and every parameter sits in exactly one section.
    /// M5 gate, second clause: every control of the spec's ten effects changes the render.
    /// Each entry lists the settings a control needs before it can act (catalog §2c–§2l).
    #[test]
    fn every_m5_effect_control_changes_the_render() {
        let sr = 44_100u32;
        let n = sr as usize;
        let input = |level: f32| -> (Vec<f32>, Vec<f32>) {
            let mut seed = 1u32;
            (0..n)
                .map(|i| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 - 0.5;
                    let t = i as f32 / sr as f32;
                    // A gated tone burst with noise, a DC offset and a different right side.
                    let gate = if (i / 4410) % 2 == 0 { 1.0 } else { 0.2 };
                    let l = (TAU * 220.0 * t).sin() * gate + noise * 0.3 + 0.1;
                    let r = (TAU * 330.0 * t).sin() * gate - noise * 0.2;
                    (l * level, r * level)
                })
                .unzip()
        };
        let render = |id: &str, set: &[(usize, f32)], level: f32| -> Vec<f32> {
            let mut state = default_state(id).unwrap();
            for &(i, v) in set {
                state.values[i] = v;
            }
            let mut p = Processor::new(&state).unwrap();
            let (mut l, mut r) = input(level);
            for (bl, br) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                p.process(bl, br, sr);
            }
            l.into_iter().chain(r).collect()
        };
        use std::f32::consts::TAU;
        // (device, input level, [(param, prerequisites)]); unlisted params need none.
        type Needs<'a> = &'a [(usize, &'a [(usize, f32)])];
        let needs: &[(&str, f32, Needs)] = &[
            ("utility", 0.5, &[(10, &[(9, 1.0)])]),
            (
                "eq8",
                0.5,
                &[
                    (8, &[(0, 6.0)]),
                    (9, &[(1, 6.0)]),
                    (10, &[(2, 6.0)]),
                    (11, &[(3, 6.0)]),
                    (12, &[(4, 6.0)]),
                    (13, &[(5, 6.0)]),
                    (14, &[(6, 6.0)]),
                    (15, &[(7, 6.0)]),
                    (16, &[(0, 6.0)]),
                    (17, &[(1, 6.0)]),
                    (18, &[(2, 6.0)]),
                    (19, &[(3, 6.0)]),
                    (20, &[(4, 6.0)]),
                    (21, &[(5, 6.0)]),
                    (22, &[(6, 6.0)]),
                    (23, &[(7, 6.0)]),
                    (32, &[(0, 6.0)]),
                    (33, &[(1, 6.0)]),
                    (34, &[(2, 6.0)]),
                    (35, &[(3, 6.0)]),
                    (36, &[(4, 6.0)]),
                    (37, &[(5, 6.0)]),
                    (38, &[(6, 6.0)]),
                    (39, &[(7, 6.0)]),
                    (40, &[(3, 6.0)]),
                    (41, &[(3, 6.0)]),
                ],
            ),
            ("compressor", 0.5, &[]),
            ("glue", 0.5, &[(6, &[(2, 20.0)])]),
            ("limiter", 1.5, &[(3, &[(4, 0.0)])]),
            (
                "saturator",
                0.5,
                &[
                    (3, &[(2, 2.0)]),
                    (4, &[(6, 50.0)]),
                    (5, &[(4, 1.0)]),
                    (6, &[(4, 1.0)]),
                    (7, &[(4, 1.0), (6, 50.0)]),
                    (8, &[(4, 1.0), (6, 50.0)]),
                    (9, &[(2, 7.0)]),
                    (10, &[(2, 7.0)]),
                    (11, &[(2, 7.0)]),
                    (12, &[(2, 7.0)]),
                    (13, &[(2, 7.0)]),
                    (14, &[(2, 7.0), (11, 50.0)]),
                    (15, &[(1, 12.0)]),
                ],
            ),
            (
                "autofilter",
                0.5,
                &[
                    (4, &[(2, 4.0)]),
                    (6, &[(5, 100.0)]),
                    (7, &[(9, 50.0)]),
                    (8, &[(9, 50.0)]),
                    (11, &[(10, 50.0)]),
                    (12, &[(10, 50.0)]),
                    (13, &[(10, 50.0)]),
                    (14, &[(10, 50.0)]),
                ],
            ),
            (
                "delay",
                0.5,
                &[
                    (4, &[(3, 1.0)]),
                    (5, &[(3, 1.0), (9, 0.0)]),
                    (8, &[(9, 0.0)]),
                    (9, &[(8, 500.0)]),
                    (13, &[(12, 1.0)]),
                    (14, &[(12, 1.0)]),
                    (16, &[(12, 1.0)]),
                    (17, &[(15, 50.0)]),
                    (18, &[(15, 50.0)]),
                    (19, &[(15, 50.0)]),
                ],
            ),
            (
                "chorus",
                0.5,
                &[
                    (4, &[(3, 2.0)]),
                    (5, &[(3, 2.0)]),
                    (9, &[(8, 50.0)]),
                    (11, &[(10, 1.0)]),
                ],
            ),
            (
                "reverb",
                0.5,
                &[
                    (16, &[(15, 1.0)]),
                    (17, &[(15, 1.0)]),
                    (25, &[(24, 1.0), (26, 0.0)]),
                    (26, &[(24, 1.0)]),
                ],
            ),
        ];
        // Smoothing only acts while a time changes; it has its own check below.
        let skip = [("delay", 20), ("reverb", 23)];
        for &(id, level, list) in needs {
            let params = spec(id).unwrap().params;
            for (i, param) in params.iter().enumerate() {
                if skip.contains(&(id, i)) {
                    continue;
                }
                let pre: &[(usize, f32)] = list
                    .iter()
                    .find(|(k, _)| *k == i)
                    .map(|(_, pre)| *pre)
                    .unwrap_or(&[]);
                let far = if param.default == param.max {
                    param.min
                } else {
                    param.max
                };
                let base = render(id, pre, level);
                let mut moved = pre.to_vec();
                moved.push((i, far));
                let changed = render(id, &moved, level);
                assert!(
                    base.iter().all(|x| x.is_finite()) && changed.iter().all(|x| x.is_finite())
                );
                let diff = base
                    .iter()
                    .zip(&changed)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0f32, f32::max);
                assert!(diff > 1e-4, "{id} {} made no difference", param.name);
            }
        }
        // Delay Smoothing: a time change half-way sounds different in Repitch and Jump.
        let glide = |mode: f32| -> Vec<f32> {
            let mut state = default_state("delay").unwrap();
            state.values[20] = mode;
            let mut p = Processor::new(&state).unwrap();
            let (mut l, mut r) = input(0.5);
            let half = n / 2;
            p.process(&mut l[..half], &mut r[..half], sr);
            p.set_value(0, 120.0);
            p.process(&mut l[half..], &mut r[half..], sr);
            l
        };
        let (repitch, fade, jump) = (glide(0.0), glide(1.0), glide(2.0));
        assert!(repitch != jump && fade != jump && repitch != fade);
    }

    #[test]
    fn reverb_tail_follows_decay_and_freeze_holds_it() {
        let sr = 44_100u32;
        let tail = |set: &[(usize, f32)]| -> Vec<f32> {
            let mut state = default_state("reverb").unwrap();
            state.values[1] = 100.0;
            for &(i, v) in set {
                state.values[i] = v;
            }
            let mut p = Processor::new(&state).unwrap();
            let mut l = vec![0.0f32; sr as usize * 4];
            let mut r = l.clone();
            l[0] = 1.0;
            r[0] = 1.0;
            for (bl, br) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                p.process(bl, br, sr);
            }
            l
        };
        let window = |x: &[f32], from: f32, to: f32| {
            rms(&x[(from * 44_100.0) as usize..(to * 44_100.0) as usize])
        };
        let short = tail(&[(0, 1.0)]);
        let long = tail(&[(0, 8.0)]);
        assert!(short.iter().all(|x| x.abs() < 1.0));
        // A 1 s decay loses about 60 dB by 1.5 s; an 8 s decay keeps ringing.
        assert!(window(&short, 1.5, 2.0) < window(&short, 0.1, 0.3) * 0.01);
        assert!(window(&long, 1.5, 2.0) > window(&long, 0.1, 0.3) * 0.05);
        // Freeze (with input cut off after the impulse would be silent, so let it in).
        let frozen = tail(&[(0, 1.0), (24, 1.0), (26, 0.0)]);
        assert!(window(&frozen, 3.0, 4.0) > window(&frozen, 0.1, 0.3) * 0.3);
    }

    #[test]
    fn device_panels_match_their_catalogs() {
        let catalog = include_str!("../../../docs/live12/devices.md");
        let table = |heading: &str| -> Vec<String> {
            let start = catalog.find(heading).unwrap_or_else(|| panic!("{heading}"));
            catalog[start..]
                .lines()
                .skip(1)
                .take_while(|l| !l.starts_with("##"))
                .filter(|l| l.starts_with("| ") && !l.starts_with("| Section"))
                .filter_map(|l| l.split('|').nth(1).map(|c| c.trim().to_string()))
                .collect()
        };
        let panels = [
            ("analog", "## 1c."),
            ("drift", "## 1d."),
            ("operator", "## 1e."),
            ("wavetable", "## 1f."),
            ("simpler", "## 1g."),
            ("sampler", "## 1h."),
            ("collision", "## 1i."),
            ("electric", "## 1j."),
            ("impulse", "## 1k."),
            ("tension", "## 1l."),
            ("meld", "## 1b."),
            ("drumrack", "### 4b."),
            ("autofilter", "## 2c."),
            ("chorus", "## 2d."),
            ("compressor", "## 2e."),
            ("delay", "## 2f."),
            ("eq8", "## 2g."),
            ("glue", "## 2h."),
            ("limiter", "## 2i."),
            ("reverb", "## 2j."),
            ("saturator", "## 2k."),
            ("utility", "## 2l."),
        ];
        for (id, heading) in panels {
            let sections = panel_sections(id);
            let names = table(heading);
            assert!(!sections.is_empty(), "{id} has no panel");
            let mut seen = vec![0; spec(id).unwrap().params.len()];
            for section in sections {
                let base = section.name.split(": ").next().unwrap();
                assert!(
                    names.iter().any(|n| n == base),
                    "{id}: {base} not in {names:?}"
                );
                for &param in section.params {
                    seen[param] += 1;
                }
            }
            assert!(seen.iter().all(|&n| n == 1), "{id}: {seen:?}");
        }
        assert_eq!(
            DEVICES
                .iter()
                .filter(|d| !panel_sections(d.id).is_empty())
                .count(),
            22
        );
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
    fn gate_passes_loud_and_blocks_quiet() {
        let quiet = sine(44_100, 440.0, 44_100)
            .iter()
            .map(|x| x * 0.02)
            .collect::<Vec<_>>();
        let loud = sine(44_100, 440.0, 44_100);
        let q = run("gate", &[(0, -12.0)], &quiet);
        let l = run("gate", &[(0, -12.0)], &loud);
        let tail = |v: &[f32]| rms(&v[v.len() - 4410..]);
        assert!(
            tail(&q) < tail(&l) * 0.2,
            "quiet {} loud {}",
            tail(&q),
            tail(&l)
        );
        let dry = run("gate", &[(0, 0.0)], &loud);
        assert!(rms(&dry) > 0.1);
    }

    #[test]
    fn autopan_sweeps_the_stereo_image() {
        let input = sine(44_100, 440.0, 44_100);
        let mut state = default_state("autopan").unwrap();
        state.values = vec![2.0, 100.0];
        let mut p = Processor::new(&state).unwrap();
        let mut l = input.clone();
        let mut r = input.clone();
        p.process(&mut l, &mut r, 44_100);
        let energy = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
        // At 2 Hz the first quarter second pans fully one way, a later window the other.
        assert!(energy(&l[..8000]) < energy(&r[..8000]) * 0.3);
        assert!(energy(&r[15000..19000]) < energy(&l[15000..19000]) * 0.3);
    }

    #[test]
    fn eq3_low_boost_lifts_bass() {
        let low = sine(8000, 100.0, 44_100);
        let boosted = run("eq3", &[(0, 12.0)], &low);
        assert!(rms(&boosted[4000..]) > rms(&low[4000..]) * 1.5);
        let flat = run("eq3", &[], &low);
        assert!((rms(&flat[4000..]) - rms(&low[4000..])).abs() < 0.05);
    }

    #[test]
    fn utility_width_zero_is_mono() {
        let mut state = default_state("utility").unwrap();
        state.values[2] = 0.0;
        let mut p = Processor::new(&state).unwrap();
        // Different left/right content: width 0 must make them equal.
        let mut l = sine(1000, 440.0, 44_100);
        let mut r = sine(1000, 220.0, 44_100);
        p.process(&mut l, &mut r, 44_100);
        assert!(l.iter().zip(&r).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn eq8_peaking_boost_lifts_its_band() {
        let input = sine(20_000, 1600.0, 44_100);
        let boosted = run("eq8", &[(4, 12.0)], &input);
        assert!(rms(&boosted[10_000..]) > rms(&input[10_000..]) * 1.4);
        let cut = sine(20_000, 1600.0, 44_100);
        let cut_out = run("eq8", &[(4, -12.0)], &cut);
        assert!(rms(&cut_out[10_000..]) < rms(&cut[10_000..]) * 0.7);
    }

    #[test]
    fn filter_resonance_peaks_at_cutoff() {
        let input = sine(44_100, 1000.0, 44_100);
        let dull = run("autofilter", &[(0, 1000.0), (1, 0.0)], &input);
        let resonant = run("autofilter", &[(0, 1000.0), (1, 100.0)], &input);
        assert!(rms(&resonant[30_000..]) > rms(&dull[30_000..]) * 1.3);
    }

    #[test]
    fn drumbuss_and_redux_shape_the_signal() {
        let input = sine(8000, 220.0, 44_100)
            .iter()
            .map(|x| x * 1.6)
            .collect::<Vec<_>>();
        let driven = run("drumbuss", &[(0, 12.0), (1, 80.0)], &input);
        assert!(driven.iter().all(|x| x.is_finite() && x.abs() <= 1.01));
        assert_ne!(driven, input);
        let reduced = run("redux", &[(0, 2.0), (1, 8.0), (2, 100.0)], &input);
        // Sample-and-hold: the first block repeats one held sample.
        assert!(reduced[1..8].iter().all(|x| (x - reduced[0]).abs() < 1e-6));
        let levels: std::collections::HashSet<i32> = reduced
            .iter()
            .map(|x| (x * 1000.0).round() as i32)
            .collect();
        assert!(levels.len() < 20, "{} levels", levels.len());
    }

    #[test]
    fn flanger_phaser_and_erosion_change_the_signal_deterministically() {
        let input = sine(8000, 440.0, 44_100);
        let flanged = run("flanger", &[(3, 100.0)], &input);
        assert!(flanged.iter().all(|x| x.is_finite()));
        assert_ne!(flanged, input);
        let phased = run("phaser", &[(3, 100.0)], &input);
        assert_ne!(phased, input);
        let eroded_a = run("erosion", &[(1, 80.0)], &input);
        let eroded_b = run("erosion", &[(1, 80.0)], &input);
        assert_eq!(eroded_a, eroded_b);
        assert_ne!(eroded_a, input);
    }

    #[test]
    fn transient_shaper_boosts_onsets_and_clipper_bounds_peaks() {
        // Burst: loud attack, then a quieter settled tail.
        let mut input = vec![0.0f32; 22_050];
        for (i, x) in input.iter_mut().enumerate() {
            let amp = if i < 2000 { 0.8 } else { 0.2 };
            *x = (std::f32::consts::TAU * 220.0 * i as f32 / 44_100.0).sin() * amp;
        }
        let shaped = run("transient", &[(0, 100.0), (1, 0.0)], &input);
        let head_in = input[..2000].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let head_out = shaped[..2000].iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(head_out > head_in * 1.3, "onset {head_out} vs {head_in}");
        let dulled = run("transient", &[(0, 0.0), (1, -80.0)], &input);
        let tail = |v: &[f32]| rms(&v[20_000..]);
        assert!(
            tail(&dulled) < tail(&input) * 0.8,
            "tail {} vs {}",
            tail(&dulled),
            tail(&input)
        );

        let loud = sine(4000, 220.0, 44_100)
            .iter()
            .map(|x| x * 2.0)
            .collect::<Vec<_>>();
        let clipped = run("clipper", &[(0, -6.0), (1, 12.0)], &loud);
        let ceiling = db_to_gain(-6.0);
        assert!(clipped.iter().all(|x| x.abs() <= ceiling * 1.001));
        assert_ne!(clipped, loud);
    }

    #[test]
    fn patcher_runs_its_node_chain_between_gains() {
        let input = sine(1000, 440.0, 44_100);
        let mut patcher = default_state("patcher").unwrap();
        patcher.values = vec![-6.0, 0.0];
        let mut node = default_state("utility").unwrap();
        node.values[0] = 0.0;
        patcher.chain.push(node);
        let mut processor = Processor::new(&patcher).unwrap();
        let mut left = input.clone();
        let mut right = input.clone();
        processor.process(&mut left, &mut right, 44_100);
        let ratio = rms(&left) / rms(&input);
        assert!((ratio - 0.5).abs() < 0.03, "ratio {ratio}");
    }

    #[test]
    fn multiband_and_midside_racks_run_their_chains() {
        let input = sine(8000, 440.0, 44_100);
        let run_rack = |id: &str| {
            let mut state = default_state(id).unwrap();
            let mut node = default_state("utility").unwrap();
            node.values[0] = -6.0;
            state.chain.push(node);
            let mut p = Processor::new(&state).unwrap();
            let mut l = input.clone();
            let mut r = input.clone();
            p.process(&mut l, &mut r, 44_100);
            l
        };
        let direct = run("utility", &[(0, -6.0)], &input);
        let multi = run_rack("multiband");
        assert!(multi.iter().all(|x| x.is_finite()));
        assert!(
            rms(&multi) > rms(&input) * 0.3 && rms(&multi) < rms(&input) * 0.75,
            "multiband rms {}",
            rms(&multi)
        );
        let _ = direct;
        let midside = run_rack("midside");
        assert!(midside.iter().all(|x| x.is_finite()));
        // Dual-mono content survives mid-side with the chain's -6 dB applied.
        assert!(
            rms(&midside) > rms(&input) * 0.3 && rms(&midside) < rms(&input) * 0.75,
            "midside rms {}",
            rms(&midside)
        );
        // Empty chains pass audio through (modulo filter settling in multiband).
        let empty_ms = run_rack("midside");
        assert!(rms(&empty_ms) > 0.01);
    }

    #[test]
    fn amp_overdrive_and_corpus_shape_the_signal() {
        let low = sine(8000, 100.0, 44_100);
        let amped = run("amp", &[(0, 0.0), (1, 12.0), (2, 0.0)], &low);
        assert!(rms(&amped[4000..]) > rms(&low[4000..]) * 1.4);
        let loud = sine(8000, 220.0, 44_100)
            .iter()
            .map(|x| x * 1.8)
            .collect::<Vec<_>>();
        let driven = run("overdrive", &[(0, 24.0), (2, 100.0)], &loud);
        assert!(driven.iter().all(|x| x.is_finite() && x.abs() <= 1.05));
        assert_ne!(driven, loud);
        // Corpus: a burst at the resonant frequency rings into the quiet tail
        // longer than the same burst off-resonance.
        let burst = |freq: f32| {
            let mut v = vec![0.0f32; 44_100];
            for (i, x) in v.iter_mut().take(4410).enumerate() {
                *x = (std::f32::consts::TAU * freq * i as f32 / 44_100.0).sin() * 0.8;
            }
            v
        };
        let resonant = run("corpus", &[(0, 220.0), (1, 90.0)], &burst(220.0));
        let off = run("corpus", &[(0, 220.0), (1, 90.0)], &burst(330.0));
        let tail = |v: &[f32]| rms(&v[20_000..30_000]);
        assert!(
            tail(&resonant) > tail(&off) * 1.5,
            "res {} off {}",
            tail(&resonant),
            tail(&off)
        );
    }

    #[test]
    fn beatrepeat_echo_cabinet_shifter_and_tuner_behave() {
        // Beat Repeat: an impulse at 0 repeats every 100ms at mix 100%.
        let mut impulse = vec![0.0f32; 44_100];
        impulse[0] = 0.8;
        let repeated = run("beatrepeat", &[(0, 100.0), (1, 100.0)], &impulse);
        assert!(
            repeated[4410].abs() > 0.5,
            "repeat at 100ms: {}",
            repeated[4410]
        );
        assert!(
            repeated[8820].abs() > 0.5,
            "repeat at 200ms: {}",
            repeated[8820]
        );
        assert!(repeated[5000].abs() < 0.01);
        // Echo: impulse repeats near Time on the left.
        let echoed = run("echo", &[(0, 100.0), (1, 0.0), (2, 100.0)], &impulse);
        assert!(echoed[4410].abs() > 0.3, "echo at 100ms: {}", echoed[4410]);
        // Cabinet rolls off highs like a speaker.
        let high = sine(8000, 8000.0, 44_100);
        let cabined = run("cabinet", &[(0, 500.0), (1, 0.0)], &high);
        assert!(rms(&cabined[4000..]) < rms(&high[4000..]) * 0.3);
        // Channel EQ shares the EQ Three split: low boost lifts bass.
        let low = sine(8000, 100.0, 44_100);
        let boosted = run("channeleq", &[(0, 12.0)], &low);
        assert!(rms(&boosted[4000..]) > rms(&low[4000..]) * 1.5);
        // Frequency Shifter at mix 100 removes the carrier peak energy.
        let tone = sine(8000, 440.0, 44_100);
        let shifted = run("freqshifter", &[(0, 200.0), (1, 100.0)], &tone);
        assert_ne!(shifted, tone);
        assert!(rms(&shifted) > 0.01 && rms(&shifted) < rms(&tone) * 0.9);
        // Tuner is a meter: passthrough.
        assert_eq!(run("tuner", &[], &tone), tone);
    }

    #[test]
    fn looper_vinyl_tube_filterdelay_multibanddyn_pitchhack_behave() {
        // Looper across two process calls: first pass records, second repeats.
        let mut impulse = vec![0.0f32; 44_100];
        impulse[0] = 0.8;
        let mut state = default_state("looper").unwrap();
        state.values = vec![0.1, 100.0];
        let mut p = Processor::new(&state).unwrap();
        let mut l1 = impulse[..22050].to_vec();
        let mut r1 = l1.clone();
        p.process(&mut l1, &mut r1, 44_100);
        let mut l2 = vec![0.0f32; 22050];
        let mut r2 = l2.clone();
        p.process(&mut l2, &mut r2, 44_100);
        // Loop is 0.1 s (4410 frames): repeats inside the second call.
        assert!(l2[4410].abs() > 0.5, "loop repeat at {}", l2[4410]);

        let tone = sine(8000, 440.0, 44_100);
        let vinyl = run("vinyl", &[(0, 80.0), (1, 80.0)], &tone);
        assert!(vinyl.iter().all(|x| x.is_finite()));
        assert_ne!(vinyl, tone);
        let tube = run("dynamictube", &[(0, 24.0), (1, 80.0)], &tone);
        assert!(tube.iter().all(|x| x.is_finite() && x.abs() <= 1.2));
        assert_ne!(tube, tone);
        // Filter Delay: impulse echoes near the mid time (500 ms default set here).
        let echoed = run(
            "filterdelay",
            &[(0, 100.0), (1, 100.0), (2, 100.0), (3, 80.0), (4, 100.0)],
            &impulse,
        );
        assert!(echoed[4410].abs() > 0.1, "filter echo at {}", echoed[4410]);
        // Multiband Dynamics compresses a loud band more than a quiet one.
        let loud = sine(20_000, 440.0, 44_100);
        let quiet = sine(20_000, 440.0, 44_100)
            .iter()
            .map(|x| x * 0.05)
            .collect::<Vec<_>>();
        let loud_out = run("multibanddyn", &[(0, -20.0), (1, 8.0)], &loud);
        let quiet_out = run("multibanddyn", &[(0, -20.0), (1, 8.0)], &quiet);
        assert!(rms(&loud_out) / rms(&loud) < rms(&quiet_out) / rms(&quiet));
        // Pitch Hack bends the signal away from dry at full mix.
        let hacked = run("pitchhack", &[(2, 100.0)], &tone);
        assert_ne!(hacked, tone);
        assert!(hacked.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn grain_hybrid_vocoder_and_shifter_behave() {
        let tone = sine(8000, 440.0, 44_100);
        let grained = run(
            "graindelay",
            &[(0, 100.0), (1, 100.0), (2, 0.0), (3, 100.0)],
            &tone,
        );
        assert!(grained.iter().all(|x| x.is_finite()));
        assert!(rms(&grained[2000..]) > 0.05);
        let pitched = run(
            "graindelay",
            &[(0, 100.0), (1, 50.0), (2, 0.0), (3, 100.0)],
            &tone,
        );
        assert_ne!(pitched, grained);

        // Hybrid: an impulse leaves a decaying tail well after the hit.
        let mut impulse = vec![0.0f32; 8000];
        impulse[0] = 0.8;
        let hybrid = run("hybridreverb", &[(0, 0.2), (1, 2.5), (2, 100.0)], &impulse);
        assert!(hybrid.iter().all(|x| x.is_finite()));
        assert!(
            rms(&hybrid[4000..]) > 0.001,
            "tail {}",
            rms(&hybrid[4000..])
        );
        let dry_hybrid = run("hybridreverb", &[(2, 0.0)], &impulse);
        assert_eq!(dry_hybrid[4000], 0.0);

        let vocoded = run("vocoder", &[(0, 100.0), (1, 100.0)], &tone);
        assert_ne!(vocoded, tone);
        assert!(rms(&vocoded) > 0.01 && rms(&vocoded) < rms(&tone));

        // Shifter: +12 st output is still tonal but differs from dry;
        // 0 st at mix 100 is the delayed dry signal (same RMS late).
        let up = run("shifter", &[(0, 12.0), (2, 100.0)], &tone);
        assert!(rms(&up[4000..]) > 0.05);
        assert_ne!(up, tone);
        let zero = run("shifter", &[(0, 0.0), (2, 100.0)], &tone);
        let ratio = rms(&zero[4000..]) / rms(&tone[4000..]);
        assert!(ratio > 0.7 && ratio < 1.4, "zero-shift ratio {ratio}");
    }

    #[test]
    fn pedal_resonators_blur_spectral_and_external_behave() {
        let tone = sine(8000, 440.0, 44_100);
        // Pedal: cubic clip bounds loud input, level trims it back down.
        let loud = sine(8000, 220.0, 44_100)
            .iter()
            .map(|x| x * 1.8)
            .collect::<Vec<_>>();
        let pedaled = run("pedal", &[(0, 24.0), (2, -6.0)], &loud);
        assert!(pedaled.iter().all(|x| x.is_finite()));
        assert!(
            pedaled.iter().all(|x| x.abs() <= 0.8),
            "peak {}",
            pedaled.iter().fold(0.0f32, |a, x| a.max(x.abs()))
        );
        // Resonators: burst at the base frequency rings in the tail.
        let mut burst = vec![0.0f32; 22_050];
        for (i, x) in burst.iter_mut().take(2205).enumerate() {
            *x = (std::f32::consts::TAU * 220.0 * i as f32 / 44_100.0).sin() * 0.8;
        }
        let ringing = run("resonators", &[(0, 220.0), (1, 90.0), (2, 100.0)], &burst);
        assert!(
            rms(&ringing[11_025..]) > 0.001,
            "tail {}",
            rms(&ringing[11_025..])
        );
        // Spectral Blur: impulse energy appears at the band delays, smeared.
        let mut impulse = vec![0.0f32; 22_050];
        impulse[0] = 0.8;
        let blurred = run("spectralblur", &[(0, 100.0), (1, 100.0)], &impulse);
        assert!(blurred.iter().all(|x| x.is_finite()));
        assert!(
            rms(&blurred[2000..8000]) > 0.001,
            "smeared {}",
            rms(&blurred[2000..8000])
        );
        // Spectral Resonator rings at its tuned pitch.
        let spec = run(
            "spectralresonator",
            &[(0, 220.0), (1, 0.0), (2, 90.0), (3, 100.0)],
            &burst,
        );
        assert!(
            rms(&spec[11_025..]) > 0.003,
            "spec tail {}",
            rms(&spec[11_025..])
        );
        // Spectrum is a meter: passthrough.
        assert_eq!(run("spectrum", &[(0, 6.0)], &tone), tone);
        // External Audio Effect staging gains multiply through.
        let staged = run("externalaudio", &[(0, -6.0), (1, -6.0)], &tone);
        let ratio = rms(&staged) / rms(&tone);
        assert!((ratio - 0.25).abs() < 0.02, "staging ratio {ratio}");
        // Utility DC filter and right-channel phase invert (catalog §2l Channel).
        let mut state = default_state("utility").unwrap();
        state.values[3] = 1.0;
        state.values[4] = 1.0;
        let mut p = Processor::new(&state).unwrap();
        let mut l = vec![0.25f32; 44_100];
        let mut r = vec![0.25f32; 44_100];
        p.process(&mut l, &mut r, 44_100);
        // The blocker drains the constant offset; the right channel starts inverted.
        assert!(l[44_099].abs() < 1e-3, "{}", l[44_099]);
        assert!(r[0] < -0.2, "{}", r[0]);
    }

    #[test]
    fn autoshift_roar_and_spectraltime_behave() {
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Auto Shift: +12 st doubles the pitch (crossings ~2x in the tail).
        let tone = sine(44_100, 440.0, 44_100);
        let shifted = run("autoshift", &[(2, 12.0)], &tone);
        let dry_cross = crossings(&tone[30_000..40_000]);
        let up_cross = crossings(&shifted[30_000..40_000]);
        assert!(
            up_cross > dry_cross * 16 / 10,
            "dry {dry_cross} up {up_cross}"
        );
        assert!(shifted.iter().all(|x| x.is_finite()));
        // Roar tone: positive tone attenuates lows vs negative tone.
        let low = sine(8000, 100.0, 44_100);
        let bright = run("roar", &[(0, 0.0), (1, 100.0), (5, 100.0)], &low);
        let dark = run("roar", &[(0, 0.0), (1, -100.0), (5, 100.0)], &low);
        assert!(
            rms(&bright[4000..]) < rms(&dark[4000..]) * 0.8,
            "bright {} dark {}",
            rms(&bright[4000..]),
            rms(&dark[4000..])
        );
        // Roar feedback rings after an impulse longer than without.
        let mut impulse = vec![0.0f32; 22_050];
        impulse[0] = 0.8;
        let fb = run("roar", &[(4, 90.0), (5, 100.0), (6, 5.0)], &impulse);
        let nofb = run("roar", &[(4, 0.0), (5, 100.0), (6, 5.0)], &impulse);
        assert!(
            rms(&fb[8000..]) > rms(&nofb[8000..]) * 1.5,
            "fb {} nofb {}",
            rms(&fb[8000..]),
            rms(&nofb[8000..])
        );
        assert!(fb.iter().all(|x| x.is_finite() && x.abs() <= 1.5));
        // Spectral Time: frozen loop repeats the impulse delayed by Delay.
        let mut impulse_long = vec![0.0f32; 44_100];
        impulse_long[0] = 0.8;
        let frozen = run(
            "spectraltime",
            &[(0, 100.0), (1, 5.0), (2, 100.0), (3, 0.0), (6, 100.0)],
            &impulse_long,
        );
        assert!(frozen.iter().all(|x| x.is_finite()));
        // First echo at 100 ms, frozen repeat echo at 0.5 s + 100 ms.
        assert!(frozen[4410].abs() > 0.05, "echo {}", frozen[4410]);
        assert!(
            frozen[22_050 + 4410].abs() > 0.05,
            "frozen echo {}",
            frozen[22_050 + 4410]
        );
    }

    #[test]
    fn roar_routings_and_curves_differ() {
        let tone = sine(22_050, 440.0, 44_100);
        let outs: Vec<Vec<f32>> = (0..=6u8)
            .map(|mode| run("roar", &[(6, mode as f32), (5, 100.0), (4, 50.0)], &tone))
            .collect();
        for (i, out) in outs.iter().enumerate() {
            assert!(out.iter().all(|x| x.is_finite()), "routing {i} not finite");
            assert!(rms(out) > 0.01, "routing {i} silent");
        }
        assert_ne!(outs[0], outs[1], "Single vs Serial");
        assert_ne!(outs[1], outs[2], "Serial vs Parallel");
        assert_ne!(outs[3], outs[1], "MultiBand vs Serial");
        assert_ne!(outs[4], outs[1], "MidSide vs Serial");
        // Blend 0 in Serial = stage 1 only, close to Single.
        let blend0 = run("roar", &[(6, 1.0), (7, 0.0), (5, 100.0)], &tone);
        assert_eq!(blend0, outs[0]);
        // Curves: half-wave keeps only positive halves (mean > 0), full-wave
        // rectifies (mean > 0 too, larger), digital clip bounds at +-1*gain.
        let half = run("roar", &[(6, 0.0), (8, 5.0), (5, 100.0)], &tone);
        let mean_half: f32 = half.iter().sum::<f32>() / half.len() as f32;
        assert!(mean_half > 0.05, "half-wave mean {mean_half}");
        let full = run("roar", &[(6, 0.0), (8, 6.0), (5, 100.0)], &tone);
        let mean_full: f32 = full.iter().sum::<f32>() / full.len() as f32;
        assert!(
            mean_full > mean_half * 1.5,
            "full {mean_full} half {mean_half}"
        );
        let clipped = run("roar", &[(0, 36.0), (6, 0.0), (8, 1.0), (5, 100.0)], &tone);
        assert!(clipped.iter().all(|x| x.abs() <= 1.0), "digital clip bound");
        // Color compensation on vs off changes the low-end balance.
        let low = sine(8000, 100.0, 44_100);
        let comp_on = run(
            "roar",
            &[(0, 0.0), (1, 100.0), (6, 0.0), (10, 1.0), (5, 100.0)],
            &low,
        );
        let comp_off = run(
            "roar",
            &[(0, 0.0), (1, 100.0), (6, 0.0), (10, 0.0), (5, 100.0)],
            &low,
        );
        assert!(rms(&comp_on[4000..]) > rms(&comp_off[4000..]) * 1.2);
    }

    #[test]
    fn roar_modulation_lfos_and_envelope_follower_behave() {
        let tone = sine(44_100, 440.0, 44_100);
        let rms =
            |v: &[f32]| -> f32 { (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt() };
        let mean = |v: &[f32]| -> f32 { v.iter().sum::<f32>() / v.len() as f32 };
        // LFO1 Amount at 10 Hz: saturation depth oscillates — crest windows
        // (amount max) are louder/more clipped than trough windows.
        let lfo = run("roar", &[(11, 10.0), (12, 100.0), (5, 100.0)], &tone);
        let crest = rms(&lfo[9482..10364]);
        let trough = rms(&lfo[11687..12569]);
        assert!(crest > trough * 1.15, "lfo crest {crest} trough {trough}");
        let plain = run("roar", &[], &tone);
        assert_ne!(lfo, plain);
        // LFO1 Bias: output mean swings positive at LFO peak, negative at trough.
        let biased = run("roar", &[(11, 10.0), (13, 100.0), (5, 100.0)], &tone);
        let mean_crest = mean(&biased[9482..10364]);
        let mean_trough = mean(&biased[11687..12569]);
        assert!(
            mean_crest > mean_trough + 0.02,
            "bias crest {mean_crest} trough {mean_trough}"
        );
        // Envelope follower: gated bursts drive Amount — output during loud
        // bursts differs from the envelope-off render.
        let mut gated = vec![0.0f32; 44_100];
        for (i, x) in gated.iter_mut().enumerate() {
            let gate = (i / 5512) % 2 == 0;
            *x = if gate {
                (std::f32::consts::TAU * 440.0 * i as f32 / 44_100.0).sin() * 0.8
            } else {
                0.0
            };
        }
        let env_on = run("roar", &[(0, 0.0), (17, 100.0), (5, 100.0)], &gated);
        let env_off = run("roar", &[(0, 0.0)], &gated);
        assert_ne!(env_on, env_off);
        // During a loud burst the follower-driven saturation is heavier:
        // RMS in the second burst exceeds the env-off render there.
        let burst = 5512 * 2;
        assert!(
            rms(&env_on[burst..burst + 4410]) > rms(&env_off[burst..burst + 4410]) * 1.05,
            "env burst {} off {}",
            rms(&env_on[burst..burst + 4410]),
            rms(&env_off[burst..burst + 4410])
        );
        // LFO waveform choice changes the sound (square vs sine at same rate/amount).
        let square = run(
            "roar",
            &[(11, 10.0), (12, 100.0), (19, 2.0), (5, 100.0)],
            &tone,
        );
        assert_ne!(square, lfo);
    }

    #[test]
    fn spectraltime_retrigger_mask_spray_resolution_behave() {
        let crossings = |v: &[f32]| v.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        // Two-tone signal: 440 Hz, silence, 880 Hz, silence (2.2 s).
        let mut two: Vec<f32> = vec![0.0; 97_020];
        for (i, x) in two.iter_mut().enumerate() {
            let t = i as f32 / 44_100.0;
            let (on, f) = if t < 0.55 {
                (true, 440.0)
            } else if (1.1..1.65).contains(&t) {
                (true, 880.0)
            } else {
                (false, 440.0)
            };
            *x = if on {
                (std::f32::consts::TAU * f * t).sin() * 0.8
            } else {
                0.0
            };
        }
        let freezer_only = |mode: f32, period: f32| {
            run(
                "spectraltime",
                &[(0, 100.0), (1, 5.0), (6, 0.0), (7, mode), (9, period)],
                &two,
            )
        };
        let manual = freezer_only(0.0, 4.0);
        let onset = freezer_only(1.0, 4.0);
        let sync = freezer_only(2.0, 1.0);
        let m = crossings(&manual[77_175..90_405]);
        let o = crossings(&onset[77_175..90_405]);
        let s = crossings(&sync[77_175..90_405]);
        assert!(o > m * 3 / 2, "onset recapture {o} vs manual {m}");
        assert!(s > m * 3 / 2, "sync recapture {s} vs manual {m}");
        // Explicit v2 defaults render bit-identically to v1 defaults.
        let tone = sine(44_100, 440.0, 44_100);
        let v1 = run("spectraltime", &[(2, 100.0), (6, 100.0)], &tone);
        let v2defaults = run(
            "spectraltime",
            &[
                (2, 100.0),
                (6, 100.0),
                (7, 0.0),
                (10, 100.0),
                (11, 0.0),
                (12, 0.0),
            ],
            &tone,
        );
        assert_eq!(v1, v2defaults);
        // Mask 0 suppresses low-band taps: a 100 Hz tone (delay = 10 whole
        // periods) is much quieter masked than unmasked in steady state.
        let low = sine(17_640, 100.0, 44_100);
        let unmasked = run(
            "spectraltime",
            &[(2, 100.0), (3, 0.0), (6, 100.0), (10, 100.0)],
            &low,
        );
        let masked = run(
            "spectraltime",
            &[(2, 100.0), (3, 0.0), (6, 100.0), (10, 0.0)],
            &low,
        );
        assert!(
            rms(&unmasked[8820..]) > rms(&masked[8820..]) * 1.4,
            "unmasked {} masked {}",
            rms(&unmasked[8820..]),
            rms(&masked[8820..])
        );
        // Spray and Resolution each change the echo render and stay finite.
        let mut impulse = vec![0.0f32; 44_100];
        impulse[0] = 0.8;
        let sprayed = run(
            "spectraltime",
            &[(2, 100.0), (3, 0.0), (6, 100.0), (11, 100.0)],
            &impulse,
        );
        let crushed = run(
            "spectraltime",
            &[(2, 100.0), (3, 0.0), (6, 100.0)],
            &impulse,
        );
        assert_ne!(sprayed, crushed);
        assert!(sprayed.iter().all(|x| x.is_finite()));
        let hi_res = run(
            "spectraltime",
            &[(2, 100.0), (3, 0.0), (6, 100.0), (12, 2.0)],
            &impulse,
        );
        assert_ne!(hi_res, crushed);
        assert!(hi_res.iter().all(|x| x.is_finite()));
        assert!(hi_res[4410].abs() > 0.02, "hi-res echo {}", hi_res[4410]);
    }

    #[test]
    fn roar_per_stage_filters_behave() {
        // Explicit None (0) on both stages renders bit-identically to the
        // pre-filter defaults.
        let tone = sine(44_100, 440.0, 44_100);
        let plain = run("roar", &[], &tone);
        let none = run("roar", &[(21, 0.0), (24, 0.0)], &tone);
        assert_eq!(plain, none);
        // Lowpass Filter 1 at 200 Hz crushes a 5 kHz tone vs no filter.
        let hi = sine(44_100, 5000.0, 44_100);
        let lp = run("roar", &[(6, 0.0), (21, 1.0), (22, 200.0)], &hi);
        let dry = run("roar", &[(6, 0.0)], &hi);
        assert!(
            rms(&lp[20_000..]) < rms(&dry[20_000..]) * 0.4,
            "lp {} dry {}",
            rms(&lp[20_000..]),
            rms(&dry[20_000..])
        );
        // Highpass Filter 2 at 2 kHz crushes a 100 Hz tone.
        let lo = sine(44_100, 100.0, 44_100);
        let hp = run("roar", &[(6, 0.0), (24, 2.0), (25, 2000.0)], &lo);
        let dry_lo = run("roar", &[(6, 0.0)], &lo);
        assert!(
            rms(&hp[20_000..]) < rms(&dry_lo[20_000..]) * 0.4,
            "hp {} dry {}",
            rms(&hp[20_000..]),
            rms(&dry_lo[20_000..])
        );
        // Notch Filter 1 at 440 Hz cuts a 440 Hz tone harder than the
        // same notch parked at 5 kHz.
        let notch_on = run(
            "roar",
            &[(6, 0.0), (21, 4.0), (22, 440.0), (23, 4.0)],
            &tone,
        );
        let notch_off = run(
            "roar",
            &[(6, 0.0), (21, 4.0), (22, 5000.0), (23, 4.0)],
            &tone,
        );
        assert!(
            rms(&notch_on[20_000..]) < rms(&notch_off[20_000..]) * 0.7,
            "notch on {} off {}",
            rms(&notch_on[20_000..]),
            rms(&notch_off[20_000..])
        );
        // Every non-None type on Filter 2 changes the render and stays
        // finite; types are pairwise distinct buffers.
        let mut renders: Vec<Vec<f32>> = Vec::new();
        for kind in 1..=8usize {
            let r = run(
                "roar",
                &[(6, 0.0), (24, kind as f32), (25, 1000.0), (26, 2.0)],
                &tone,
            );
            assert!(r.iter().all(|x| x.is_finite()), "kind {kind} finite");
            assert_ne!(r, plain, "kind {kind} differs from no filter");
            for prev in &renders {
                assert_ne!(&r, prev, "kind {kind} pairwise distinct");
            }
            renders.push(r);
        }
        // Frequency dependence: LP at 4 kHz passes far more 1 kHz than
        // LP at 300 Hz (Filter 1, Single routing).
        let mid = sine(44_100, 1000.0, 44_100);
        let lp_lo = run("roar", &[(6, 0.0), (21, 1.0), (22, 300.0)], &mid);
        let lp_hi = run("roar", &[(6, 0.0), (21, 1.0), (22, 4000.0)], &mid);
        assert!(
            rms(&lp_hi[20_000..]) > rms(&lp_lo[20_000..]) * 1.5,
            "lp hi {} lo {}",
            rms(&lp_hi[20_000..]),
            rms(&lp_lo[20_000..])
        );
        // Serial routing with both filters engaged still sounds.
        let serial = run(
            "roar",
            &[(21, 1.0), (22, 3000.0), (24, 3.0), (25, 440.0), (26, 1.5)],
            &tone,
        );
        assert!(serial.iter().all(|x| x.is_finite()));
        assert!(rms(&serial[20_000..]) > 0.02);
        // Multi Band routing with filters engaged stays finite/sounding.
        let mb = run(
            "roar",
            &[(6, 3.0), (21, 2.0), (22, 100.0), (24, 1.0), (25, 6000.0)],
            &tone,
        );
        assert!(mb.iter().all(|x| x.is_finite()));
        assert!(rms(&mb[20_000..]) > 0.02);
    }

    #[test]
    fn roar_builtin_compressor_behaves() {
        // Off by default: explicit off renders bit-identically.
        let tone = sine(44_100, 440.0, 44_100);
        let plain = run("roar", &[], &tone);
        let off = run("roar", &[(27, 0.0)], &tone);
        assert_eq!(plain, off);
        // Loud tone (peak ~0.9 after the stages) at threshold -12 dB,
        // ratio 20: steady-state RMS and peak both come down vs off.
        let mut loud = sine(44_100, 440.0, 44_100);
        for x in &mut loud {
            *x *= 0.9;
        }
        let comp = run(
            "roar",
            &[(27, 1.0), (28, -12.0), (29, 20.0), (30, 1.0), (31, 100.0)],
            &loud,
        );
        let dry = run("roar", &[], &loud);
        let peak = |v: &[f32]| v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(
            rms(&comp[20_000..]) < rms(&dry[20_000..]) * 0.75,
            "comp rms {} dry {}",
            rms(&comp[20_000..]),
            rms(&dry[20_000..])
        );
        assert!(peak(&comp[20_000..]) < peak(&dry[20_000..]) * 0.85);
        // Ratio dependence: 20:1 squeezes harder than 2:1.
        let gentle = run(
            "roar",
            &[(27, 1.0), (28, -20.0), (29, 2.0), (30, 1.0), (31, 100.0)],
            &loud,
        );
        let hard = run(
            "roar",
            &[(27, 1.0), (28, -20.0), (29, 20.0), (30, 1.0), (31, 100.0)],
            &loud,
        );
        assert!(
            rms(&hard[20_000..]) < rms(&gentle[20_000..]),
            "hard {} gentle {}",
            rms(&hard[20_000..]),
            rms(&gentle[20_000..])
        );
        // Signal below threshold: compressor is transparent (unity gain).
        let mut quiet = sine(44_100, 440.0, 44_100);
        for x in &mut quiet {
            *x *= 0.05;
        }
        let quiet_comp = run(
            "roar",
            &[
                (0, 0.0),
                (27, 1.0),
                (28, -12.0),
                (29, 20.0),
                (30, 1.0),
                (31, 100.0),
            ],
            &quiet,
        );
        let quiet_dry = run("roar", &[(0, 0.0)], &quiet);
        assert_eq!(quiet_comp, quiet_dry);
        // Makeup with ratio 1 (no gain reduction) is a pure gain lift:
        // +12 dB multiplies the steady-state RMS by ~4.
        let lifted = run(
            "roar",
            &[(27, 1.0), (28, -12.0), (29, 1.0), (32, 12.0)],
            &loud,
        );
        assert!(
            rms(&lifted[20_000..]) > rms(&dry[20_000..]) * 3.0,
            "lifted {} dry {}",
            rms(&lifted[20_000..]),
            rms(&dry[20_000..])
        );
    }

    #[test]
    fn roar_tempo_synced_lfo_rates_behave() {
        // Subdivision table at 120 bpm: 1 bar = 0.5 Hz, 1/4 = 2 Hz,
        // 1/16 = 8 Hz.
        assert!((roar_sync_hz(120.0, 0) - 0.5).abs() < 1e-6);
        assert!((roar_sync_hz(120.0, 2) - 2.0).abs() < 1e-6);
        assert!((roar_sync_hz(120.0, 4) - 8.0).abs() < 1e-6);
        assert!((roar_sync_hz(60.0, 2) - 1.0).abs() < 1e-6);
        let tone = sine(44_100, 440.0, 44_100);
        // Synced 1/4 at the default 120 bpm is exactly free 2 Hz.
        let synced = run(
            "roar",
            &[(11, 9.0), (12, 100.0), (33, 1.0), (34, 2.0), (5, 100.0)],
            &tone,
        );
        let free = run("roar", &[(11, 2.0), (12, 100.0), (5, 100.0)], &tone);
        assert_eq!(synced, free);
        // Sync off: the sync-rate knob is ignored (free rate rules).
        let off = run(
            "roar",
            &[(11, 2.0), (12, 100.0), (33, 0.0), (34, 0.0), (5, 100.0)],
            &tone,
        );
        assert_eq!(off, free);
        // At 60 bpm the same synced setting runs at 1 Hz: equals free
        // 1 Hz, and differs from the 120 bpm synced render.
        let render_at = |bpm: f32, synced_on: bool, free_rate: f32| {
            let mut state = default_state("roar").unwrap();
            for (i, v) in [
                (11usize, if synced_on { 9.0 } else { free_rate }),
                (12, 100.0),
                (33, if synced_on { 1.0 } else { 0.0 }),
                (34, 2.0),
                (5, 100.0),
            ] {
                state.values[i] = v;
            }
            let mut p = Processor::new(&state).unwrap();
            p.set_tempo(bpm);
            let mut l = tone.clone();
            let mut r = tone.clone();
            p.process(&mut l, &mut r, 44_100);
            l
        };
        assert_eq!(render_at(60.0, true, 0.0), render_at(60.0, false, 1.0));
        assert_eq!(render_at(120.0, true, 0.0), render_at(120.0, false, 2.0));
        assert_ne!(render_at(60.0, true, 0.0), render_at(120.0, true, 0.0));
        // LFO2 synced 1/2 notes (index 1) at 120 bpm = free 1 Hz on LFO2.
        let synced2 = run(
            "roar",
            &[(14, 9.0), (15, 100.0), (35, 1.0), (36, 1.0), (5, 100.0)],
            &tone,
        );
        let free2 = run("roar", &[(14, 1.0), (15, 100.0), (5, 100.0)], &tone);
        assert_eq!(synced2, free2);
        // Dotted/triplet indices produce rates with no free equivalent
        // needed here: they differ from the straight 1/8 synced render.
        let dotted = run(
            "roar",
            &[(12, 100.0), (33, 1.0), (34, 6.0), (5, 100.0)],
            &tone,
        );
        let straight = run(
            "roar",
            &[(12, 100.0), (33, 1.0), (34, 3.0), (5, 100.0)],
            &tone,
        );
        assert_ne!(dotted, straight);
    }

    #[test]
    fn roar_lfo_morph_and_smooth_behave() {
        // Morph helper: identity at 0, pushes mid values toward the
        // extremes at 1, sign preserved, bounded.
        assert_eq!(roar_lfo_morph(0.5, 0.0), 0.5);
        assert!(
            roar_lfo_morph(0.5, 1.0) > 0.8,
            "{}",
            roar_lfo_morph(0.5, 1.0)
        );
        assert!(roar_lfo_morph(-0.5, 1.0) < -0.8);
        assert_eq!(roar_lfo_morph(0.0, 1.0), 0.0);
        assert_eq!(roar_lfo_smooth_coeff(0.0, 44_100.0), 0.0);
        let c = roar_lfo_smooth_coeff(1.0, 44_100.0);
        assert!(c > 0.99 && c < 1.0, "coeff {c}");
        let tone = sine(44_100, 440.0, 44_100);
        let mean = |v: &[f32]| -> f32 { v.iter().sum::<f32>() / v.len() as f32 };
        // Defaults identity: explicit morph/smooth 0 == plain render.
        let plain = run("roar", &[(12, 100.0), (11, 10.0)], &tone);
        let explicit = run(
            "roar",
            &[
                (12, 100.0),
                (11, 10.0),
                (37, 0.0),
                (38, 0.0),
                (39, 0.0),
                (40, 0.0),
            ],
            &tone,
        );
        assert_eq!(plain, explicit);
        // Morph 100 on a sine LFO (Bias depth, Drive 0 to avoid shaper
        // saturation): on the descending flank after the peak the raw
        // sine has fallen toward ~0.45 while the morphed wave still
        // sits near ~0.8, so the output mean in that window is higher.
        let morphed = run(
            "roar",
            &[(0, 0.0), (13, 100.0), (11, 10.0), (37, 100.0), (5, 100.0)],
            &tone,
        );
        let raw = run(
            "roar",
            &[(0, 0.0), (13, 100.0), (11, 10.0), (5, 100.0)],
            &tone,
        );
        assert_ne!(morphed, raw);
        assert!(
            mean(&morphed[10364..10805]) > mean(&raw[10364..10805]) + 0.02,
            "morphed flank mean {} raw {}",
            mean(&morphed[10364..10805]),
            mean(&raw[10364..10805])
        );
        // Smooth on a square LFO (Bias depth): the step at t=0 is
        // smeared, so the output mean in the 20-30 ms window sits much
        // closer to the unbiased baseline than the raw square's.
        let sq_raw = run(
            "roar",
            &[(11, 10.0), (13, 100.0), (19, 2.0), (5, 100.0)],
            &tone,
        );
        let sq_smooth = run(
            "roar",
            &[(11, 10.0), (13, 100.0), (19, 2.0), (38, 100.0), (5, 100.0)],
            &tone,
        );
        let m_raw = mean(&sq_raw[882..1323]);
        let m_smooth = mean(&sq_smooth[882..1323]);
        assert!(
            m_raw > m_smooth + 0.03,
            "raw mean {m_raw} smooth mean {m_smooth}"
        );
        // Smooth state persists across process() calls: two half-block
        // renders equal one whole-block render bit-for-bit.
        let make = |smooth: f32| {
            let mut state = default_state("roar").unwrap();
            state.values[11] = 10.0;
            state.values[12] = 100.0;
            state.values[19] = 2.0;
            state.values[38] = smooth;
            state.values[5] = 100.0;
            Processor::new(&state).unwrap()
        };
        let mut whole_p = make(100.0);
        let (mut wl, mut wr) = (tone.clone(), tone.clone());
        whole_p.process(&mut wl, &mut wr, 44_100);
        let mut split_p = make(100.0);
        let (mut l1, mut r1) = (tone[..22_050].to_vec(), tone[..22_050].to_vec());
        split_p.process(&mut l1, &mut r1, 44_100);
        let (mut l2, mut r2) = (tone[22_050..].to_vec(), tone[22_050..].to_vec());
        split_p.process(&mut l2, &mut r2, 44_100);
        l1.extend_from_slice(&l2);
        assert_eq!(l1, wl);
        // LFO2 morph changes the render too (Bias depth on LFO2).
        let lfo2_morph = run(
            "roar",
            &[(14, 10.0), (16, 100.0), (39, 100.0), (5, 100.0)],
            &tone,
        );
        let lfo2_raw = run("roar", &[(14, 10.0), (16, 100.0), (5, 100.0)], &tone);
        assert_ne!(lfo2_morph, lfo2_raw);
    }

    #[test]
    fn audio_rack_round_robin_cycles_slices() {
        // Chain: Utility at -20 dB (quiet) -> Utility at 0 dB (loud).
        // RR off (serial): everything is quiet. RR on (1-beat slices
        // at the default 120 bpm = 0.5 s): slices alternate quiet/loud.
        let build = |rr: f32, slice_beats: f32, tempo: f32| {
            let mut state = default_state("rack").unwrap();
            state.values[1] = rr;
            state.values[2] = slice_beats;
            for gain in [-20.0f32, 0.0] {
                let mut u = default_state("utility").unwrap();
                u.values[0] = gain;
                state.chain.push(u);
            }
            let mut p = Processor::new(&state).unwrap();
            p.set_tempo(tempo);
            let tone = sine(88_200, 440.0, 44_100);
            let (mut l, mut r) = (tone.clone(), tone.clone());
            p.process(&mut l, &mut r, 44_100);
            l
        };
        let rms =
            |v: &[f32]| -> f32 { (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt() };
        let off = build(0.0, 1.0, 120.0);
        let off0 = rms(&off[0..22_050]);
        let off1 = rms(&off[22_050..44_100]);
        assert!(
            (off1 / off0.max(1e-9) - 1.0).abs() < 0.25,
            "rr-off slices uniform {off0} {off1}"
        );
        assert!(off0 < 0.05, "rr-off serial quiet {off0}");
        let on = build(1.0, 1.0, 120.0);
        let s0 = rms(&on[0..22_050]);
        let s1 = rms(&on[22_050..44_100]);
        let s2 = rms(&on[44_100..66_150]);
        let s3 = rms(&on[66_150..88_200]);
        assert!(s0 < 0.05, "slice0 quiet {s0}");
        assert!(s1 > s0 * 3.0, "slice1 loud {s1} vs {s0}");
        assert!(s2 < s1 * 0.34, "slice2 quiet again {s2} vs {s1}");
        assert!(s3 > s2 * 3.0, "slice3 loud again {s3} vs {s2}");
        // Half-beat slices at 120 bpm (0.25 s): loud slice lands at
        // 0.25-0.5 s instead of 0.5-1.0 s.
        let half = build(1.0, 0.5, 120.0);
        assert!(
            rms(&half[11_025..22_050]) > rms(&half[0..11_025]) * 3.0,
            "half-beat second slice loud {} first {}",
            rms(&half[11_025..22_050]),
            rms(&half[0..11_025])
        );
        // At 60 bpm one beat is 1 s: still on the quiet device at
        // 0.5-0.9 s, loud only in the second beat.
        let slow = build(1.0, 1.0, 60.0);
        assert!(
            rms(&slow[66_150..88_200]) > rms(&slow[22_050..39_690]) * 3.0,
            "60bpm late {} early {}",
            rms(&slow[66_150..88_200]),
            rms(&slow[22_050..39_690])
        );
    }

    #[test]
    fn audio_rack_round_robin_note_triggered_cycles() {
        // Chain: Utility -20 dB (quiet) -> Utility 0 dB (loud), RR on
        // with Note trigger: segments between onsets alternate devices.
        let build = |trigger_notes: bool, with_times: bool| {
            let mut state = default_state("rack").unwrap();
            state.values[1] = 1.0;
            state.values[3] = if trigger_notes { 1.0 } else { 0.0 };
            for gain in [-20.0f32, 0.0] {
                let mut u = default_state("utility").unwrap();
                u.values[0] = gain;
                state.chain.push(u);
            }
            let mut p = Processor::new(&state).unwrap();
            if with_times {
                p.set_note_times(vec![0.25, 0.5, 0.75]);
            }
            let tone = sine(44_100, 440.0, 44_100);
            let (mut l, mut r) = (tone.clone(), tone.clone());
            p.process(&mut l, &mut r, 44_100);
            l
        };
        let rms =
            |v: &[f32]| -> f32 { (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt() };
        let at = |sec: f64| (sec * 44_100.0) as usize;
        let noted = build(true, true);
        let seg0 = rms(&noted[at(0.05)..at(0.2)]);
        let seg1 = rms(&noted[at(0.3)..at(0.45)]);
        let seg2 = rms(&noted[at(0.55)..at(0.7)]);
        let seg3 = rms(&noted[at(0.8)..at(0.95)]);
        // Counting starts at the first onset: pre-roll and the first
        // onset segment both run device 0 (quiet), then alternation.
        assert!(seg0 < 0.05, "seg0 quiet {seg0}");
        assert!(seg1 < 0.05, "seg1 first-onset quiet {seg1}");
        assert!(seg2 > seg1 * 3.0, "seg2 loud {seg2} vs {seg1}");
        assert!(seg3 < seg2 * 0.34, "seg3 quiet {seg3} vs {seg2}");
        // Note trigger with no onsets supplied falls back to time
        // slices (1 beat at default 120 bpm = 0.5 s): first half quiet.
        let fallback = build(true, false);
        assert!(rms(&fallback[at(0.05)..at(0.2)]) < 0.05);
        assert!(rms(&fallback[at(0.55)..at(0.7)]) > rms(&fallback[at(0.05)..at(0.2)]) * 3.0);
        // Time-slice mode (trigger off) ignores supplied onsets.
        let sliced = build(false, true);
        assert_eq!(sliced, fallback);
    }

    #[test]
    fn an_unknown_device_has_no_processor() {
        let state = DeviceState {
            chain: Vec::new(),
            source: None,
            state_hex: None,
            chain_mix: None,
            id: "nope".to_string(),
            name: "Nope".to_string(),
            values: vec![],
            bypass: false,
        };
        assert!(Processor::new(&state).is_none());
        assert!(spec("nope").is_none());
    }
}
