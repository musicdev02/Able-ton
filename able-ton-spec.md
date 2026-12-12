# Able-ton — Clean-Room Ableton Live Workstation

**Spec version:** 1.0 · **Date:** 2026-12-12 · **Status:** agreed with the owner
**Short name:** Able-ton (`musicdev02/Able-ton`)
**Request:** Build our own Ableton Live as a native Rust app, 1:1 in layout, wording and behaviour, learned only from public material under the Craft clean-room protocol.

---

## 1. What we are building

Able-ton is a desktop digital audio workstation that reproduces Ableton Live: the same two main
views, the same browser, the same device chain, the same keyboard map, the same menus and the same
names on screen. It is written in pure Rust with an egui interface. It is not a skin and not a
mock-up: every panel is backed by a real model and real audio, built up milestone by milestone.

Three rules decide every judgement call:

1. **Truth from public sources.** We learn from Ableton's own manual, release notes, help pages,
   published screenshots and videos. We never open Ableton's install, code, presets or assets.
2. **Our own making.** Codes, tests in fixtures, icons, colours and fonts are ours. We record the
   provenance of each one.
3. **No interpretation of the target.** The layout, the order of controls, the wording of labels
   and the keyboard map come from the catalogs in §7, not from our taste.

---

## 2. Decisions that are fixed

These come from the interview. The work loop must not reopen them.

| # | Decision | Value |
|---|---|---|
| D1 | Parity target | **Live 12 Suite** as the base, latest public 12.x. Live 13 beta features are a later milestone layered on top. |
| D2 | Edition scope | **Suite** (the widest feature set). Intro/Standard limits are a setting, not the target. |
| D3 | Stack | **Pure Rust + egui**. No webview, no Electron, no Tauri, no hand-written JS. |
| D4 | First milestone content | **UI shell with exact layout**: every screen area exists and matches, with stubs behind it. |
| D5 | Observation source | **Public docs only**. Manual, release notes, help centre, published screenshots, walkthrough videos. |
| D6 | Name and repo | Keep **Able-ton**, public repo. README carries a disclaimer. |
| D7 | v0.1 screen areas | Session View, Arrangement View, Browser, Detail/Device View, Control Bar, Mixer, menus and Info View, Preferences: **everything, 1 to 1**. |
| D8 | Themes | **Dark and light**, both token-driven, switchable like Live. |
| D9 | Font | **An open-licensed font tuned** to Live's sizes and spacing. No Ableton font file, ever. |
| D10 | Geometry | **Exact measured grid, responsive**: exact pixel sizes from public screenshots at 100% zoom; named regions stretch on resize. |
| D11 | Shortcuts | **Full map** for the features that exist in each milestone. |
| D12 | Order of work | Continuous build. Shell first, then depth area by area. No waiting for permission between steps. |
| D13 | Subsystems | **All in scope**: built-in instruments and effects, Max-for-Live equivalent, plugin hosting, warping, Push/Link, project compatibility, ARA 2, Live 13 features. Where a licence blocks the original, we build the closest clean-room equivalent. |
| D14 | Research depth | **Exhaustive catalogs committed before UI code.** |
| D15 | Agent control | **Every UI action is a command** from day one: menu, key, CLI, JSON control channel, MCP. |
| D16 | Repo workflow | **Direct commits to `main`**, small patches, pushed continuously. No PR gate. |
| D17 | Licence | **MIT OR Apache-2.0** dual. |
| D18 | Role separation | **Two-role loop**, see §5. |
| D19 | Catalog text | **Literal labels** for anything on screen; **our own prose** for behaviour, with a citation. |
| D20 | Live sets | **`.als` read only** for now. Our own format is the write format. |
| D21 | Container changes | **Install everything needed**: Rust, ALSA, Xvfb, Mesa. |
| D22 | Run length | **12–15 hours of continuous work**, then keep going until the goal is met. |

---

## 3. Environment (measured, not assumed)

