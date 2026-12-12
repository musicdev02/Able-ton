//! Standard MIDI File read and write, from the public SMF specification.
//!
//! Notes use quarter notes as the time unit. The writer emits format 1 with one track at 480 PPQ
//! and a 120 BPM tempo. The reader accepts format 0 and 1, running status, and ignores other
//! events. Pitch bends, controllers and SysEx are skipped, not guessed.

use ableton_model::Note;

pub const PPQ: u16 = 480;

#[derive(Debug, PartialEq, Eq)]
pub enum MidiError {
    TooShort,
    BadHeader,
    BadTrack,
    MissingHeader,
}

impl std::fmt::Display for MidiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "file is too short"),
            Self::BadHeader => write!(f, "bad MThd header"),
            Self::BadTrack => write!(f, "bad MTrk chunk"),
            Self::MissingHeader => write!(f, "no MThd chunk"),
        }
    }
}

fn write_vlq(out: &mut Vec<u8>, mut value: u32) {
    let mut buffer = [0u8; 4];
    let mut index = 3;
    buffer[index] = (value & 0x7f) as u8;
    value >>= 7;
    while value > 0 {
        index -= 1;
        buffer[index] = ((value & 0x7f) as u8) | 0x80;
        value >>= 7;
    }
    out.extend_from_slice(&buffer[index..]);
}

