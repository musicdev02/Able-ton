# Racks catalog — Live 12

**Source:** `devices.md` §2b/§4, `shortcuts.md` §42.1 and `live13-delta.md`
rows 6–11/16/17, synthesized in an observer step.

| Rack / feature | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| Audio Effect Rack | named rack; this build runs a nested device chain plus Volume | devices.md §2b row 1, §4 | documented |
| Instrument Rack | named rack | devices.md §4 | documented |
| Drum Rack | named instrument; `D` toggles Drum Rack / last selected pad | devices.md §2b row 12; shortcuts.md §42.1 | documented |
| MIDI Effect Rack | named rack | devices.md §4 | documented |
| Instrument Rack chains | every chain gets the same MIDI in parallel; a note reaches a chain only inside its key, velocity and chain-select zones; chain outputs sum into the rack output | manual §26.3.1, §26.6.1 | documented |
| Instrument Rack chain list | per chain: activator (on/off), Solo, Hot-Swap, volume and pan; mirrored in the Session mixer | manual §26.5, §26.9 | documented |
| Rack key zones | span any keys (splits); fades attenuate incoming velocity | manual §26.6.2 | documented |
| Rack velocity zones | velocity 1-127; fades attenuate velocity | manual §26.6.3 | documented |
| Rack chain-select zones | 0-127 with a selector; zone length 1 at value 0 by default; notes only unless the MIDI Ctrl option is on; in Instrument Racks fades attenuate chain output | manual §26.6.4 | documented |
| Rack Randomize and Variations | Rand randomizes mapped macros (exclusions allowed); variations store macro states (New, Overwrite, Launch) | manual §26.8.2–3 | documented |
| Drum Rack pads | 128 pads, one per MIDI note, shown in groups of 16; each pad triggers the chain whose Receive note matches | manual §26.7, §26.7.1 | documented |
| Drum Rack sample drop | a sample dropped on an empty pad makes a chain holding a Simpler with that sample, played from the pad's note; a second drop replaces only the Simpler's sample; several samples map upward chromatically | manual §26.7.1 | documented |
| Drum chain I/O | Receive (input note, or All Notes), Play (note sent to the chain's devices), Choke (one of 16 groups; members silence each other), Preview | manual §26.7 | documented |
| Drum chain mixer | volume, pan, solo, mute (chain activator), Hot-Swap; sends to up to six return chains | manual §26.1, §26.7 | documented |
| Rack macros (Live 12) | up to 16 macros, 8 shown on a new rack | manual §26.8 | documented |
| Rack Macros (Live 13 delta) | up to 32 macros per rack | live13-delta.md row 6 | documented |
| Macro order (Live 13 delta) | reorder macros | live13-delta.md row 10 | documented |
| Round Robin (Live 13 delta) | cycle notes through chains | live13-delta.md row 11 | documented |
| Multiband Rack (Live 13 delta) | new rack type that splits by band | live13-delta.md row 16 | documented |
| Mid-Side Rack (Live 13 delta) | new rack type that splits mid and side | live13-delta.md row 17 | documented |

## This build

- Instrument Rack: with Round Robin off, the instruments in its chain play in
  parallel (layered); `rack.zone track chain lowkey highkey lowvel highvel`
  gives a chain a key and velocity zone (no args after chain clears it);
  the rack panel lists chains and a click opens a zone prompt.
  Gaps: zone fades, chain-select zones, per-chain volume/pan/solo, chain
  effects per chain, Randomize, Variations.
- Drum Rack pads: `drum.pad_sample track note path` puts a sample on a pad
  (chain Receive = note; re-drop replaces). A pad note plays its sample
  unpitched through a Simpler-style voice at track volume x chain Volume;
  other notes use the track instrument. Browser audio onto a track with a
  Drum Rack fills the next empty pad from C1 (36, unknown #10). Choke: `drum.pad_choke track note
  group` (1-16, 0 clears); a later hit on another member cuts the pad.
  The Drum Rack panel lists pads (note, sample, choke); a click
  cycles the choke group. Gaps: Play/Preview, pad view grid, chromatic multi-drop.
- Audio Effect Rack holds a nested chain (`rack.device.add`) processed in
  order, then its Volume; a rack-with-Utility render is bit-identical to the
  direct device (tested).
- Track macros: add, map to a device parameter over a range, and turn; the
  Device view draws a macro strip. No 32-macro cap, mapping curves, macro
  buttons, reorder, chain zones or MIDI/Instrument rack types yet.
- Drum Rack plays a decaying hit per note through its Chain Volume.

## Unknowns

- Chain zone rules (key/velocity ranges), chain on/off and hot-swap between
  chains, and per-rack macro counts for Live 12 (vs the Live 13 row of 32)
  are not described in the committed catalogs.
