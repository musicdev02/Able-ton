//! The command registry. Every menu item, key binding, CLI verb and control message runs one of
//! these commands, so the UI can never do something the registry does not know about.

use ableton_model::{LiveSet, ModelError, TrackFlag, TrackKind, WarpMode};

/// Command ids. The UI, the CLI and the JSON channel use the same strings.
pub mod id {
    pub const TRANSPORT_PLAY: &str = "transport.play";
    pub const TRANSPORT_STOP: &str = "transport.stop";
    pub const TRANSPORT_RECORD: &str = "transport.record";
    pub const TRANSPORT_METRONOME: &str = "transport.metronome";
    pub const SET_TEMPO: &str = "set.tempo";
    pub const SET_NAME: &str = "set.name";
    pub const SET_TEMPO_POINT: &str = "set.tempo_point";
    pub const SET_SIGNATURE_POINT: &str = "set.signature_point";
    pub const SET_LOOP: &str = "set.loop";
    pub const SET_PUNCH: &str = "set.punch";
    pub const TRACK_GROUP: &str = "track.group";
    pub const TRACK_UNGROUP: &str = "track.ungroup";
    pub const TRACK_ROUTE: &str = "track.route";
    pub const TRACK_UNSOLO: &str = "track.unsolo";
    pub const CLIP_WARP_MARKER_REMOVE: &str = "clip.warp_marker_remove";
    pub const CLIP_WARP_MARKER_MOVE: &str = "clip.warp_marker_move";
    pub const VIEW_THEME: &str = "view.theme";
    pub const TRACK_ADD_AUDIO: &str = "track.add_audio";
    pub const TRACK_ADD_MIDI: &str = "track.add_midi";
    pub const TRACK_ADD_RETURN: &str = "track.add_return";
    pub const TRACK_REMOVE: &str = "track.remove";
    pub const TRACK_RENAME: &str = "track.rename";
    pub const TRACK_MUTE: &str = "track.mute";
    pub const TRACK_SOLO: &str = "track.solo";
    pub const TRACK_ARM: &str = "track.arm";
    pub const SEND_SET: &str = "send.set";
    pub const CLIP_ADD: &str = "clip.add";
    pub const CLIP_ADD_STEP: &str = "clip.add_step";
    pub const STEP_SET: &str = "step.set";
    pub const STEP_COUNT: &str = "step.count";
    pub const STEP_PLAYBACK: &str = "step.playback";
    pub const STEP_RATE: &str = "step.rate";
    pub const GROOVE_SET: &str = "groove.set";
    pub const CLIP_REMOVE: &str = "clip.remove";
    pub const CLIP_SOURCE: &str = "clip.source";
    pub const CLIP_WARP: &str = "clip.warp";
    pub const CLIP_WARP_MODE: &str = "clip.warp_mode";
    pub const CLIP_WARP_MARKER: &str = "clip.warp_marker";
    pub const AUTOMATION_ADD: &str = "automation.add";
    pub const AUTOMATION_CAPTURE: &str = "automation.capture";
    pub const RACK_DEVICE_ADD: &str = "rack.device.add";
    pub const MODULATION_ADD: &str = "modulation.add";
    pub const MACRO_ADD: &str = "macro.add";
    pub const MACRO_MAP: &str = "macro.map";
    pub const MACRO_SET: &str = "macro.set";
    pub const MACRO_BUTTON: &str = "macro.button";
    pub const MACRO_MOVE: &str = "macro.move";
    pub const CLIP_START: &str = "clip.start";
    pub const NOTE_ADD: &str = "note.add";
    pub const NOTE_REMOVE: &str = "note.remove";
    pub const NOTE_QUANTIZE: &str = "note.quantize";
    pub const NOTE_TRANSPOSE: &str = "note.transpose";
    pub const MIDI_IMPORT: &str = "midi.import";
    pub const MIDI_EXPORT: &str = "midi.export";
    pub const MIDI_EFFECT: &str = "midi.effect";
    pub const SET_EXPORT: &str = "set.export";
    pub const EDIT_UNDO: &str = "edit.undo";
    pub const EDIT_REDO: &str = "edit.redo";
    pub const VIEW_SESSION: &str = "view.session";
    pub const VIEW_ARRANGEMENT: &str = "view.arrangement";
    pub const VIEW_CLIP: &str = "view.clip";
    pub const VIEW_DEVICE: &str = "view.device";
    pub const VIEW_BROWSER: &str = "view.browser";
    pub const VIEW_MIXER: &str = "view.mixer";
    pub const VIEW_INFO: &str = "view.info";
    pub const DEVICE_ADD: &str = "device.add";
    pub const DEVICE_ADD_PLUGIN: &str = "device.add_plugin";
    pub const DEVICE_REPLACE: &str = "device.replace";
    pub const DEVICE_ADD_PRESET: &str = "device.add_preset";
    pub const DEVICE_SAMPLE: &str = "device.sample";
    pub const DRUM_PAD_SAMPLE: &str = "drum.pad_sample";
    pub const DRUM_PAD_CHOKE: &str = "drum.pad_choke";
    pub const RACK_ZONE: &str = "rack.zone";
    pub const SAMPLER_ZONE: &str = "sampler.zone";
    pub const SAMPLER_ZONE_VEL: &str = "sampler.zone_vel";
    pub const SAMPLER_ZONE_SELECT: &str = "sampler.zone_select";
    pub const SAMPLER_ZONE_FADE: &str = "sampler.zone_fade";
    pub const DEVICE_REMOVE: &str = "device.remove";
    pub const DEVICE_PARAM: &str = "device.param";
    pub const DEVICE_BYPASS: &str = "device.bypass";
    pub const SLOT_SELECT: &str = "slot.select";
    pub const SLOT_LAUNCH: &str = "slot.launch";
    pub const TRACK_SELECT: &str = "track.select";
    pub const VIEW_SETTINGS: &str = "view.settings";
    pub const SET_SAVE: &str = "set.save";
    pub const SET_LOAD: &str = "set.load";
    pub const SET_NEW: &str = "set.new";
    pub const SET_SAVE_AS: &str = "set.save_as";
    pub const APP_QUIT: &str = "app.quit";
}

/// Where a command acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Changes the Set.
    Model,
    /// Changes only what the window shows.
    View,
    /// Saves or loads the Set.
    File,
}

/// One command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
    pub section: &'static str,
    pub scope: Scope,
}

