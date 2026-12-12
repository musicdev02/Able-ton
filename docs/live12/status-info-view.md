# Status Bar and Info View catalog — Live 12

**Source:** `screens.md` §1 (Status Bar, Info View rows) and `shortcuts.md`
§42.1, synthesized in an observer step.

| Surface | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| Status Bar | messages, analysis progress, selected note or marker details | screens.md §1 (live-concepts §3.2) | documented |
| Info View | help text for the hovered control, our own prose | screens.md §1 | documented |
| Toggle Info View | `Shift` `?` | shortcuts.md §42.1; menus.md §2 | documented |
| Track Status field | per-track status above the mixer controls; holds the Clip Stop button | screens.md §3 (session-view §7.3) | documented |
| Stop All Clips | in the Main track status field | screens.md §3 | documented |

## This build

- The Status Bar shows the Set name, track count, dirty marker (`*`), audio
  device line, sample rate and buffer size.
- The Info View shows the last command's note or the current selection help
  (for example what Enter or Delete will do at the selected slot).
- Command results and errors go to the Info View in the GUI and to stdout/
  stderr in the CLI, so a headless run explains every action.

## Unknowns

- Exact analysis-progress messages and selected-note detail formats are not
  in the committed catalogs; our status text is our own.
