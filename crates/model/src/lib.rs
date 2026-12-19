//! The Live Set model: tracks, clips, transport values, undo and the `.ablt` file format.
//!
//! Every change goes through [`LiveSet::edit`], which stores a snapshot for undo. That is our own
//! format, not Ableton's `.als`; `.als` is read-only and arrives in M13.

pub mod als;
pub mod library;

use serde::{Deserialize, Serialize};

/// The kind of a track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Audio,
    Midi,
    Return,
    Group,
    Main,
}

impl TrackKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Midi => "MIDI",
            Self::Return => "Return",
            Self::Group => "Group",
            Self::Main => "Main",
        }
    }

    pub fn can_hold_clips(self) -> bool {
        matches!(self, Self::Audio | Self::Midi)
    }
}

/// The kind of a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Audio,
    Midi,
    /// A step-sequencer clip: one step per sixteenth at the Set tempo.
    Step,
}

/// One step-sequencer step. A `None` pitch is a rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub pitch: Option<u8>,
    pub velocity: u8,
    /// Fraction of the step length that sounds, 0..1.
    pub gate: f64,
    /// Retrigger the pitch this many times inside the gate, 1..16.
    #[serde(default = "default_repeat")]
    pub repeat: u8,
    /// Probability the step sounds on a pass, 0..1 (deterministic per seed).
    #[serde(default = "default_chance")]
    pub chance: f64,
    /// Timing offset in beats (negative pulls the step earlier).
    #[serde(default)]
    pub shift_beats: f64,
}

fn default_repeat() -> u8 {
    1
}

fn default_chance() -> f64 {
    1.0
}

fn default_seed() -> u64 {
    1
}

impl Default for Step {
    fn default() -> Self {
        Self {
            pitch: None,
            velocity: 0,
            gate: 0.8,
            repeat: 1,
            chance: 1.0,
            shift_beats: 0.0,
        }
    }
}

/// How a warped clip stretches its audio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WarpMode {
    #[default]
    Beats,
    Tones,
    Texture,
    RePitch,
    Complex,
    ComplexPro,
}

impl WarpMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Beats => "Beats",
            Self::Tones => "Tones",
            Self::Texture => "Texture",
            Self::RePitch => "Re-Pitch",
            Self::Complex => "Complex",
            Self::ComplexPro => "Complex Pro",
        }
    }

    pub fn from_label(text: &str) -> Option<Self> {
        let key: String = text
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        match key.as_str() {
            "beats" => Some(Self::Beats),
            "tones" => Some(Self::Tones),
            "texture" => Some(Self::Texture),
            "repitch" => Some(Self::RePitch),
            "complex" => Some(Self::Complex),
            "complexpro" => Some(Self::ComplexPro),
            _ => None,
        }
    }
}

/// One warp marker: a beat position and the source frame it plays from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub beat: f64,
    pub sample: f64,
}

/// One MIDI note. Times are in quarter notes from the clip start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub pitch: u8,
    pub start: f64,
    pub duration: f64,
    pub velocity: u8,
}

/// One clip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: u64,
    pub name: String,
    pub kind: ClipKind,
    /// Start of the clip, in seconds, for rendering. Arrangement placement in bars comes later.
    pub start: f64,
    pub length: f64,
    pub color: u8,
    /// Path to a WAV file, or `None` for an empty clip.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// Play the audio at the Set tempo instead of its own tempo.
    #[serde(default)]
    pub warp: bool,
    /// Tempo the audio was recorded at, in BPM.
    #[serde(default = "default_bpm")]
    pub original_bpm: f64,
    #[serde(default)]
    pub warp_mode: WarpMode,
    /// Markers stay sorted by beat. An empty list uses the tempo ratio.
    #[serde(default)]
    pub warp_markers: Vec<WarpMarker>,
    /// Steps of a step-sequencer clip, in order. Empty for other clip kinds.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Seed for deterministic per-step chance rolls.
    #[serde(default = "default_seed")]
    pub step_seed: u64,
    /// Swing amount 0..1: odd steps are delayed by up to half a step.
    #[serde(default)]
    pub swing: f64,
    /// Play steps in reverse order.
    #[serde(default)]
    pub step_reverse: bool,
    /// Step playback-rate multiplier (2.0 plays steps twice as fast).
    #[serde(default = "default_step_rate")]
    pub step_rate: f64,
    /// Groove timing amount 0..1 applied to note starts at render time.
    #[serde(default)]
    pub groove_amount: f64,
}

fn default_step_rate() -> f64 {
    1.0
}

fn default_bpm() -> f64 {
    120.0
}

/// One device in a track's chain. Values are raw parameter values in the device's own units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceState {
    pub id: String,
    pub name: String,
    pub values: Vec<f32>,
    #[serde(default)]
    pub bypass: bool,
    /// Devices inside a rack, in chain order.
    #[serde(default)]
    pub chain: Vec<DeviceState>,
    /// For a hosted plugin device (`clap:<plugin-id>`): the library path.
    #[serde(default)]
    pub source: Option<String>,
    /// For a hosted plugin device: saved plugin state, hex-encoded.
    #[serde(default)]
    pub state_hex: Option<String>,
    /// For a Drum Rack pad chain: the MIDI note it receives.
    #[serde(default)]
    pub receive: Option<u8>,
    /// For a Drum Rack pad chain: its choke group (1-16); members cut each other.
    #[serde(default)]
    pub choke: Option<u8>,
    /// For an Instrument Rack chain: the notes and velocities it plays.
    #[serde(default)]
    pub zone: Option<Zone>,
}

/// An Instrument Rack chain's key and velocity zone, both ends inclusive
/// (manual §26.6.2-3).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub keys: [u8; 2],
    pub velocities: [u8; 2],
}

impl Zone {
    /// Whether a note at `pitch` and `velocity` passes this zone.
    pub fn contains(&self, pitch: u8, velocity: u8) -> bool {
        (self.keys[0]..=self.keys[1]).contains(&pitch)
            && (self.velocities[0]..=self.velocities[1]).contains(&velocity)
    }
}

/// One automation point: time in seconds from the Set start, value in the target's unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutomationPoint {
    pub time: f64,
    pub value: f32,
}

/// One automated control, for example `volume` or `device:0:0`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutomationLane {
    pub target: String,
    pub points: Vec<AutomationPoint>,
}

/// One modulator: a sine that moves a device parameter between min and max.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modulation {
    pub target: String,
    pub rate_hz: f64,
    pub depth: f32,
    pub min: f32,
    pub max: f32,
}

fn default_curve() -> f64 {
    1.0
}

/// One macro knob on a track. Value runs from 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub value: f32,
    /// Draw and toggle this macro as a button (0 or 1) instead of a knob.
    #[serde(default)]
    pub is_button: bool,
}

/// A macro knob mapped to one device parameter over a range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroMapping {
    pub macro_index: usize,
    pub device: usize,
    pub param: usize,
    pub min: f32,
    pub max: f32,
    /// Mapping curve exponent: the macro value is raised to this power
    /// before it sweeps the parameter. 1.0 is linear.
    #[serde(default = "default_curve")]
    pub curve: f64,
}

fn default_input() -> String {
    "None".to_string()
}

fn default_output() -> String {
    "Master".to_string()
}

/// One tempo automation point: at `beat` quarters, the tempo is `bpm`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoPoint {
    pub beat: f64,
    pub bpm: f64,
}

/// One time-signature change point: at `beat` quarters, the signature changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignaturePoint {
    pub beat: f64,
    pub signature: (u8, u8),
}

/// The arrangement loop brace, in quarter notes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoopBrace {
    pub enabled: bool,
    pub start_beats: f64,
    pub length_beats: f64,
}

impl Default for LoopBrace {
    fn default() -> Self {
        Self {
            enabled: false,
            start_beats: 0.0,
            length_beats: 16.0,
        }
    }
}