| Item | Value | Effect on the plan |
|---|---|---|
| CPU | 2 vCPU | Release builds are slow. One release build per milestone, debug for the rest. |
| RAM | 12 GB | Fine for the app; watch rustc link steps. |
| Disk | 226 GB free | Fine. The Live 12 manual PDF alone is 108 MB. |
| OS | Ubuntu 24.04 | Standard Linux desktop stack. |
| Rust | **missing** | Must install `rustup`, toolchain **1.97+**. |
| ALSA headers | **missing** | `libasound2-dev` needed for audio. |
| Display | **none** (`DISPLAY` empty) | Real screenshots need Xvfb plus Mesa software GL. |
| Audio device | **none** | Audio is verified offline (render to buffer), not by listening. |
| Coding-agent CLI (`claude`, `codex`) | **missing** | craft-anything cannot use its own builder. We are the builder. |
| `gh` | 2.106.1, logged in as `musicdev02` | Push works over HTTPS with the `gh` credential helper. |
| Node / Python / ffmpeg | 22 / 3.13 / 6.1 | Node for tooling, Python for doc extraction, ffmpeg for test fixtures. |
| Target repo | `musicdev02/Able-ton`, **empty**, public | Bootstrap from nothing. |

### 3.1 Install commands (first action of the run)

```sh
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.97.0
. "$HOME/.cargo/env"

# System libraries for egui, audio and headless rendering
apt-get update && apt-get install -y \
  build-essential pkg-config libasound2-dev \
  libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev \
  libx11-dev libxrandr-dev libxi-dev libgl1-mesa-dev libgtk-3-dev \
  xvfb mesa-utils libegl1 libgl1 mesa-vulkan-drivers fonts-inter

# Tooling
rustup component add rustfmt clippy
cargo install cargo-nextest --locked   # optional, only if the build time allows it
```

Headless screenshot run:

```sh
xvfb-run -a -s "-screen 0 1920x1080x24" \
  cargo run -p ableton -- --screenshot out/session-view.png --size 1920x1080
```

### 3.2 craft-anything

`craft-anything` is an inspection engine: 320 tools, an egui app, a CLI and an MCP server. It needs
Rust 1.97+ and, for *building*, a signed-in coding agent. This container has no agent CLI, so:

- We use **`craft-anything-cli`** as a study and capture tool: screenshots of published pages,
  text extraction, layout and colour measurement, evidence records. No AI is needed for that.
- We **are** the builder. `craft-anything-cli rebuild` is not used.
- If building its CLI on 2 cores takes more than 90 minutes, stop that build and continue with the
  protocol itself. The protocol, not the binary, is the requirement.

Install path:

```sh
git clone --depth 1 https://github.com/storytold/craft-anything /opt/craft-anything
cargo install --path /opt/craft-anything/apps/craft-anything-cli --locked
craft-anything-cli doctor
```

---

## 4. Clean room on this target

The rules are from `storytold/craft-contrib`, `standards/clean-room.md`. They bind this repo even
though it is not a Craft repo, because the owner asked for "the clean room method".

### 4.1 Allowed

- Ableton's **manual** (HTML and the 108 MB PDF), **release notes**, **help-centre articles**,
  **published screenshots**, **walkthrough videos**, **edition comparison pages**.
- Public **format and protocol specifications**: Standard MIDI File, WAV/BWF/RF64, AIFF, FLAC,
  VST3 SDK, CLAP, ARA 2 SDK, Ableton **Link** as a published protocol description.
- **Behaviour specs** we write ourselves: what a user sees and does, screen by screen.

### 4.2 Forbidden

- Opening, installing, decompiling, tracing or reading anything inside Ableton's app, packs,
  presets, samples, fonts, icons or installers.
- Copying Ableton code, shaders, presets, string tables, help text, UI wording beyond control
  names, icons, artwork or pixels, in the app or in tests and fixtures.
- Reading **GPL/LGPL/AGPL source**. This includes the `Ableton/link` repository (GPLv2+): we
  implement Link from its published protocol description only.
- Using remembered knowledge of Live's internals (SDK class names, IDs, Undo history format,
  persistence details). A fact must be visible in a public source or it does not go in.
- Committing screenshots, recordings or observation notes. They stay in `plan/` (gitignored).

### 4.3 The conflict we must state out loud

