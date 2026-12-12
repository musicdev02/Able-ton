# Racks catalog — Live 12

**Source:** `devices.md` §2b/§4, `shortcuts.md` §42.1 and `live13-delta.md`
rows 6–11/16/17, synthesized in an observer step.

| Rack / feature | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| Audio Effect Rack | named rack; this build runs a nested device chain plus Volume | devices.md §2b row 1, §4 | documented |
| Instrument Rack | named rack | devices.md §4 | documented |
| Drum Rack | named instrument; `D` toggles Drum Rack / last selected pad | devices.md §2b row 12; shortcuts.md §42.1 | documented |
| MIDI Effect Rack | named rack | devices.md §4 | documented |
| Rack Macros (Live 13 delta) | up to 32 macros per rack | live13-delta.md row 6 | documented |
| Macro order (Live 13 delta) | reorder macros | live13-delta.md row 10 | documented |
| Round Robin (Live 13 delta) | cycle notes through chains | live13-delta.md row 11 | documented |
| Multiband Rack (Live 13 delta) | new rack type that splits by band | live13-delta.md row 16 | documented |
| Mid-Side Rack (Live 13 delta) | new rack type that splits mid and side | live13-delta.md row 17 | documented |

## This build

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
