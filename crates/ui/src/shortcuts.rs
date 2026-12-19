//! Key bindings from `docs/live12/shortcuts.md`.
//!
//! One action per shortcut. The shell, the menu bar and the CLI all feed the same [`Action`],
//! so a key never does something the command registry cannot do (M3).

use egui::{Key, Modifiers};

use crate::geometry::{DetailPage, Screen};

/// A user action that the shell knows how to apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    ToggleView,
    ToggleDetailPage,
    ShowClipView,
    ShowDeviceView,
    ToggleMixer,
    ToggleBrowser,
    ToggleInfoView,
    TogglePlay,
    ToggleRecord,
    ToggleMetronome,
    OpenSettings,
    ShowScreen(Screen),
    SetDetailPage(DetailPage),
    SelectSlot {
        track: u16,
        scene: u16,
    },
    SelectTrack(u16),
    LaunchSelected,
    AddAudioTrack,
    AddMidiTrack,
    AddReturnTrack,
    Undo,
    Redo,
    MoveSelection {
        track: i16,
        scene: i16,
    },
    PageScenes(i16),
    DeleteSelected,
    ToggleLoop,
    CloseDialog,
    SoloSelected,
    ArmSelected,
    ActivateTrack(u16),
    TransportHome,
    FocusRegion(u8),
    GroupSelected,
    UngroupSelected,
    InsertMidiClip,
    ToggleTheme,
    ToggleDetailView,
    ToggleSends,
    ToggleDeviceSlots,
    SetTrackFlag {
        track: u16,
        flag: u8,
    },
    UnsoloAll,
    LoadLibraryItem(usize),
    WaveClick(f32),
    BeginRename,
    BeginTempoEntry(char),
    SubmitTextEntry,
    ResizeMixer(i8),
    MoveWarpMarkerAt {
        index: u16,
        fraction: f32,
    },
    SetSendFromDrag {
        track: u16,
        send: u8,
        fraction: f32,
    },
    DragClipTo {
        clip: u64,
        start: f32,
    },
    SetDeviceParamDrag {
        track: u16,
        device: u8,
        param: u8,
        fraction: f32,
    },
    ToggleCapture,
    CycleRouting {
        output: bool,
    },
    CycleLibraryPack,
    /// File > Save Live Set: write the Set to its file.
    SaveSet,
    /// File > Export Audio/Video: render the Set to a WAV next to it.
    ExportAudio,
    /// File > Export MIDI File: the selected MIDI clip to a `.mid`.
    ExportMidi,
    /// File > Open Live Set: prompts for a path.
    OpenSet,
    /// File > Save Live Set As: prompts for a path.
    SaveSetAs,
    /// File > New Live Set (asks once when there are unsaved changes).
    NewSet,
    /// File > Quit Live (asks once when there are unsaved changes).
    Quit,
    CycleLibraryTag,
    ToggleFilterView,
    ToggleTagEditor,
    SelectLibraryPack(u16),
    SelectLibraryTag(u16),
    BeginTagEdit,
    RemoveTagOverride(u16),
    SelectDevice(u16),
    OpenDeviceForTrack(u16),
    /// Drum Rack pad on this note: next choke group (none, 1..16, none).
    CyclePadChoke(u8),
    /// Instrument Rack chain: type its key and velocity zone.
    EditChainZone(u16),
    /// Sampler zone: type its velocity range.
    EditSamplerZone(u16),
}