/// One track with its mixer values and clips.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: u64,
    pub name: String,
    pub kind: TrackKind,
    pub color: u8,
    /// Group this track belongs to, if any. Grouping is structural only.
    #[serde(default)]
    pub group_id: Option<u64>,
    /// Input routing label: a source token such as `Ext-In`, `All-Ins` or `None`.
    #[serde(default = "default_input")]
    pub input: String,
    /// Output routing label: `Master`, a return name, or `None` for no direct output.
    #[serde(default = "default_output")]
    pub output: String,
    pub volume: f32,
    pub pan: f32,
    /// Send levels to the return tracks, in return-track order. 0 is off, 1 is unity.
    #[serde(default)]
    pub sends: Vec<f32>,
    pub mute: bool,
    pub solo: bool,
    pub arm: bool,
    pub clips: Vec<Clip>,
    #[serde(default)]
    pub devices: Vec<DeviceState>,
    #[serde(default)]
    pub automation: Vec<AutomationLane>,
    #[serde(default)]
    pub macros: Vec<Macro>,
    #[serde(default)]
    pub macro_mappings: Vec<MacroMapping>,
    #[serde(default)]
    pub modulation: Vec<Modulation>,
}

impl Track {
    fn new(id: u64, name: String, kind: TrackKind, color: u8) -> Self {
        Self {
            id,
            name,
            kind,
            color,
            group_id: None,
            input: match kind {
                TrackKind::Audio => "Ext-In".to_string(),
                TrackKind::Midi => "All-Ins".to_string(),
                _ => "None".to_string(),
            },
            output: default_output(),
            volume: 0.85,
            pan: 0.0,
            sends: Vec::new(),
            mute: false,
            solo: false,
            arm: false,
            clips: Vec::new(),
            devices: Vec::new(),
            automation: Vec::new(),
            macros: Vec::new(),
            macro_mappings: Vec::new(),
            modulation: Vec::new(),
        }
    }
}

/// The persisted part of a Set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetState {
    pub name: String,
    pub tempo: f64,
    pub signature: (u8, u8),
    pub tracks: Vec<Track>,
    pub main: Track,
    /// Arrangement loop brace.
    #[serde(default)]
    pub loop_brace: LoopBrace,
    /// Punch-in point in seconds for arrangement recording, if set.
    #[serde(default)]
    pub punch_in: Option<f64>,
    /// Punch-out point in seconds for arrangement recording, if set.
    #[serde(default)]
    pub punch_out: Option<f64>,
    /// Tempo automation points, sorted by beat. Empty means the single Set tempo.
    #[serde(default)]
    pub tempo_points: Vec<TempoPoint>,
    /// Time-signature change points, sorted by beat.
    #[serde(default)]
    pub signature_points: Vec<SignaturePoint>,
    next_id: u64,
}

impl Default for SetState {
    fn default() -> Self {
        let mut state = Self {
            name: "Untitled".to_string(),
            tempo: 120.0,
            signature: (4, 4),
            tracks: Vec::new(),
            main: Track::new(0, "Main".to_string(), TrackKind::Main, 7),
            loop_brace: LoopBrace::default(),
            punch_in: None,
            punch_out: None,
            tempo_points: Vec::new(),
            signature_points: Vec::new(),
            next_id: 1,
        };
        state.push_track(TrackKind::Audio);
        state
    }
}

impl SetState {
    fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn push_track(&mut self, kind: TrackKind) -> u64 {
        let id = self.next_id();
        let count = self.tracks.iter().filter(|t| t.kind == kind).count() + 1;
        let name = format!("{count} {}", kind.label());
        let color = self.tracks.len() as u8 % 8;
        self.tracks.push(Track::new(id, name, kind, color));
        id
    }
}

/// A Set plus its undo and redo history.
#[derive(Clone, Debug)]
pub struct LiveSet {
    state: SetState,
    undo: Vec<SetState>,
    redo: Vec<SetState>,
}

impl Default for LiveSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors from model edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelError {
    TrackNotFound(u64),
    ClipNotFound(u64),
    TrackCannotHoldClips(TrackKind),
    BadTempo,
    BadJson(String),
    DeviceNotFound(usize),
    ParamNotFound(usize),
    NotAMidiClip(u64),
    NoteNotFound(usize),
    BadTime,
    MacroNotFound(usize),
    NotARack(usize),
    ReturnNotFound(usize),
    BadLoop,
    BadPunch,
    BadRouting,
    WarpMarkerNotFound(usize),
    TooManyMacros,
    BadCurve,
    BadStepCount,
    NotAStepClip(u64),
    BadSignature,
    BadRate,
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "track {id} not found"),
            Self::ClipNotFound(id) => write!(f, "clip {id} not found"),
            Self::TrackCannotHoldClips(kind) => {
                write!(f, "a {} track cannot hold clips", kind.label())
            }
            Self::BadTempo => write!(f, "tempo must be between 20 and 999"),
            Self::BadTime => write!(f, "time must not be negative"),
            Self::MacroNotFound(index) => write!(f, "macro {index} not found"),
            Self::NotARack(index) => write!(f, "device {index} is not a rack"),
            Self::ReturnNotFound(index) => write!(f, "return track {index} not found"),
            Self::BadLoop => write!(f, "loop needs a non-negative start and a positive length"),
            Self::BadPunch => write!(f, "punch needs 0 <= in < out"),
            Self::BadRouting => write!(f, "routing labels must not be empty"),
            Self::WarpMarkerNotFound(index) => write!(f, "warp marker {index} not found"),
            Self::TooManyMacros => write!(f, "a track holds at most 32 macros"),
            Self::BadCurve => write!(f, "mapping curve must be a positive number"),
            Self::BadStepCount => write!(f, "a step clip holds 8 to 128 steps"),
            Self::NotAStepClip(id) => write!(f, "clip {id} is not a step-sequencer clip"),
            Self::BadSignature => write!(
                f,
                "signature needs 1-32 beats and a power-of-two denominator 1-32"
            ),
            Self::BadRate => write!(f, "step rate must be between 0.25 and 4"),
            Self::BadJson(err) => write!(f, "cannot read the Set: {err}"),
            Self::DeviceNotFound(index) => write!(f, "device {index} not found"),
            Self::ParamNotFound(index) => write!(f, "parameter {index} not found"),
            Self::NotAMidiClip(id) => write!(f, "clip {id} is not a MIDI clip"),
            Self::NoteNotFound(index) => write!(f, "note {index} not found"),
        }
    }
}

impl LiveSet {
    pub fn new() -> Self {
        Self {
            state: SetState::default(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn state(&self) -> &SetState {
        &self.state
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Apply one edit and store a snapshot for undo. A no-op edit stores nothing.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut SetState) -> R) -> R {
        let before = self.state.clone();
        let out = f(&mut self.state);
        if self.state != before {
            if self.undo.len() >= 200 {
                self.undo.remove(0);
            }
            self.undo.push(before);
            self.redo.clear();
        }
        out
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(previous) => {
                self.redo.push(std::mem::replace(&mut self.state, previous));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(&mut self.state, next));
                true
            }
            None => false,
        }
    }

    pub fn set_tempo(&mut self, tempo: f64) -> Result<(), ModelError> {
        if !(20.0..=999.0).contains(&tempo) {
            return Err(ModelError::BadTempo);
        }
        self.edit(|s| s.tempo = tempo);
        Ok(())
    }

    /// Insert or replace the tempo automation point at `beat`.
    pub fn set_tempo_point(&mut self, beat: f64, bpm: f64) -> Result<(), ModelError> {
        if !(20.0..=999.0).contains(&bpm) {
            return Err(ModelError::BadTempo);
        }
        if beat < 0.0 || !beat.is_finite() {
            return Err(ModelError::BadTime);
        }
        self.edit(|s| {
            if let Some(point) = s.tempo_points.iter_mut().find(|p| p.beat == beat) {
                point.bpm = bpm;
            } else {
                s.tempo_points.push(TempoPoint { beat, bpm });
                s.tempo_points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            }
        });
        Ok(())
    }

    /// Insert or replace the signature change point at `beat`.
    pub fn set_signature_point(
        &mut self,
        beat: f64,
        signature: (u8, u8),
    ) -> Result<(), ModelError> {
        let (n, d) = signature;
        if beat < 0.0 || !beat.is_finite() {
            return Err(ModelError::BadTime);
        }
        if !(1..=32).contains(&n) || !(1..=32).contains(&d) || !d.is_power_of_two() {
            return Err(ModelError::BadSignature);
        }
        self.edit(|s| {
            if let Some(point) = s.signature_points.iter_mut().find(|p| p.beat == beat) {
                point.signature = signature;
            } else {
                s.signature_points.push(SignaturePoint { beat, signature });
                s.signature_points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            }
        });
        Ok(())
    }