/// Every command that exists, in menu order. Shortcuts come from `docs/live12/shortcuts.md`.
pub const COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: id::SET_SAVE,
        label: "Save Live Set",
        shortcut: "Ctrl S",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::SET_LOAD,
        label: "Open Live Set",
        shortcut: "Ctrl O",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::SET_SAVE_AS,
        label: "Save Live Set As",
        shortcut: "Ctrl Shift S",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::SET_NEW,
        label: "New Live Set",
        shortcut: "Ctrl N",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::APP_QUIT,
        label: "Quit Live",
        shortcut: "Ctrl Q",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::EDIT_UNDO,
        label: "Undo",
        shortcut: "Ctrl Z",
        section: "Edit",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::EDIT_REDO,
        label: "Redo",
        shortcut: "Ctrl Y",
        section: "Edit",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_TEMPO,
        label: "Tempo",
        shortcut: "",
        section: "Control Bar",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_NAME,
        label: "Set Name",
        shortcut: "",
        section: "Control Bar",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_TEMPO_POINT,
        label: "Tempo Automation Point",
        shortcut: "",
        section: "Automation",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_SIGNATURE_POINT,
        label: "Signature Change Point",
        shortcut: "",
        section: "Automation",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_LOOP,
        label: "Loop Brace",
        shortcut: "Ctrl L",
        section: "Arrangement",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_PUNCH,
        label: "Punch In/Out",
        shortcut: "",
        section: "Arrangement",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_GROUP,
        label: "Group Tracks",
        shortcut: "Ctrl G",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_UNGROUP,
        label: "Ungroup Tracks",
        shortcut: "Ctrl Shift G",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_ROUTE,
        label: "Track Routing",
        shortcut: "",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_UNSOLO,
        label: "Unsolo",
        shortcut: "",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_WARP_MARKER_REMOVE,
        label: "Remove Warp Marker",
        shortcut: "Delete",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_WARP_MARKER_MOVE,
        label: "Move Warp Marker",
        shortcut: "",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::VIEW_THEME,
        label: "Toggle Theme",
        shortcut: "",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::TRACK_ADD_AUDIO,
        label: "Insert Audio Track",
        shortcut: "Ctrl T",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_ADD_MIDI,
        label: "Insert MIDI Track",
        shortcut: "Ctrl Shift T",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_ADD_RETURN,
        label: "Insert Return Track",
        shortcut: "Ctrl Alt T",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_REMOVE,
        label: "Delete Track",
        shortcut: "Delete",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_RENAME,
        label: "Rename Track",
        shortcut: "Ctrl R",
        section: "Edit",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_MUTE,
        label: "Track Activator",
        shortcut: "",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_SOLO,
        label: "Solo",
        shortcut: "S",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRACK_ARM,
        label: "Arm Recording",
        shortcut: "C",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SEND_SET,
        label: "Send Level",
        shortcut: "",
        section: "Mixer",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_ADD,
        label: "Insert Clip",
        shortcut: "",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MODULATION_ADD,
        label: "Add Modulator",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::RACK_DEVICE_ADD,
        label: "Add Device to Rack",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MACRO_ADD,
        label: "Add Macro",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MACRO_MAP,
        label: "Map Macro to Parameter",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MACRO_SET,
        label: "Set Macro Value",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MACRO_BUTTON,
        label: "Macro Button",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MACRO_MOVE,
        label: "Move Macro",
        shortcut: "",
        section: "Racks",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_WARP_MODE,
        label: "Warp Mode",
        shortcut: "",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_WARP_MARKER,
        label: "Add Warp Marker",
        shortcut: "",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::AUTOMATION_ADD,
        label: "Add Automation Point",
        shortcut: "",
        section: "Automation",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::AUTOMATION_CAPTURE,
        label: "Capture Automation",
        shortcut: "",
        section: "Automation",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::CLIP_WARP,
        label: "Warp Clip",
        shortcut: "",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_SOURCE,
        label: "Clip Sample",
        shortcut: "",
        section: "Clip View",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_START,
        label: "Clip Start",
        shortcut: "",
        section: "Clip View",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::NOTE_ADD,
        label: "Add Note",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::NOTE_REMOVE,
        label: "Delete Note",
        shortcut: "Delete",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::NOTE_QUANTIZE,
        label: "Quantize Notes",
        shortcut: "Ctrl U",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::NOTE_TRANSPOSE,
        label: "Transpose Notes",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::MIDI_IMPORT,
        label: "Import MIDI File",
        shortcut: "",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::MIDI_EXPORT,
        label: "Export MIDI File",
        shortcut: "Ctrl Shift E",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::MIDI_EFFECT,
        label: "Apply MIDI Effect",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SET_EXPORT,
        label: "Export Audio/Video",
        shortcut: "Ctrl Shift R",
        section: "File",
        scope: Scope::File,
    },
    CommandSpec {
        id: id::CLIP_ADD_STEP,
        label: "Insert Step Clip",
        shortcut: "",
        section: "Create",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::STEP_SET,
        label: "Set Step",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::STEP_COUNT,
        label: "Step Count",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::STEP_PLAYBACK,
        label: "Step Swing/Reverse",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::STEP_RATE,
        label: "Step Playback Rate",
        shortcut: "",
        section: "MIDI",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::GROOVE_SET,
        label: "Groove Amount",
        shortcut: "",
        section: "Clip",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::CLIP_REMOVE,
        label: "Delete Clip",
        shortcut: "Delete",
        section: "Edit",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::TRANSPORT_PLAY,
        label: "Play",
        shortcut: "Space",
        section: "Transport",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::TRANSPORT_STOP,
        label: "Stop",
        shortcut: "Space",
        section: "Transport",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::TRANSPORT_RECORD,
        label: "Record",
        shortcut: "F9",
        section: "Transport",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::TRANSPORT_METRONOME,
        label: "Metronome",
        shortcut: "O",
        section: "Transport",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_SESSION,
        label: "Session View",
        shortcut: "Tab",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_ARRANGEMENT,
        label: "Arrangement View",
        shortcut: "Tab",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_CLIP,
        label: "Clip View",
        shortcut: "Ctrl Alt 3",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_DEVICE,
        label: "Device View",
        shortcut: "Ctrl Alt 4",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_BROWSER,
        label: "Browser",
        shortcut: "Ctrl Alt B",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_MIXER,
        label: "Mixer",
        shortcut: "Ctrl Alt M",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_INFO,
        label: "Info View",
        shortcut: "Shift ?",
        section: "View",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::DEVICE_ADD,
        label: "Add Device",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_ADD_PLUGIN,
        label: "Add Plugin Device",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_SAMPLE,
        label: "Load Sample",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DRUM_PAD_SAMPLE,
        label: "Load Sample to Pad",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DRUM_PAD_CHOKE,
        label: "Set Pad Choke Group",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::RACK_ZONE,
        label: "Set Chain Zone",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SAMPLER_ZONE,
        label: "Add Sampler Zone",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SAMPLER_ZONE_VEL,
        label: "Set Sampler Zone Velocity",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SAMPLER_ZONE_SELECT,
        label: "Set Sampler Zone Select Range",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SAMPLER_ZONE_FADE,
        label: "Set Sampler Zone Fades",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_ADD_PRESET,
        label: "Add Device Preset",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_REPLACE,
        label: "Replace Device with Preset",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_REMOVE,
        label: "Remove Device",
        shortcut: "Delete",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_PARAM,
        label: "Set Device Parameter",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::DEVICE_BYPASS,
        label: "Device Activator",
        shortcut: "",
        section: "Devices",
        scope: Scope::Model,
    },
    CommandSpec {
        id: id::SLOT_SELECT,
        label: "Select Clip Slot",
        shortcut: "arrows",
        section: "Session",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::SLOT_LAUNCH,
        label: "Launch Clip",
        shortcut: "Enter",
        section: "Session",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::TRACK_SELECT,
        label: "Select Track",
        shortcut: "",
        section: "Session",
        scope: Scope::View,
    },
    CommandSpec {
        id: id::VIEW_SETTINGS,
        label: "Settings",
        shortcut: "Ctrl ,",
        section: "Help",
        scope: Scope::View,
    },
];

