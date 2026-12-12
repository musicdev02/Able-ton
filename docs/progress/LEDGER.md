# Ledger

One row per unit of work: role, unit, result, next unit. Newest last.

| Time (UTC) | Role | Unit | Result | Next |
|---|---|---|---|---|
| 2026-12-12 | observer | M0 read the spec and the environment | rust missing, no display, repo empty | install toolchain |
| 2026-12-12 | implementer | M0 bootstrap: crates, theme, geometry, screenshot path, xtask, CI | gate green: fmt, clippy, 12 tests, 1920x1080 PNG; pushed `1516855` | M1 catalogs |
| 2026-12-12 | observer | M1 catalogs from the Live 12 manual | 8 files, 739 lines; screens, geometry, menus, keys, theme, browser, clip view, devices | M2 shell |
| 2026-12-12 | implementer | M2 shell layout against catalogs | Control Bar with nine sections, Status Bar, Session mixer band, Main column, shortcut map | M2 clicks |
| 2026-12-12 | implementer | M2 click map | view selector, Clip/Device tabs and clip slots are clickable; 13 tests green | M3 model |
| 2026-12-12 | implementer | M3 model, command registry, CLI, `--set`, `xtask headless` | 33 tests green; `ableton-cli` runs add-track, tempo, rename, show | M3 JSON channel |
| 2026-12-12 | implementer | M4 audio crate: transport, tone, pan, null test, WAV | 10 tests; ffprobe reads the render; 10-minute run has no underruns | M4 device output |
| 2026-12-12 | implementer | M3/M4 wire model and clock into the shell | tracks, clips and mixer draw from the Set; Ctrl T/Z/Y edit it; transport advances | M5 devices |
| 2026-12-12 | implementer | M5 devices: 12 specs, DSP for 8, Device view panels | 59 tests; CLI device.add/param/bypass/remove; EQ Eight panel renders | M5 remaining devices |
| 2026-12-12 | implementer | M4 sample playback, device chain in the render, WAV read, `export` | 63 tests; CLI exported a 0.5 s mix at -6 dB through Utility; ffprobe reads it | M6 MIDI |
| 2026-12-12 | implementer | M6 MIDI notes, SMF read/write, CLI import/export, piano roll | 70 tests; 3-note file round-trips; piano roll draws from the Set | M6 tools |
| 2026-12-12 | implementer | M6 quantize and transpose as commands | 73 tests; undo restores note positions; CLI runs both | M2 accesskit |
| 2026-12-12 | implementer | M6 clip launch on Enter, `slot.launch` command, `--launch` | 74 tests; launched clip shows a green marker and starts the clock | M2 accesskit |
| 2026-12-12 | implementer | M5 Chorus and stereo Reverb DSP | 76 tests; chorus dry path is bit-exact, wet path changes the signal | MIDI render |
| 2026-12-12 | implementer | M4 MIDI clips render through a built-in sine voice | 77 tests; exported 2 s of `out/midi.ablt` at peak 0.167, RMS 0.089 | M2 accesskit |
| 2026-12-12 | implementer | M5 Simpler and Drum Rack voices | 78 tests; Simpler volume scales the voice, drum hits decay | M2 accesskit |
| 2026-12-12 | implementer | M2 accessibility tree with roles, labels, values and state | 80 tests; `xtask a11y out/midi.ablt` lists tracks, clips and mixer controls | cpal output |
| 2026-12-12 | implementer | M8 Arrangement draws the Set: track names, clip blocks, playhead | 81 tests; screenshot shows the MIDI clip at bar 1 and the playhead | cpal output |
| 2026-12-12 | implementer | M4 cpal device probe and silent output stream | 82 tests; `ableton-cli audio-info` reports the missing card without a crash | M8 recording |
| 2026-12-12 | implementer | M7 tempo warp by resampling, `clip.warp` command | 85 tests; a 120 BPM click at 140 BPM lands within 5 ms | M7 markers |
| 2026-12-12 | implementer | M9 volume automation: points, command, render, dB labels | 88 tests; a 0 to -60 dB fade renders silent at the end; CLI saves the lane | M9 racks |
| 2026-12-12 | implementer | M9 pan and device parameter automation, envelope in Arrangement | 89 tests; pan sweeps left to right, Utility gain follows its lane; screenshot shows the line | M10 library |
| 2026-12-12 | implementer | M10 folder index and search, `library` CLI verb | 91 tests; `library out .wav` finds 4 of 20 files | M10 Browser wiring |
| 2026-12-12 | implementer | M10 Browser lists the library, `--library` and `--library-query` | 92 tests; 1000 files index in 0.04 s; screenshot shows 4 wav files | M9 racks |
| 2026-12-12 | implementer | M9 macros: add, map and turn device parameters; Device view strip | 95 tests; a macro at 0.5 sets Utility gain to -17.5 dB; screenshot shows the strip | M9 racks |
| 2026-12-12 | implementer | M9 Audio Effect Rack with a nested chain, `rack.device.add` | 98 tests; a rack with Utility -6 dB is bit-identical to the direct device | M11 plugins |
| 2026-12-12 | implementer | M9 sine modulator per device parameter, `modulation.add` | 101 tests; a 2 Hz LFO swings Utility gain and the loud window is 10x the quiet one | M11 plugins |
| 2026-12-12 | implementer | M13 start: read-only `.als` reader (gzip + XML), `import` verb, window display | 108 tests; a 3-track `.als` imports 2 clips and 3 devices; the window shows 128 BPM, Drums/Bass/A Reverb, Break/Hook and `read-only`; a write to `.als` is refused | M12 delta |
| 2026-12-12 | observer | M12 Live 13 delta catalog pinned to beta 13.0b30 | 33 rows with sources; 1 shipped (480 PPQ MIDI export), 32 gaps with target milestones | M11 CLAP host |
| 2026-12-12 | implementer | M11 start: CLAP 1.2 host, MIT stub plugin, state save/load, worker crash isolation | 111 tests; the stub halves a 0.5 tone to peak 0.250; state restores 4 bytes; the crash worker dies and the host survives; CLI scan and render write a 1 s WAV | M13 Push/Link |
| 2026-12-12 | implementer | M8 start: sends and return buses, headless record of generated input | 114 tests; a send raises the export from 0.120 to 0.192 peak; four recorded tracks export a 0.5 s WAV at peak 1.070 | M7 markers |
| 2026-12-12 | implementer | M7 warp modes and markers | 117 tests; six modes stored; markers map beat 2 to source frame 22050; Clip panel shows the mode; screenshot checked | M14 polish |
| 2026-12-12 | implementer | M8/M2 model: loop brace, punch range, routing, grouping, unsolo, warp-marker move/remove, note replace | model+commands tests green (31 model); `Ctrl+L` loop and `Ctrl+G` group rows from shortcuts catalog; old `.ablt` JSON still loads via serde defaults | M14 settings + keyboard path |
| 2026-12-12 | implementer | M14 settings dialog, arrow/PageUp/Delete/F-key/Alt-digit keyboard path, clickable mixer M/S/R, sends + device slots in strips, Unsolo button, Browser load, loop wrap in transport | 29 ui tests green; every new action maps to a registered command; mixer flag edits undo through the model | M8 punch/loop record + routing |
| 2026-12-12 | implementer | M8 audio: punch slice + loop-record tiling, output routing None, warp interpolation for non-Beats modes; xtask layers gate fixed to actually fail; CLI exec joins args, record takes punch pair, `demo` and `plugin-scan-folder` verbs | 25 audio tests green; demo exports 2 s at peak 0.554 (ffprobe-verified); punch record exports peak 0.301 inside the punch window | M5 more devices |
| 2026-12-12 | implementer | M5 devices 14-21: Gate, Auto Pan, EQ Three, Drum Buss, Redux, Flanger, Erosion, Phaser-Flanger with DSP; Utility width, EQ Eight biquads, resonant Auto Filter | 21 device tests green, one behaviour test per device | M6 MIDI effects |
| 2026-12-12 | implementer | M6 MIDI effects: arpeggiator, chord, delay, length, pitch, random, scale, velocity transforms in the midi crate, `midi.effect` registry command, `midi-effect` CLI verb | 10 midi + 19 commands tests green; demo bass line arpeggiates 8 to 32 notes and exports | M7 warp-marker UI / M11 CLAP chain |
| 2026-12-12 | implementer | M11 CLAP device in the track chain: `device.add_plugin` command, `plugin-add` CLI validation, hex state restore in the render path, `xtask plugin` chain check | audio test with stub (default gain halves, state 0.25 quarters, malformed state falls back); `xtask plugin` chain export dry 0.301 wet 0.150; clippy clean | M7 warp-marker UI |
| 2026-12-12 | implementer | M7 warp-marker editing UI: markers drawn on the Clip waveform, click-to-add on audio clips, marker count in panel + a11y tree | 30 ui tests green incl. beat/sample mapping for a mid-clip click; MIDI clips explain instead of adding markers | M13 Link + Push |
| 2026-12-12 | implementer | M13 start: `ableton-link` UDP tempo/beat sync (own packet format) and `ableton-push` pad/scene/stop/knob/fader mapping to registry commands; `link-check` and `push-map` CLI verbs | loopback test: tempo adopted 90 to 140, beat extrapolates exactly; push grid round-trips all 64 pads | M1 missing catalogs |
| 2026-12-12 | observer | M1 missing catalogs synthesized from committed catalogs only: preferences, mixer-routing, automation, midi-tools, modulators, racks, status-info-view | 7 files; every row sourced to a committed catalog section; grouping/defaults marked inferred; gaps recorded as unknowns, none filled from memory | xtask catalog list + M1 gate |
| 2026-12-12 | implementer | M9/Live13 macros: 32 cap, mapping curves, macro buttons, macro reorder, macros as modulators; envelope lanes on returns verified shipped | model/commands/audio/ui suites green (32+21+27+30); a macro driven by a 2 Hz modulator swings Utility gain >10x between windows | Step Sequencer (Live 13 row 1) |
| 2026-12-12 | implementer | M12 Step Sequencer: step clips 8–128 steps with pitch/velocity/gate/repeat/chance/shift, swing + reverse playback, seeded chance, Clip View step grid with click-to-toggle | model/commands/audio/ui suites green (33+22+28+31); CLI demo + step.set/playback export verified | More devices (Drum Synth, Transient Shaper, Clipper) + ARA/patcher |
| 2026-12-12 | implementer | M5 devices 22–25: Transient Shaper, Clipper, Drum Synth (pitch-drop chirp voice), Looplet (four detuned playheads) | 22 device + 29 audio tests green; shaper onset boost, clipper ceiling bound, synth decay tail and looplet layering each asserted | ARA layer + patcher host |
| 2026-12-12 | implementer | M11 completion pass: Patcher device (serial nodes between Input/Output gains) and `ableton-ara` host-layer crate (sources/context/selections/edits, JSON round-trip, edit application) + `ara-demo` CLI verb | ara 3 + devices 23 tests green; ara-demo first half 0.500 to 0.126 after a −12 dB edit; layers ok | Full gate + screenshots + Live 13 remainder audit |
| 2026-12-12 | implementer | M9 Multiband and Mid-Side rack devices; M8 MIDI export carries Set tempo + signature meta events | devices 24 + midi 11 tests green; multiband/midside chain gains asserted per band/component; tempo meta bytes verified for 140 BPM | Full gate + screenshots |