impl Action {
    /// The command id this action runs. Every id must exist in the registry.
    pub fn id(self) -> &'static str {
        use ableton_commands::id as c;
        use Action::*;
        match self {
            ToggleView => c::VIEW_SESSION,
            ToggleDetailPage => c::VIEW_DEVICE,
            ShowClipView => c::VIEW_CLIP,
            ShowDeviceView => c::VIEW_DEVICE,
            ToggleMixer => c::VIEW_MIXER,
            ToggleBrowser => c::VIEW_BROWSER,
            ToggleInfoView => c::VIEW_INFO,
            TogglePlay => c::TRANSPORT_PLAY,
            ToggleRecord => c::TRANSPORT_RECORD,
            ToggleMetronome => c::TRANSPORT_METRONOME,
            OpenSettings => c::VIEW_SETTINGS,
            ShowScreen(Screen::Session) => c::VIEW_SESSION,
            ShowScreen(Screen::Arrangement) => c::VIEW_ARRANGEMENT,
            SetDetailPage(DetailPage::Clip) => c::VIEW_CLIP,
            SetDetailPage(DetailPage::Device) => c::VIEW_DEVICE,
            SelectSlot { .. } => c::SLOT_SELECT,
            SelectTrack(_) => c::TRACK_SELECT,
            LaunchSelected => c::SLOT_LAUNCH,
            AddAudioTrack => c::TRACK_ADD_AUDIO,
            AddMidiTrack => c::TRACK_ADD_MIDI,
            AddReturnTrack => c::TRACK_ADD_RETURN,
            Undo => c::EDIT_UNDO,
            Redo => c::EDIT_REDO,
            MoveSelection { .. } | PageScenes(_) | FocusRegion(_) => c::SLOT_SELECT,
            DeleteSelected => c::CLIP_REMOVE,
            ToggleLoop => c::SET_LOOP,
            CloseDialog => c::VIEW_SETTINGS,
            SoloSelected | SetTrackFlag { flag: 1, .. } => c::TRACK_SOLO,
            ArmSelected | SetTrackFlag { flag: 2, .. } => c::TRACK_ARM,
            ActivateTrack(_) | SetTrackFlag { .. } => c::TRACK_MUTE,
            TransportHome => c::TRANSPORT_STOP,
            GroupSelected => c::TRACK_GROUP,
            UngroupSelected => c::TRACK_UNGROUP,
            InsertMidiClip => c::CLIP_ADD,
            ToggleTheme => c::VIEW_THEME,
            ToggleDetailView => c::VIEW_CLIP,
            ToggleSends | ToggleDeviceSlots | ResizeMixer(_) => c::VIEW_MIXER,
            UnsoloAll => c::TRACK_UNSOLO,
            WaveClick(_) => c::CLIP_WARP_MARKER,
            BeginRename => c::TRACK_RENAME,
            BeginTempoEntry(_) | SubmitTextEntry => c::SET_TEMPO,
            MoveWarpMarkerAt { .. } => c::CLIP_WARP_MARKER_MOVE,
            SetSendFromDrag { .. } => c::SEND_SET,
            DragClipTo { .. } => c::CLIP_START,
            SetDeviceParamDrag { .. } => c::DEVICE_PARAM,
            ToggleCapture => c::AUTOMATION_CAPTURE,
            CycleRouting { .. } => c::TRACK_ROUTE,
            CycleLibraryPack | CycleLibraryTag | ToggleFilterView | ToggleTagEditor
            | SelectLibraryPack(_) | SelectLibraryTag(_) | BeginTagEdit | RemoveTagOverride(_) => {
                c::VIEW_BROWSER
            }
            SelectDevice(_) | OpenDeviceForTrack(_) => c::VIEW_DEVICE,
            CyclePadChoke(_) => c::DRUM_PAD_CHOKE,
            EditChainZone(_) => c::RACK_ZONE,
            EditSamplerZone(_) => c::SAMPLER_ZONE_VEL,
            SaveSet => c::SET_SAVE,
            ExportAudio => c::SET_EXPORT,
            ExportMidi => c::MIDI_EXPORT,
            NewSet => c::SET_NEW,
            OpenSet => c::SET_LOAD,
            SaveSetAs => c::SET_SAVE_AS,
            Quit => c::APP_QUIT,
            LoadLibraryItem(_) => c::DEVICE_ADD,
        }
    }
}

