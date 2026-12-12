# Preferences catalog — Live 12

**Source:** synthesized from the committed catalogs (`screens.md`, `menus.md`,
`theme.md`, `shortcuts.md`) in an observer step; no new material was opened.
Rows that group options into a tab are `inferred` — the grouping is ours.
**Coverage:** the Settings surface and the options the other catalogs name.

| Setting | Where | Default (this build) | Source | Confidence |
|---|---|---|---|---|
| Open Settings | Options menu, `Ctrl` `,` | opens the Settings panel | menus.md §2; shortcuts.md §42.1 | documented |
| Theme (Dark / Light) | Settings, theme chooser | Dark | theme.md (Light row: theme chooser in Settings) | documented |
| Show/Hide Browser | View menu, `Ctrl` `Alt` `B` | on | menus.md §2; shortcuts.md §42.1 | documented |
| Show/Hide Mixer | View menu, `Ctrl` `Alt` `M` | on | menus.md §2; shortcuts.md §42.1 | documented |
| Show/Hide Info View | Help, `Shift` `?` | on | menus.md §2; shortcuts.md §42.1 | documented |
| Detail view (Clip/Device) | View menu, `Ctrl` `Alt` `3` / `4` | Clip shown | menus.md §2; shortcuts.md §42.1 | documented |
| Metronome enable | Control Bar, `O` | off | shortcuts.md §42.20 | documented |
| Link toggle | Control Bar tempo section | off | screens.md §2 row 2 | documented |
| Follow | Options menu, `Alt` `Shift` `F` | off | menus.md §2 | documented |
| Exclusive Solo | Options menu | off | menus.md §2 (§18.1) | documented |
| Exclusive Arm | Options menu | off | menus.md §2 (§3.17) | documented |
| Use Tab Key to Move Focus | Options menu; when on, `Tab` moves focus instead of switching view | off | menus.md §2 (§42.26.1); shortcuts.md Rules row 3 | documented |
| Computer MIDI Keyboard | `M` toggles; single-letter shortcuts then play notes | off | shortcuts.md §42.24 | documented |
| Key/MIDI map modes | `Ctrl` `K` / `Ctrl` `M` | off | shortcuts.md §42.24 | documented |
| Sends shown in Mixer | Settings (mixer configuration) | on | live13-delta.md row 26 | documented |
| Device Slots shown in Mixer | Settings (mixer configuration) | on | live13-delta.md row 18 | documented |
| Sample rate / buffer display | Status Bar (`44.1 kHz · 512 samples`) | 44.1 kHz / 512 | screens.md §1 Status Bar; our shell draws the same tokens | inferred |
| Audio/MIDI device choices | Settings tabs (grouping ours) | system default probe | shortcuts.md §42.24 (MIDI); screens.md §2 row 8 (MIDI and CPU Settings) | inferred |

## Unknowns

- The exact tab list and order of the target Settings dialog are not published
  in the committed catalogs; the panel groups rows as above and records the
  grouping as inferred. Per-option defaults beyond the rows above are unknown.
