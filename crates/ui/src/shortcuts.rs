//! Key bindings from `docs/live12/shortcuts.md`.
//!
//! One action per shortcut. The shell, the menu bar and the CLI all feed the same [`Action`],
//! so a key never does something the command registry cannot do (M3).

use egui::{Key, Modifiers};

use crate::geometry::{DetailPage, Screen};

/// A user action that the shell knows how to apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    SelectSlot { track: u16, scene: u16 },
    SelectTrack(u16),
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
            Key::Space => Some(TogglePlay),
            Key::F9 => Some(ToggleRecord),
            Key::O => Some(ToggleMetronome),
            _ => None,
        };
    }
    if mods == Modifiers::SHIFT {
        return match key {
            Key::Tab => Some(ToggleDetailPage),
            Key::Questionmark => Some(ToggleInfoView),
            _ => None,
        };
    }
    if mods == ctrl_alt {
        return match key {
            Key::Num3 => Some(ShowClipView),
            Key::Num4 => Some(ShowDeviceView),
            Key::M => Some(ToggleMixer),
            Key::B => Some(ToggleBrowser),
            _ => None,
        };
    }
    if mods == Modifiers::CTRL && key == Key::Comma {
        return Some(OpenSettings);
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
        ];
        for action in actions {
            assert!(
                ableton_commands::find(action.id()).is_some(),
                "missing command for {action:?}"
            );
        }
    }
}
