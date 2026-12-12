# Set and audio file formats

Source: the Live 12 manual does not describe the Set file. This page records what our own
reader does. Values that are not public are marked `inferred`.

## `.als` (read only)

An Ableton Live Set is a gzip stream that holds an XML document with an `<Ableton>` root and a
`<LiveSet>` child. The reader in `crates/model/src/als.rs` is tolerant:

| Value | Where it comes from |
|---|---|
| tempo | the `Value` of `Tempo/Manual`, or a `Value` on `Tempo` |
| meter | `Signature/Numerator` and `Denominator` when present |
| track name | `UserName`, else `EffectiveName` |
| track kind | `AudioTrack`, `MidiTrack`, `ReturnTrack`, `GroupTrack` |
| clips | `ClipSlot/Clip` |
| clip length | `CurrentEnd - CurrentStart`, in beats |
| notes | `MidiNoteEvent` `Time`, `Duration`, `Velocity`; pitch from `MidiKey` |

Every other node is ignored. An `.als` file is never written: `ableton-cli import <in.als> <out.ablt>`
makes a normal Set, and an edit command on an `.als` path is refused. The window shows an
imported Set with a `read-only` status. Devices are counted, not built.

## `.ablt` (write format)

Our own format is JSON with a version-free schema: `SetState` in `crates/model/src/lib.rs`.
It holds the name, tempo, meter, tracks, clips, notes, devices, macros and automation.
`LiveSet::to_json` and `LiveSet::from_json` round-trip it.

## Audio

| File | Read | Write |
|---|---|---|
| WAV | yes, `ableton-audio::read_wav` | yes, 32-bit float stereo |
| AIFF, FLAC, MP3 | no | no |

MIDI files use the standard MIDI file format with 480 ticks per quarter note
(`crates/midi`).