The owner asks for "exactly the style Ableton uses". The protocol allows us to follow **layout,
arrangement and conventions**, and forbids tracing or sampling **icons, colours and fonts** from
screens. We resolve it like this:

| Thing | What we do |
|---|---|
| Layout, order, sizes, groupings | Match the measured catalogs. Allowed. |
| Menu and control labels | Match literally. Allowed. |
| Behaviour and interaction | Match from the behaviour spec. Allowed. |
| Colours | Choose our own token values, calibrated by eye against published screenshots, never sampled pixel by pixel. Record the choice and the reason. |
| Icons and cursors | Draw our own SVG set that does the same job. No tracing, no redrawing of Ableton art. |
| Font | OFL font (Inter first choice), tuned sizes, tracking and spacing. |
| Sounds and demo content | Synthesised or generated in code by us. |

A screenshot comparison will therefore never be pixel-identical. It can be **geometry-identical**
and **structure-identical**, with a small, documented colour and glyph delta. That is the ceiling
of this method, and the parity reports must say so.

---

## 5. Two-role loop

The protocol says one session must not both observe the app and write the code. This client has no
sub-agent tool, so the same agent alternates roles in **separate, recorded steps**, never mixing
them inside one step.

**Role A — Observer / Analyst**
1. Read only public Ableton material.
2. Write behaviour specs and catalogs into `docs/live12/**` and evidence into `plan/`.
3. Commit catalogs with citations. No Rust code in an Observer commit.

**Role B — Implementer**
1. Read only the committed catalogs, the design system and the roadmap.
2. Write Rust, tests and assets.
3. Never open an Ableton page, PDF or screenshot while implementing. If a fact is missing, it goes
   into `docs/live12/unknowns.md` and the implementer builds the stub.

**The handoff**: `docs/progress/LEDGER.md` records the last role, the current unit, and the next
unit. Every turn starts by reading it and ends by updating it. A commit tagged `docs(observe):`
must never contain Rust; a commit tagged `feat:` must never cite an Ableton URL.

Rationale for the wall: it stops the implementer from filling gaps with guesses and stops copied
wording from entering the code.

---

## 6. Architecture

### 6.1 Workspace

```
able-ton/
├── Cargo.toml                  # workspace, edition 2024, resolver 3
├── apps/
│   ├── ableton/                # desktop app (egui/eframe)
│   └── ableton-cli/            # CLI + MCP server
├── crates/
│   ├── ableton-model/          # Live Set model: tracks, clips, scenes, devices, routing
│   ├── ableton-command/        # command registry, undo/redo, parameter ids
│   ├── ableton-audio/          # engine: graph, transport, buffer, offline render
│   ├── ableton-dsp/            # devices, metering, warping, analysis
│   ├── ableton-midi/           # MIDI files, clips, tools, piano roll model
│   ├── ableton-browser/        # library index, tags, search, preview
│   ├── ableton-io/             # .als reader, .ablt format, WAV/AIFF/FLAC/MP3
│   ├── ableton-plugin/         # CLAP, VST3, AU host, out-of-process sandbox
│   ├── ableton-ara/            # ARA 2 host layer
│   ├── ableton-link/           # Link protocol from the published description
│   ├── ableton-push/           # Push 2/3 surface support
│   ├── ableton-ui/             # egui widgets, theme tokens, layout grid
│   └── ableton-testkit/        # golden screenshots, model builders, fixtures
├── docs/                       # catalogs, design system, roadmap, progress
├── assets/                     # our fonts, our icons, our demo content
└── xtask/                      # parity, layers, assets, screenshots, secrets checks
```

Layering is enforced: nothing below `ableton-ui` may use egui, eframe, winit or rfd. `xtask layers`
fails the build if a crate imports upward.

### 6.2 Hard rules

- `unsafe_code = "forbid"` workspace-wide, except one named module with `// SAFETY:` comments.
- Non-test code does not panic. Every `unwrap` on user data becomes a typed error.
- Every panel changes state only through a registered command.
- Every command appears in the CLI, the JSON control channel and MCP. `xtask headless` fails if a
  command is UI-only without a recorded reason (`window`, `os`, or `engine-gap`).
