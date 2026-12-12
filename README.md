# Able-ton

> Able-ton is an independent, unofficial project. It is not made by, endorsed by, or affiliated with
> Ableton AG. "Ableton" and "Live" are trademarks of Ableton AG and are used only to describe the
> target of a clean-room reimplementation. This repository contains no Ableton code, assets, fonts,
> presets or samples.

Able-ton is a clean-room rebuild of an Ableton Live 12 Suite-style music workstation, written in pure
Rust with an [egui](https://github.com/emilk/egui) interface. The goal is a native desktop app whose
screens, labels, keyboard map and behaviour match the published Live 12 documentation, with every
panel backed by a real model and real audio.

The work follows the Craft clean-room protocol: we read only public material (manual, release notes,
help pages, published screenshots and videos), and we write and own every line of code and art.

## Status

The shell, the Live Set model, the command registry and the offline audio engine are in place.
The window draws tracks and clips from the Set, the Device view shows the device chain, the Clip
view shows a piano roll for MIDI clips, and `ableton-cli` can build, edit, render and export a Set.

| Milestone | State |
|---|---|
| M0 Bootstrap | done |
| M1 Research catalogs | partial |
| M2 Shell | done |
| M3 Model and commands | done |
| M4 Audio engine | partial (offline only) |
| M5 Devices | partial (13 specs with DSP) |
| M6 MIDI | partial (notes, piano roll, SMF) |
| M7 Warping | partial (tempo warp, modes, markers) |
| M8 Arrangement | partial (4-track headless record, sends/returns, export) |
| M9 Racks and automation | partial |
| M10 Library | partial (index and search) |
| M11 Plugins | partial (CLAP host, stub plugin only) |
| M12 Live 13 delta | partial (catalog) |
| M13 Push, Link, `.als` | partial (read-only `.als` import) |
| M14 Polish | not started |

See [`docs/roadmap.md`](docs/roadmap.md) and [`able-ton-spec.md`](able-ton-spec.md).

## Build

Requirements: Rust stable (see `rust-toolchain.toml`), and on Linux the X11/Wayland and ALSA
development packages.

```sh
cargo build
cargo run -p ableton-app --bin ableton
```

## Control

Every action is a command. The same ids drive the window, the keyboard and the CLI.

```sh
cargo run -p ableton-app --bin ableton-cli -- commands
cargo run -p ableton-app --bin ableton-cli -- new song.ablt
cargo run -p ableton-app --bin ableton-cli -- exec song.ablt track.add_midi
cargo run -p ableton-app --bin ableton-cli -- exec song.ablt set.tempo 96
cargo run -p ableton-app --bin ableton-cli -- show song.ablt
cargo run -p ableton-app --bin ableton-cli -- import song.als song.ablt
cargo run -p ableton-app --bin ableton-cli -- plugin-scan target/debug/libableton_clap_stub.so
cargo run -p ableton-app --bin ableton-cli -- plugin-render target/debug/libableton_clap_stub.so dev.ableton.stub.gain out/clap.wav
```

Headless screenshot (no display needed):

```sh
xvfb-run -a -s "-screen 0 1920x1080x24" \
  cargo run -p ableton-app -- --screenshot out/session-view.png --size 1920x1080
```

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo xtask layers
cargo xtask secrets
```

## Licence

Licensed under either of Apache License, Version 2.0 or MIT licence, at your option. See
`LICENSE-APACHE` and `LICENSE-MIT`. Asset provenance is recorded in `ATTRIBUTION.md`.