/// Find a command by id.
pub fn find(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Run a model command. View and file commands are handled by the caller and return a note.
pub fn apply(set: &mut LiveSet, command: &str, arg: Option<&str>) -> Result<String, String> {
    let note = |text: String| Ok(text);
    match command {
        id::SET_TEMPO => {
            let tempo: f64 = arg
                .ok_or("set.tempo needs a number")?
                .parse()
                .map_err(|_| "set.tempo needs a number".to_string())?;
            set.set_tempo(tempo).map_err(err)?;
            note(format!("tempo {tempo}"))
        }
        id::SET_TEMPO_POINT => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [beat, bpm] = parts.as_slice() else {
                return Err("set.tempo_point needs \"beat bpm\"".to_string());
            };
            let beat: f64 = beat
                .parse()
                .map_err(|_| "beat must be a number".to_string())?;
            let bpm: f64 = bpm
                .parse()
                .map_err(|_| "bpm must be a number".to_string())?;
            set.set_tempo_point(beat, bpm).map_err(err)?;
            note(format!("tempo {bpm} at beat {beat}"))
        }
        id::SET_SIGNATURE_POINT => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [beat, n, d] = parts.as_slice() else {
                return Err("set.signature_point needs \"beat numerator denominator\"".to_string());
            };
            let beat: f64 = beat
                .parse()
                .map_err(|_| "beat must be a number".to_string())?;
            let n: u8 = n
                .parse()
                .map_err(|_| "numerator must be a number".to_string())?;
            let d: u8 = d
                .parse()
                .map_err(|_| "denominator must be a number".to_string())?;
            set.set_signature_point(beat, (n, d)).map_err(err)?;
            note(format!("signature {n}/{d} at beat {beat}"))
        }
        id::SET_LOOP => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [on, start, length] = parts.as_slice() else {
                return Err("set.loop needs \"on|off start_beats length_beats\"".to_string());
            };
            let start: f64 = start
                .parse()
                .map_err(|_| "loop start must be a number".to_string())?;
            let length: f64 = length
                .parse()
                .map_err(|_| "loop length must be a number".to_string())?;
            set.set_loop(parse_bool(on)?, start, length).map_err(err)?;
            note(format!(
                "loop {} at {start} beats, length {length}",
                parse_bool(on)?
            ))
        }
        id::SET_PUNCH => {
            let text = arg.unwrap_or("").trim();
            if text == "off" {
                set.set_punch(None, None).map_err(err)?;
                note("punch cleared".to_string())
            } else {
                let parts: Vec<&str> = text.split_whitespace().collect();
                let [i, o] = parts.as_slice() else {
                    return Err("set.punch needs \"in out\" or \"off\"".to_string());
                };
                let i: f64 = i
                    .parse()
                    .map_err(|_| "punch in must be a number".to_string())?;
                let o: f64 = o
                    .parse()
                    .map_err(|_| "punch out must be a number".to_string())?;
                set.set_punch(Some(i), Some(o)).map_err(err)?;
                note(format!("punch {i} to {o} s"))
            }
        }
        id::TRACK_GROUP | id::TRACK_UNGROUP => {
            let ids: Vec<u64> = arg
                .unwrap_or("")
                .split_whitespace()
                .map(|part| {
                    part.parse()
                        .map_err(|_| "track ids must be numbers".to_string())
                })
                .collect::<Result<Vec<u64>, String>>()?;
            if ids.is_empty() {
                return Err("command needs at least one track id".to_string());
            }
            if command == id::TRACK_GROUP {
                note(format!("group {}", set.group_tracks(&ids).map_err(err)?))
            } else {
                set.ungroup_tracks(&ids).map_err(err)?;
                note(format!("ungrouped {} track(s)", ids.len()))
            }
        }
        id::TRACK_ROUTE => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, input, output] = parts.as_slice() else {
                return Err("track.route needs \"id input output\"".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            set.set_routing(track, input, output).map_err(err)?;
            note(format!("track {track} in {input} out {output}"))
        }
        id::TRACK_UNSOLO => {
            set.unsolo_all();
            note("all solos cleared".to_string())
        }
        id::CLIP_WARP_MARKER_REMOVE => {
            let (clip, index) = split_id_text(arg)?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            set.remove_warp_marker(clip, index).map_err(err)?;
            note(format!("warp marker {index} removed from clip {clip}"))
        }
        id::CLIP_WARP_MARKER_MOVE => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [clip, index, beat, sample] = parts.as_slice() else {
                return Err("expected: clip index beat sample".to_string());
            };
            let clip: u64 = clip.parse().map_err(|_| "clip must be an id".to_string())?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            let beat: f64 = beat
                .parse()
                .map_err(|_| "beat must be a number".to_string())?;
            let sample: f64 = sample
                .parse()
                .map_err(|_| "sample must be a number".to_string())?;
            set.move_warp_marker(clip, index, beat, sample)
                .map_err(err)?;
            note(format!("warp marker {index} moved to beat {beat}"))
        }
        id::TRACK_ADD_AUDIO => note(format!("track {}", set.add_track(TrackKind::Audio))),
        id::TRACK_ADD_MIDI => note(format!("track {}", set.add_track(TrackKind::Midi))),
        id::TRACK_ADD_RETURN => note(format!("track {}", set.add_track(TrackKind::Return))),
        id::TRACK_REMOVE => {
            let id = parse_id(arg)?;
            set.remove_track(id).map_err(err)?;
            note(format!("removed track {id}"))
        }
        id::TRACK_RENAME => {
            let (id, name) = split_id_text(arg)?;
            set.rename_track(id, name).map_err(err)?;
            note(format!("track {id} renamed"))
        }
        id::TRACK_MUTE | id::TRACK_SOLO | id::TRACK_ARM => {
            let (id, value) = split_id_text(arg)?;
            let flag = match command {
                id::TRACK_MUTE => TrackFlag::Mute,
                id::TRACK_SOLO => TrackFlag::Solo,
                _ => TrackFlag::Arm,
            };
            let on = parse_bool(value)?;
            set.set_track_flag(id, flag, on).map_err(err)?;
            note(format!("track {id} flag set"))
        }
        id::SEND_SET => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, ret, level] = parts.as_slice() else {
                return Err("expected: track return level".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let ret: usize = ret
                .parse()
                .map_err(|_| "return must be an index".to_string())?;
            let level: f32 = level
                .parse()
                .map_err(|_| "level must be a number".to_string())?;
            set.set_send(track, ret, level).map_err(err)?;
            note(format!("send {ret} = {level}"))
        }
        id::CLIP_ADD => {
            let (id, name) = split_id_text(arg)?;
            let clip = set.add_clip(id, name, 4.0).map_err(err)?;
            note(format!("clip {clip}"))
        }
        id::CLIP_ADD_STEP => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            if parts.len() < 3 {
                return Err("clip.add_step needs \"track name step_count\"".to_string());
            }
            let track: u64 = parts[0]
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let count: usize = parts[parts.len() - 1]
                .parse()
                .map_err(|_| "step count must be a number".to_string())?;
            let name = parts[1..parts.len() - 1].join(" ");
            let clip = set.add_step_clip(track, &name, count).map_err(err)?;
            note(format!("clip {clip}"))
        }
        id::STEP_SET => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            if parts.len() < 5 {
                return Err(
                    "step.set needs \"clip index pitch velocity gate [repeat] [chance] [shift]\""
                        .to_string(),
                );
            }
            let clip: u64 = parts[0]
                .parse()
                .map_err(|_| "clip must be an id".to_string())?;
            let index: usize = parts[1]
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            let pitch = if parts[2] == "-" {
                None
            } else {
                Some(
                    parts[2]
                        .parse::<u8>()
                        .map_err(|_| "pitch must be 0-127 or -".to_string())?,
                )
            };
            let velocity: u8 = parts[3]
                .parse()
                .map_err(|_| "velocity must be a number".to_string())?;
            let gate: f64 = parts[4]
                .parse()
                .map_err(|_| "gate must be a number".to_string())?;
            let num = |i: usize, fallback: f64| -> Result<f64, String> {
                match parts.get(i) {
                    Some(p) => p
                        .parse()
                        .map_err(|_| "step parameter must be a number".to_string()),
                    None => Ok(fallback),
                }
            };
            let step = ableton_model::Step {
                pitch,
                velocity,
                gate,
                repeat: num(5, 1.0)? as u8,
                chance: num(6, 1.0)?,
                shift_beats: num(7, 0.0)?,
            };
            set.set_step(clip, index, step).map_err(err)?;
            note(format!("step {index} set on clip {clip}"))
        }
        id::STEP_COUNT => {
            let (clip, count) = split_id_text(arg)?;
            let count: usize = count
                .parse()
                .map_err(|_| "count must be a number".to_string())?;
            set.set_step_count(clip, count).map_err(err)?;
            note(format!("clip {clip} has {count} steps"))
        }
        id::STEP_PLAYBACK => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [clip, swing, reverse] = parts.as_slice() else {
                return Err("step.playback needs \"clip swing on|off\"".to_string());
            };
            let clip: u64 = clip.parse().map_err(|_| "clip must be an id".to_string())?;
            let swing: f64 = swing
                .parse()
                .map_err(|_| "swing must be a number".to_string())?;
            set.set_step_playback(clip, swing, parse_bool(reverse)?)
                .map_err(err)?;
            note(format!(
                "clip {clip} swing {swing} reverse {}",
                parse_bool(reverse)?
            ))
        }
        id::STEP_RATE => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [clip, rate] = parts.as_slice() else {
                return Err("step.rate needs \"clip rate\"".to_string());
            };
            let clip: u64 = clip.parse().map_err(|_| "clip must be an id".to_string())?;
            let rate: f64 = rate
                .parse()
                .map_err(|_| "rate must be a number".to_string())?;
            set.set_step_rate(clip, rate).map_err(err)?;
            note(format!("clip {clip} step rate {rate}"))
        }
        id::GROOVE_SET => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [clip, amount] = parts.as_slice() else {
                return Err("groove.set needs \"clip amount\"".to_string());
            };
            let clip: u64 = clip.parse().map_err(|_| "clip must be an id".to_string())?;
            let amount: f64 = amount
                .parse()
                .map_err(|_| "amount must be a number".to_string())?;
            set.set_groove_amount(clip, amount).map_err(err)?;
            note(format!(
                "clip {clip} groove {:.0}%",
                amount.clamp(0.0, 1.0) * 100.0
            ))
        }
        id::DEVICE_ADD => {
            let (track, device) = split_id_text(arg)?;
            let state = ableton_devices::default_state(device)
                .ok_or_else(|| format!("unknown device: {device}"))?;
            let index = set.add_device(track, state).map_err(err)?;
            note(format!("device {index}"))
        }
        id::DEVICE_ADD_PLUGIN => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, path, plugin] = parts.as_slice() else {
                return Err("device.add_plugin needs \"track path plugin-id\"".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let state = ableton_model::DeviceState {
                id: format!("clap:{plugin}"),
                name: plugin.to_string(),
                values: Vec::new(),
                bypass: false,
                chain: Vec::new(),
                source: Some(path.to_string()),
                state_hex: None,
                receive: None,
                choke: None,
                zone: None,
            };
            let index = set.add_device(track, state).map_err(err)?;
            note(format!("device {index}"))
        }
        id::DEVICE_REPLACE => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, index, path] = parts.as_slice() else {
                return Err("device.replace needs \"track index preset-file\"".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            let state = read_preset(path)?;
            set.replace_device(track, index, state.clone())
                .map_err(err)?;
            note(format!("device {index} replaced with {}", state.name))
        }
        id::DEVICE_SAMPLE => {
            // "track path": load into the track's first Simpler,
            // Impulse or Sampler, adding a Simpler when it has neither.
            let (track, path) = split_id_text(arg)?;
            let path = path.trim().to_string();
            let existing = set
                .state()
                .tracks
                .iter()
                .find(|t| t.id == track)
                .ok_or_else(|| err(ModelError::TrackNotFound(track)))?
                .devices
                .iter()
                .position(|d| matches!(d.id.as_str(), "simpler" | "impulse" | "sampler"));
            let index = match existing {
                Some(index) => index,
                None => {
                    let state = ableton_devices::default_state("simpler")
                        .ok_or("no Simpler device".to_string())?;
                    set.add_device(track, state).map_err(err)?
                }
            };
            set.set_device_source(track, index, Some(path.clone()))
                .map_err(err)?;
            note(format!("device {index} plays {path}"))
        }
        id::DRUM_PAD_SAMPLE => {
            // "track note path": the pad receiving `note` on the track's
            // Drum Rack (added when missing) plays `path` through a Simpler.
            let (track, rest) = split_id_text(arg)?;
            let (pitch, path) = rest
                .split_once(' ')
                .ok_or("drum.pad_sample needs \"track note path\"")?;
            let pitch: u8 = pitch
                .parse()
                .ok()
                .filter(|n| *n < 128)
                .ok_or("note must be 0-127".to_string())?;
            let path = path.trim().to_string();
            let existing = set
                .state()
                .tracks
                .iter()
                .find(|t| t.id == track)
                .ok_or_else(|| err(ModelError::TrackNotFound(track)))?
                .devices
                .iter()
                .position(|d| d.id == "drumrack");
            let rack = match existing {
                Some(index) => index,
                None => {
                    let state = ableton_devices::default_state("drumrack")
                        .ok_or("no Drum Rack device".to_string())?;
                    set.add_device(track, state).map_err(err)?
                }
            };
            let pad =
                ableton_devices::default_state("simpler").ok_or("no Simpler device".to_string())?;
            set.set_drum_pad_sample(track, rack, pitch, path.clone(), pad)
                .map_err(err)?;
            note(format!("pad {pitch} plays {path}"))
        }
        id::DRUM_PAD_CHOKE => {
            // "track note group": group 1-16, 0 for none (manual §26.7).
            let (track, rest) = split_id_text(arg)?;
            let mut parts = rest.split_whitespace().map(|p| p.parse::<u8>().ok());
            let (Some(Some(pitch)), Some(Some(group)), None) =
                (parts.next(), parts.next(), parts.next())
            else {
                return Err("drum.pad_choke needs \"track note group\"".into());
            };
            if group > 16 {
                return Err("choke group must be 0-16".into());
            }
            set.set_drum_pad_choke(track, pitch, (group > 0).then_some(group))
                .map_err(err)?;
            note(format!("pad {pitch} choke group {group}"))
        }
        id::RACK_ZONE => {
            // "track chain low-key high-key low-vel high-vel", or
            // "track chain" alone to clear (manual §26.6).
            let (track, rest) = split_id_text(arg)?;
            let nums: Option<Vec<u8>> = rest.split_whitespace().map(|p| p.parse().ok()).collect();
            let usage = || "rack.zone needs \"track chain [lowkey highkey lowvel highvel]\"";
            let nums = nums.ok_or_else(usage)?;
            let zone = match nums[..] {
                [_] => None,
                [_, k0, k1, v0, v1] if k0 <= k1 && k1 < 128 && 1 <= v0 && v0 <= v1 && v1 < 128 => {
                    Some(ableton_model::Zone {
                        keys: [k0, k1],
                        velocities: [v0, v1],
                    })
                }
                _ => return Err(usage().into()),
            };
            set.set_rack_chain_zone(track, nums[0] as usize, zone)
                .map_err(err)?;
            note(format!("chain {} zone {zone:?}", nums[0]))
        }
        id::SAMPLER_ZONE => {
            // "track lowkey highkey root path": a key zone on the track's
            // Sampler (added when missing), full velocity range.
            let (track, rest) = split_id_text(arg)?;
            let usage = || "sampler.zone needs \"track lowkey highkey root path\"";
            let mut parts = rest.splitn(4, ' ');
            let mut key = || {
                parts
                    .next()
                    .and_then(|p| p.parse::<u8>().ok())
                    .filter(|k| *k < 128)
            };
            let (Some(low), Some(high), Some(root)) = (key(), key(), key()) else {
                return Err(usage().into());
            };
            let path = parts.next().map(str::trim).filter(|p| !p.is_empty());
            let (Some(path), true) = (path, low <= high) else {
                return Err(usage().into());
            };
            let existing = set
                .state()
                .tracks
                .iter()
                .find(|t| t.id == track)
                .ok_or_else(|| err(ModelError::TrackNotFound(track)))?
                .devices
                .iter()
                .position(|d| d.id == "sampler");
            let device = match existing {
                Some(index) => index,
                None => {
                    let state = ableton_devices::default_state("sampler")
                        .ok_or("no Sampler device".to_string())?;
                    set.add_device(track, state).map_err(err)?
                }
            };
            let zone = ableton_model::Zone {
                keys: [low, high],
                velocities: [1, 127],
            };
            set.add_sampler_zone(track, device, path.to_string(), root, zone)
                .map_err(err)?;
            note(format!("zone {low}-{high} root {root} plays {path}"))
        }
        id::SAMPLER_ZONE_VEL => {
            // "track zone lowvel highvel" (velocity 1-127).
            let (track, rest) = split_id_text(arg)?;
            let nums: Vec<Option<usize>> =
                rest.split_whitespace().map(|p| p.parse().ok()).collect();
            let [Some(zone), Some(low), Some(high)] = nums[..] else {
                return Err("sampler.zone_vel needs \"track zone lowvel highvel\"".into());
            };
            if !(1 <= low && low <= high && high < 128) {
                return Err("velocities must be 1-127, low <= high".into());
            }
            set.set_sampler_zone_velocity(track, zone, [low as u8, high as u8])
                .map_err(err)?;
            note(format!("zone {zone} velocity {low}-{high}"))
        }
        id::SAMPLER_ZONE_SELECT => {
            // "track zone low high" on the 0-127 Sample Select scale.
            let (track, rest) = split_id_text(arg)?;
            let nums: Vec<Option<usize>> =
                rest.split_whitespace().map(|p| p.parse().ok()).collect();
            let [Some(zone), Some(low), Some(high)] = nums[..] else {
                return Err("sampler.zone_select needs \"track zone low high\"".into());
            };
            if !(low <= high && high < 128) {
                return Err("select range must be 0-127, low <= high".into());
            }
            set.set_sampler_zone_select(track, zone, [low as u8, high as u8])
                .map_err(err)?;
            note(format!("zone {zone} select {low}-{high}"))
        }
        id::SAMPLER_ZONE_FADE => {
            // "track zone below above": key fade widths, 0-127 keys each.
            let (track, rest) = split_id_text(arg)?;
            // Optional last word picks the editor: key (default), vel, sel.
            let mut words: Vec<&str> = rest.split_whitespace().collect();
            let kind = match words.last() {
                Some(&"vel") => 1,
                Some(&"sel") => 2,
                Some(&"key") => 0,
                _ => 3,
            };
            if kind < 3 {
                words.pop();
            }
            let nums: Vec<Option<usize>> = words.iter().map(|p| p.parse().ok()).collect();
            let [Some(zone), Some(below), Some(above)] = nums[..] else {
                return Err(
                    "sampler.zone_fade needs \"track zone below above [key|vel|sel]\"".into(),
                );
            };
            if below > 127 || above > 127 {
                return Err("fade widths must be 0-127".into());
            }
            set.set_sampler_zone_fades(track, zone, kind % 3, [below as u8, above as u8])
                .map_err(err)?;
            note(format!("zone {zone} fades {below}/{above}"))
        }
        id::DEVICE_ADD_PRESET => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, path] = parts.as_slice() else {
                return Err("device.add_preset needs \"track preset-file\"".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let state = read_preset(path)?;
            let index = set.add_device(track, state.clone()).map_err(err)?;
            note(format!("device {index} added from preset {}", state.name))
        }
        id::DEVICE_REMOVE => {
            let (track, index) = split_id_text(arg)?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            set.remove_device(track, index).map_err(err)?;
            note(format!("removed device {index}"))
        }
        id::DEVICE_PARAM => {
            let arg = arg.ok_or("device.param needs \"track index param value\"")?;
            let parts: Vec<&str> = arg.split_whitespace().collect();
            if parts.len() != 4 {
                return Err("device.param needs \"track index param value\"".to_string());
            }
            let track: u64 = parts[0]
                .parse()
                .map_err(|_| "track must be a number".to_string())?;
            let index: usize = parts[1]
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            let param: usize = parts[2]
                .parse()
                .map_err(|_| "param must be a number".to_string())?;
            let value: f32 = parts[3]
                .parse()
                .map_err(|_| "value must be a number".to_string())?;
            set.set_device_param(track, index, param, value)
                .map_err(err)?;
            note(format!("device {index} param {param} = {value}"))
        }
        id::DEVICE_BYPASS => {
            let (track, rest) = split_id_text(arg)?;
            let (index, value) = rest
                .split_once(' ')
                .ok_or("device.bypass needs \"track index on|off\"")?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            set.set_device_bypass(track, index, parse_bool(value)?)
                .map_err(err)?;
            note(format!("device {index} bypass set"))
        }
        id::CLIP_REMOVE => {
            let id = parse_id(arg)?;
            set.remove_clip(id).map_err(err)?;
            note(format!("removed clip {id}"))
        }
        id::NOTE_ADD => {
            let arg = arg.ok_or("note.add needs \"clip pitch start duration velocity\"")?;
            let parts: Vec<&str> = arg.split_whitespace().collect();
            if parts.len() != 5 {
                return Err("note.add needs \"clip pitch start duration velocity\"".to_string());
            }
            let clip: u64 = parts[0]
                .parse()
                .map_err(|_| "clip must be a number".to_string())?;
            let pitch: u8 = parts[1]
                .parse()
                .map_err(|_| "pitch must be 0-127".to_string())?;
            let start: f64 = parts[2]
                .parse()
                .map_err(|_| "start must be a number".to_string())?;
            let duration: f64 = parts[3]
                .parse()
                .map_err(|_| "duration must be a number".to_string())?;
            let velocity: u8 = parts[4]
                .parse()
                .map_err(|_| "velocity must be 0-127".to_string())?;
            set.add_note(
                clip,
                ableton_model::Note {
                    pitch: pitch.min(127),
                    start: start.max(0.0),
                    duration: duration.max(0.0),
                    velocity: velocity.clamp(1, 127),
                },
            )
            .map_err(err)?;
            note(format!("note added to clip {clip}"))
        }
        id::NOTE_REMOVE => {
            let (clip, index) = split_id_text(arg)?;
            let index: usize = index
                .parse()
                .map_err(|_| "index must be a number".to_string())?;
            set.remove_note(clip, index).map_err(err)?;
            note(format!("note {index} removed"))
        }
        id::MODULATION_ADD => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, target, rate, depth, min, max] = parts.as_slice() else {
                return Err("expected: track target rate depth min max".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let rate: f64 = rate
                .parse()
                .map_err(|_| "rate must be a number".to_string())?;
            let depth: f32 = depth
                .parse()
                .map_err(|_| "depth must be a number".to_string())?;
            let min: f32 = min
                .parse()
                .map_err(|_| "min must be a number".to_string())?;
            let max: f32 = max
                .parse()
                .map_err(|_| "max must be a number".to_string())?;
            set.add_modulation(track, target, rate, depth, min, max)
                .map_err(err)?;
            note(format!("modulator on {target} at {rate} Hz"))
        }
        id::RACK_DEVICE_ADD => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, rack, device] = parts.as_slice() else {
                return Err("expected: track rack device-id".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let rack: usize = rack
                .parse()
                .map_err(|_| "rack must be an index".to_string())?;
            let state = ableton_devices::default_state(device)
                .ok_or_else(|| format!("unknown device {device}"))?;
            let index = set.add_rack_device(track, rack, state).map_err(err)?;
            note(format!("device {index} added to rack {rack}"))
        }
        id::MACRO_ADD => {
            let (track, name) = split_id_text(arg)?;
            let index = set.add_macro(track, name).map_err(err)?;
            note(format!("macro {index} added"))
        }
        id::MACRO_MAP => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let (track, mac, device, param, min, max, curve) = match parts.as_slice() {
                [t, m, d, p, lo, hi] => (*t, *m, *d, *p, *lo, *hi, None),
                [t, m, d, p, lo, hi, c] => (*t, *m, *d, *p, *lo, *hi, Some(*c)),
                _ => return Err("expected: track macro device param min max [curve]".to_string()),
            };
            let parse = |text: &str, what: &str| {
                text.parse::<f32>()
                    .map_err(|_| format!("{what} must be a number"))
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let mac: usize = mac
                .parse()
                .map_err(|_| "macro must be an index".to_string())?;
            let device: usize = device
                .parse()
                .map_err(|_| "device must be an index".to_string())?;
            let param: usize = param
                .parse()
                .map_err(|_| "param must be an index".to_string())?;
            let curve = match curve {
                Some(c) => c
                    .parse::<f64>()
                    .map_err(|_| "curve must be a number".to_string())?,
                None => 1.0,
            };
            set.map_macro_curve(
                track,
                ableton_model::MacroMapping {
                    macro_index: mac,
                    device,
                    param,
                    min: parse(min, "min")?,
                    max: parse(max, "max")?,
                    curve,
                },
            )
            .map_err(err)?;
            note(format!(
                "macro {mac} mapped to device {device} param {param}"
            ))
        }
        id::MACRO_SET => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, mac, value] = parts.as_slice() else {
                return Err("expected: track macro value".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let mac: usize = mac
                .parse()
                .map_err(|_| "macro must be an index".to_string())?;
            let value: f32 = value
                .parse()
                .map_err(|_| "value must be a number".to_string())?;
            set.set_macro(track, mac, value).map_err(err)?;
            note(format!("macro {mac} = {value}"))
        }
        id::MACRO_BUTTON => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, mac, on] = parts.as_slice() else {
                return Err("expected: track macro on|off".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let mac: usize = mac
                .parse()
                .map_err(|_| "macro must be an index".to_string())?;
            set.set_macro_button(track, mac, parse_bool(on)?)
                .map_err(err)?;
            note(format!("macro {mac} button {}", parse_bool(on)?))
        }
        id::MACRO_MOVE => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, from, to] = parts.as_slice() else {
                return Err("expected: track from to".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let from: usize = from
                .parse()
                .map_err(|_| "from must be an index".to_string())?;
            let to: usize = to.parse().map_err(|_| "to must be an index".to_string())?;
            set.move_macro(track, from, to).map_err(err)?;
            note(format!("macro {from} moved to {to}"))
        }
        id::AUTOMATION_ADD => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [track, target, time, value] = parts.as_slice() else {
                return Err("expected: track target time value".to_string());
            };
            let track: u64 = track
                .parse()
                .map_err(|_| "track must be an id".to_string())?;
            let time: f64 = time
                .parse()
                .map_err(|_| "time must be a number".to_string())?;
            let value: f32 = value
                .parse()
                .map_err(|_| "value must be a number".to_string())?;
            set.add_automation_point(track, target, time, value)
                .map_err(err)?;
            note(format!("automation {target} at {time:.2} s = {value}"))
        }
        id::CLIP_WARP => {
            let (clip, bpm) = split_id_text(arg)?;
            let bpm: f64 = bpm
                .parse()
                .map_err(|_| "bpm must be a number".to_string())?;
            set.set_clip_warp(clip, bpm).map_err(err)?;
            note(format!("clip {clip} warped from {bpm} BPM"))
        }
        id::CLIP_WARP_MODE => {
            let (clip, mode) = split_id_text(arg)?;
            let mode =
                WarpMode::from_label(mode).ok_or_else(|| format!("unknown warp mode {mode}"))?;
            set.set_clip_warp_mode(clip, mode).map_err(err)?;
            note(format!("clip {clip} warp mode {}", mode.label()))
        }
        id::CLIP_WARP_MARKER => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            let [clip, beat, sample] = parts.as_slice() else {
                return Err("expected: clip beat sample".to_string());
            };
            let clip: u64 = clip.parse().map_err(|_| "clip must be an id".to_string())?;
            let beat: f64 = beat
                .parse()
                .map_err(|_| "beat must be a number".to_string())?;
            let sample: f64 = sample
                .parse()
                .map_err(|_| "sample must be a number".to_string())?;
            set.add_warp_marker(clip, beat, sample).map_err(err)?;
            note(format!("warp marker at beat {beat}"))
        }
        id::MIDI_EFFECT => {
            let parts: Vec<&str> = arg.unwrap_or("").split_whitespace().collect();
            if parts.len() < 2 {
                return Err("midi.effect needs \"clip effect [numbers...]\"".to_string());
            }
            let clip: u64 = parts[0]
                .parse()
                .map_err(|_| "clip must be an id".to_string())?;
            let effect = parts[1];
            let mut params: Vec<f64> = Vec::new();
            for part in &parts[2..] {
                params.push(
                    part.parse()
                        .map_err(|_| format!("parameter {part} must be a number"))?,
                );
            }
            let notes: Vec<ableton_model::Note> = set
                .state()
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter())
                .find(|c| c.id == clip)
                .map(|c| c.notes.clone())
                .ok_or_else(|| format!("clip {clip} not found"))?;
            let transformed =
                ableton_midi::transform(&notes, effect, &params).map_err(|e| e.to_string())?;
            let count = transformed.len();
            set.replace_notes(clip, transformed).map_err(err)?;
            note(format!("{effect} on clip {clip}: {count} notes"))
        }
        id::NOTE_QUANTIZE => {
            let (clip, grid) = split_id_text(arg)?;
            let grid: f64 = grid
                .parse()
                .map_err(|_| "grid must be a number".to_string())?;
            let moved = set.quantize_notes(clip, grid).map_err(err)?;
            note(format!("{moved} notes quantized"))
        }
        id::NOTE_TRANSPOSE => {
            let (clip, semitones) = split_id_text(arg)?;
            let semitones: i32 = semitones
                .parse()
                .map_err(|_| "semitones must be a number".to_string())?;
            set.transpose_notes(clip, semitones).map_err(err)?;
            note(format!("clip {clip} transposed {semitones}"))
        }
        id::CLIP_SOURCE => {
            let (clip, path) = split_id_text(arg)?;
            set.set_clip_source(clip, Some(path.to_string()))
                .map_err(err)?;
            note(format!("clip {clip} source set"))
        }
        id::CLIP_START => {
            let (clip, seconds) = split_id_text(arg)?;
            let seconds: f64 = seconds
                .parse()
                .map_err(|_| "seconds must be a number".to_string())?;
            set.set_clip_start(clip, seconds).map_err(err)?;
            note(format!("clip {clip} at {seconds} s"))
        }
        id::EDIT_UNDO => note(format!("undo {}", set.undo())),
        id::EDIT_REDO => note(format!("redo {}", set.redo())),
        id::SET_NAME => {
            let name = arg.unwrap_or("Untitled").to_string();
            set.edit(|s| s.name = name);
            note("set renamed".to_string())
        }
        id::SET_SAVE
        | id::SET_LOAD
        | id::SET_NEW
        | id::SET_SAVE_AS
        | id::APP_QUIT
        | id::SET_EXPORT
        | id::MIDI_IMPORT
        | id::MIDI_EXPORT => Err(format!("{command} is handled by the file layer")),
        id::VIEW_SESSION
        | id::VIEW_ARRANGEMENT
        | id::VIEW_CLIP
        | id::VIEW_DEVICE
        | id::VIEW_BROWSER
        | id::VIEW_MIXER
        | id::VIEW_INFO
        | id::VIEW_SETTINGS
        | id::VIEW_THEME
        | id::SLOT_SELECT
        | id::SLOT_LAUNCH
        | id::TRACK_SELECT
        | id::AUTOMATION_CAPTURE
        | id::TRANSPORT_PLAY
        | id::TRANSPORT_STOP
        | id::TRANSPORT_RECORD
        | id::TRANSPORT_METRONOME => note(format!("{command}: view state")),
        other => Err(format!("unknown command: {other}")),
    }
}