- Colours, sizes and fonts come from theme tokens only. A literal `Color32::from_rgb` outside the
  theme crate fails the build.
- User-facing text is a translation key with English as the key.
- Secrets and personal data never enter the repo. `xtask secrets` runs before each push.

### 6.3 Command shape

```rust
// One example of the registry shape; ids are ours, not Ableton's.
CommandSpec {
    id: "session.launch_scene",
    params: &[Param::new("track", ParamType::TrackId), Param::new("scene", ParamType::SceneIndex)],
    undo: UndoPolicy::Single,
    reach: Reach::Engine,
    label_key: "Launch Scene",
}
```

---

## 7. Research deliverables (Role A)

Every file below is committed before the UI that depends on it. Counts are the Suite edition, from
Ableton's own comparison page.

### 7.1 Catalogs

| File | Contents | Size target |
|---|---|---|
| `docs/live12/screens.md` | Every screen, panel, window and dialog; region tree; what shows and hides; default state. | 60+ entries |
| `docs/live12/geometry.md` | Named regions with exact px (width, height, min/max), grid, row heights, control sizes at 100% zoom. | 250+ rows |
| `docs/live12/theme.md` | Our token set: surfaces, text, accent, track colours, meters, selection, focus, disabled, per-theme values; contrast ratios. | 120+ tokens |
| `docs/live12/menus.md` | Complete menu tree with labels, separators, shortcuts, enablement rules, check states. | every leaf |
| `docs/live12/shortcuts.md` | Full keyboard map, per platform, with conflicts and context rules. | every shortcut |
| `docs/live12/browser.md` | Sidebar sections (Collections, Library, Places), labels, filters, tags, search, preview, hot-swap. | 80+ entries |
| `docs/live12/clip-view.md` | Audio and MIDI clip panels: every control, default, range, behaviour. | 120+ controls |
| `docs/live12/devices-instruments.md` | 20 instruments: panel layout, every parameter, range, display behaviour. | 20 devices |
| `docs/live12/devices-audio-effects.md` | 58 audio effects, same depth. | 58 devices |
| `docs/live12/devices-midi-effects.md` | 14 MIDI effects, same depth. | 14 devices |
| `docs/live12/midi-tools.md` | 14 MIDI tools and their transforms. | 14 tools |
| `docs/live12/modulators.md` | 6 modulators. | 6 devices |
| `docs/live12/racks.md` | Drum Rack, Instrument/Audio/MIDI Effect Racks, chains, macros, zones, send/receive. | full |
| `docs/live12/mixer-routing.md` | Tracks, returns, master, groups, sends, routing menus, solo/mute rules, metering. | full |
| `docs/live12/automation.md` | Envelopes, breakpoints, modes, clip envelopes, MIDI/key remote. | full |
| `docs/live12/preferences.md` | Every preference tab and option with default. | full |
| `docs/live12/status-info-view.md` | Status bar messages, Info View text policy (ours), hints. | full |
| `docs/live12/file-formats.md` | `.als` structure as published, `.ablt` design, audio format matrix. | full |
| `docs/live12/live13-delta.md` | Live 13 beta additions: ARA 2, Step Sequencer, Capture Automation, Contextual Browsing, new devices, rack changes. | delta only |

### 7.2 Rules for catalogs

- Control names are **literal**. Prose is **ours**, one line where possible, with a source link.
- Every row carries `source:` (manual URL + section, or release-notes version, or screenshot id).
- Every row carries `confidence:` `documented`, `inferred` or `unknown`. Unknowns are allowed; gaps
  are never filled with memory.
- Screenshots used for measurement get an id (`shot-012`) and live in `plan/shots/`. Only the
  measured numbers are committed.
- The manual PDF is 108 MB. Extract with `pdftotext -layout` once into `plan/manual/`, never commit.

### 7.3 What "exhaustive" means here

- Every menu leaf appears in `menus.md`.
- Every device in the Suite edition appears with every parameter.
- Every shortcut in the published shortcut documentation appears.
- Every control visible on a published screenshot of Live 12 appears in a screen entry.

---

## 8. Milestones