/// Map a key and its modifiers to an action, or `None`.
pub fn action_for(key: Key, mods: Modifiers) -> Option<Action> {
    use Action::*;
    let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
    if mods == Modifiers::NONE {
        return match key {
            Key::Tab => Some(ToggleView),
            Key::Enter => Some(LaunchSelected),
            Key::Space => Some(TogglePlay),
            Key::F9 => Some(ToggleRecord),
            Key::O => Some(ToggleMetronome),
            Key::ArrowUp => Some(MoveSelection {
                track: 0,
                scene: -1,
            }),
            Key::ArrowDown => Some(MoveSelection { track: 0, scene: 1 }),
            Key::ArrowLeft => Some(MoveSelection {
                track: -1,
                scene: 0,
            }),
            Key::ArrowRight => Some(MoveSelection { track: 1, scene: 0 }),
            Key::PageDown => Some(PageScenes(1)),
            Key::PageUp => Some(PageScenes(-1)),
            Key::Delete => Some(DeleteSelected),
            Key::Escape => Some(CloseDialog),
            Key::Home => Some(TransportHome),
            Key::F12 => Some(ToggleDetailPage),
            Key::F1 => Some(ActivateTrack(0)),
            Key::F2 => Some(ActivateTrack(1)),
            Key::F3 => Some(ActivateTrack(2)),
            Key::F4 => Some(ActivateTrack(3)),
            Key::F5 => Some(ActivateTrack(4)),
            Key::F6 => Some(ActivateTrack(5)),
            Key::F7 => Some(ActivateTrack(6)),
            Key::F8 => Some(ActivateTrack(7)),
            Key::S => Some(SoloSelected),
            Key::C => Some(ArmSelected),
            _ => None,
        };
    }
    if mods == Modifiers::SHIFT {
        return match key {
            Key::Tab => Some(ToggleDetailPage),
            Key::Questionmark => Some(ToggleInfoView),
            Key::Space => Some(TogglePlay),
            Key::F9 => Some(ToggleRecord),
            _ => None,
        };
    }
    if mods == Modifiers::ALT {
        return match key {
            Key::Num0 => Some(FocusRegion(0)),
            Key::Num1 => Some(FocusRegion(1)),
            Key::Num2 => Some(FocusRegion(2)),
            Key::Num3 => Some(FocusRegion(3)),
            Key::Num4 => Some(FocusRegion(4)),
            Key::Num5 => Some(FocusRegion(5)),
            Key::Num6 => Some(FocusRegion(6)),
            Key::Num7 => Some(FocusRegion(7)),
            Key::Num8 => Some(FocusRegion(8)),
            _ => None,
        };
    }
    if mods == ctrl_alt {
        return match key {
            Key::ArrowUp => Some(ResizeMixer(1)),
            Key::ArrowDown => Some(ResizeMixer(-1)),
            Key::Num3 => Some(ShowClipView),
            Key::Num4 => Some(ShowDeviceView),
            Key::M => Some(ToggleMixer),
            Key::B => Some(ToggleBrowser),
            Key::G => Some(ToggleFilterView),
            Key::H => Some(ToggleTagEditor),
            Key::T => Some(AddReturnTrack),
            _ => None,
        };
    }
    if mods == Modifiers::CTRL {
        return match key {
            Key::T => Some(AddAudioTrack),
            Key::Z => Some(Undo),
            Key::Y => Some(Redo),
            Key::Comma => Some(OpenSettings),
            Key::R => Some(BeginRename),
            Key::L => Some(ToggleLoop),
            Key::G => Some(GroupSelected),
            Key::S => Some(SaveSet),
            Key::N => Some(NewSet),
            Key::O => Some(OpenSet),
            Key::Q => Some(Quit),
            _ => None,
        };
    }
    if mods == (Modifiers::CTRL | Modifiers::SHIFT) {
        return match key {
            Key::T => Some(AddMidiTrack),
            Key::G => Some(UngroupSelected),
            Key::M => Some(InsertMidiClip),
            Key::R => Some(ExportAudio),
            Key::E => Some(ExportMidi),
            Key::S => Some(SaveSetAs),
            _ => None,
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_switches_views_and_shift_tab_switches_detail_page() {
        assert_eq!(
            action_for(Key::Tab, Modifiers::NONE),
            Some(Action::ToggleView)
        );
        assert_eq!(
            action_for(Key::Tab, Modifiers::SHIFT),
            Some(Action::ToggleDetailPage)
        );
    }

    #[test]
    fn ctrl_alt_digits_open_the_detail_views() {
        let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
        assert_eq!(action_for(Key::Num3, ctrl_alt), Some(Action::ShowClipView));
        assert_eq!(
            action_for(Key::Num4, ctrl_alt),
            Some(Action::ShowDeviceView)
        );
        assert_eq!(action_for(Key::G, ctrl_alt), Some(Action::ToggleFilterView));
        assert_eq!(action_for(Key::H, ctrl_alt), Some(Action::ToggleTagEditor));
    }

    #[test]
    fn transport_keys_map() {
        assert_eq!(
            action_for(Key::Space, Modifiers::NONE),
            Some(Action::TogglePlay)
        );
        assert_eq!(
            action_for(Key::F9, Modifiers::NONE),
            Some(Action::ToggleRecord)
        );
        assert_eq!(
            action_for(Key::O, Modifiers::NONE),
            Some(Action::ToggleMetronome)
        );
    }

    #[test]
    fn unmapped_keys_do_nothing() {
        assert_eq!(action_for(Key::A, Modifiers::NONE), None);
        assert_eq!(action_for(Key::Num3, Modifiers::NONE), None);
    }

    #[test]
    fn track_and_undo_keys_map() {
        assert_eq!(action_for(Key::S, Modifiers::CTRL), Some(Action::SaveSet));
        assert_eq!(action_for(Key::N, Modifiers::CTRL), Some(Action::NewSet));
        assert_eq!(action_for(Key::O, Modifiers::CTRL), Some(Action::OpenSet));
        assert_eq!(
            action_for(Key::S, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::SaveSetAs)
        );
        assert_eq!(action_for(Key::Q, Modifiers::CTRL), Some(Action::Quit));
        assert_eq!(
            action_for(Key::E, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::ExportMidi)
        );
        assert_eq!(
            action_for(Key::R, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::ExportAudio)
        );
        assert_eq!(
            action_for(Key::T, Modifiers::CTRL),
            Some(Action::AddAudioTrack)
        );
        assert_eq!(
            action_for(Key::T, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::AddMidiTrack)
        );
        assert_eq!(
            action_for(Key::T, Modifiers::CTRL | Modifiers::ALT),
            Some(Action::AddReturnTrack)
        );
        assert_eq!(action_for(Key::Z, Modifiers::CTRL), Some(Action::Undo));
        assert_eq!(action_for(Key::Y, Modifiers::CTRL), Some(Action::Redo));
        assert_eq!(
            action_for(Key::R, Modifiers::CTRL),
            Some(Action::BeginRename)
        );
    }

    #[test]
    fn navigation_and_focus_keys_map() {
        assert_eq!(
            action_for(Key::ArrowDown, Modifiers::NONE),
            Some(Action::MoveSelection { track: 0, scene: 1 })
        );
        assert_eq!(
            action_for(Key::PageDown, Modifiers::NONE),
            Some(Action::PageScenes(1))
        );
        assert_eq!(
            action_for(Key::Delete, Modifiers::NONE),
            Some(Action::DeleteSelected)
        );
        assert_eq!(
            action_for(Key::Escape, Modifiers::NONE),
            Some(Action::CloseDialog)
        );
        assert_eq!(
            action_for(Key::F3, Modifiers::NONE),
            Some(Action::ActivateTrack(2))
        );
        assert_eq!(
            action_for(Key::S, Modifiers::NONE),
            Some(Action::SoloSelected)
        );
        assert_eq!(
            action_for(Key::C, Modifiers::NONE),
            Some(Action::ArmSelected)
        );
        assert_eq!(
            action_for(Key::Num2, Modifiers::ALT),
            Some(Action::FocusRegion(2))
        );
        assert_eq!(
            action_for(Key::L, Modifiers::CTRL),
            Some(Action::ToggleLoop)
        );
        assert_eq!(
            action_for(Key::G, Modifiers::CTRL),
            Some(Action::GroupSelected)
        );
        assert_eq!(
            action_for(Key::G, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::UngroupSelected)
        );
        assert_eq!(
            action_for(Key::M, Modifiers::CTRL | Modifiers::SHIFT),
            Some(Action::InsertMidiClip)
        );
        assert_eq!(
            action_for(Key::F12, Modifiers::NONE),
            Some(Action::ToggleDetailPage)
        );
    }

    #[test]
    fn every_action_maps_to_a_registered_command() {
        let actions = [
            Action::ToggleView,
            Action::ToggleDetailPage,
            Action::ShowClipView,
            Action::ShowDeviceView,
            Action::ToggleMixer,
            Action::ToggleBrowser,
            Action::ToggleInfoView,
            Action::TogglePlay,
            Action::ToggleRecord,
            Action::ToggleMetronome,
            Action::OpenSettings,
            Action::ShowScreen(Screen::Session),
            Action::ShowScreen(Screen::Arrangement),
            Action::SetDetailPage(DetailPage::Clip),
            Action::SetDetailPage(DetailPage::Device),
            Action::SelectSlot { track: 0, scene: 0 },
            Action::SelectTrack(0),
            Action::LaunchSelected,
            Action::SaveSet,
            Action::ExportAudio,
            Action::ExportMidi,
            Action::NewSet,
            Action::OpenSet,
            Action::SaveSetAs,
            Action::Quit,
            Action::AddAudioTrack,
            Action::AddMidiTrack,
            Action::AddReturnTrack,
            Action::Undo,
            Action::Redo,
            Action::MoveSelection { track: 0, scene: 1 },
            Action::PageScenes(1),
            Action::DeleteSelected,
            Action::ToggleLoop,
            Action::CloseDialog,
            Action::SoloSelected,
            Action::ArmSelected,
            Action::ActivateTrack(0),
            Action::TransportHome,
            Action::FocusRegion(1),
            Action::GroupSelected,
            Action::UngroupSelected,
            Action::InsertMidiClip,
            Action::ToggleTheme,
            Action::ToggleDetailView,
            Action::ToggleSends,
            Action::ToggleDeviceSlots,
            Action::SetTrackFlag { track: 0, flag: 0 },
            Action::SetTrackFlag { track: 0, flag: 1 },
            Action::SetTrackFlag { track: 0, flag: 2 },
            Action::UnsoloAll,
            Action::LoadLibraryItem(0),
            Action::WaveClick(0.5),
            Action::BeginRename,
            Action::BeginTempoEntry('1'),
            Action::SubmitTextEntry,
            Action::ResizeMixer(1),
            Action::MoveWarpMarkerAt {
                index: 0,
                fraction: 0.5,
            },
            Action::SetSendFromDrag {
                track: 0,
                send: 0,
                fraction: 0.5,
            },
            Action::DragClipTo {
                clip: 1,
                start: 1.0,
            },
            Action::SetDeviceParamDrag {
                track: 0,
                device: 0,
                param: 0,
                fraction: 0.5,
            },
            Action::ToggleCapture,
            Action::CycleRouting { output: true },
            Action::CycleLibraryPack,
            Action::CycleLibraryTag,
            Action::ToggleFilterView,
            Action::ToggleTagEditor,
            Action::SelectLibraryPack(0),
            Action::SelectLibraryTag(0),
            Action::BeginTagEdit,
            Action::RemoveTagOverride(0),
            Action::SelectDevice(0),
            Action::OpenDeviceForTrack(0),
        ];
        for action in actions {
            assert!(
                ableton_commands::find(action.id()).is_some(),
                "missing command for {action:?}"
            );
        }
    }
}