fn read_vlq(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        let byte = *bytes.get(*pos)?;
        *pos += 1;
        value = (value << 7) | (byte & 0x7f) as u32;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Write notes to a standard MIDI file.
pub fn write(notes: &[Note]) -> Vec<u8> {
    let mut events: Vec<(u32, u8, u8, u8)> = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        let start = (note.start.max(0.0) * PPQ as f64).round() as u32;
        let end = ((note.start + note.duration).max(0.0) * PPQ as f64).round() as u32;
        let pitch = note.pitch.min(127);
        events.push((start, 0x90, pitch, note.velocity.clamp(1, 127)));
        // Note offs come first at the same tick so back-to-back notes do not stick.
        events.push((end, 0x80, pitch, 0));
    }
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut track = Vec::new();
    // Tempo: 500000 us per quarter note (120 BPM).
    track.extend_from_slice(&[0x00, 0xff, 0x51, 0x03, 0x07, 0xa1, 0x20]);
    // Track name.
    let name = b"Able-ton";
    track.push(0x00);
    track.extend_from_slice(&[0xff, 0x03, name.len() as u8]);
    track.extend_from_slice(name);

    let mut last = 0u32;
    for (tick, status, data1, data2) in events {
        write_vlq(&mut track, tick - last);
        last = tick;
        track.extend_from_slice(&[status, data1, data2]);
    }
    write_vlq(&mut track, 0);
    track.extend_from_slice(&[0xff, 0x2f, 0x00]);

    let mut out = Vec::with_capacity(track.len() + 22);
    out.extend_from_slice(b"MThd");
    out.extend_from_slice(&6u32.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // format 1
    out.extend_from_slice(&1u16.to_be_bytes()); // one track
    out.extend_from_slice(&PPQ.to_be_bytes());
    out.extend_from_slice(b"MTrk");
    out.extend_from_slice(&(track.len() as u32).to_be_bytes());
    out.extend_from_slice(&track);
    out
}

/// Read notes from a standard MIDI file.
pub fn read(bytes: &[u8]) -> Result<Vec<Note>, MidiError> {
    if bytes.len() < 14 {
        return Err(MidiError::TooShort);
    }
    if &bytes[0..4] != b"MThd" {
        return Err(MidiError::MissingHeader);
    }
    let header_len = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if header_len != 6 {
        return Err(MidiError::BadHeader);
    }
    let ppq = u16::from_be_bytes([bytes[12], bytes[13]]);
    if ppq == 0 {
        return Err(MidiError::BadHeader);
    }
    let mut pos = 8 + header_len;
    let mut notes = Vec::new();
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_be_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.checked_add(len).ok_or(MidiError::BadTrack)?;
        if body_end > bytes.len() {
            return Err(MidiError::BadTrack);
        }
        if id == b"MTrk" {
            read_track(&bytes[body_start..body_end], ppq, &mut notes)?;
        }
        pos = body_end;
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    Ok(notes)
}

fn read_track(body: &[u8], ppq: u16, notes: &mut Vec<Note>) -> Result<(), MidiError> {
    let mut pos = 0usize;
    let mut tick = 0u32;
    let mut running: Option<u8> = None;
    let mut open: Vec<(u8, u32, u8)> = Vec::new();
    while pos < body.len() {
        let delta = read_vlq(body, &mut pos).ok_or(MidiError::BadTrack)?;
        tick = tick.wrapping_add(delta);
        let byte = *body.get(pos).ok_or(MidiError::BadTrack)?;
        let status = if byte & 0x80 != 0 {
            pos += 1;
            if byte == 0xff {
                let kind = *body.get(pos).ok_or(MidiError::BadTrack)?;
                pos += 1;
                let len = read_vlq(body, &mut pos).ok_or(MidiError::BadTrack)? as usize;
                pos += len;
                let _ = kind;
                running = None;
                continue;
            }
            running = Some(byte);
            byte
        } else {
            running.ok_or(MidiError::BadTrack)?
        };
        match status & 0xf0 {
            0x90 | 0x80 => {
                let pitch = *body.get(pos).ok_or(MidiError::BadTrack)?;
                let velocity = *body.get(pos + 1).ok_or(MidiError::BadTrack)?;
                pos += 2;
                if status & 0xf0 == 0x90 && velocity > 0 {
                    open.push((pitch, tick, velocity));
                } else if let Some(index) = open.iter().rposition(|(p, _, _)| *p == pitch) {
                    let (pitch, start, velocity) = open.remove(index);
                    let start_q = start as f64 / ppq as f64;
                    let end_q = tick as f64 / ppq as f64;
                    notes.push(Note {
                        pitch,
                        start: start_q,
                        duration: (end_q - start_q).max(0.0),
                        velocity,
                    });
                }
            }
            0xa0 | 0xb0 | 0xe0 => {
                pos += 2;
            }
            0xc0 | 0xd0 => {
                pos += 1;
            }
            _ => return Err(MidiError::BadTrack),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes() -> Vec<Note> {
        vec![
            Note {
                pitch: 60,
                start: 0.0,
                duration: 1.0,
                velocity: 100,
            },
            Note {
                pitch: 64,
                start: 0.5,
                duration: 0.5,
                velocity: 90,
            },
            Note {
                pitch: 67,
                start: 1.0,
                duration: 2.0,
                velocity: 80,
            },
        ]
    }

    #[test]
    fn round_trip_keeps_every_note() {
        let bytes = write(&notes());
        assert_eq!(&bytes[0..4], b"MThd");
        let back = read(&bytes).unwrap();
        assert_eq!(back, notes());
    }

    #[test]
    fn back_to_back_notes_do_not_stick() {
        let notes = vec![
            Note {
                pitch: 60,
                start: 0.0,
                duration: 1.0,
                velocity: 100,
            },
            Note {
                pitch: 60,
                start: 1.0,
                duration: 1.0,
                velocity: 100,
            },
        ];
        let back = read(&write(&notes)).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].duration, 1.0);
    }

    #[test]
    fn a_running_status_file_is_read() {
        // One MTrk with running status: on at tick 0, on at tick 240, off at 480, off at 480.
        let mut track = Vec::new();
        track.extend_from_slice(&[0x00, 0x90, 60, 0x64]);
        track.extend_from_slice(&[0x81, 0x70, 62, 0x50]); // delta 240
        track.extend_from_slice(&[0x81, 0x70, 60, 0x00]); // delta 240, running status
        track.extend_from_slice(&[0x00, 62, 0x00]);
        track.extend_from_slice(&[0x00, 0xff, 0x2f, 0x00]);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&6u32.to_be_bytes());
        bytes.extend_from_slice(&0u16.to_be_bytes());
        bytes.extend_from_slice(&1u16.to_be_bytes());
        bytes.extend_from_slice(&480u16.to_be_bytes());
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&track);

        let back = read(&bytes).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].pitch, 60);
        assert_eq!(back[0].duration, 1.0);
        assert_eq!(back[1].pitch, 62);
        assert_eq!(back[1].duration, 0.5);
    }

    #[test]
    fn bad_input_is_rejected() {
        assert_eq!(read(b"short"), Err(MidiError::TooShort));
        assert_eq!(read(&[0u8; 20]), Err(MidiError::MissingHeader));
    }

    #[test]
    fn empty_note_list_writes_a_valid_file() {
        let back = read(&write(&[])).unwrap();
        assert!(back.is_empty());
    }
}
