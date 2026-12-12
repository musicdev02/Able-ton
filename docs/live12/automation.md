# Automation catalog — Live 12

**Source:** synthesized from `screens.md` (Control Bar §2 row 6, editor tabs),
`clip-view.md` §8.1.3/§42.10 and `live13-delta.md` rows 4/15 in an observer
step. Target behaviour and this build's behaviour are kept in separate rows.

| Behaviour | Detail | Source | Confidence |
|---|---|---|---|
| Automation section in Control Bar | MIDI overdub, automation arm, re-enable automation, Capture MIDI, session record | screens.md §2 row 6 (live-concepts §3.1) | documented |
| Envelope Editor tab | Clip View editor tabs: Sample/Notes, Envelopes, MPE | screens.md §5; clip-view.md §8.1.3, §42.10 | documented |
| Clip envelopes | envelopes belong to clips and open with `Alt` `Shift` `2` | clip-view.md (Envelopes row, §42.10) | documented |
| Capture Automation (Live 13 delta) | turns recent control gestures into editable automation | live13-delta.md row 4 | documented |
| Envelope clips on returns (Live 13 delta) | automate and modulate effects on return tracks | live13-delta.md row 15 | documented |

## This build

- Lanes are sorted breakpoint lists per track addressed by target string:
  `volume` (dB), `pan`, and `device:<index>:<param>` for device parameters.
  Interpolation between points is linear (our choice, recorded here).
- Volume and pan lanes render per-sample; device lanes update the parameter
  once per audio block. Lanes draw as a line in Arrangement lanes.
- Return tracks run the same lane processing on their send bus, so envelope
  control of return effects works in the offline render.
- Points are added with the `automation.add` command and undo with all edits.

## Unknowns

- Automation write modes (draw/touch/write/read), breakpoint limits, curve
  types per segment and clip-envelope ownership rules are not described in
  the committed catalogs; they are recorded here as unknown rather than
  filled from memory. Capture Automation (delta row 4) has no model yet.
