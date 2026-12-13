# Roadmap

Milestones and their gates come from `able-ton-spec.md` §8. This page tracks state only.

| # | Milestone | Gate (short) | State |
|---|---|---|---|
| M0 | Bootstrap | tests + clippy pass, PNG under Xvfb, first push | done |
| M1 | Research catalogs | every catalog non-empty and sourced | partial: 17 catalogs checked by `xtask catalog --check` (spec §7.1 list complete); device parameter catalogs still stub-depth for most Suite devices |
| M2 | Shell | 1920×1080 screenshot matches geometry within 1 px | done: screenshot gate and an accessibility tree dump; not wired to OS screen readers yet |
| M3 | Model and commands | every panel action is a command | done: 40 commands, CLI and `xtask headless` |
| M4 | Audio engine | 1 kHz tone plays sample-accurate; null test -120 dB | partial: offline engine, audio and MIDI clip playback, export, device probe; the desktop output stream plays the Set rendered off the UI thread from the transport position (loop-brace wrap not yet followed by the audio); 10-minute underrun run not yet measured |
| M5 | Devices, part 1 | 12 device panels match catalogs; state round-trips | partial: 68 specs with DSP (Auto Shift, Roar, Spectral Time added from manual §29.4/§29.33/§29.37; every name in devices catalog §2 now implemented), panels draw generic parameter bars |
| M6 | MIDI | MIDI file round-trip with no data loss | partial: notes, piano roll, SMF read/write, quantize/transpose, and 8 MIDI effects as note transforms (`midi.effect` command and `midi-effect` CLI verb); groove and inspector tools pending |
| M7 | Warping | warped click stays within 5 ms over 3 minutes | partial: tempo warp, six warp modes (interpolated except Beats/Re-Pitch) and beat-to-sample markers drive playback; markers are drawn on the waveform and added by clicking it (`clip.warp_marker`, move/remove commands exist); drag-to-move in the waveform is pending |
| M8 | Record, route, export | headless 4-track record and export | partial: 4-track headless record and export; sends feed returns; punch-range record and loop tiling; routing labels applied with In/Out cycling in the UI; live input monitoring through cpal (`InputMonitor`, bounded ring buffer) with the generated-tone fallback headlessly; the desktop app records the live device into a new clip on every armed, routed audio track when Record and Play are both on (takes resampled to 44.1 kHz) |
| M9 | Racks, macros, modulation, automation | automation writes and plays back | partial: automation renders, macros map device parameters, a rack runs a nested chain, a sine modulator moves a parameter; no MIDI-effect racks or drum-pad view |
| M10 | Library and content | 1000+ items indexed under a second | partial: index and search, 1000 items in 0.04 s, shown in the Browser; no packs or tags yet |
| M11 | Plugins, ARA, patcher host | host a MIT CLAP plugin; crash isolation | partial: CLAP 1.2 host loads the MIT stub, saves state, isolates crashes and runs as a track device with restored state; Patcher device (serial node chain between gain stages) shipped as our Max-for-Live equivalent; `ableton-ara` host layer (document model + edit application) shipped without the licence-gated SDK; no third-party plugin binary tested, no node-graph branching yet |
| M12 | Live 13 delta | every delta row shipped or recorded as a gap | partial: 33-row catalog pinned to beta 13.0b30; 18 shipped, 9 partial, 6 gaps (Softube pack, cross-app Link arrangement sync, Push layouts) |
| M13 | Push, Link, `.als` import | `.als` import visible in UI; Link within 1 ms | partial: read-only `.als` import shows tempo, tracks and clips in the UI; `ableton-link` syncs tempo/beat between two local instances over loopback UDP (own packet format, not wire-compatible with Ableton Link) and `ableton-push` maps pads/knobs to commands under a project-defined v1 mapping; hardware Push and cross-app Link are open unknowns (see unknowns #4) |
| M14 | Polish | keyboard-only path through every screen | partial: Settings dialog, arrow/PageUp/Delete/F-key/Alt-digit focus path, clickable mixer flags with undo, and text entry (Ctrl+R rename, digit type-in tempo after Alt+0 focus) shipped; drag editing pending |