    /// The tempo in effect at a beat position: the last point at or before
    /// it, or the Set tempo when no point applies.
    pub fn tempo_at(&self, beat: f64) -> f64 {
        let mut tempo = self.state.tempo;
        for point in &self.state.tempo_points {
            if point.beat <= beat {
                tempo = point.bpm;
            }
        }
        tempo
    }

    pub fn add_track(&mut self, kind: TrackKind) -> u64 {
        self.edit(|s| s.push_track(kind))
    }

    pub fn remove_track(&mut self, id: u64) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == id) {
            return Err(ModelError::TrackNotFound(id));
        }
        self.edit(|s| s.tracks.retain(|t| t.id != id));
        Ok(())
    }

    pub fn rename_track(&mut self, id: u64, name: &str) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == id) {
            return Err(ModelError::TrackNotFound(id));
        }
        let name = name.trim().to_string();
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == id) {
                track.name = name;
            }
        });
        Ok(())
    }

    pub fn set_track_flag(&mut self, id: u64, flag: TrackFlag, on: bool) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == id) {
            return Err(ModelError::TrackNotFound(id));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == id) {
                match flag {
                    TrackFlag::Mute => track.mute = on,
                    TrackFlag::Solo => track.solo = on,
                    TrackFlag::Arm => track.arm = on,
                }
            }
        });
        Ok(())
    }

    pub fn add_clip(&mut self, track_id: u64, name: &str, length: f64) -> Result<u64, ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if !track.kind.can_hold_clips() {
            return Err(ModelError::TrackCannotHoldClips(track.kind));
        }
        let kind = match track.kind {
            TrackKind::Midi => ClipKind::Midi,
            _ => ClipKind::Audio,
        };
        let color = track.color;
        let id = self.edit(|s| {
            let id = s.next_id();
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.clips.push(Clip {
                    id,
                    name: name.to_string(),
                    kind,
                    start: 0.0,
                    length,
                    color,
                    source: None,
                    notes: Vec::new(),
                    warp: false,
                    original_bpm: 120.0,
                    warp_mode: WarpMode::Beats,
                    warp_markers: Vec::new(),
                    steps: Vec::new(),
                    step_seed: 1,
                    swing: 0.0,
                    step_reverse: false,
                    step_rate: 1.0,
                    groove_amount: 0.0,
                });
            }
            id
        });
        Ok(id)
    }

    /// Add a step-sequencer clip on a MIDI track with a rest step per step.
    pub fn add_step_clip(
        &mut self,
        track_id: u64,
        name: &str,
        step_count: usize,
    ) -> Result<u64, ModelError> {
        if !(8..=128).contains(&step_count) {
            return Err(ModelError::BadStepCount);
        }
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if track.kind != TrackKind::Midi {
            return Err(ModelError::TrackCannotHoldClips(track.kind));
        }
        let color = track.color;
        let id = self.edit(|s| {
            let id = s.next_id();
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.clips.push(Clip {
                    id,
                    name: name.to_string(),
                    kind: ClipKind::Step,
                    start: 0.0,
                    length: step_count as f64 * 0.25,
                    color,
                    source: None,
                    notes: Vec::new(),
                    warp: false,
                    original_bpm: 120.0,
                    warp_mode: WarpMode::Beats,
                    warp_markers: Vec::new(),
                    steps: vec![Step::default(); step_count],
                    step_seed: 1,
                    swing: 0.0,
                    step_reverse: false,
                    step_rate: 1.0,
                    groove_amount: 0.0,
                });
            }
            id
        });
        Ok(id)
    }

    fn step_clip_mut(&self, clip_id: u64) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if clip.kind != ClipKind::Step {
            return Err(ModelError::NotAStepClip(clip_id));
        }
        Ok(())
    }

    /// Resize a step clip to 8..=128 steps, padding with rests or truncating.
    pub fn set_step_count(&mut self, clip_id: u64, count: usize) -> Result<(), ModelError> {
        if !(8..=128).contains(&count) {
            return Err(ModelError::BadStepCount);
        }
        self.step_clip_mut(clip_id)?;
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.steps.resize(count, Step::default());
                }
            }
        });
        Ok(())
    }

    /// Set one step, growing the step list with rests when needed.
    pub fn set_step(&mut self, clip_id: u64, index: usize, step: Step) -> Result<(), ModelError> {
        self.step_clip_mut(clip_id)?;
        let step = Step {
            pitch: step.pitch.map(|p| p.min(127)),
            velocity: step.velocity.min(127),
            gate: step.gate.clamp(0.0, 1.0),
            repeat: step.repeat.clamp(1, 16),
            chance: step.chance.clamp(0.0, 1.0),
            shift_beats: step.shift_beats,
        };
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    if index >= clip.steps.len() {
                        clip.steps.resize(index + 1, Step::default());
                    }
                    clip.steps[index] = step.clone();
                }
            }
        });
        Ok(())
    }

    /// Set a step clip's swing (0..1) and reverse playback flag.
    pub fn set_step_playback(
        &mut self,
        clip_id: u64,
        swing: f64,
        reverse: bool,
    ) -> Result<(), ModelError> {
        self.step_clip_mut(clip_id)?;
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.swing = swing.clamp(0.0, 1.0);
                    clip.step_reverse = reverse;
                }
            }
        });
        Ok(())
    }

    /// Set a step clip's playback-rate multiplier (0.25..4).
    pub fn set_step_rate(&mut self, clip_id: u64, rate: f64) -> Result<(), ModelError> {
        if !(0.25..=4.0).contains(&rate) {
            return Err(ModelError::BadRate);
        }
        self.step_clip_mut(clip_id)?;
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.step_rate = rate;
                }
            }
        });
        Ok(())
    }

    /// Set a clip's groove timing amount (0..1, clamped).
    pub fn set_groove_amount(&mut self, clip_id: u64, amount: f64) -> Result<(), ModelError> {
        if !amount.is_finite() {
            return Err(ModelError::BadTime);
        }
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.groove_amount = amount.clamp(0.0, 1.0);
                }
            }
        });
        Ok(())
    }

    /// Add an automation point. Points stay sorted by time.
    pub fn add_automation_point(
        &mut self,
        track_id: u64,
        target: &str,
        time: f64,
        value: f32,
    ) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == track_id) {
            return Err(ModelError::TrackNotFound(track_id));
        }
        if time < 0.0 {
            return Err(ModelError::BadTime);
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                let lane = match track.automation.iter_mut().find(|l| l.target == target) {
                    Some(lane) => lane,
                    None => {
                        track.automation.push(AutomationLane {
                            target: target.to_string(),
                            points: Vec::new(),
                        });
                        track.automation.last_mut().unwrap()
                    }
                };
                lane.points.push(AutomationPoint { time, value });
                lane.points.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        });
        Ok(())
    }

    /// Set the send level from a track to one return track.
    pub fn set_send(
        &mut self,
        track_id: u64,
        return_index: usize,
        level: f32,
    ) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == track_id) {
            return Err(ModelError::TrackNotFound(track_id));
        }
        let returns = self
            .state
            .tracks
            .iter()
            .filter(|t| t.kind == TrackKind::Return)
            .count();
        if return_index >= returns {
            return Err(ModelError::ReturnNotFound(return_index));
        }
        let level = level.clamp(0.0, 1.0);
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                if track.sends.len() < returns {
                    track.sends.resize(returns, 0.0);
                }
                track.sends[return_index] = level;
            }
        });
        Ok(())
    }

    /// Set the arrangement loop brace. Turning it off keeps the last range.
    pub fn set_loop(
        &mut self,
        enabled: bool,
        start_beats: f64,
        length_beats: f64,
    ) -> Result<(), ModelError> {
        if start_beats < 0.0 || length_beats <= 0.0 {
            return Err(ModelError::BadLoop);
        }
        self.edit(|s| {
            s.loop_brace = LoopBrace {
                enabled,
                start_beats,
                length_beats,
            };
        });
        Ok(())
    }

    /// Set or clear the punch range for arrangement recording, in seconds.
    pub fn set_punch(
        &mut self,
        punch_in: Option<f64>,
        punch_out: Option<f64>,
    ) -> Result<(), ModelError> {
        match (punch_in, punch_out) {
            (None, None) => {}
            (Some(i), Some(o)) if i >= 0.0 && o > i => {}
            _ => return Err(ModelError::BadPunch),
        }
        self.edit(|s| {
            s.punch_in = punch_in;
            s.punch_out = punch_out;
        });
        Ok(())
    }

    /// Set a track's input and output routing labels.
    pub fn set_routing(
        &mut self,
        track_id: u64,
        input: &str,
        output: &str,
    ) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == track_id) {
            return Err(ModelError::TrackNotFound(track_id));
        }
        let input = input.trim().to_string();
        let output = output.trim().to_string();
        if input.is_empty() || output.is_empty() {
            return Err(ModelError::BadRouting);
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.input = input;
                track.output = output;
            }
        });
        Ok(())
    }

    /// Group the named tracks under a fresh group id and return it.
    pub fn group_tracks(&mut self, ids: &[u64]) -> Result<u64, ModelError> {
        if ids.is_empty() {
            return Err(ModelError::TrackNotFound(0));
        }
        for id in ids {
            if !self.state.tracks.iter().any(|t| t.id == *id) {
                return Err(ModelError::TrackNotFound(*id));
            }
        }
        let owned: Vec<u64> = ids.to_vec();
        Ok(self.edit(|s| {
            let group = s.next_id();
            for track in &mut s.tracks {
                if owned.contains(&track.id) {
                    track.group_id = Some(group);
                }
            }
            group
        }))
    }

    /// Remove grouping from the named tracks.
    pub fn ungroup_tracks(&mut self, ids: &[u64]) -> Result<(), ModelError> {
        for id in ids {
            if !self.state.tracks.iter().any(|t| t.id == *id) {
                return Err(ModelError::TrackNotFound(*id));
            }
        }
        let owned: Vec<u64> = ids.to_vec();
        self.edit(|s| {
            for track in &mut s.tracks {
                if owned.contains(&track.id) {
                    track.group_id = None;
                }
            }
        });
        Ok(())
    }

    /// Clear solo on every track.
    pub fn unsolo_all(&mut self) {
        self.edit(|s| {
            for track in &mut s.tracks {
                track.solo = false;
            }
            s.main.solo = false;
        });
    }

    /// Replace every note of a MIDI clip, sorted by start then pitch.
    pub fn replace_notes(&mut self, clip_id: u64, mut notes: Vec<Note>) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if clip.kind != ClipKind::Midi {
            return Err(ModelError::NotAMidiClip(clip_id));
        }
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.notes = notes.clone();
                }
            }
        });
        Ok(())
    }

    /// Remove one warp marker by its sorted index.
    pub fn remove_warp_marker(&mut self, clip_id: u64, index: usize) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if index >= clip.warp_markers.len() {
            return Err(ModelError::WarpMarkerNotFound(index));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.warp_markers.remove(index);
                }
            }
        });
        Ok(())
    }

    /// Move one warp marker to a new beat/sample pair, keeping markers sorted.
    pub fn move_warp_marker(
        &mut self,
        clip_id: u64,
        index: usize,
        beat: f64,
        sample: f64,
    ) -> Result<(), ModelError> {
        if beat < 0.0 || sample < 0.0 {
            return Err(ModelError::BadTime);
        }
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if index >= clip.warp_markers.len() {
            return Err(ModelError::WarpMarkerNotFound(index));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.warp_markers[index] = WarpMarker { beat, sample };
                    clip.warp_markers.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                }
            }
        });
        Ok(())
    }

    /// Add a sine modulator for a device parameter.
    pub fn add_modulation(
        &mut self,
        track_id: u64,
        target: &str,
        rate_hz: f64,
        depth: f32,
        min: f32,
        max: f32,
    ) -> Result<(), ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == track_id) {
            return Err(ModelError::TrackNotFound(track_id));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.modulation.push(Modulation {
                    target: target.to_string(),
                    rate_hz: rate_hz.clamp(0.01, 50.0),
                    depth: depth.clamp(0.0, 1.0),
                    min,
                    max,
                });
            }
        });
        Ok(())
    }

    /// Put a device inside a rack on the track.
    pub fn add_rack_device(
        &mut self,
        track_id: u64,
        rack_index: usize,
        device: DeviceState,
    ) -> Result<usize, ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let rack = track
            .devices
            .get(rack_index)
            .ok_or(ModelError::DeviceNotFound(rack_index))?;
        if !matches!(
            rack.id.as_str(),
            "rack" | "patcher" | "multiband" | "midside" | "instrrack"
        ) {
            return Err(ModelError::NotARack(rack_index));
        }
        Ok(self.edit(|s| {
            let track = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .expect("checked");
            track.devices[rack_index].chain.push(device);
            track.devices[rack_index].chain.len() - 1
        }))
    }

    /// Add a macro knob and return its index. A track holds at most 32 macros.
    pub fn add_macro(&mut self, track_id: u64, name: &str) -> Result<usize, ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if track.macros.len() >= 32 {
            return Err(ModelError::TooManyMacros);
        }
        Ok(self.edit(|s| {
            let track = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .expect("checked");
            track.macros.push(Macro {
                name: name.to_string(),
                value: 0.0,
                is_button: false,
            });
            track.macros.len() - 1
        }))
    }

    /// Set whether a macro is drawn and toggled as a button.
    pub fn set_macro_button(
        &mut self,
        track_id: u64,
        index: usize,
        is_button: bool,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.macros.len() {
            return Err(ModelError::MacroNotFound(index));
        }
        self.edit(|s| {
            if let Some(mac) = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .and_then(|t| t.macros.get_mut(index))
            {
                mac.is_button = is_button;
            }
        });
        Ok(())
    }

    /// Move a macro to a new position, remapping its mappings with it.
    pub fn move_macro(&mut self, track_id: u64, from: usize, to: usize) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if from >= track.macros.len() {
            return Err(ModelError::MacroNotFound(from));
        }
        if to >= track.macros.len() {
            return Err(ModelError::MacroNotFound(to));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                let mac = track.macros.remove(from);
                track.macros.insert(to, mac);
                // Rebuild the old-index to new-index permutation for mappings.
                let mut order: Vec<usize> = (0..track.macros.len()).collect();
                order.remove(from);
                order.insert(to, from);
                let mut remap = vec![0usize; order.len()];
                for (new_index, old_index) in order.iter().enumerate() {
                    remap[*old_index] = new_index;
                }
                for mapping in &mut track.macro_mappings {
                    if mapping.macro_index < remap.len() {
                        mapping.macro_index = remap[mapping.macro_index];
                    }
                }
            }
        });
        Ok(())
    }

    /// Map a macro to a device parameter with a linear curve.
    pub fn map_macro(
        &mut self,
        track_id: u64,
        macro_index: usize,
        device: usize,
        param: usize,
        min: f32,
        max: f32,
    ) -> Result<(), ModelError> {
        self.map_macro_curve(
            track_id,
            MacroMapping {
                macro_index,
                device,
                param,
                min,
                max,
                curve: 1.0,
            },
        )
    }

    /// Map a macro to a device parameter. The macro sweeps the parameter from
    /// `min` to `max` along the mapping's curve: value^curve normalized to 0..1.
    pub fn map_macro_curve(
        &mut self,
        track_id: u64,
        mapping: MacroMapping,
    ) -> Result<(), ModelError> {
        if mapping.curve <= 0.0 || !mapping.curve.is_finite() {
            return Err(ModelError::BadCurve);
        }
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if mapping.macro_index >= track.macros.len() {
            return Err(ModelError::MacroNotFound(mapping.macro_index));
        }
        let device_state = track
            .devices
            .get(mapping.device)
            .ok_or(ModelError::DeviceNotFound(mapping.device))?;
        if mapping.param >= device_state.values.len() {
            return Err(ModelError::ParamNotFound(mapping.param));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.macro_mappings.push(mapping.clone());
            }
        });
        Ok(())
    }

    /// Turn a macro knob and move every parameter mapped to it.
    pub fn set_macro(&mut self, track_id: u64, index: usize, value: f32) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.macros.len() {
            return Err(ModelError::MacroNotFound(index));
        }
        let value = value.clamp(0.0, 1.0);
        // Button macros snap to fully on or off.
        let value = if track.macros[index].is_button {
            if value >= 0.5 {
                1.0
            } else {
                0.0
            }
        } else {
            value
        };
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                if let Some(mac) = track.macros.get_mut(index) {
                    mac.value = value;
                }
                let mappings: Vec<MacroMapping> = track
                    .macro_mappings
                    .iter()
                    .filter(|m| m.macro_index == index)
                    .cloned()
                    .collect();
                for mapping in mappings {
                    if let Some(device) = track.devices.get_mut(mapping.device) {
                        if let Some(slot) = device.values.get_mut(mapping.param) {
                            let shaped = value.powf(mapping.curve as f32);
                            *slot = mapping.min + (mapping.max - mapping.min) * shaped;
                        }
                    }
                }
            }
        });
        Ok(())
    }

    pub fn add_device(&mut self, track_id: u64, device: DeviceState) -> Result<usize, ModelError> {
        if !self.state.tracks.iter().any(|t| t.id == track_id) {
            return Err(ModelError::TrackNotFound(track_id));
        }
        Ok(self.edit(|s| {
            let track = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .expect("checked");
            track.devices.push(device);
            track.devices.len() - 1
        }))
    }

    pub fn remove_device(&mut self, track_id: u64, index: usize) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.devices.len() {
            return Err(ModelError::DeviceNotFound(index));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.devices.remove(index);
            }
        });
        Ok(())
    }

    /// Replace the device at `index` wholesale (preset swap), keeping its
    /// position in the chain. Undoable like every model edit.
    pub fn replace_device(
        &mut self,
        track_id: u64,
        index: usize,
        device: DeviceState,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.devices.len() {
            return Err(ModelError::DeviceNotFound(index));
        }
        self.edit(|s| {
            if let Some(track) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                track.devices[index] = device.clone();
            }
        });
        Ok(())
    }

    pub fn set_device_param(
        &mut self,
        track_id: u64,
        index: usize,
        param: usize,
        value: f32,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let device = track
            .devices
            .get(index)
            .ok_or(ModelError::DeviceNotFound(index))?;
        if param >= device.values.len() {
            return Err(ModelError::ParamNotFound(param));
        }
        self.edit(|s| {
            if let Some(device) = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .and_then(|t| t.devices.get_mut(index))
            {
                device.values[param] = value;
            }
        });
        Ok(())
    }

    /// Load `path` onto the Drum Rack pad that receives `note`: replaces the
    /// pad chain's sample, or adds `pad` (a Simpler state) as a new chain
    /// receiving `note`. One undo step.
    pub fn set_drum_pad_sample(
        &mut self,
        track_id: u64,
        rack: usize,
        note: u8,
        path: String,
        pad: DeviceState,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if track.devices.get(rack).is_none_or(|d| d.id != "drumrack") {
            return Err(ModelError::DeviceNotFound(rack));
        }
        self.edit(|s| {
            let Some(rack) = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .and_then(|t| t.devices.get_mut(rack))
            else {
                return;
            };
            match rack.chain.iter_mut().find(|c| c.receive == Some(note)) {
                Some(chain) => chain.source = Some(path),
                None => rack.chain.push(DeviceState {
                    receive: Some(note),
                    source: Some(path),
                    ..pad
                }),
            }
        });
        Ok(())
    }

    /// Put the pad receiving `note` on the track's first Drum Rack into a
    /// choke group (1-16), or out of one with `None`.
    pub fn set_drum_pad_choke(
        &mut self,
        track_id: u64,
        note: u8,
        group: Option<u8>,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let rack = track
            .devices
            .iter()
            .position(|d| d.id == "drumrack")
            .ok_or(ModelError::DeviceNotFound(0))?;
        let pad = track.devices[rack]
            .chain
            .iter()
            .position(|c| c.receive == Some(note))
            .ok_or(ModelError::DeviceNotFound(note as usize))?;
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                t.devices[rack].chain[pad].choke = group;
            }
        });
        Ok(())
    }

    /// Add a key zone to the track's Sampler at `device`: `sample` played
    /// from Root Key `root` over `zone` (§32.10.5).
    pub fn add_sampler_zone(
        &mut self,
        track_id: u64,
        device: usize,
        sample: String,
        root: u8,
        zone: Zone,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if track.devices.get(device).is_none_or(|d| d.id != "sampler") {
            return Err(ModelError::DeviceNotFound(device));
        }
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                t.devices[device].chain.push(DeviceState {
                    id: "zone".to_string(),
                    name: "Zone".to_string(),
                    values: Vec::new(),
                    bypass: false,
                    chain: Vec::new(),
                    source: Some(sample),
                    state_hex: None,
                    receive: Some(root),
                    choke: None,
                    zone: Some(zone),
                });
            }
        });
        Ok(())
    }

    /// Set the Sample Select range of zone `zone` on the track's first
    /// Sampler (§32.10.5.5), stored as the zone entry's first two values.
    pub fn set_sampler_zone_select(
        &mut self,
        track_id: u64,
        zone: usize,
        range: [u8; 2],
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let device = track
            .devices
            .iter()
            .position(|d| d.id == "sampler")
            .ok_or(ModelError::DeviceNotFound(0))?;
        if zone >= track.devices[device].chain.len() {
            return Err(ModelError::DeviceNotFound(zone));
        }
        let current = &track.devices[device].chain[zone].values;
        let fades = [2, 3].map(|i| current.get(i).copied().unwrap_or(0.0));
        let values = vec![range[0] as f32, range[1] as f32, fades[0], fades[1]];
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                t.devices[device].chain[zone].values = values;
            }
        });
        Ok(())
    }

    /// Set the key fade widths (keys below and above) of zone `zone` on the
    /// track's first Sampler (§32.10.5.3); notes there play softer.
    pub fn set_sampler_zone_fades(
        &mut self,
        track_id: u64,
        zone: usize,
        fades: [u8; 2],
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let device = track
            .devices
            .iter()
            .position(|d| d.id == "sampler")
            .ok_or(ModelError::DeviceNotFound(0))?;
        let entry = track.devices[device]
            .chain
            .get(zone)
            .ok_or(ModelError::DeviceNotFound(zone))?;
        let select = [(0, 0.0), (1, 127.0)].map(|(i, d)| entry.values.get(i).copied().unwrap_or(d));
        let values = vec![select[0], select[1], fades[0] as f32, fades[1] as f32];
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                t.devices[device].chain[zone].values = values;
            }
        });
        Ok(())
    }

    /// Set the velocity range of zone `zone` on the track's first Sampler
    /// (§32.10.5.4).
    pub fn set_sampler_zone_velocity(
        &mut self,
        track_id: u64,
        zone: usize,
        velocities: [u8; 2],
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let device = track
            .devices
            .iter()
            .position(|d| d.id == "sampler")
            .ok_or(ModelError::DeviceNotFound(0))?;
        if zone >= track.devices[device].chain.len() {
            return Err(ModelError::DeviceNotFound(zone));
        }
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                let entry = &mut t.devices[device].chain[zone];
                let mut z = entry.zone.unwrap_or(Zone {
                    keys: [0, 127],
                    velocities: [1, 127],
                });
                z.velocities = velocities;
                entry.zone = Some(z);
            }
        });
        Ok(())
    }

    /// Set the zone of chain `chain` in the track's first Instrument Rack;
    /// `None` makes it play every note.
    pub fn set_rack_chain_zone(
        &mut self,
        track_id: u64,
        chain: usize,
        zone: Option<Zone>,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        let rack = track
            .devices
            .iter()
            .position(|d| d.id == "instrrack")
            .ok_or(ModelError::DeviceNotFound(0))?;
        if chain >= track.devices[rack].chain.len() {
            return Err(ModelError::DeviceNotFound(chain));
        }
        self.edit(|s| {
            if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track_id) {
                t.devices[rack].chain[chain].zone = zone;
            }
        });
        Ok(())
    }

    /// Point a device at a file (a sample for Simpler/Impulse); `None`
    /// clears it.
    pub fn set_device_source(
        &mut self,
        track_id: u64,
        index: usize,
        source: Option<String>,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.devices.len() {
            return Err(ModelError::DeviceNotFound(index));
        }
        self.edit(|s| {
            if let Some(device) = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .and_then(|t| t.devices.get_mut(index))
            {
                device.source = source;
            }
        });
        Ok(())
    }

    pub fn set_device_bypass(
        &mut self,
        track_id: u64,
        index: usize,
        bypass: bool,
    ) -> Result<(), ModelError> {
        let track = self
            .state
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .ok_or(ModelError::TrackNotFound(track_id))?;
        if index >= track.devices.len() {
            return Err(ModelError::DeviceNotFound(index));
        }
        self.edit(|s| {
            if let Some(device) = s
                .tracks
                .iter_mut()
                .find(|t| t.id == track_id)
                .and_then(|t| t.devices.get_mut(index))
            {
                device.bypass = bypass;
            }
        });
        Ok(())
    }

    pub fn add_note(&mut self, clip_id: u64, note: Note) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if clip.kind != ClipKind::Midi {
            return Err(ModelError::NotAMidiClip(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.notes.push(note.clone());
                    clip.notes
                        .sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
                }
            }
        });
        Ok(())
    }

    pub fn remove_note(&mut self, clip_id: u64, index: usize) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if index >= clip.notes.len() {
            return Err(ModelError::NoteNotFound(index));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.notes.remove(index);
                }
            }
        });
        Ok(())
    }

    /// Snap note starts to the nearest multiple of `grid` quarter notes. Returns the count of
    /// notes that moved.
    pub fn quantize_notes(&mut self, clip_id: u64, grid: f64) -> Result<usize, ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if clip.kind != ClipKind::Midi {
            return Err(ModelError::NotAMidiClip(clip_id));
        }
        if grid <= 0.0 {
            return Ok(0);
        }
        let mut moved = 0usize;
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    for note in &mut clip.notes {
                        let snapped = (note.start / grid).round() * grid;
                        if (snapped - note.start).abs() > 1e-9 {
                            moved += 1;
                            note.start = snapped.max(0.0);
                        }
                    }
                    clip.notes
                        .sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
                }
            }
        });
        Ok(moved)
    }

    /// Move every note by `semitones`, clamped to the MIDI range.
    pub fn transpose_notes(&mut self, clip_id: u64, semitones: i32) -> Result<(), ModelError> {
        let clip = self
            .state
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .find(|c| c.id == clip_id)
            .ok_or(ModelError::ClipNotFound(clip_id))?;
        if clip.kind != ClipKind::Midi {
            return Err(ModelError::NotAMidiClip(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    for note in &mut clip.notes {
                        note.pitch = (note.pitch as i32 + semitones).clamp(0, 127) as u8;
                    }
                }
            }
        });
        Ok(())
    }

    /// Turn warping on for a clip and record the tempo its audio was made at.
    pub fn set_clip_warp(&mut self, clip_id: u64, original_bpm: f64) -> Result<(), ModelError> {
        if !(20.0..=999.0).contains(&original_bpm) {
            return Err(ModelError::BadTempo);
        }
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.warp = true;
                    clip.original_bpm = original_bpm;
                }
            }
        });
        Ok(())
    }

    /// Set the warp mode of a clip.
    pub fn set_clip_warp_mode(&mut self, clip_id: u64, mode: WarpMode) -> Result<(), ModelError> {
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.warp_mode = mode;
                }
            }
        });
        Ok(())
    }

    /// Add a warp marker. Markers stay sorted by beat.
    pub fn add_warp_marker(
        &mut self,
        clip_id: u64,
        beat: f64,
        sample: f64,
    ) -> Result<(), ModelError> {
        if beat < 0.0 || sample < 0.0 {
            return Err(ModelError::BadTime);
        }
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.warp_markers.push(WarpMarker { beat, sample });
                    clip.warp_markers.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                }
            }
        });
        Ok(())
    }

    pub fn set_clip_source(
        &mut self,
        clip_id: u64,
        source: Option<String>,
    ) -> Result<(), ModelError> {
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.source = source.clone();
                }
            }
        });
        Ok(())
    }

    pub fn set_clip_start(&mut self, clip_id: u64, start: f64) -> Result<(), ModelError> {
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                if let Some(clip) = track.clips.iter_mut().find(|c| c.id == clip_id) {
                    clip.start = start.max(0.0);
                }
            }
        });
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> Result<(), ModelError> {
        let found = self
            .state
            .tracks
            .iter()
            .any(|t| t.clips.iter().any(|c| c.id == clip_id));
        if !found {
            return Err(ModelError::ClipNotFound(clip_id));
        }
        self.edit(|s| {
            for track in &mut s.tracks {
                track.clips.retain(|c| c.id != clip_id);
            }
        });
        Ok(())
    }

    /// Serialize to our own `.ablt` JSON text.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.state).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, ModelError> {
        let state: SetState =
            serde_json::from_str(text).map_err(|e| ModelError::BadJson(e.to_string()))?;
        Ok(Self {
            state,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }
}

