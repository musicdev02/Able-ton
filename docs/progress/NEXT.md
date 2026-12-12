# Next queue

Ordered. Take the top item. Never leave this list empty.

1. M0: install Rust stable, rustfmt, clippy; install X11/Wayland/ALSA/GL dev packages and Xvfb.
2. M0: workspace crates `ableton-theme`, `ableton-ui`, `ableton-app`, `xtask`; licences; CI.
3. M0: headless screenshot harness (`--screenshot PATH --size WxH`), render shell to PNG under Xvfb.
4. M0 gate: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, PNG exists; push to `main`.
5. M1: `docs/live12/screens.md`, `geometry.md`, `menus.md`, `shortcuts.md`, `theme.md`.
