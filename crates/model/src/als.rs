//! Read-only reader for Ableton Live Sets (`.als`).
//!
//! An `.als` file is a gzip stream that holds an XML document. Ableton publishes no schema for
//! it, so this reader is tolerant: it walks the tags, takes the values it knows, and ignores
//! every node it does not. It never writes an `.als` file.

use std::io::Read;
use std::path::Path;

use flate2::read::GzDecoder;

use crate::{Clip, ClipKind, LiveSet, Note, SetState, Track, TrackKind};

/// An error from the `.als` reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlsError {
    Io(String),
    Gzip(String),
    NotALiveSet,
}

impl std::fmt::Display for AlsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::Gzip(err) => write!(f, "cannot unzip the file: {err}"),
            Self::NotALiveSet => write!(f, "not a Live Set"),
        }
    }
}

impl std::error::Error for AlsError {}

/// One clip read from the file.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedClip {
    pub name: String,
    pub notes: Vec<Note>,
    /// First beat of the clip.
    pub start_beats: f64,
    /// Last beat of the clip.
    pub end_beats: f64,
}

/// One track read from the file.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedTrack {
    pub name: String,
    pub kind: TrackKind,
    pub clips: Vec<ImportedClip>,
    /// Count of top-level devices in the track. They are not loaded.
    pub devices: usize,
}

/// The visible part of an `.als` Set.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub tempo: f64,
    pub signature: (u8, u8),
    pub tracks: Vec<ImportedTrack>,
}

impl Imported {
    pub fn clip_count(&self) -> usize {
        self.tracks.iter().map(|t| t.clips.len()).sum()
    }

    pub fn device_count(&self) -> usize {
        self.tracks.iter().map(|t| t.devices).sum()
    }