Each milestone has a gate. The loop does not start the next one until the gate passes, and never
marks a gate passed that did not run.

### M0 — Bootstrap (target: first 2 hours)
Repo skeleton, licences, README with disclaimer, `AGENTS.md`, workspace crates, CI workflow,
theme crate with tokens, headless screenshot harness, `xtask` with `layers`, `fmt`, `assets`,
`secrets`, `screenshots`.
**Gate:** `cargo test` and `cargo clippy -D warnings` pass; a blank egui window renders to PNG
under Xvfb; first push to `main`.

### M1 — Research catalogs (target: hours 2–8)
All files in §7.1, at least to `documented` coverage for screens, geometry, menus, shortcuts,
theme, browser, clip view and the 20 instruments.
**Gate:** `xtask catalog --check` reports every catalog non-empty, every row sourced, no row
marked `transcribed-from-app`.

### M2 — Shell (target: hours 8–15)
Window chrome, Control Bar, Status Bar, Browser, Session View grid, Arrangement View, Detail View,
Mixer, Info View, Preferences dialog, dark and light themes, zoom levels, resizable regions.
Stub content that is clearly labelled as stub.
**Gate:** screenshot at 1920×1080 matches `geometry.md` within 1 px per region; both themes render;
keyboard focus works with no trap; accessibility tree names match labels.

### M3 — Model and commands
Live Set model, selection, undo/redo, command registry, CLI, JSON control channel, MCP.
**Gate:** every M2 panel action exists as a command; `ableton-cli commands` lists them; a headless
run reproduces the M2 layout; `xtask headless` passes.

### M4 — Audio engine
Transport, sample clock, audio graph, track/clip playback, mixer, meters, offline render.
**Gate:** a generated 1 kHz tone plays back sample-accurate; offline render null-tests to -120 dB;
buffer underrun counter stays zero in a 10-minute headless run.

### M5 — Devices, part 1
EQ Eight, Compressor, Glue, Limiter, Saturator, Utility, Auto Filter, Delay, Reverb, Chorus,
Drum Rack, Simpler.
**Gate:** each device's panel matches its catalog entry; parameter changes are audible in render;
state saves and reloads.

### M6 — MIDI
MIDI clips, piano roll, arrangement editing, quantize, scale awareness, MIDI tools, Standard MIDI
File import/export, computer-keyboard input.
**Gate:** round-trip a public MIDI file with no data loss; piano roll edits undo correctly.

### M7 — Warping
Warp markers, Beats/Tones/Texture/Re-Pitch/Complex modes, clip tempo following, transient detect.
**Gate:** a click track warped to a new tempo stays within 5 ms of the beat grid over 3 minutes.

### M8 — Recording, routing, export
Input monitoring, punch, loop record, routing menus, sends/returns, groups, export audio and video
ranges.
**Gate:** record and export a 4-track session headlessly; file opens in another tool.

### M9 — Racks, macros, modulation, automation
Racks with chains and zones, up to 16 macros, modulators, automation envelopes in all modes.
**Gate:** every rack and automation action is a command; automation writes and plays back.

### M10 — Library and content
Browser index over a generated Core-Library-equivalent: our own samples, presets and demo sets.
**Gate:** 1,000+ items index in under a second; search, tags, filters and preview work.

### M11 — Plugins, ARA, Max-for-Live equivalent
CLAP first, then VST3, then AU on macOS. Out-of-process sandbox. ARA 2 host layer. A patcher-style
device host of our own (node graph + scripting), which is the clean-room equivalent of Max for Live.
**Gate:** host a public MIT-licensed CLAP plugin; state restores; a crashed plugin does not take the
app down.

### M12 — Live 13 delta
Step Sequencer, Capture Automation, Contextual Browsing, expanded Racks, new devices, ARA 2 UI.
**Gate:** `live13-delta.md` rows each map to a shipped feature or a recorded gap.

### M13 — Push, Link, `.als` import
Push 2 control surface over USB MIDI, Link from the published protocol, `.als` reader for a public
sample set.
**Gate:** `.als` import shows tracks, clips and devices in the UI; Link syncs two local instances
within 1 ms.

