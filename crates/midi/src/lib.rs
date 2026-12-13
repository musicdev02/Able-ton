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

/// Write notes to a standard MIDI file at 120 BPM in 4/4.
pub fn write(notes: &[Note]) -> Vec<u8> {
    write_ex(notes, 120.0, (4, 4))
}

/// Write notes to a standard MIDI file carrying the given tempo and time
/// signature as meta events (Live 13 delta rows 22/23, single values).
pub fn write_ex(notes: &[Note], tempo_bpm: f64, signature: (u8, u8)) -> Vec<u8> {
    write_with_maps(notes, tempo_bpm, signature, &[], &[])
}

fn tempo_payload(bpm: f64) -> Vec<u8> {
    let bpm = if bpm > 0.0 && bpm.is_finite() {
        bpm
    } else {
        120.0
    };
    let micros = (60_000_000.0 / bpm).round() as u32;
    let mut payload = vec![0xff, 0x51, 0x03];
    payload.extend_from_slice(&micros.to_be_bytes()[1..]);
    payload
}

fn signature_payload(signature: (u8, u8)) -> Vec<u8> {
    let dd: u8 = match signature.1 {
        1 => 0,
        2 => 1,
        4 => 2,
        8 => 3,
        16 => 4,
        32 => 5,
        _ => 2,
    };
    let nn = if signature.0 == 0 { 4 } else { signature.0 };
    vec![0xff, 0x58, 0x04, nn, dd, 24, 8]
}