    /// Build a normal Set from the imported values. Clips start at bar 1 and lengths follow the
    /// Set tempo. Devices are counted but not built.
    pub fn to_set(&self, name: &str) -> LiveSet {
        let tempo = if (20.0..=999.0).contains(&self.tempo) {
            self.tempo
        } else {
            120.0
        };
        let mut state = SetState {
            name: name.to_string(),
            tempo,
            signature: self.signature,
            tracks: Vec::new(),
            main: Track::new(0, "Main".to_string(), TrackKind::Main, 7),
            loop_brace: crate::LoopBrace::default(),
            punch_in: None,
            punch_out: None,
            tempo_points: Vec::new(),
            signature_points: Vec::new(),
            next_id: 1,
        };
        let mut next = self.tracks.len() as u64 + 1;
        for (index, imported) in self.tracks.iter().enumerate() {
            let count = state
                .tracks
                .iter()
                .filter(|t| t.kind == imported.kind)
                .count()
                + 1;
            let name = if imported.name.trim().is_empty() {
                format!("{count} {}", imported.kind.label())
            } else {
                imported.name.clone()
            };
            let mut track = Track::new(index as u64 + 1, name, imported.kind, (index % 8) as u8);
            let kind = match imported.kind {
                TrackKind::Midi => ClipKind::Midi,
                _ => ClipKind::Audio,
            };
            for clip in &imported.clips {
                let beats = (clip.end_beats - clip.start_beats).max(0.25);
                let name = if clip.name.trim().is_empty() {
                    "Clip".to_string()
                } else {
                    clip.name.clone()
                };
                track.clips.push(Clip {
                    id: next,
                    name,
                    kind,
                    start: 0.0,
                    length: beats * 60.0 / tempo,
                    color: track.color,
                    source: None,
                    notes: clip.notes.clone(),
                    warp: false,
                    original_bpm: tempo,
                    warp_mode: crate::WarpMode::Beats,
                    warp_markers: Vec::new(),
                    steps: Vec::new(),
                    step_seed: 1,
                    swing: 0.0,
                    step_reverse: false,
                    step_rate: 1.0,
                    groove_amount: 0.0,
                });
                next += 1;
            }
            state.tracks.push(track);
        }
        state.next_id = next;
        LiveSet {
            state,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

/// True when the bytes start with the gzip magic number.
pub fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

/// Read a Set from raw bytes. Gzip and plain XML are both accepted.
pub fn read_bytes(bytes: &[u8]) -> Result<Imported, AlsError> {
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let text = if is_gzip(bytes) {
        let mut decoder = GzDecoder::new(bytes);
        let mut text = String::new();
        decoder
            .read_to_string(&mut text)
            .map_err(|e| AlsError::Gzip(e.to_string()))?;
        text
    } else {
        String::from_utf8_lossy(bytes).to_string()
    };
    read_text(&text)
}

/// Read a Set from an XML string.
pub fn read_text(text: &str) -> Result<Imported, AlsError> {
    let mut imported = Imported {
        tempo: 120.0,
        signature: (4, 4),
        tracks: Vec::new(),
    };
    let elems = scan(text)?;
    if !elems.iter().any(|e| !e.closing && e.name == "Ableton") {
        return Err(AlsError::NotALiveSet);
    }

    let mut stack: Vec<&str> = Vec::new();
    let mut tracks: Vec<usize> = Vec::new();
    let mut clip_at: Option<(usize, usize)> = None;
    let mut key: Option<u8> = None;
    let mut has_user_name = false;

    for elem in elems {
        if elem.closing {
            while let Some(top) = stack.pop() {
                if top == elem.name {
                    break;
                }
            }
            if track_kind(elem.name).is_some() {
                tracks.pop();
                has_user_name = false;
            }
            if elem.name == "Clip" {
                clip_at = None;
            }
            if elem.name == "KeyTrack" {
                key = None;
            }
            continue;
        }

        let parent = stack.last().copied();
        let track_index = tracks.last().copied();

        if let Some(kind) = track_kind(elem.name) {
            let count = imported.tracks.iter().filter(|t| t.kind == kind).count() + 1;
            imported.tracks.push(ImportedTrack {
                name: format!("{count} {}", kind.label()),
                kind,
                clips: Vec::new(),
                devices: 0,
            });
            tracks.push(imported.tracks.len() - 1);
            has_user_name = false;
        } else if let Some(index) = track_index {
            if parent == Some("Name") && matches!(elem.name, "EffectiveName" | "UserName") {
                if let Some(value) = attr(elem.attrs, "Value") {
                    let value = unescape(value);
                    if !value.trim().is_empty() {
                        if elem.name == "UserName" {
                            has_user_name = true;
                            imported.tracks[index].name = value;
                        } else if !has_user_name {
                            imported.tracks[index].name = value;
                        }
                    }
                }
            }
            if parent == Some("Devices") && attr(elem.attrs, "Id").is_some() {
                imported.tracks[index].devices += 1;
            }
        }

        let tempo_value = elem.name == "Tempo"
            || (parent == Some("Tempo") && matches!(elem.name, "Manual" | "Automated"));
        if tempo_value {
            if let Some(value) = attr(elem.attrs, "Value").and_then(parse_f64) {
                imported.tempo = value;
            }
        }

        if matches!(parent, Some("Signature") | Some("TimeSignature")) {
            match elem.name {
                "Numerator" => {
                    if let Some(value) = attr(elem.attrs, "Value").and_then(parse_u8) {
                        imported.signature.0 = value;
                    }
                }
                "Denominator" => {
                    if let Some(value) = attr(elem.attrs, "Value").and_then(parse_u8) {
                        imported.signature.1 = value;
                    }
                }
                _ => {}
            }
        }

        if let Some(index) = track_index {
            if elem.name == "Clip" && parent == Some("ClipSlot") {
                imported.tracks[index].clips.push(ImportedClip {
                    name: "Clip".to_string(),
                    notes: Vec::new(),
                    start_beats: 0.0,
                    end_beats: 4.0,
                });
                clip_at = Some((index, imported.tracks[index].clips.len() - 1));
            }
        }

        if parent == Some("KeyTrack") && elem.name == "MidiKey" {
            key = attr(elem.attrs, "Value").and_then(parse_u8);
        }

        if let Some((index, clip_index)) = clip_at {
            let clip = &mut imported.tracks[index].clips[clip_index];
            if parent == Some("Clip") {
                match elem.name {
                    "Name" => {
                        if let Some(value) = attr(elem.attrs, "Value") {
                            let value = unescape(value);
                            if !value.trim().is_empty() {
                                clip.name = value;
                            }
                        }
                    }
                    "CurrentStart" => {
                        if let Some(value) = attr(elem.attrs, "Value").and_then(parse_f64) {
                            clip.start_beats = value.max(0.0);
                        }
                    }
                    "CurrentEnd" => {
                        if let Some(value) = attr(elem.attrs, "Value").and_then(parse_f64) {
                            clip.end_beats = value.max(0.0);
                        }
                    }
                    _ => {}
                }
            }
            if elem.name == "MidiNoteEvent" && parent == Some("Notes") {
                let enabled = attr(elem.attrs, "IsEnabled") != Some("false");
                if enabled {
                    let start = attr(elem.attrs, "Time")
                        .and_then(parse_f64)
                        .unwrap_or(0.0)
                        .max(0.0);
                    let duration = attr(elem.attrs, "Duration")
                        .and_then(parse_f64)
                        .unwrap_or(0.25)
                        .max(0.01);
                    let velocity = attr(elem.attrs, "Velocity")
                        .or_else(|| attr(elem.attrs, "Vel"))
                        .and_then(parse_u8)
                        .unwrap_or(100)
                        .min(127);
                    clip.notes.push(Note {
                        pitch: key.unwrap_or(60).min(127),
                        start,
                        duration,
                        velocity,
                    });
                }
            }
        }

        if !elem.empty {
            stack.push(elem.name);
        }
    }

    Ok(imported)
}

/// Read a Set from a file path.
pub fn open(path: &Path) -> Result<Imported, AlsError> {
    let bytes =
        std::fs::read(path).map_err(|e| AlsError::Io(format!("{}: {e}", path.display())))?;
    read_bytes(&bytes)
}

/// True when the path names an `.als` file.
pub fn is_als_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("als"))
        .unwrap_or(false)
}

fn track_kind(name: &str) -> Option<TrackKind> {
    match name {
        "AudioTrack" => Some(TrackKind::Audio),
        "MidiTrack" => Some(TrackKind::Midi),
        "ReturnTrack" => Some(TrackKind::Return),
        "GroupTrack" => Some(TrackKind::Group),
        _ => None,
    }
}

#[derive(Debug)]
struct Elem<'a> {
    name: &'a str,
    attrs: &'a str,
    closing: bool,
    empty: bool,
}