/// Which mixer flag to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackFlag {
    Mute,
    Solo,
    Arm,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_set_has_one_audio_track_and_a_main() {
        let set = LiveSet::new();
        assert_eq!(set.state().tracks.len(), 1);
        assert_eq!(set.state().tracks[0].name, "1 Audio");
        assert_eq!(set.state().main.kind, TrackKind::Main);
        assert!(!set.can_undo());
    }

    #[test]
    fn edits_undo_and_redo() {
        let mut set = LiveSet::new();
        set.set_tempo(90.0).unwrap();
        assert_eq!(set.state().tempo, 90.0);
        assert!(set.can_undo());
        assert!(set.undo());
        assert_eq!(set.state().tempo, 120.0);
        assert!(set.redo());
        assert_eq!(set.state().tempo, 90.0);
    }

    #[test]
    fn a_no_op_edit_is_not_stored() {
        let mut set = LiveSet::new();
        set.set_tempo(120.0).unwrap();
        assert!(!set.can_undo());
    }

    #[test]
    fn a_new_redo_is_cleared_by_an_edit() {
        let mut set = LiveSet::new();
        set.set_tempo(90.0).unwrap();
        set.undo();
        set.set_tempo(100.0).unwrap();
        assert!(!set.can_redo());
    }

    #[test]
    fn track_names_count_per_kind() {
        let mut set = LiveSet::new();
        set.add_track(TrackKind::Audio);
        let midi = set.add_track(TrackKind::Midi);
        let names: Vec<_> = set.state().tracks.iter().map(|t| t.name.clone()).collect();
        assert_eq!(names, ["1 Audio", "2 Audio", "1 MIDI"]);
        assert_eq!(set.state().tracks[2].id, midi);
    }

    #[test]
    fn clips_only_go_on_clip_tracks() {
        let mut set = LiveSet::new();
        let audio = set.state().tracks[0].id;
        assert!(set.add_clip(audio, "Bass", 4.0).is_ok());
        let ret = set.add_track(TrackKind::Return);
        assert_eq!(
            set.add_clip(ret, "x", 4.0),
            Err(ModelError::TrackCannotHoldClips(TrackKind::Return))
        );
    }

    #[test]
    fn bad_tempo_is_rejected() {
        let mut set = LiveSet::new();
        assert_eq!(set.set_tempo(5.0), Err(ModelError::BadTempo));
        assert!(!set.can_undo());
    }

    #[test]
    fn json_round_trip_keeps_everything() {
        let mut set = LiveSet::new();
        set.set_tempo(133.0).unwrap();
        let track = set.add_track(TrackKind::Midi);
        set.rename_track(track, "Lead").unwrap();
        set.add_clip(track, "Hook", 8.0).unwrap();
        let text = set.to_json();
        let back = LiveSet::from_json(&text).unwrap();
        assert_eq!(back.state(), set.state());
    }

    #[test]
    fn devices_are_added_and_their_values_change() {
        let mut set = LiveSet::new();
        let id = set.state().tracks[0].id;
        let device = DeviceState {
            id: "utility".to_string(),
            name: "Utility".to_string(),
            values: vec![0.0, 0.0],
            bypass: false,
            chain: Vec::new(),
            source: None,
            state_hex: None,
            receive: None,
            choke: None,
            zone: None,
        };
        assert_eq!(set.add_device(id, device).unwrap(), 0);
        set.set_device_param(id, 0, 0, -6.0).unwrap();
        assert_eq!(set.state().tracks[0].devices[0].values[0], -6.0);
        assert_eq!(set.remove_device(id, 0), Ok(()));
        assert!(set.state().tracks[0].devices.is_empty());
    }

    #[test]
    fn a_send_reaches_only_an_existing_return() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        assert_eq!(
            set.set_send(track, 0, 0.5),
            Err(ModelError::ReturnNotFound(0))
        );
        set.add_track(TrackKind::Return);
        set.set_send(track, 0, 0.5).unwrap();
        assert_eq!(set.state().tracks[0].sends, [0.5]);
        set.set_send(track, 0, 2.0).unwrap();
        assert_eq!(set.state().tracks[0].sends, [1.0]);
        assert!(set.set_send(track, 1, 0.5).is_err());
    }

    #[test]
    fn a_modulator_is_stored_on_the_track() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        set.add_modulation(track, "device:0:0", 2.0, 1.0, -35.0, 0.0)
            .unwrap();
        let modulation = &set.state().tracks[1].modulation[0];
        assert_eq!(modulation.rate_hz, 2.0);
        assert_eq!(modulation.max, 0.0);
        assert!(set
            .add_modulation(999, "volume", 1.0, 1.0, 0.0, 1.0)
            .is_err());
    }

    #[test]
    fn a_rack_holds_a_chain() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let rack = DeviceState {
            id: "rack".to_string(),
            name: "Audio Effect Rack".to_string(),
            values: vec![0.0],
            bypass: false,
            chain: Vec::new(),
            source: None,
            state_hex: None,
            receive: None,
            choke: None,
            zone: None,
        };
        set.add_device(track, rack).unwrap();
        let effect = DeviceState {
            id: "utility".to_string(),
            name: "Utility".to_string(),
            values: vec![0.0, 0.0, 100.0],
            bypass: false,
            chain: Vec::new(),
            source: None,
            state_hex: None,
            receive: None,
            choke: None,
            zone: None,
        };
        set.add_rack_device(track, 0, effect).unwrap();
        assert_eq!(set.state().tracks[1].devices[0].chain.len(), 1);
        assert!(set
            .add_rack_device(
                track,
                1,
                DeviceState {
                    id: "utility".to_string(),
                    name: "Utility".to_string(),
                    values: vec![0.0, 0.0, 100.0],
                    bypass: false,
                    chain: Vec::new(),
                    source: None,
                    state_hex: None,
                    receive: None,
                    choke: None,
                    zone: None,
                }
            )
            .is_err());
    }

    #[test]
    fn a_macro_sweeps_a_device_parameter() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let device = DeviceState {
            id: "utility".to_string(),
            name: "Utility".to_string(),
            values: vec![0.0, 0.0, 100.0],
            bypass: false,
            chain: Vec::new(),
            source: None,
            state_hex: None,
            receive: None,
            choke: None,
            zone: None,
        };
        set.add_device(track, device).unwrap();
        let mac = set.add_macro(track, "Tone").unwrap();
        set.map_macro(track, mac, 0, 0, -35.0, 0.0).unwrap();
        set.set_macro(track, mac, 0.5).unwrap();
        let state = set.state();
        assert_eq!(state.tracks[1].macros[0].value, 0.5);
        assert!((state.tracks[1].devices[0].values[0] + 17.5).abs() < 0.01);
        set.set_macro(track, mac, 2.0).unwrap();
        assert_eq!(set.state().tracks[1].macros[0].value, 1.0);
        assert!(set.set_macro(track, 9, 0.5).is_err());
    }

    #[test]
    fn automation_points_stay_sorted() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        set.add_automation_point(track, "volume", 2.0, -6.0)
            .unwrap();
        set.add_automation_point(track, "volume", 0.5, 0.0).unwrap();
        let lane = &set.state().tracks[1].automation[0];
        assert_eq!(lane.target, "volume");
        assert_eq!(lane.points[0].time, 0.5);
        assert_eq!(lane.points[1].time, 2.0);
        assert!(set
            .add_automation_point(track, "volume", -1.0, 0.0)
            .is_err());
        assert!(set.add_automation_point(999, "volume", 0.0, 0.0).is_err());
    }

    #[test]
    fn warp_records_the_original_tempo() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let clip = set.add_clip(track, "Loop", 4.0).unwrap();
        set.set_clip_warp(clip, 100.0).unwrap();
        let clip = &set.state().tracks[1].clips[0];
        assert!(clip.warp);
        assert_eq!(clip.original_bpm, 100.0);
        assert!(set.set_clip_warp(clip.id, 5.0).is_err());
    }

    #[test]
    fn warp_modes_and_markers_are_stored() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let clip = set.add_clip(track, "Loop", 4.0).unwrap();
        set.set_clip_warp_mode(clip, WarpMode::Texture).unwrap();
        set.add_warp_marker(clip, 4.0, 44_100.0).unwrap();
        set.add_warp_marker(clip, 0.0, 0.0).unwrap();
        let state = set.state();
        let stored = &state.tracks[1].clips[0];
        assert_eq!(stored.warp_mode, WarpMode::Texture);
        assert_eq!(stored.warp_markers[0].beat, 0.0);
        assert_eq!(stored.warp_markers[1].sample, 44_100.0);
        assert!(set.add_warp_marker(clip, -1.0, 0.0).is_err());
        assert!(set.set_clip_warp_mode(999, WarpMode::Beats).is_err());
        assert_eq!(
            WarpMode::from_label("complex pro"),
            Some(WarpMode::ComplexPro)
        );
        assert_eq!(WarpMode::from_label("Re-Pitch"), Some(WarpMode::RePitch));
        assert_eq!(WarpMode::from_label("nope"), None);
    }

    #[test]
    fn quantize_snaps_note_starts() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Q", 4.0).unwrap();
        for (start, pitch) in [(0.1, 60), (0.62, 62), (1.0, 64)] {
            set.add_note(
                clip,
                Note {
                    pitch,
                    start,
                    duration: 0.5,
                    velocity: 100,
                },
            )
            .unwrap();
        }
        let moved = set.quantize_notes(clip, 0.25).unwrap();
        assert_eq!(moved, 2);
        let notes = &set.state().tracks[1].clips[0].notes;
        assert_eq!(notes[0].start, 0.0);
        assert_eq!(notes[1].start, 0.5);
        assert_eq!(notes[2].start, 1.0);
        assert!(set.undo());
        assert_eq!(set.state().tracks[1].clips[0].notes[0].start, 0.1);
    }

    #[test]
    fn transpose_clamps_to_the_midi_range() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "T", 4.0).unwrap();
        set.add_note(
            clip,
            Note {
                pitch: 120,
                start: 0.0,
                duration: 1.0,
                velocity: 100,
            },
        )
        .unwrap();
        set.transpose_notes(clip, 12).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes[0].pitch, 127);
        set.transpose_notes(clip, -24).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes[0].pitch, 103);
    }

    #[test]
    fn loop_brace_and_punch_are_validated_and_undo() {
        let mut set = LiveSet::new();
        set.set_loop(true, 4.0, 8.0).unwrap();
        assert!(set.state().loop_brace.enabled);
        assert_eq!(set.state().loop_brace.start_beats, 4.0);
        assert_eq!(set.set_loop(true, -1.0, 8.0), Err(ModelError::BadLoop));
        assert_eq!(set.set_loop(true, 0.0, 0.0), Err(ModelError::BadLoop));
        set.set_punch(Some(1.0), Some(3.0)).unwrap();
        assert_eq!(set.state().punch_in, Some(1.0));
        assert_eq!(
            set.set_punch(Some(3.0), Some(3.0)),
            Err(ModelError::BadPunch)
        );
        assert_eq!(set.set_punch(Some(1.0), None), Err(ModelError::BadPunch));
        set.set_punch(None, None).unwrap();
        assert_eq!(set.state().punch_out, None);
        assert!(set.undo());
        assert_eq!(set.state().punch_in, Some(1.0));
    }

    #[test]
    fn routing_grouping_and_unsolo_are_stored() {
        let mut set = LiveSet::new();
        let a = set.state().tracks[0].id;
        let b = set.add_track(TrackKind::Midi);
        assert_eq!(set.state().tracks[0].input, "Ext-In");
        assert_eq!(set.state().tracks[1].input, "All-Ins");
        set.set_routing(a, "Ext-In-1", "A").unwrap();
        assert_eq!(set.state().tracks[0].output, "A");
        assert_eq!(set.set_routing(a, "", "A"), Err(ModelError::BadRouting));
        assert!(set.set_routing(999, "x", "y").is_err());
        let group = set.group_tracks(&[a, b]).unwrap();
        assert_eq!(set.state().tracks[0].group_id, Some(group));
        assert_eq!(set.state().tracks[1].group_id, Some(group));
        assert!(set.group_tracks(&[999]).is_err());
        set.ungroup_tracks(&[a]).unwrap();
        assert_eq!(set.state().tracks[0].group_id, None);
        set.set_track_flag(a, TrackFlag::Solo, true).unwrap();
        set.set_track_flag(b, TrackFlag::Solo, true).unwrap();
        set.unsolo_all();
        assert!(set.state().tracks.iter().all(|t| !t.solo));
    }

    #[test]
    fn warp_markers_move_and_remove_and_notes_replace() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "M", 4.0).unwrap();
        set.add_warp_marker(clip, 0.0, 0.0).unwrap();
        set.add_warp_marker(clip, 4.0, 44_100.0).unwrap();
        set.move_warp_marker(clip, 1, 2.0, 22_050.0).unwrap();
        let markers = &set.state().tracks[1].clips[0].warp_markers;
        assert_eq!(markers[1].beat, 2.0);
        assert_eq!(markers[1].sample, 22_050.0);
        set.remove_warp_marker(clip, 0).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].warp_markers.len(), 1);
        assert!(set.remove_warp_marker(clip, 9).is_err());
        assert!(set.move_warp_marker(clip, 9, 0.0, 0.0).is_err());
        set.replace_notes(
            clip,
            vec![Note {
                pitch: 64,
                start: 1.0,
                duration: 0.5,
                velocity: 90,
            }],
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes.len(), 1);
        assert_eq!(set.state().tracks[1].clips[0].notes[0].pitch, 64);
    }

    #[test]
    fn macro_cap_curve_button_and_reorder() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        for i in 0..32 {
            set.add_macro(track, &format!("M{i}")).unwrap();
        }
        assert_eq!(set.add_macro(track, "M32"), Err(ModelError::TooManyMacros));
        // Curve: value 0.5 with curve 2 shapes to 0.25 of the range.
        let device = DeviceState {
            id: "utility".to_string(),
            name: "Utility".to_string(),
            values: vec![0.0, 0.0, 100.0],
            bypass: false,
            chain: Vec::new(),
            source: None,
            state_hex: None,
            receive: None,
            choke: None,
            zone: None,
        };
        set.add_device(track, device).unwrap();
        set.map_macro_curve(
            track,
            MacroMapping {
                macro_index: 0,
                device: 0,
                param: 0,
                min: -35.0,
                max: 0.0,
                curve: 2.0,
            },
        )
        .unwrap();
        assert_eq!(
            set.map_macro_curve(
                track,
                MacroMapping {
                    macro_index: 0,
                    device: 0,
                    param: 0,
                    min: 0.0,
                    max: 1.0,
                    curve: 0.0,
                }
            ),
            Err(ModelError::BadCurve)
        );
        set.set_macro(track, 0, 0.5).unwrap();
        let gain = set.state().tracks[1].devices[0].values[0];
        assert!((gain - (-35.0 + 35.0 * 0.25)).abs() < 0.01, "{gain}");
        // Button macros snap.
        set.set_macro_button(track, 1, true).unwrap();
        set.set_macro(track, 1, 0.7).unwrap();
        assert_eq!(set.state().tracks[1].macros[1].value, 1.0);
        set.set_macro(track, 1, 0.2).unwrap();
        assert_eq!(set.state().tracks[1].macros[1].value, 0.0);
        // Reorder remaps: macro 0 (with the mapping) moves to index 2.
        set.move_macro(track, 0, 2).unwrap();
        let mapped = &set.state().tracks[1].macro_mappings[0];
        assert_eq!(mapped.macro_index, 2);
        assert_eq!(set.state().tracks[1].macros[2].name, "M0");
        assert!(set.move_macro(track, 99, 0).is_err());
        set.set_macro(track, 2, 1.0).unwrap();
        assert_eq!(set.state().tracks[1].devices[0].values[0], 0.0);
    }

    #[test]
    fn step_clips_are_created_sized_and_edited() {
        let mut set = LiveSet::new();
        let audio = set.state().tracks[0].id;
        assert_eq!(
            set.add_step_clip(audio, "S", 16),
            Err(ModelError::TrackCannotHoldClips(TrackKind::Audio))
        );
        let midi = set.add_track(TrackKind::Midi);
        assert_eq!(
            set.add_step_clip(midi, "S", 7),
            Err(ModelError::BadStepCount)
        );
        assert_eq!(
            set.add_step_clip(midi, "S", 129),
            Err(ModelError::BadStepCount)
        );
        let clip = set.add_step_clip(midi, "Seq", 16).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].steps.len(), 16);
        set.set_step(
            clip,
            2,
            Step {
                pitch: Some(64),
                velocity: 100,
                gate: 0.5,
                repeat: 2,
                chance: 0.5,
                shift_beats: 0.25,
            },
        )
        .unwrap();
        let step = &set.state().tracks[1].clips[0].steps[2];
        assert_eq!(step.pitch, Some(64));
        assert_eq!(step.repeat, 2);
        set.set_step_count(clip, 8).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].steps.len(), 8);
        set.set_step_count(clip, 128).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].steps.len(), 128);
        set.set_step_playback(clip, 2.0, true).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].swing, 1.0);
        assert!(set.state().tracks[1].clips[0].step_reverse);
        let midi_clip = set.add_clip(midi, "Notes", 4.0).unwrap();
        assert_eq!(
            set.set_step(midi_clip, 0, Step::default()),
            Err(ModelError::NotAStepClip(midi_clip))
        );
        assert!(set.undo());
    }

    #[test]
    fn tempo_and_signature_points_sort_replace_and_validate() {
        let mut set = LiveSet::new();
        set.set_tempo_point(16.0, 140.0).unwrap();
        set.set_tempo_point(0.0, 120.0).unwrap();
        set.set_tempo_point(16.0, 128.0).unwrap();
        let points = &set.state().tempo_points;
        assert_eq!(points.len(), 2);
        assert_eq!(points[0].beat, 0.0);
        assert_eq!(points[1].bpm, 128.0);
        assert_eq!(set.set_tempo_point(4.0, 5.0), Err(ModelError::BadTempo));
        assert_eq!(set.set_tempo_point(-1.0, 120.0), Err(ModelError::BadTime));
        set.set_signature_point(16.0, (3, 4)).unwrap();
        set.set_signature_point(0.0, (4, 4)).unwrap();
        assert_eq!(set.state().signature_points.len(), 2);
        assert_eq!(
            set.set_signature_point(8.0, (4, 3)),
            Err(ModelError::BadSignature)
        );
        assert_eq!(
            set.set_signature_point(8.0, (33, 4)),
            Err(ModelError::BadSignature)
        );
        assert!(set.undo());
    }

    #[test]
    fn tempo_at_follows_the_points() {
        let mut set = LiveSet::new();
        assert_eq!(set.tempo_at(100.0), 120.0);
        set.set_tempo_point(8.0, 140.0).unwrap();
        set.set_tempo_point(16.0, 90.0).unwrap();
        assert_eq!(set.tempo_at(0.0), 120.0);
        assert_eq!(set.tempo_at(7.99), 120.0);
        assert_eq!(set.tempo_at(8.0), 140.0);
        assert_eq!(set.tempo_at(15.0), 140.0);
        assert_eq!(set.tempo_at(16.0), 90.0);
        assert_eq!(set.tempo_at(1000.0), 90.0);
    }

    #[test]
    fn step_rate_and_groove_amount_are_stored() {
        let mut set = LiveSet::new();
        let midi = set.add_track(TrackKind::Midi);
        let clip = set.add_step_clip(midi, "Seq", 16).unwrap();
        set.set_step_rate(clip, 2.0).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].step_rate, 2.0);
        assert_eq!(set.set_step_rate(clip, 9.0), Err(ModelError::BadRate));
        set.set_groove_amount(clip, 0.75).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].groove_amount, 0.75);
        set.set_groove_amount(clip, 5.0).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].groove_amount, 1.0);
        assert!(set.set_groove_amount(999, 0.5).is_err());
    }

    #[test]
    fn mixing_flags_are_per_track() {
        let mut set = LiveSet::new();
        let id = set.state().tracks[0].id;
        set.set_track_flag(id, TrackFlag::Solo, true).unwrap();
        assert!(set.state().tracks[0].solo);
        set.set_track_flag(id, TrackFlag::Mute, true).unwrap();
        assert!(set.state().tracks[0].mute);
    }
}
