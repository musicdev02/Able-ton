# Unknowns

Gaps found while building. A stub and a row here keep the loop moving.

| # | Unknown | Effect | Workaround | State |
|---|---|---|---|---|
| 1 | Exact pixel sizes of every panel are not fully published | Geometry may be off | Derive from published screenshots at a known window size, mark `inferred` | open |
| 2 | Undo history internals are not public | Cannot mirror the file format | Command-level undo of our own | open |
| 3 | `.als` schema is not officially documented | Import may miss nodes | Tolerant read-only parser; tempo, tracks, clips and notes read, devices counted only | open |
| 4 | Push 2 MIDI protocol is only partly public; Ableton Link wire format is not used (GPL codebase must not be read) | Hardware surface and cross-app Link sessions may not interoperate | Project-defined pad/knob mapping (`ableton-push`) and our own UDP sync packet (`ableton-link`); two local instances sync tempo and beat | open |
| 5 | No third-party CLAP plugin binary in the container | The host is tested with our own stub only | The MIT stub covers load, stereo process, state save/load and a crash | open |
| 6 | The Suite edition count (58 audio effects) exceeds the 44 effects named in manual chapter 29 | 14 effects have no public names to implement from | Recorded here; only publicly named devices are built | open |
| 7 | Roar's nine filter types (§29.33) are counted in the manual/catalog but not individually named | Our per-stage filter type list (LP/HP/BP/Notch/Peak/Low Shelf/High Shelf/Allpass) is a v1 mapping, not verified names or order | Nine RBJ biquad types implemented with that mapping; rename/reorder when public names surface | open |
| 8 | Meld's 32 Plate/Membrane modal ratios (§31.8.9) are not published in our catalog | Modes 9–32 of our resonator banks use a generated decaying-spacing continuation, not measured plate/membrane eigenvalues | First 8 ratios preserved from the v1 banks; modes 9–32 generated (spacing ×0.95/step); replace when exact ratios are sourced | open |
| 9 | Drum Synth's engine names and order are not in our catalog (Live 13 counts 20+ engines) | Our 21 engines (chirp/noise/square/click/sub/FM bell/hat/triangle/saw/clap/ping/cowbell/shaker/rimshot/long sub/snare body/metallic FM/spray/crackle/sweep/echo tom) are own synthesis types with our labels, not verified Live engine identities | Engines implemented as labeled v1 types; rename/reorder when public names surface (count now exceeds 20, identities still unverified) | open |
| 10 | Drum Rack's first pad note is not stated in our catalog (§4b) | Pads may sit one octave off Live's layout | First pad on C1 (MIDI 36, with C3 = 60); Simpler slices start there too | open |
| 11 | Simpler/Sampler details are only partly catalogued (§1g rows `inferred`; Release Mode behaviour, Transient/Beat slicing rules, warp, LFOs, mod oscillator, MIDI routing and multi-layer zone maps not specified) | The sample engine plays one file per device: region, sustain loop (forward / back-and-forth, crossfade), reverse, root key, ADSR, filter, shaper, key/velocity zone, One-Shot, equal-region Slicing; a loop keeps looping through the release | Missing controls are not in the parameter tables; add them when the catalog rows are re-read verbatim | open |
