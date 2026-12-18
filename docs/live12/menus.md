# Menus catalog — Live 12

**Source:** Ableton Live 12 Reference Manual, `https://www.ableton.com/en/live-manual/12/`, plus the
commands named in the manual's shortcut chapter (§42).
**Coverage:** partial. The top-level menus are documented; per-item order is not published in the
manual and is marked `inferred` until confirmed.
**Note:** on Windows the menu bar sits at the top of the window; on macOS it is the system menu bar.

## 1. Top-level menus

| Menu | Evidence | Tag |
|---|---|---|
| File | live-keyboard-shortcuts §42.28 names `Alt` `F` for File | documented |
| Edit | manual references Edit menu commands (Select Loop, Add/Remove Stop Button) | documented |
| Create | manual references Create menu (Insert Return Track, Consolidate Time to New Scene) | documented |
| View | manual references View menu (Mixer Controls, Arrangement Track Controls) | documented |
| Options | manual references Options menu (Use Tab Key to Move Focus) | documented |
| Help | manual references the Help menu for Info View and updates | documented |

## 2. Commands that must exist as menu items

| Command | Menu | Shortcut (Win) | Evidence | Tag |
|---|---|---|---|---|
| New Live Set | File | `Ctrl` `N` | §43.3 | documented |
| Open Live Set | File | `Ctrl` `O` | §43.3 | documented |
| Save Live Set | File | `Ctrl` `S` | §43.3 | documented |
| Save Live Set As | File | `Ctrl` `Shift` `S` | §43.3 | documented |
| Export Audio/Video | File | `Ctrl` `Shift` `R` | §43.3 | documented |
| Export MIDI File | File | `Ctrl` `Shift` `E` | §43.3 | documented |
| Quit Live | File | `Ctrl` `Q` | §43.3 | documented |
| Undo | Edit | `Ctrl` `Z` | §42.5 | documented |
| Redo | Edit | `Ctrl` `Y` | §42.5 | documented |
| Cut / Copy / Paste | Edit | `Ctrl` `X` / `C` / `V` | §42.5 | documented |
| Duplicate | Edit | `Ctrl` `D` | §42.5 | documented |
| Rename | Edit | `Ctrl` `R` | §42.5 | documented |
| Select All | Edit | `Ctrl` `A` | §42.5 | documented |
| Select Loop | Edit | `Ctrl` `Shift` `L` | §42.8 | documented |
| Add/Remove Stop Button | Edit | `Ctrl` `E` | §42.15 | documented |
| Split Clip | Edit | `Ctrl` `E` | §42.16 | documented |
| Consolidate | Edit | `Ctrl` `J` | §42.16 | documented |
| Crop Clips | Edit | `Ctrl` `Shift` `J` | §42.16 | documented |
| Cut / Copy / Paste / Duplicate / Delete Time | Edit | `Ctrl` `Shift` `X` / `C` / `V` / `D` / `Delete` | §42.16 | documented |
| Insert Silence | Edit | `Ctrl` `I` | §42.16 | documented |
| Insert MIDI Track | Create | `Ctrl` `Shift` `T` | §42.19 | documented |
| Insert Audio Track | Create | `Ctrl` `T` | §42.19 | documented |
| Insert Return Track | Create | `Ctrl` `Alt` `T` | §42.19 | documented |
| Insert Scene | Create | `Ctrl` `I` | §42.15 | documented |
| Capture and Insert Scene | Create | `Ctrl` `Shift` `I` | §42.15 | documented |
| Insert MIDI Clip | Create | `Ctrl` `Shift` `M` | §42.15 | documented |
| Consolidate Time to New Scene | Create | — | §7.5 | documented |
| Group Tracks | Create | `Ctrl` `G` | §42.19 | documented |
| Ungroup Tracks | Create | `Ctrl` `Shift` `G` | §42.19 | documented |
| Link Tracks / Unlink Track(s) | Create | — | §6.14 | documented |
| Mixer / Mixer Controls | View | `Ctrl` `Alt` `M` | §42.1 | documented |
| Clip View | View | `Ctrl` `Alt` `3` | §42.1 | documented |
| Device View | View | `Ctrl` `Alt` `4` | §42.1 | documented |
| Browser | View | `Ctrl` `Alt` `B` | §42.1 | documented |
| Groove Pool | View | `Ctrl` `Alt` `6` | §42.1 | documented |
| Info View | View | `Shift` `?` | §42.1 | documented |
| Arrangement Track Controls | View | — | §6.1 | documented |
| Full Screen | View | `F11` | §42.1 | documented |
| Use Tab Key to Move Focus | Options | — | §42.26.1 | documented |
| Exclusive Solo | Options | — | §18.1 | documented |
| Exclusive Arm | Options | — | §3.17 | documented |
| Follow | Options | `Alt` `Shift` `F` | §42.9 | documented |
| Settings | Options | `Ctrl` `,` | §42.1 | documented |
| Info View / Help | Help | `Shift` `?` | §42.1 | documented |

## 3. Rules

1. Every menu item is a command in the command registry (M3), with the same id as the CLI verb.
2. A command that is not implemented appears disabled, with the same label and shortcut.
3. Menu order is `inferred`; it must match Live's order once a published screenshot confirms it.
