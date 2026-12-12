# Working rules for the Able-ton loop

These rules apply to every agent turn in this repository. The full contract is `able-ton-spec.md`.

## 1. Two roles, one wall

- **Observer** reads public Ableton material only. It writes catalog files under `docs/live12/` and
  evidence notes. It does not write Rust.
- **Implementer** reads only committed catalogs and this repository. It never opens Ableton
  material, screenshots of Live, or anything Ableton ships. It writes all Rust and all assets.

Every commit is tagged with its role in the body: `role: observer` or `role: implementer`.
A turn is one role at a time. Record the switch in `docs/progress/LEDGER.md`.

## 2. Sources

Permitted: ableton.com manual, release notes, help centre, published screenshots and videos,
community documentation of file formats (facts only).

Forbidden: Ableton installs, binaries, Live Sets, presets, samples, fonts, icons, artwork; tracing or
sampling Ableton art; copying Ableton prose beyond short quoted labels.

## 3. Gates

A milestone gate must run and pass before the next milestone starts. Never mark a gate green that
did not run. A red check is recorded red in the ledger, with the command and the first error line.

## 4. Commits

- `main` only. Small commits. `type(scope): summary`, imperative, one idea.
- Body: why, the catalog rows implemented, and `role: ...`.
- Footer: `🤖 Generated with Codebuff` and `Co-Authored-By: Codebuff <noreply@codebuff.com>`.
- Never `--no-verify`, never force-push, never commit `plan/` or tool scratch files.
- Push after each green gate, or every ~20 minutes of work, whichever comes first.

## 5. When blocked

Write a stub, record the gap in `docs/live12/unknowns.md`, and continue with the next unit. If a
check fails twice for different reasons, record the evidence, park the unit as `blocked`, and move on.

## 6. Honesty

Parity is measured against our catalogs, not against a running Ableton Live, because no Ableton
install is available. Every parity or status report says this in its first paragraph.