/// Write notes with tempo and signature change points as meta events merged
/// into the note stream by tick (Live 13 delta rows 22/23). Points at beat 0
/// replace the base tempo/signature; meta events sort before notes at the
/// same tick, and note-offs before note-ons.
pub fn write_with_maps(
    notes: &[Note],
    base_tempo_bpm: f64,
    base_signature: (u8, u8),
    tempo_points: &[(f64, f64)],
    signature_points: &[(f64, (u8, u8))],
) -> Vec<u8> {
    // (tick, priority, payload) — priority orders events sharing a tick.
    let mut events: Vec<(u32, u8, Vec<u8>)> = Vec::new();
    let tick_of = |beat: f64| (beat.max(0.0) * PPQ as f64).round() as u32;
    let mut tempos: Vec<(f64, f64)> = tempo_points.to_vec();
    if !tempos.iter().any(|(beat, _)| *beat == 0.0) {
        tempos.push((0.0, base_tempo_bpm));
    }
    for (beat, bpm) in &tempos {
        events.push((tick_of(*beat), 0, tempo_payload(*bpm)));
    }
    let mut sigs: Vec<(f64, (u8, u8))> = signature_points.to_vec();
    if !sigs.iter().any(|(beat, _)| *beat == 0.0) {
        sigs.push((0.0, base_signature));
    }
    for (beat, sig) in &sigs {
        events.push((tick_of(*beat), 1, signature_payload(*sig)));
    }
    // Track name rides along at tick 0 after the other meta events.
    let mut name_payload = vec![0xff, 0x03, b"Able-ton".len() as u8];
    name_payload.extend_from_slice(b"Able-ton");
    events.push((0, 2, name_payload));
    for note in notes {
        let start = tick_of(note.start);
        let end = tick_of(note.start + note.duration);
        let pitch = note.pitch.min(127);
        events.push((start, 4, vec![0x90, pitch, note.velocity.clamp(1, 127)]));
        // Note offs come first at the same tick so back-to-back notes do not stick.
        events.push((end, 3, vec![0x80, pitch, 0]));
    }
    events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let mut track = Vec::new();
    let mut last = 0u32;
    for (tick, _, payload) in &events {
        write_vlq(&mut track, tick - last);
        last = *tick;
        track.extend_from_slice(payload);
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
            if byte == 0xf0 || byte == 0xf7 {
                // SysEx: a length-prefixed blob, skipped like other non-note data.
                let len = read_vlq(body, &mut pos).ok_or(MidiError::BadTrack)? as usize;
                pos += len;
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

/// Errors from a MIDI effect transform.
#[derive(Debug, PartialEq, Eq)]
pub enum EffectError {
    UnknownEffect(String),
    BadParam(&'static str),
}

impl std::fmt::Display for EffectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownEffect(name) => write!(f, "unknown MIDI effect: {name}"),
            Self::BadParam(what) => write!(f, "bad parameter: {what}"),
        }
    }
}

impl std::error::Error for EffectError {}

fn clamp_pitch(pitch: i32) -> u8 {
    pitch.clamp(0, 127) as u8
}

fn param_or(params: &[f64], index: usize, fallback: f64) -> f64 {
    params.get(index).copied().unwrap_or(fallback)
}

/// Apply one MIDI effect (devices catalog §3) to a clip's notes.
///
/// Times stay in the notes' own unit. Parameters per effect:
/// `pitch` semitones; `velocity` percent scale; `length` percent scale;
/// `delay` repeats, then interval; `chord` extra intervals in semitones
/// (default +4, +7); `arpeggiator` step length, then chord intervals
/// (default step 0.25 and 0, +4, +7, +12); `random` chance percent, then seed;
/// `scale` root pitch class (0 = C), then scale intervals (default major);
/// `roundrobin` chain count (default 3), then semitones per chain (default 0).
pub fn transform(notes: &[Note], effect: &str, params: &[f64]) -> Result<Vec<Note>, EffectError> {
    let sorted = |mut out: Vec<Note>| {
        out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
        out
    };
    match effect {
        "pitch" => {
            let shift = param_or(params, 0, 12.0).round() as i32;
            Ok(sorted(
                notes
                    .iter()
                    .map(|n| Note {
                        pitch: clamp_pitch(n.pitch as i32 + shift),
                        ..n.clone()
                    })
                    .collect(),
            ))
        }
        "velocity" => {
            let scale = param_or(params, 0, 100.0) / 100.0;
            Ok(sorted(
                notes
                    .iter()
                    .map(|n| Note {
                        velocity: ((n.velocity as f64 * scale).round() as i32).clamp(1, 127) as u8,
                        ..n.clone()
                    })
                    .collect(),
            ))
        }
        "length" => {
            let scale = param_or(params, 0, 100.0) / 100.0;
            if scale < 0.0 {
                return Err(EffectError::BadParam("length scale must not be negative"));
            }
            Ok(sorted(
                notes
                    .iter()
                    .map(|n| Note {
                        duration: n.duration * scale,
                        ..n.clone()
                    })
                    .collect(),
            ))
        }
        "delay" => {
            let repeats = param_or(params, 0, 3.0).round();
            if !(0.0..=16.0).contains(&repeats) {
                return Err(EffectError::BadParam("delay repeats must be 0-16"));
            }
            let interval = param_or(params, 1, 0.5);
            let mut out: Vec<Note> = notes.to_vec();
            for k in 1..=repeats as usize {
                let decay = 0.8f64.powi(k as i32);
                for note in notes {
                    out.push(Note {
                        start: note.start + interval * k as f64,
                        velocity: ((note.velocity as f64 * decay).round() as i32).clamp(1, 127)
                            as u8,
                        ..note.clone()
                    });
                }
            }
            Ok(sorted(out))
        }
        "chord" => {
            let intervals: Vec<i32> = if params.is_empty() {
                vec![4, 7]
            } else {
                params.iter().map(|p| p.round() as i32).collect()
            };
            let mut out: Vec<Note> = notes.to_vec();
            for note in notes {
                for interval in &intervals {
                    out.push(Note {
                        pitch: clamp_pitch(note.pitch as i32 + interval),
                        ..note.clone()
                    });
                }
            }
            Ok(sorted(out))
        }
        "arpeggiator" => {
            let step = param_or(params, 0, 0.25);
            if step <= 0.0 {
                return Err(EffectError::BadParam("arpeggiator step must be positive"));
            }
            let intervals: Vec<i32> = if params.len() > 1 {
                params[1..].iter().map(|p| p.round() as i32).collect()
            } else {
                vec![0, 4, 7, 12]
            };
            let mut out = Vec::new();
            for note in notes {
                for (i, interval) in intervals.iter().enumerate() {
                    out.push(Note {
                        pitch: clamp_pitch(note.pitch as i32 + interval),
                        start: note.start + step * i as f64,
                        duration: step * 0.9,
                        ..note.clone()
                    });
                }
            }
            Ok(sorted(out))
        }
        "random" => {
            let chance = param_or(params, 0, 50.0).clamp(0.0, 100.0);
            let mut state = (param_or(params, 1, 1.0) as u32).max(1);
            let mut next = move || {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state
            };
            Ok(sorted(
                notes
                    .iter()
                    .map(|n| {
                        let roll = (next() % 100) as f64;
                        if roll < chance {
                            let shift = (next() % 5) as i32 - 2;
                            let vel = (next() % 41) as i32 - 20;
                            Note {
                                pitch: clamp_pitch(n.pitch as i32 + shift),
                                velocity: ((n.velocity as i32 + vel).clamp(1, 127)) as u8,
                                ..n.clone()
                            }
                        } else {
                            n.clone()
                        }
                    })
                    .collect(),
            ))
        }
        "scale" => {
            let root = param_or(params, 0, 0.0).round() as i32;
            let scale: Vec<i32> = if params.len() > 1 {
                params[1..].iter().map(|p| p.round() as i32).collect()
            } else {
                vec![0, 2, 4, 5, 7, 9, 11]
            };
            if scale.is_empty() {
                return Err(EffectError::BadParam("scale needs at least one interval"));
            }
            let in_scale = |pitch: i32| scale.contains(&((pitch - root).rem_euclid(12)));
            Ok(sorted(
                notes
                    .iter()
                    .map(|n| {
                        let mut best: Option<i32> = None;
                        for offset in -6..=6 {
                            let candidate = n.pitch as i32 + offset;
                            if (0..=127).contains(&candidate)
                                && in_scale(candidate)
                                && best.is_none_or(|b| {
                                    (candidate - n.pitch as i32).abs() < (b - n.pitch as i32).abs()
                                })
                            {
                                best = Some(candidate);
                            }
                        }
                        Note {
                            pitch: clamp_pitch(best.unwrap_or(n.pitch as i32)),
                            ..n.clone()
                        }
                    })
                    .collect(),
            ))
        }
        "roundrobin" => {
            let chains = param_or(params, 0, 3.0).round();
            if !(1.0..=8.0).contains(&chains) {
                return Err(EffectError::BadParam("roundrobin chains must be 1-8"));
            }
            let interval = param_or(params, 1, 0.0).round() as i32;
            let chains = chains as usize;
            Ok(sorted(
                notes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Note {
                        pitch: clamp_pitch(n.pitch as i32 + (i % chains) as i32 * interval),
                        ..n.clone()
                    })
                    .collect(),
            ))
        }
        other => Err(EffectError::UnknownEffect(other.to_string())),
    }
}

