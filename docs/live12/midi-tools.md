# MIDI tools and MIDI effects catalog — Live 12

**Source:** `devices.md` §3 (chapter 30 names), `screens.md` §5
(Transform/Generate panels), `clip-view.md` §8.2.3 (groove) and
`shortcuts.md` §42.15/§42.24, synthesized in an observer step.

| Tool / effect | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| Arpeggiator | named MIDI effect | devices.md §3 | documented |
| Chord | named MIDI effect | devices.md §3 | documented |
| Delay | named MIDI effect | devices.md §3 | documented |
| Note Length | named MIDI effect | devices.md §3 | documented |
| Pitch | named MIDI effect | devices.md §3 | documented |
| Random | named MIDI effect | devices.md §3 | documented |
| Scale | named MIDI effect | devices.md §3 | documented |
| Velocity | named MIDI effect | devices.md §3 | documented |
| Transform / Generate panels | MIDI tools panels in Clip View | screens.md §5 (§8.6) | documented |
| Groove chooser + Commit | pick a groove from the Groove Pool; Commit writes groove values into the clip | clip-view.md (§8.2.3) | documented |
| Computer MIDI Keyboard | `M` toggles; `X`/`Z` octave, `C`/`V` velocity | shortcuts.md §42.24 | documented |
| Quantize | shared edit command (`Ctrl` `U` in our registry) | shortcuts.md §42.5 area; this build | inferred |

## This build

All eight named effects exist as note transforms in the midi crate
(`pitch`, `velocity`, `length`, `delay`, `chord`, `arpeggiator`, `random`,
`scale`), applied to a whole clip through the `midi.effect` command and
undoable. Their parameter meanings are defined in
`crates/midi/src/lib.rs` (our semantics, recorded there). The Transform/
Generate panels and the Groove Pool/Commit flow have no UI yet.

## Unknowns

- Per-effect parameter lists and ranges from the manual are not in the
  committed catalogs; the transforms above use the defaults documented in
  code. Groove timing values are unknown beyond the chooser/commit rows.