fn scan(text: &str) -> Result<Vec<Elem<'_>>, AlsError> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while let Some(offset) = text[cursor..].find('<') {
        let start = cursor + offset;
        let rest = &text[start..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->")
                .map(|end| end + 3)
                .ok_or(AlsError::NotALiveSet)?
        } else if rest.starts_with("<![CDATA[") {
            rest.find("]]>")
                .map(|end| end + 3)
                .ok_or(AlsError::NotALiveSet)?
        } else if rest.starts_with("<?") {
            rest.find("?>").ok_or(AlsError::NotALiveSet)? + 2
        } else if rest.starts_with("<!") {
            rest.find('>').ok_or(AlsError::NotALiveSet)? + 1
        } else {
            let found = rest.find('>').ok_or(AlsError::NotALiveSet)?;
            let body = rest[1..found].trim();
            if !body.is_empty() {
                let closing = body.starts_with('/');
                let body = if closing { body[1..].trim() } else { body };
                let cut = body
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(body.len());
                let name = &body[..cut];
                let attrs = body[cut..].trim();
                let empty = attrs.ends_with('/');
                let attrs = attrs.strip_suffix('/').unwrap_or(attrs).trim();
                if !name.is_empty() {
                    out.push(Elem {
                        name,
                        attrs,
                        closing,
                        empty,
                    });
                }
            }
            found + 1
        };
        cursor = start + end;
    }
    Ok(out)
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = attrs;
    loop {
        let pos = rest.find(key)?;
        let before_ok = pos == 0 || rest.as_bytes()[pos - 1].is_ascii_whitespace();
        let after = &rest[pos + key.len()..];
        if before_ok {
            if let Some(after) = after.trim_start().strip_prefix('=') {
                if let Some(after) = after.trim_start().strip_prefix('"') {
                    if let Some(end) = after.find('"') {
                        return Some(&after[..end]);
                    }
                }
            }
        }
        rest = after;
    }
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let replacement = after.find(';').and_then(|end| {
            let entity = &after[1..end];
            let c = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => entity.strip_prefix('#').and_then(|number| {
                    if let Some(hex) = number.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                    } else {
                        number.parse::<u32>().ok().and_then(char::from_u32)
                    }
                }),
            };
            c.map(|c| (c, end))
        });
        match replacement {
            Some((c, end)) => {
                out.push(c);
                rest = &after[end + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn parse_f64(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

fn parse_u8(text: &str) -> Option<u8> {
    text.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Ableton MajorVersion="5" MinorVersion="12.0_12000">
  <LiveSet>
    <Tempo><Manual Value="128"/></Tempo>
    <Signature><Numerator Value="3"/><Denominator Value="4"/></Signature>
    <Tracks>
      <AudioTrack Id="1">
        <Name><EffectiveName Value="1 Audio"/><UserName Value="Drums &amp; Bass"/></Name>
        <ClipSlotList>
          <ClipSlot Id="0">
            <Clip Id="1"><Name Value="Loop"/><CurrentStart Value="0"/><CurrentEnd Value="8"/></Clip>
          </ClipSlot>
          <ClipSlot Id="1"/>
        </ClipSlotList>
        <DeviceChain><Devices><Eq8 Id="0"/><Compressor2 Id="1"/></Devices></DeviceChain>
      </AudioTrack>
      <MidiTrack Id="2">
        <Name><EffectiveName Value="2 MIDI"/></Name>
        <ClipSlotList>
          <ClipSlot Id="0">
            <Clip Id="2"><Name Value="Hook"/><CurrentEnd Value="4"/>
              <Notes><KeyTracks><KeyTrack><MidiKey Value="60"/>
                <Notes>
                  <MidiNoteEvent Time="0" Duration="1" Velocity="100"/>
                  <MidiNoteEvent Time="1" Duration="0.5" Velocity="90"/>
                </Notes>
              </KeyTrack></KeyTracks></Notes>
            </Clip>
          </ClipSlot>
        </ClipSlotList>
      </MidiTrack>
      <ReturnTrack Id="3"><Name><EffectiveName Value="A Reverb"/></Name></ReturnTrack>
    </Tracks>
  </LiveSet>
</Ableton>"#;

    #[test]
    fn reads_tempo_tracks_clips_and_notes() {
        let imported = read_text(SAMPLE).unwrap();
        assert_eq!(imported.tempo, 128.0);
        assert_eq!(imported.signature, (3, 4));
        assert_eq!(imported.tracks.len(), 3);
        assert_eq!(imported.tracks[0].name, "Drums & Bass");
        assert_eq!(imported.tracks[0].kind, TrackKind::Audio);
        assert_eq!(imported.tracks[0].clips.len(), 1);
        assert_eq!(imported.tracks[0].clips[0].name, "Loop");
        assert_eq!(imported.tracks[0].clips[0].end_beats, 8.0);
        assert_eq!(imported.tracks[0].devices, 2);
        assert_eq!(imported.tracks[1].name, "2 MIDI");
        assert_eq!(imported.tracks[1].clips[0].notes.len(), 2);
        assert_eq!(imported.tracks[1].clips[0].notes[0].pitch, 60);
        assert_eq!(imported.tracks[1].clips[0].notes[1].start, 1.0);
        assert_eq!(imported.tracks[2].kind, TrackKind::Return);
    }

    #[test]
    fn gzip_bytes_are_unpacked() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(SAMPLE.as_bytes()).unwrap();
        let bytes = encoder.finish().unwrap();
        assert!(is_gzip(&bytes));
        let imported = read_bytes(&bytes).unwrap();
        assert_eq!(imported.tempo, 128.0);
        assert_eq!(imported.clip_count(), 2);
    }

    #[test]
    fn the_import_builds_a_playable_set() {
        let imported = read_text(SAMPLE).unwrap();
        let set = imported.to_set("Song");
        let state = set.state();
        assert_eq!(state.name, "Song");
        assert_eq!(state.tempo, 128.0);
        assert_eq!(state.signature, (3, 4));
        assert_eq!(state.tracks.len(), 3);
        assert_eq!(state.tracks[0].clips[0].length, 8.0 * 60.0 / 128.0);
        assert_eq!(state.tracks[1].clips[0].notes.len(), 2);
        let ids: Vec<u64> = state.tracks.iter().map(|t| t.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert!(!set.can_undo());
    }

    #[test]
    fn a_document_without_a_live_set_is_rejected() {
        assert_eq!(read_text("<html></html>"), Err(AlsError::NotALiveSet));
        assert_eq!(read_bytes(b"not xml"), Err(AlsError::NotALiveSet));
    }

    #[test]
    fn missing_values_fall_back_to_defaults() {
        let imported = read_text(
            "<Ableton><LiveSet><Tracks><MidiTrack Id=\"1\"/></Tracks></LiveSet></Ableton>",
        )
        .unwrap();
        assert_eq!(imported.tempo, 120.0);
        assert_eq!(imported.signature, (4, 4));
        assert_eq!(imported.tracks[0].name, "1 MIDI");
        assert_eq!(imported.tracks[0].kind, TrackKind::Midi);
    }

    #[test]
    fn entities_and_comments_are_handled() {
        let text = "<!-- top --><Ableton><LiveSet><Tracks><AudioTrack Id=\"1\">\
            <Name><EffectiveName Value=\"A &#38; B\"/></Name></AudioTrack></Tracks></LiveSet></Ableton>";
        let imported = read_text(text).unwrap();
        assert_eq!(imported.tracks[0].name, "A & B");
    }
}