/// Names of the MIDI effects this crate provides.
pub const EFFECTS: &[&str] = &[
    "arpeggiator",
    "chord",
    "delay",
    "length",
    "pitch",
    "random",
    "roundrobin",
    "scale",
    "velocity",
];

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

    /// M6 gate: a multi-track format-1 file as other tools write it (96 PPQ,
    /// SysEx GM reset, tempo meta, program change, controllers, pitch bend,
    /// running status, note-on velocity 0 as note-off) round-trips its notes
    /// through our writer with no loss.
    #[test]
    fn a_foreign_format_1_file_round_trips_its_notes() {
        fn chunk(id: &[u8], body: &[u8]) -> Vec<u8> {
            let mut out = id.to_vec();
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(body);
            out
        }
        let conductor = [
            0x00, 0xf0, 0x05, 0x7e, 0x7f, 0x09, 0x01, 0xf7, // GM reset SysEx
            0x00, 0xff, 0x51, 0x03, 0x07, 0xa1, 0x20, // 120 BPM
            0x00, 0xff, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08, // 4/4
            0x00, 0xff, 0x2f, 0x00,
        ];
        let melody = [
            0x00, 0xc0, 0x05, // program change
            0x00, 0xb0, 0x07, 0x64, // volume CC
            0x00, 0x90, 0x3c, 0x50, // C4 on
            0x30, 0x40, 0x60, // running status: E4 on, 48 ticks in
            0x30, 0xe0, 0x00, 0x48, // pitch bend
            0x00, 0x90, 0x3c, 0x00, // C4 off (velocity 0)
            0x00, 0x80, 0x40, 0x40, // E4 off
            0x60, 0x90, 0x43, 0x7f, // G4 on at tick 192
            0x81, 0x40, 0x80, 0x43, 0x00, // off 192 ticks later
            0x00, 0xff, 0x2f, 0x00,
        ];
        let mut file = chunk(b"MThd", &[0, 1, 0, 2, 0, 96]);
        file.extend(chunk(b"MTrk", &conductor));
        file.extend(chunk(b"MTrk", &melody));
        let notes = read(&file).unwrap();
        let summary: Vec<(u8, f64, f64, u8)> = notes
            .iter()
            .map(|n| (n.pitch, n.start, n.duration, n.velocity))
            .collect();
        assert_eq!(
            summary,
            vec![(60, 0.0, 1.0, 80), (64, 0.5, 0.5, 96), (67, 2.0, 2.0, 127)]
        );
        assert_eq!(read(&write(&notes)).unwrap(), notes);
    }

    #[test]
    fn bad_input_is_rejected() {
        assert_eq!(read(b"short"), Err(MidiError::TooShort));
        assert_eq!(read(&[0u8; 20]), Err(MidiError::MissingHeader));
    }

    #[test]
    fn pitch_velocity_and_length_transforms() {
        let up = transform(&notes(), "pitch", &[12.0]).unwrap();
        assert_eq!(up[0].pitch, 72);
        let quiet = transform(&notes(), "velocity", &[50.0]).unwrap();
        assert_eq!(quiet[0].velocity, 50);
        let short = transform(&notes(), "length", &[50.0]).unwrap();
        assert_eq!(short[0].duration, 0.5);
        assert_eq!(short[2].duration, 1.0);
        assert!(transform(&notes(), "length", &[-1.0]).is_err());
        assert!(transform(&notes(), "nope", &[]).is_err());
    }

    #[test]
    fn chord_and_delay_add_notes() {
        let chord = transform(&notes()[..1], "chord", &[4.0, 7.0]).unwrap();
        assert_eq!(chord.len(), 3);
        assert_eq!(chord[2].pitch, 67);
        let echoed = transform(&notes()[..1], "delay", &[2.0, 0.5]).unwrap();
        assert_eq!(echoed.len(), 3);
        assert_eq!(echoed[1].start, 0.5);
        assert!(echoed[1].velocity < echoed[0].velocity);
        assert!(echoed[2].velocity < echoed[1].velocity);
    }

    #[test]
    fn arpeggiator_spreads_a_chord_over_steps() {
        let out = transform(&notes()[..1], "arpeggiator", &[0.25]).unwrap();
        assert_eq!(out.len(), 4);
        let pitches: Vec<u8> = out.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [60, 64, 67, 72]);
        assert_eq!(out[3].start, 0.75);
        assert!(transform(&notes(), "arpeggiator", &[0.0]).is_err());
    }

    #[test]
    fn scale_quantizes_to_the_major_scale() {
        let off = vec![Note {
            pitch: 61,
            start: 0.0,
            duration: 1.0,
            velocity: 100,
        }];
        let out = transform(&off, "scale", &[0.0]).unwrap();
        assert!(out[0].pitch == 60 || out[0].pitch == 62, "{}", out[0].pitch);
        let in_scale = vec![Note {
            pitch: 64,
            start: 0.0,
            duration: 1.0,
            velocity: 100,
        }];
        assert_eq!(transform(&in_scale, "scale", &[0.0]).unwrap()[0].pitch, 64);
    }

    #[test]
    fn random_is_deterministic_for_a_seed() {
        let a = transform(&notes(), "random", &[100.0, 7.0]).unwrap();
        let b = transform(&notes(), "random", &[100.0, 7.0]).unwrap();
        assert_eq!(a, b);
        let none = transform(&notes(), "random", &[0.0, 7.0]).unwrap();
        assert_eq!(none, notes());
    }

    #[test]
    fn export_carries_tempo_and_signature() {
        let bytes = write_ex(&notes(), 140.0, (3, 4));
        // 140 BPM = 428571 us per quarter = 0x068A1B.
        let tempo_meta: &[u8] = &[0xff, 0x51, 0x03, 0x06, 0x8a, 0x1b];
        assert!(
            bytes.windows(tempo_meta.len()).any(|w| w == tempo_meta),
            "tempo meta missing"
        );
        let sig_meta: &[u8] = &[0xff, 0x58, 0x04, 0x03, 0x02, 24, 8];
        assert!(
            bytes.windows(sig_meta.len()).any(|w| w == sig_meta),
            "signature meta missing"
        );
        // Notes still round-trip through the extended writer.
        assert_eq!(read(&bytes).unwrap(), notes());
        // The plain writer keeps 120 BPM / 4/4.
        let plain = write(&notes());
        let plain_tempo: &[u8] = &[0xff, 0x51, 0x03, 0x07, 0xa1, 0x20];
        assert!(plain.windows(plain_tempo.len()).any(|w| w == plain_tempo));
    }

    #[test]
    fn export_with_maps_carries_change_points() {
        let bytes = write_with_maps(
            &notes(),
            120.0,
            (4, 4),
            &[(0.0, 120.0), (2.0, 140.0)],
            &[(0.0, (4, 4)), (2.0, (3, 4))],
        );
        let t120: &[u8] = &[0xff, 0x51, 0x03, 0x07, 0xa1, 0x20];
        let t140: &[u8] = &[0xff, 0x51, 0x03, 0x06, 0x8a, 0x1b];
        assert!(bytes.windows(6).any(|w| w == t120));
        assert!(bytes.windows(6).any(|w| w == t140));
        let sig34: &[u8] = &[0xff, 0x58, 0x04, 0x03, 0x02, 24, 8];
        assert!(bytes.windows(sig34.len()).any(|w| w == sig34));
        assert_eq!(read(&bytes).unwrap(), notes());
        // A beat-0 point replaces the base values instead of duplicating them.
        let replaced = write_with_maps(&notes(), 120.0, (4, 4), &[(0.0, 140.0)], &[]);
        assert!(replaced.windows(6).any(|w| w == t140));
        assert!(!replaced.windows(6).any(|w| w == t120));
    }

    #[test]
    fn roundrobin_cycles_notes_through_chains() {
        let out = transform(&notes(), "roundrobin", &[3.0, 12.0]).unwrap();
        let pitches: Vec<u8> = out.iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, [60, 76, 91]);
        let same = transform(&notes(), "roundrobin", &[2.0, 0.0]).unwrap();
        assert_eq!(same, notes());
        assert!(transform(&notes(), "roundrobin", &[9.0]).is_err());
    }

    #[test]
    fn empty_note_list_writes_a_valid_file() {
        let back = read(&write(&[])).unwrap();
        assert!(back.is_empty());
    }
}