### M14 — Polish
Accessibility pass, localization harness, installer builds, release notes, demo song.
**Gate:** keyboard-only path through every M2 screen; nightly build for Linux x86_64.

---

## 9. UI/UX fidelity method

Measured, not guessed.

1. **Regions.** Every screen is a tree of named regions (`control_bar`, `browser`, `session.grid`,
   `detail.device_chain`). Each has a size rule: fixed px, min/max, or stretch weight.
2. **Grid.** Live's layout numbers come from `geometry.md`. A test loads the tree, applies a window
   size, and asserts each region's rect.
3. **Tokens.** Surfaces, text, accent, status colours, track palette, meter colours, focus ring.
   Two themes. CI checks contrast: 4.5:1 for text, 3:1 for controls.
4. **Density.** Font sizes, row heights, control heights and paddings are tokens, so themes and zoom
   levels change them together.
5. **Icons.** One SVG set drawn by us, 16 px grid, one stroke width. Every icon has a functional
   name and an accessible label.
6. **States.** Hover, active, armed, muted, soloed, selected, focus, disabled, playing, recording.
   Every interactive control implements all of them.
7. **Reference screenshots** for our own app go in `docs/images/`, regenerated by
   `xtask screenshots`. Ableton material never appears there.

---

## 10. Verification

| Kind | How | Gate |
|---|---|---|
| Geometry | Region rect assertions from `geometry.md` | ≤1 px per region at reference sizes |
| Screenshots | Xvfb + Mesa, PNG per screen, both themes | Stored, reviewed by the loop, deltas listed |
| Accessibility | egui accesskit tree dump | Role, label, state, editable flag for each control |
| Model | Property tests over random edits | No panic, undo/redo round-trips |
| Audio | Offline render + null test | -120 dB against the expected signal |
| Commands | `xtask headless` coverage report | No unrecorded UI-only command |
| Performance | Headless frame-time harness | 60 fps at 1920×1080 on software GL for the shell |
| Catalogs | `xtask catalog --check` | Every row sourced |

**Honest limit:** we cannot compare against a running Ableton Live. Parity is measured against the
catalogs. Every parity report says this in its first paragraph.

---

## 11. Repo workflow

- **Branch:** `main` only. Small commits, pushed as soon as the checks pass. No force-push.
- **Commit style:** `type(scope): summary`, imperative, one idea.
  `docs(observe): add session view geometry`, `feat(ui): draw control bar transport`,
  `test(geometry): assert browser width`.
- **Commit body:** why, and which catalog row it implements.
- **Footer:** 🤖 Generated with Codebuff · Co-Authored-By: Codebuff <noreply@codebuff.com>
- **Push cadence:** after each green gate or every ~20 minutes of work, whichever comes first.
- **Checks before push:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `cargo xtask layers`, `cargo xtask secrets`, `cargo xtask catalog --check` (once it
  exists).
- **Never:** `--no-verify`, committing `plan/`, committing tool scratch files, weakening a test.

### 11.1 Files at the root

```
README.md            what it is, disclaimer, screenshots, build steps
LICENSE-MIT
LICENSE-APACHE
NOTICE
ATTRIBUTION.md       every asset: path, author, source, licence
AGENTS.md            the working rules for the loop
docs/progress/LEDGER.md
docs/progress/NEXT.md
docs/roadmap.md
plan/                gitignored: manual extracts, shots, notes
```

### 11.2 Disclaimer (README, top)

> Able-ton is an independent, unofficial project. It is not made by, endorsed by, or affiliated with
> Ableton AG. "Ableton" and "Live" are trademarks of Ableton AG and are used only to describe the
> target of a clean-room reimplementation. This repository contains no Ableton code, assets, fonts,
> presets or samples.

---

## 12. Autonomy loop

The owner asked for 12–15 hours of continuous work with no check-ins. The loop is:

1. Read `docs/progress/LEDGER.md` and `NEXT.md`.
2. Do the next unit in the current role (Observer or Implementer).
3. Run the checks for that unit.
4. Commit and push, tag the commit with the role.
5. Update `LEDGER.md` (role, unit, result, next unit) and `NEXT.md` (queue).
6. Continue with the next unit. Never end a turn with an empty queue.

