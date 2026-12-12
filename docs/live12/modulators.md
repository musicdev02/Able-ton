# Modulators catalog — Live 12

**Source:** `devices.md` §4 (chapter 30/31 names) and `live13-delta.md`
rows 7–9, synthesized in an observer step.

| Modulator | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| LFO | named Max-for-Live modulator | devices.md §4 | documented |
| Envelope Follower | named modulator | devices.md §4 | documented |
| Shaper | named modulator | devices.md §4 | documented |
| Align Delay | named utility/modulator | devices.md §4 | documented |
| Mapping curves (Live 13 delta) | a custom curve for each macro mapping | live13-delta.md row 7 | documented |
| Macros as modulators (Live 13 delta) | macros can drive modulation targets | live13-delta.md row 8 | documented |
| Macro buttons (Live 13 delta) | buttons for macros | live13-delta.md row 9 | documented |

## This build

- One sine modulator per device parameter exists (`modulation.add`):
  target `device:<index>:<param>`, rate, depth, min and max. It renders per
  audio block in the offline engine, like device automation lanes.
- Macro knobs map to device parameters over a min/max range
  (`macro.add/map/set`); turning a macro writes the mapped parameters.

## Unknowns

- LFO waveform choices, shaper curves and envelope-follower smoothing are
  not described in the committed catalogs. Mapping curves, macro buttons
  and macros-as-modulators are recorded Live 13 gaps (rows 7–9).
