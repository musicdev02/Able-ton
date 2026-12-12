//! A control-surface mapping for an 8x8 pad grid, scene buttons, track stops,
//! transport and macro knobs.
//!
//! This mapping is project-defined v1, chosen for this app and recorded here;
//! it is not a claim about any hardware vendor's wire protocol. The exact
//! Push 2 MIDI protocol is only partly public and stays an open unknown in
//! `docs/live12/unknowns.md`, so hardware support is built on this stable
//! internal mapping first: decoding a MIDI message gives a surface event,
//! and [`command_id`] names the registry command it drives.

/// Pads across (tracks) and down (scenes).
pub const COLUMNS: usize = 8;
pub const ROWS: usize = 8;
/// First pad note; pads run bottom-left upward, 36..=99.
pub const PAD_BASE: u8 = 36;
/// Scene launch buttons: notes 101..=108, one per scene row.
pub const SCENE_BASE: u8 = 101;
/// Track stop buttons: notes 109..=116, one per track column.
pub const STOP_BASE: u8 = 109;
/// Transport play/stop toggle controller.
pub const CC_TRANSPORT: u8 = 14;
/// Macro knob controllers: 71..=78.
pub const CC_KNOB_BASE: u8 = 71;
/// Fader controllers: 1..=8.
pub const CC_FADER_BASE: u8 = 1;

/// One control-surface event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceEvent {
    Pad { track: usize, scene: usize },
    SceneLaunch { scene: usize },
    TrackStop { track: usize },
    TransportTogglePlay,
    Knob { index: usize, value: f32 },
    Fader { index: usize, value: f32 },
}

impl SurfaceEvent {
    /// The registry command this event drives.
    pub fn command_id(self) -> &'static str {
        match self {
            SurfaceEvent::Pad { .. } | SurfaceEvent::SceneLaunch { .. } => "slot.launch",
            SurfaceEvent::TrackStop { .. } => "transport.stop",
            SurfaceEvent::TransportTogglePlay => "transport.play",
            SurfaceEvent::Knob { .. } | SurfaceEvent::Fader { .. } => "device.param",
        }
    }
}

/// Note number for a pad, if the position is on the 8x8 grid.
pub fn pad_note(track: usize, scene: usize) -> Option<u8> {
    if track < COLUMNS && scene < ROWS {
        Some(PAD_BASE + (scene * COLUMNS + track) as u8)
    } else {
        None
    }
}

/// Grid position for a pad note, if it is one.
pub fn pad_at(note: u8) -> Option<(usize, usize)> {
    let offset = note.checked_sub(PAD_BASE)?;
    let offset = offset as usize;
    if offset >= COLUMNS * ROWS {
        return None;
    }
    Some((offset % COLUMNS, offset / COLUMNS))
}

/// Decode one 3-byte MIDI message (note on/off or control change).
pub fn decode_midi(bytes: &[u8]) -> Option<SurfaceEvent> {
    let [status, data1, data2] = bytes else {
        return None;
    };
    match status & 0xf0 {
        0x90 if *data2 > 0 => {
            let note = *data1;
            if let Some((track, scene)) = pad_at(note) {
                Some(SurfaceEvent::Pad { track, scene })
            } else if (SCENE_BASE..SCENE_BASE + ROWS as u8).contains(&note) {
                Some(SurfaceEvent::SceneLaunch {
                    scene: (note - SCENE_BASE) as usize,
                })
            } else if (STOP_BASE..STOP_BASE + COLUMNS as u8).contains(&note) {
                Some(SurfaceEvent::TrackStop {
                    track: (note - STOP_BASE) as usize,
                })
            } else {
                None
            }
        }
        0xb0 => {
            let value = *data2 as f32 / 127.0;
            match *data1 {
                CC_TRANSPORT => Some(SurfaceEvent::TransportTogglePlay),
                n if (CC_KNOB_BASE..CC_KNOB_BASE + 8).contains(&n) => Some(SurfaceEvent::Knob {
                    index: (n - CC_KNOB_BASE) as usize,
                    value,
                }),
                n if (CC_FADER_BASE..CC_FADER_BASE + 8).contains(&n) => Some(SurfaceEvent::Fader {
                    index: (n - CC_FADER_BASE) as usize,
                    value,
                }),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A pad light message: note on at the pad with `color` as velocity,
/// or note off when the colour is 0.
pub fn pad_light(track: usize, scene: usize, color: u8) -> Option<[u8; 3]> {
    let note = pad_note(track, scene)?;
    if color == 0 {
        Some([0x80, note, 0])
    } else {
        Some([0x90, note, color])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_notes_round_trip_the_grid() {
        for track in 0..COLUMNS {
            for scene in 0..ROWS {
                let note = pad_note(track, scene).unwrap();
                assert_eq!(pad_at(note), Some((track, scene)));
            }
        }
        assert_eq!(pad_note(8, 0), None);
        assert_eq!(pad_note(0, 8), None);
        assert_eq!(pad_at(35), None);
        assert_eq!(pad_at(100), None);
    }

    #[test]
    fn note_messages_decode_to_events() {
        let pad = decode_midi(&[0x90, pad_note(2, 3).unwrap(), 100]).unwrap();
        assert_eq!(pad, SurfaceEvent::Pad { track: 2, scene: 3 });
        assert_eq!(pad.command_id(), "slot.launch");
        assert_eq!(
            decode_midi(&[0x90, SCENE_BASE + 1, 100]),
            Some(SurfaceEvent::SceneLaunch { scene: 1 })
        );
        assert_eq!(
            decode_midi(&[0x90, STOP_BASE + 4, 100]),
            Some(SurfaceEvent::TrackStop { track: 4 })
        );
        // Note-off and velocity-zero presses are not events.
        assert_eq!(decode_midi(&[0x90, 40, 0]), None);
        assert_eq!(decode_midi(&[0x80, 40, 0]), None);
    }

    #[test]
    fn controllers_decode_and_clamp_to_the_mapping() {
        assert_eq!(
            decode_midi(&[0xb0, CC_TRANSPORT, 127]),
            Some(SurfaceEvent::TransportTogglePlay)
        );
        match decode_midi(&[0xb0, CC_KNOB_BASE + 3, 127]) {
            Some(SurfaceEvent::Knob { index, value }) => {
                assert_eq!(index, 3);
                assert!((value - 1.0).abs() < 1e-6);
            }
            other => panic!("knob decoded to {other:?}"),
        }
        match decode_midi(&[0xb0, CC_FADER_BASE, 0]) {
            Some(SurfaceEvent::Fader { index, value }) => {
                assert_eq!(index, 0);
                assert_eq!(value, 0.0);
            }
            other => panic!("fader decoded to {other:?}"),
        }
        assert_eq!(decode_midi(&[0xb0, 99, 64]), None);
        assert_eq!(decode_midi(&[0x90, 40]), None);
        assert_eq!(decode_midi(&[]), None);
    }

    #[test]
    fn pad_lights_use_note_off_for_dark() {
        assert_eq!(pad_light(0, 0, 0), Some([0x80, PAD_BASE, 0]));
        assert_eq!(pad_light(1, 0, 64), Some([0x90, PAD_BASE + 1, 64]));
        assert_eq!(pad_light(8, 0, 64), None);
    }
}