**Never stop to ask.** If a fact is missing, write a stub, record it in `docs/live12/unknowns.md`,
and continue. If a check fails twice for different reasons, record it, park the unit as `blocked`
with the evidence, and move to the next unit.

**Never claim a gate passed that did not run.** A red check is recorded red.

**Defaults chosen without asking** (recorded so the loop keeps moving):

| Question | Default |
|---|---|
| Which Live 12.x exactly | Latest public 12.x at the time of the catalog build; record it in the header of each catalog. |
| Font | Inter (OFL), fallback to a system sans. |
| Icon style | 16 px grid, 1.5 px stroke, our own geometry. |
| Theme default | Dark. |
| Undo model | Command-level undo, one step per user action. |
| File extension | `.ablt` (our format), gzipped JSON. |
| Audio backend | cpal, ALSA on Linux, CoreAudio on macOS, WASAPI on Windows. |
| Sample rate | 44.1 kHz default, 44.1–192 kHz supported. |
| Plugin order | CLAP, VST3, AU. |
| Max-for-Live equivalent | Our own patcher device host, not Max compatibility. |
| Link | Protocol-only implementation, no GPL source. |
| `.als` | Read only. |
| Localization | English first; harness only. |
| Platforms | Linux x86_64 first, then macOS, Windows. |

### 12.1 Time budget for the first run

| Hours | Work |
|---|---|
| 0–2 | M0 bootstrap, toolchain, CI, first push |
| 2–8 | M1 catalogs: screens, geometry, theme, menus, shortcuts |
| 8–12 | M1 catalogs: browser, clip view, 20 instruments, 58 effects start |
| 12–15 | M2 shell: control bar, browser, session grid, detail view, mixer |
| after 15 | keep going: M2 gate, then M3, M4 |

---

## 13. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Scope is years of work | The loop never "finishes" | Milestones with gates; each push leaves the repo buildable and better. |
| No Ableton to compare against | Parity is unverified against the real app | Catalogs are the contract; reports state the limit. |
| 2 vCPU | Slow builds | Debug builds, one release build per milestone, `-j2` awareness. |
| Trademark and look-alike | Legal exposure | Disclaimer, our own art and font, no Ableton assets, no tracing. |
| `.als` is not publicly specified | Import may be wrong | Read-only, tolerant parser, unknown nodes preserved, marked `inferred`. |
| Plugin SDK licences | Cannot ship some formats | CLAP (MIT) first; VST3 under its licence; ARA 2 under its agreement; no AAX. |
| Max for Live | Cannot be compatible | Ship our own patcher host and say clearly it is not Max. |
| Live 13 is a beta | Target moves | Pin the beta build number; deltas only, base stays 12. |
| Long autonomous run | Drift from the spec | Ledger, catalogs, gates, `unknowns.md`. |

---

## 14. Non-goals for v0.1

- Real audio output. The shell may show a transport that runs on a placeholder clock.
- Working instruments. Device panels exist with real parameter models and stub DSP.
- Plugin hosting, ARA, Max-for-Live host, Push, Link, `.als`.
- Installers and releases.
- Any Ableton asset, screenshot or wording in the repository.

---

## 15. Open unknowns (tracked, not blocking)

Recorded in `docs/live12/unknowns.md` as the loop meets them:

1. The exact pixel sizes of every panel are not all published. Some must be derived from published
   screenshots at a known window size, and marked `inferred`.
2. Live's internal Undo history format is not public and will not be guessed.
3. The `.als` schema has no official documentation; only community notes exist, and those notes do
   not describe internals we may not use. Import will cover the visible model only.
4. Some Live 13 beta features may change before release. Deltas are versioned.
5. Max for Live's object semantics are out of scope; only our own patcher semantics are defined.

---

## 16. Definition of done for the whole project

Able-ton is done when a person who uses Ableton Live can open it and, without a guide, find every
screen, menu and shortcut where they expect it, and make a track end to end: create tracks, load
devices, play and record clips, arrange them, automate, mix, and export audio, with the same names
on screen and the same behaviour, on a repo that contains only our own work.
