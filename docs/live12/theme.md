# Theme catalog — Live 12

**Source:** Ableton Live 12 Reference Manual pages on the interface, plus published screenshots.
**Coverage:** structure documented, colour values `inferred`. We do not sample Ableton artwork; the
palette is our own, matched to the light/dark *structure* of a Live-style interface.
**Rule:** no Ableton font, icon or colour file enters this repository.

## 1. Themes

| Theme | Evidence | Tag |
|---|---|---|
| Dark | default look of Live 12 | documented |
| Light | theme chooser in Settings | documented |
| Follow System | theme chooser option | documented |
| High Contrast | theme chooser option | documented |

## 2. Colour roles

| Role | Used by | Dark value (hex) | Light value (hex) | Tag |
|---|---|---|---|---|
| window | view background | `#1a1a1a` | `#e2e2e2` | inferred |
| chrome | Control Bar, Status Bar | `#232323` | `#d4d4d4` | inferred |
| panel | Browser, detail view | `#2a2a2a` | `#ececec` | inferred |
| panel_alt | headers, chips | `#333333` | `#f4f4f4` | inferred |
| recessed | fields, empty slots | `#1e1e1e` | `#f7f7f7` | inferred |
| line | separators | `#3a3a3a` | `#bfbfbf` | inferred |
| line_strong | panel edges | `#505050` | `#9a9a9a` | inferred |
| text | primary text | `#d2d2d2` | `#1e1e1e` | inferred |
| text_dim | secondary text | `#8c8c8c` | `#5e5e5e` | inferred |
| text_disabled | disabled controls | `#5a5a5a` | `#8f8f8f` | inferred |
| accent | active toggle, tempo | `#e8b24a` | `#c98a1e` | inferred |
| selection | selected item | `#7a93a8` | `#4d6f8f` | inferred |
| play | playing indicator | `#8fd06a` | `#3f8a2e` | inferred |
| record | recording indicator | `#e06b5e` | `#c03f35` | inferred |
| meter_bg | meter well | `#141414` | `#cfcfcf` | inferred |

Track colours are a fixed eight-colour palette per theme; clips use their track colour.

## 3. Accessibility rules

1. Text on its background ≥ 4.5:1; controls and focus rings ≥ 3:1. Checked in CI.
2. State is never shown by colour alone: hover, active, armed, muted, soloed and selected each have a
   shape or border change too.
3. Focus ring is 2 px, drawn outside the control.

## 4. Typography

| Token | Value | Tag |
|---|---|---|
| family | Inter (SIL OFL 1.1) | inferred |
| fallback | system sans | inferred |
| small | 10 px | inferred |
| body | 11 px | inferred |
| label | 12 px | inferred |
| line height | font size × 1.25 | inferred |

## 5. Still open

1. The exact theme names and the theme chooser layout in Settings.
2. The colour of the session grid background versus the arrangement background.
3. Whether Live draws its own window decorations on each platform.
