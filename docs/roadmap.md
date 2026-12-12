# Roadmap

Milestones and their gates come from `able-ton-spec.md` §8. This page tracks state only.

| # | Milestone | Gate (short) | State |
|---|---|---|---|
| M0 | Bootstrap | tests + clippy pass, PNG under Xvfb, first push | done |
| M1 | Research catalogs | every catalog non-empty and sourced | partial: 8 catalogs; devices still stubs |
| M2 | Shell | 1920×1080 screenshot matches geometry within 1 px | done (no accesskit pass yet) |
| M3 | Model and commands | every panel action is a command | in progress: model, registry, CLI done |
| M4 | Audio engine | 1 kHz tone plays sample-accurate; null test -120 dB | not started |
| M5 | Devices, part 1 | 12 device panels match catalogs; state round-trips | not started |
| M6 | MIDI | MIDI file round-trip with no data loss | not started |
| M7 | Warping | warped click stays within 5 ms over 3 minutes | not started |
| M8 | Record, route, export | headless 4-track record and export | not started |
| M9 | Racks, macros, modulation, automation | automation writes and plays back | not started |
| M10 | Library and content | 1000+ items indexed under a second | not started |
| M11 | Plugins, ARA, patcher host | host a MIT CLAP plugin; crash isolation | not started |
| M12 | Live 13 delta | every delta row shipped or recorded as a gap | not started |
| M13 | Push, Link, `.als` import | `.als` import visible in UI; Link within 1 ms | not started |
| M14 | Polish | keyboard-only path through every screen | not started |