fn err(e: ModelError) -> String {
    e.to_string()
}

/// Read and validate one preset file (a single DeviceState as JSON).
fn read_preset(path: &str) -> Result<ableton_model::DeviceState, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let state: ableton_model::DeviceState =
        serde_json::from_str(&text).map_err(|e| format!("{path}: bad preset file: {e}"))?;
    if !state.id.starts_with("clap:") && ableton_devices::spec(&state.id).is_none() {
        return Err(format!("unknown device in preset: {}", state.id));
    }
    Ok(state)
}

fn parse_id(arg: Option<&str>) -> Result<u64, String> {
    arg.ok_or("command needs an id")?
        .trim()
        .parse()
        .map_err(|_| "id must be a number".to_string())
}

fn split_id_text(arg: Option<&str>) -> Result<(u64, &str), String> {
    let arg = arg.ok_or("command needs \"id text\"")?;
    let (id, text) = arg.split_once(' ').ok_or("command needs \"id text\"")?;
    let id = id.parse().map_err(|_| "id must be a number".to_string())?;
    Ok((id, text))
}

fn parse_bool(text: &str) -> Result<bool, String> {
    match text.trim() {
        "on" | "true" | "1" => Ok(true),
        "off" | "false" | "0" => Ok(false),
        _ => Err("value must be on or off".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn sampler_zone_adds_sampler_and_zones() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let arg = format!("{track} 0 59 48 /s/low pad.wav");
        apply(&mut set, id::SAMPLER_ZONE, Some(&arg)).unwrap();
        let arg = format!("{track} 60 127 72 /s/high.wav");
        apply(&mut set, id::SAMPLER_ZONE, Some(&arg)).unwrap();
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        assert_eq!(t.devices.len(), 1);
        let zones: Vec<_> = t.devices[0]
            .chain
            .iter()
            .map(|z| (z.source.clone().unwrap(), z.receive, z.zone.unwrap().keys))
            .collect();
        assert_eq!(zones[0], ("/s/low pad.wav".to_string(), Some(48), [0, 59]));
        assert_eq!(zones[1], ("/s/high.wav".to_string(), Some(72), [60, 127]));
        for bad in ["60 59 60 /x.wav", "0 127 60", "0 128 60 /x.wav"] {
            let arg = format!("{track} {bad}");
            assert!(
                apply(&mut set, id::SAMPLER_ZONE, Some(&arg)).is_err(),
                "{bad}"
            );
        }
        // Fades: key by default, then velocity and select pairs.
        for arg in ["0 3 4", "0 5 6 vel", "0 7 8 sel"] {
            let arg = format!("{track} {arg}");
            apply(&mut set, id::SAMPLER_ZONE_FADE, Some(&arg)).unwrap();
        }
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        let values = &t.devices[0].chain[0].values;
        assert_eq!(values[..], [0.0, 127.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let arg = format!("{track} 0 1 2 pan");
        assert!(apply(&mut set, id::SAMPLER_ZONE_FADE, Some(&arg)).is_err());
    }

    #[test]
    fn rack_zone_sets_and_clears_chain_zone() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let mut rack = ableton_devices::default_state("instrrack").unwrap();
        rack.chain
            .push(ableton_devices::default_state("simpler").unwrap());
        set.add_device(track, rack).unwrap();
        let zone = |set: &LiveSet| {
            let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
            t.devices[0].chain[0].zone
        };
        let arg = format!("{track} 0 36 59 1 100");
        apply(&mut set, id::RACK_ZONE, Some(&arg)).unwrap();
        let want = ableton_model::Zone {
            keys: [36, 59],
            velocities: [1, 100],
        };
        assert_eq!(zone(&set), Some(want));
        apply(&mut set, id::RACK_ZONE, Some(&format!("{track} 0"))).unwrap();
        assert_eq!(zone(&set), None);
        for bad in ["1", "0 60 59 1 127", "0 0 127 0 127", "0 36 59 1", "x"] {
            let arg = format!("{track} {bad}");
            assert!(apply(&mut set, id::RACK_ZONE, Some(&arg)).is_err(), "{bad}");
        }
    }

    #[test]
    fn drum_pad_choke_sets_and_clears_group() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let arg = format!("{track} 42 /hat.wav");
        apply(&mut set, id::DRUM_PAD_SAMPLE, Some(&arg)).unwrap();
        apply(&mut set, id::DRUM_PAD_CHOKE, Some(&format!("{track} 42 1"))).unwrap();
        let choke = |set: &LiveSet| {
            let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
            t.devices[0].chain[0].choke
        };
        assert_eq!(choke(&set), Some(1));
        apply(&mut set, id::DRUM_PAD_CHOKE, Some(&format!("{track} 42 0"))).unwrap();
        assert_eq!(choke(&set), None);
        for bad in ["42 17", "43 1", "42", "42 1 2"] {
            let arg = format!("{track} {bad}");
            assert!(
                apply(&mut set, id::DRUM_PAD_CHOKE, Some(&arg)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn drum_pad_sample_adds_rack_and_pads_then_replaces() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        apply(
            &mut set,
            id::DRUM_PAD_SAMPLE,
            Some(&format!("{track} 36 /k.wav")),
        )
        .unwrap();
        apply(
            &mut set,
            id::DRUM_PAD_SAMPLE,
            Some(&format!("{track} 38 /s.wav")),
        )
        .unwrap();
        apply(
            &mut set,
            id::DRUM_PAD_SAMPLE,
            Some(&format!("{track} 36 /k2.wav")),
        )
        .unwrap();
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        assert_eq!(t.devices.len(), 1);
        let rack = &t.devices[0];
        assert_eq!(rack.id, "drumrack");
        let pads: Vec<(Option<u8>, Option<&str>, &str)> = rack
            .chain
            .iter()
            .map(|c| (c.receive, c.source.as_deref(), c.id.as_str()))
            .collect();
        assert_eq!(
            pads,
            vec![
                (Some(36), Some("/k2.wav"), "simpler"),
                (Some(38), Some("/s.wav"), "simpler")
            ]
        );
        assert!(apply(
            &mut set,
            id::DRUM_PAD_SAMPLE,
            Some(&format!("{track} 200 /x.wav"))
        )
        .is_err());
    }

    #[test]
    fn device_sample_loads_into_simpler_adding_one_when_missing() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        apply(
            &mut set,
            id::DEVICE_SAMPLE,
            Some(&format!("{track} /tmp/a b.wav")),
        )
        .unwrap();
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        assert_eq!(t.devices.len(), 1);
        assert_eq!(t.devices[0].id, "simpler");
        assert_eq!(t.devices[0].source.as_deref(), Some("/tmp/a b.wav"));
        // A second load replaces the sample, not the device.
        apply(
            &mut set,
            id::DEVICE_SAMPLE,
            Some(&format!("{track} /tmp/c.wav")),
        )
        .unwrap();
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        assert_eq!(t.devices.len(), 1);
        assert_eq!(t.devices[0].source.as_deref(), Some("/tmp/c.wav"));
        assert!(set.undo());
        let t = set.state().tracks.iter().find(|t| t.id == track).unwrap();
        assert_eq!(t.devices[0].source.as_deref(), Some("/tmp/a b.wav"));
        assert!(apply(&mut set, id::DEVICE_SAMPLE, Some("999 /x.wav")).is_err());
    }

    #[test]
    fn every_id_is_unique_and_findable() {
        let mut seen = HashSet::new();
        for command in COMMANDS {
            assert!(seen.insert(command.id), "duplicate {}", command.id);
            assert!(find(command.id).is_some());
        }
        assert_eq!(seen.len(), COMMANDS.len());
        assert!(COMMANDS.len() >= 24);
    }

    #[test]
    fn tempo_command_changes_the_model() {
        let mut set = LiveSet::new();
        assert_eq!(
            apply(&mut set, id::SET_TEMPO, Some("96")).unwrap(),
            "tempo 96"
        );
        assert_eq!(set.state().tempo, 96.0);
        assert!(apply(&mut set, id::SET_TEMPO, Some("x")).is_err());
        assert!(apply(&mut set, id::SET_TEMPO, None).is_err());
    }

    #[test]
    fn undo_command_works() {
        let mut set = LiveSet::new();
        apply(&mut set, id::SET_TEMPO, Some("96")).unwrap();
        assert_eq!(apply(&mut set, id::EDIT_UNDO, None).unwrap(), "undo true");
        assert_eq!(set.state().tempo, 120.0);
    }

    #[test]
    fn track_and_clip_commands() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let note = apply(&mut set, id::CLIP_ADD, Some(&format!("{track} Bass"))).unwrap();
        assert!(note.starts_with("clip "));
        assert_eq!(set.state().tracks[0].clips.len(), 1);
        apply(&mut set, id::TRACK_RENAME, Some(&format!("{track} Drums"))).unwrap();
        assert_eq!(set.state().tracks[0].name, "Drums");
        apply(&mut set, id::TRACK_SOLO, Some(&format!("{track} on"))).unwrap();
        assert!(set.state().tracks[0].solo);
    }

    #[test]
    fn device_commands_add_and_change_a_device() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let note = apply(&mut set, id::DEVICE_ADD, Some(&format!("{track} utility"))).unwrap();
        assert_eq!(note, "device 0");
        apply(&mut set, id::DEVICE_PARAM, Some(&format!("{track} 0 0 -6"))).unwrap();
        assert_eq!(set.state().tracks[0].devices[0].values[0], -6.0);
        apply(&mut set, id::DEVICE_BYPASS, Some(&format!("{track} 0 on"))).unwrap();
        assert!(set.state().tracks[0].devices[0].bypass);
        apply(&mut set, id::DEVICE_REMOVE, Some(&format!("{track} 0"))).unwrap();
        assert!(set.state().tracks[0].devices.is_empty());
        assert!(apply(&mut set, id::DEVICE_ADD, Some(&format!("{track} nope"))).is_err());
    }

    #[test]
    fn clip_source_and_start_commands() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let clip = set.add_clip(track, "Tone", 1.0).unwrap();
        apply(
            &mut set,
            id::CLIP_SOURCE,
            Some(&format!("{clip} out/tone.wav")),
        )
        .unwrap();
        assert_eq!(
            set.state().tracks[0].clips[0].source.as_deref(),
            Some("out/tone.wav")
        );
        apply(&mut set, id::CLIP_START, Some(&format!("{clip} 1.5"))).unwrap();
        assert_eq!(set.state().tracks[0].clips[0].start, 1.5);
        assert!(apply(&mut set, id::CLIP_START, Some(&format!("{clip} x"))).is_err());
    }

    #[test]
    fn note_commands_change_a_midi_clip() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 4.0).unwrap();
        apply(&mut set, id::NOTE_ADD, Some(&format!("{clip} 60 0 1 100"))).unwrap();
        apply(&mut set, id::NOTE_ADD, Some(&format!("{clip} 64 2 0.5 90"))).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes.len(), 2);
        apply(&mut set, id::NOTE_REMOVE, Some(&format!("{clip} 0"))).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes.len(), 1);
        assert!(apply(&mut set, id::NOTE_ADD, Some(&format!("{clip} 60"))).is_err());
    }

    #[test]
    fn modulation_command_adds_a_lfo() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        apply(
            &mut set,
            id::MODULATION_ADD,
            Some(&format!("{track} device:0:0 2 1 -35 0")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].modulation.len(), 1);
        assert!(apply(&mut set, id::MODULATION_ADD, Some("x")).is_err());
    }

    #[test]
    fn rack_command_builds_a_chain() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        apply(&mut set, id::DEVICE_ADD, Some(&format!("{track} rack"))).unwrap();
        apply(
            &mut set,
            id::RACK_DEVICE_ADD,
            Some(&format!("{track} 0 utility")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].devices[0].chain.len(), 1);
        assert!(apply(
            &mut set,
            id::RACK_DEVICE_ADD,
            Some(&format!("{track} 0 nope"))
        )
        .is_err());
    }

    #[test]
    fn macro_commands_add_map_and_turn() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        apply(&mut set, id::DEVICE_ADD, Some(&format!("{track} utility"))).unwrap();
        apply(&mut set, id::MACRO_ADD, Some(&format!("{track} Tone"))).unwrap();
        apply(
            &mut set,
            id::MACRO_MAP,
            Some(&format!("{track} 0 0 0 -35 0")),
        )
        .unwrap();
        apply(&mut set, id::MACRO_SET, Some(&format!("{track} 0 1"))).unwrap();
        let state = set.state();
        assert_eq!(state.tracks[1].macros[0].value, 1.0);
        assert_eq!(state.tracks[1].devices[0].values[0], 0.0);
        assert!(apply(&mut set, id::MACRO_SET, Some("x")).is_err());
    }

    #[test]
    fn automation_command_adds_points() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        apply(
            &mut set,
            id::AUTOMATION_ADD,
            Some(&format!("{track} volume 0.0 0")),
        )
        .unwrap();
        apply(
            &mut set,
            id::AUTOMATION_ADD,
            Some(&format!("{track} volume 1.0 -60")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].automation[0].points.len(), 2);
        assert!(apply(&mut set, id::AUTOMATION_ADD, Some("x")).is_err());
    }

    #[test]
    fn warp_mode_and_marker_commands() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        let clip = set.add_clip(track, "Loop", 4.0).unwrap();
        assert_eq!(
            apply(
                &mut set,
                id::CLIP_WARP_MODE,
                Some(&format!("{clip} texture"))
            )
            .unwrap(),
            format!("clip {clip} warp mode Texture")
        );
        apply(&mut set, id::CLIP_WARP_MARKER, Some(&format!("{clip} 0 0"))).unwrap();
        apply(
            &mut set,
            id::CLIP_WARP_MARKER,
            Some(&format!("{clip} 4 44100")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].clips[0].warp_markers.len(), 2);
        assert!(apply(&mut set, id::CLIP_WARP_MODE, Some(&format!("{clip} nope"))).is_err());
    }

    #[test]
    fn send_command_sets_a_return_level() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        assert!(apply(&mut set, id::SEND_SET, Some(&format!("{track} 0 0.5"))).is_err());
        set.add_track(TrackKind::Return);
        assert_eq!(
            apply(&mut set, id::SEND_SET, Some(&format!("{track} 0 0.5"))).unwrap(),
            "send 0 = 0.5"
        );
        assert_eq!(set.state().tracks[0].sends, [0.5]);
        assert!(apply(&mut set, id::SEND_SET, Some("x")).is_err());
    }

    #[test]
    fn quantize_and_transpose_commands() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 4.0).unwrap();
        apply(
            &mut set,
            id::NOTE_ADD,
            Some(&format!("{clip} 60 0.1 0.5 100")),
        )
        .unwrap();
        assert_eq!(
            apply(&mut set, id::NOTE_QUANTIZE, Some(&format!("{clip} 0.25"))).unwrap(),
            "1 notes quantized"
        );
        assert_eq!(set.state().tracks[1].clips[0].notes[0].start, 0.0);
        apply(&mut set, id::NOTE_TRANSPOSE, Some(&format!("{clip} 12"))).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].notes[0].pitch, 72);
        assert!(apply(&mut set, id::NOTE_QUANTIZE, Some(&format!("{clip} x"))).is_err());
    }

    #[test]
    fn loop_punch_route_and_group_commands() {
        let mut set = LiveSet::new();
        let a = set.state().tracks[0].id;
        assert_eq!(
            apply(&mut set, id::SET_LOOP, Some("on 4 16")).unwrap(),
            "loop true at 4 beats, length 16"
        );
        assert!(set.state().loop_brace.enabled);
        assert!(apply(&mut set, id::SET_LOOP, Some("on -1 8")).is_err());
        assert_eq!(
            apply(&mut set, id::SET_PUNCH, Some("1 2.5")).unwrap(),
            "punch 1 to 2.5 s"
        );
        assert_eq!(
            apply(&mut set, id::SET_PUNCH, Some("off")).unwrap(),
            "punch cleared"
        );
        assert!(apply(&mut set, id::SET_PUNCH, Some("2 1")).is_err());
        apply(&mut set, id::TRACK_ROUTE, Some(&format!("{a} Ext-In-1 B"))).unwrap();
        assert_eq!(set.state().tracks[0].output, "B");
        let group = apply(&mut set, id::TRACK_GROUP, Some(&format!("{a}"))).unwrap();
        assert!(group.starts_with("group "));
        assert!(set.state().tracks[0].group_id.is_some());
        apply(&mut set, id::TRACK_UNGROUP, Some(&format!("{a}"))).unwrap();
        assert_eq!(set.state().tracks[0].group_id, None);
        apply(&mut set, id::TRACK_SOLO, Some(&format!("{a} on"))).unwrap();
        apply(&mut set, id::TRACK_UNSOLO, None).unwrap();
        assert!(!set.state().tracks[0].solo);
        assert!(apply(&mut set, id::TRACK_GROUP, Some("x")).is_err());
    }

    #[test]
    fn warp_marker_move_and_remove_commands() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let clip = set.add_clip(track, "Loop", 4.0).unwrap();
        apply(&mut set, id::CLIP_WARP_MARKER, Some(&format!("{clip} 0 0"))).unwrap();
        apply(
            &mut set,
            id::CLIP_WARP_MARKER,
            Some(&format!("{clip} 4 44100")),
        )
        .unwrap();
        apply(
            &mut set,
            id::CLIP_WARP_MARKER_MOVE,
            Some(&format!("{clip} 1 2 22050")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[0].clips[0].warp_markers[1].beat, 2.0);
        apply(
            &mut set,
            id::CLIP_WARP_MARKER_REMOVE,
            Some(&format!("{clip} 0")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[0].clips[0].warp_markers.len(), 1);
        assert!(apply(
            &mut set,
            id::CLIP_WARP_MARKER_REMOVE,
            Some(&format!("{clip} 9"))
        )
        .is_err());
    }

    #[test]
    fn midi_effect_command_transforms_clip_notes() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_clip(track, "Hook", 4.0).unwrap();
        apply(&mut set, id::NOTE_ADD, Some(&format!("{clip} 60 0 1 100"))).unwrap();
        assert_eq!(
            apply(
                &mut set,
                id::MIDI_EFFECT,
                Some(&format!("{clip} chord 4 7"))
            )
            .unwrap(),
            format!("chord on clip {clip}: 3 notes")
        );
        assert_eq!(set.state().tracks[1].clips[0].notes.len(), 3);
        assert!(apply(&mut set, id::MIDI_EFFECT, Some(&format!("{clip} nope"))).is_err());
        assert!(apply(&mut set, id::MIDI_EFFECT, Some("999 pitch 12")).is_err());
        set.undo();
        assert_eq!(set.state().tracks[1].clips[0].notes.len(), 1);
    }

    #[test]
    fn plugin_device_command_stores_library_and_id() {
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        assert_eq!(
            apply(
                &mut set,
                id::DEVICE_ADD_PLUGIN,
                Some(&format!("{track} /tmp/stub.so dev.example.gain"))
            )
            .unwrap(),
            "device 0"
        );
        let device = &set.state().tracks[0].devices[0];
        assert_eq!(device.id, "clap:dev.example.gain");
        assert_eq!(device.source.as_deref(), Some("/tmp/stub.so"));
        assert!(apply(&mut set, id::DEVICE_ADD_PLUGIN, Some("x")).is_err());
    }

    #[test]
    fn macro_button_move_and_curve_commands() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Audio);
        apply(&mut set, id::DEVICE_ADD, Some(&format!("{track} utility"))).unwrap();
        apply(&mut set, id::MACRO_ADD, Some(&format!("{track} Tone"))).unwrap();
        apply(&mut set, id::MACRO_ADD, Some(&format!("{track} Space"))).unwrap();
        apply(
            &mut set,
            id::MACRO_MAP,
            Some(&format!("{track} 0 0 0 -35 0 2")),
        )
        .unwrap();
        assert_eq!(set.state().tracks[1].macro_mappings[0].curve, 2.0);
        apply(&mut set, id::MACRO_SET, Some(&format!("{track} 0 0.5"))).unwrap();
        let gain = set.state().tracks[1].devices[0].values[0];
        assert!((gain - (-35.0 + 35.0 * 0.25)).abs() < 0.01, "{gain}");
        assert_eq!(
            apply(&mut set, id::MACRO_BUTTON, Some(&format!("{track} 1 on"))).unwrap(),
            "macro 1 button true"
        );
        assert!(set.state().tracks[1].macros[1].is_button);
        apply(&mut set, id::MACRO_MOVE, Some(&format!("{track} 1 0"))).unwrap();
        assert_eq!(set.state().tracks[1].macros[0].name, "Space");
        assert_eq!(set.state().tracks[1].macro_mappings[0].macro_index, 1);
        assert!(apply(&mut set, id::MACRO_MOVE, Some(&format!("{track} 0 9"))).is_err());
    }

    #[test]
    fn step_commands_create_and_edit_steps() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let note = apply(
            &mut set,
            id::CLIP_ADD_STEP,
            Some(&format!("{track} My Seq 16")),
        )
        .unwrap();
        assert!(note.starts_with("clip "));
        let clip: u64 = note.split_whitespace().nth(1).unwrap().parse().unwrap();
        apply(
            &mut set,
            id::STEP_SET,
            Some(&format!("{clip} 0 60 100 0.8")),
        )
        .unwrap();
        apply(
            &mut set,
            id::STEP_SET,
            Some(&format!("{clip} 1 - 0 0.8 4 0.5 -0.25")),
        )
        .unwrap();
        let clip_state = &set.state().tracks[1].clips[0];
        assert_eq!(clip_state.steps[0].pitch, Some(60));
        assert_eq!(clip_state.steps[1].pitch, None);
        assert_eq!(clip_state.steps[1].repeat, 4);
        assert_eq!(clip_state.steps[1].chance, 0.5);
        apply(&mut set, id::STEP_COUNT, Some(&format!("{clip} 8"))).unwrap();
        apply(&mut set, id::STEP_PLAYBACK, Some(&format!("{clip} 0.5 on"))).unwrap();
        assert_eq!(set.state().tracks[1].clips[0].swing, 0.5);
        assert!(apply(&mut set, id::STEP_SET, Some(&format!("{clip} 0"))).is_err());
        assert!(apply(&mut set, id::STEP_COUNT, Some(&format!("{clip} 4"))).is_err());
    }

    #[test]
    fn tempo_and_signature_point_commands() {
        let mut set = LiveSet::new();
        assert_eq!(
            apply(&mut set, id::SET_TEMPO_POINT, Some("16 140")).unwrap(),
            "tempo 140 at beat 16"
        );
        assert_eq!(
            apply(&mut set, id::SET_SIGNATURE_POINT, Some("16 3 4")).unwrap(),
            "signature 3/4 at beat 16"
        );
        assert_eq!(set.state().tempo_points.len(), 1);
        assert_eq!(set.state().signature_points[0].signature, (3, 4));
        assert!(apply(&mut set, id::SET_SIGNATURE_POINT, Some("0 4 3")).is_err());
    }

    #[test]
    fn step_rate_and_groove_commands() {
        let mut set = LiveSet::new();
        let track = set.add_track(TrackKind::Midi);
        let clip = set.add_step_clip(track, "Seq", 16).unwrap();
        assert_eq!(
            apply(&mut set, id::STEP_RATE, Some(&format!("{clip} 2"))).unwrap(),
            format!("clip {clip} step rate 2")
        );
        assert_eq!(
            apply(&mut set, id::GROOVE_SET, Some(&format!("{clip} 0.5"))).unwrap(),
            format!("clip {clip} groove 50%")
        );
        assert!(apply(&mut set, id::STEP_RATE, Some(&format!("{clip} 9"))).is_err());
    }

    #[test]
    fn preset_add_and_replace_commands() {
        let dir = std::env::temp_dir().join("ableton-preset-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("utility-preset.ablt");
        let mut state = ableton_devices::default_state("utility").unwrap();
        state.values[0] = -9.0;
        std::fs::write(&path, serde_json::to_string_pretty(&state).unwrap()).unwrap();
        let mut set = LiveSet::new();
        let track = set.state().tracks[0].id;
        let arg = format!("{track} {}", path.display());
        assert_eq!(
            apply(&mut set, id::DEVICE_ADD_PRESET, Some(&arg)).unwrap(),
            "device 0 added from preset Utility"
        );
        assert_eq!(set.state().tracks[0].devices[0].values[0], -9.0);
        state.values[0] = -3.0;
        std::fs::write(&path, serde_json::to_string_pretty(&state).unwrap()).unwrap();
        let arg = format!("{track} 0 {}", path.display());
        assert_eq!(
            apply(&mut set, id::DEVICE_REPLACE, Some(&arg)).unwrap(),
            "device 0 replaced with Utility"
        );
        assert_eq!(set.state().tracks[0].devices[0].values[0], -3.0);
        // Unknown device id in a preset is rejected; missing file too.
        let bad = dir.join("bogus-preset.ablt");
        let mut bogus = ableton_devices::default_state("utility").unwrap();
        bogus.id = "nope".to_string();
        std::fs::write(&bad, serde_json::to_string_pretty(&bogus).unwrap()).unwrap();
        assert!(apply(
            &mut set,
            id::DEVICE_ADD_PRESET,
            Some(&format!("{track} {}", bad.display()))
        )
        .is_err());
        assert!(apply(
            &mut set,
            id::DEVICE_ADD_PRESET,
            Some(&format!("{track} /nonexistent/x.ablt"))
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn view_commands_are_not_model_commands() {
        let mut set = LiveSet::new();
        let before = set.to_json();
        apply(&mut set, id::VIEW_CLIP, None).unwrap();
        assert_eq!(set.to_json(), before);
        assert_eq!(find(id::VIEW_CLIP).unwrap().scope, Scope::View);
    }

    #[test]
    fn unknown_command_is_an_error() {
        let mut set = LiveSet::new();
        assert!(apply(&mut set, "nope.nope", None).is_err());
    }
}
