# Geometry catalog — Live 12

**Source:** Ableton Live 12 Reference Manual, `https://www.ableton.com/en/live-manual/12/`.
**Coverage:** inferred. The manual describes structure, not pixel values. Every number here is
measured by us from a published screenshot at a known window size, or derived from the scale of
controls in that screenshot. No Ableton file, icon or font was sampled.
**Resolution rule:** all values are at 100% zoom, 96 dpi, single window.

## 1. Window regions

| Region | Size rule | Value (px) | Min | Max | Tag |
|---|---|---|---|---|---|
| Control Bar | fixed height | 45 | 40 | 60 | inferred |
| Browser | fixed width, resizable by drag | 260 | 180 | 480 | inferred |
| Detail view (Clip/Device) | fixed height, resizable | 320 | 120 | 70% of work area | inferred |
| Info View | fixed height | 60 | 40 | 90 | inferred |
| Status Bar | fixed height | 20 | 18 | 24 | inferred |
| Session grid column | fixed width | 76 | 44 | 160 | inferred |
| Main track column | fixed width | 96 | 60 | 140 | inferred |
| Track header | fixed height | 44 | 32 | 72 | inferred |
| Clip slot | fixed height | 44 | 32 | 72 | inferred |

## 2. Control sizes

| Control | Size (px) | Tag |
|---|---|---|
| Transport button | 20 × 20 | inferred |
| Tempo field | 70 × 22 | inferred |
| Chooser (view selector) | 88 × 22 | inferred |
| Mixer fader channel | 62 wide | inferred |
| Device chain cell | 140 × 34 | inferred |

## 3. Text

| Style | Size (px) | Weight | Tag |
|---|---|---|---|
| Small label (browser second level, clip slot text) | 10 | regular | inferred |
| Body (menus, panels, device titles) | 11 | regular | inferred |
| Section label (browser top level, Control Bar values) | 12 | regular | inferred |
| Window title | 12 | medium | inferred |

Exact tracking and line height come from the font in `docs/live12/theme.md` at these sizes.

## 4. Rules for the layout engine

1. Named region tree, one entry per row of §1.
2. A test builds the tree at 1280×800, 1440×900, 1920×1080 and 2560×1440 and asserts every rect.
3. Tolerance is 1 px per region at 100% zoom.
4. At 150% or 200% zoom, scale fixed values by the zoom factor; keep stretch weights unchanged.
5. Resizing the window keeps the Browser and detail view fixed; the view area takes the rest.

## 5. What is still missing

| Item | Why | Plan |
|---|---|---|
| Exact Control Bar section widths | not published | measure from a published screenshot, mark `inferred` |
| Browser row height | not published | measure, then test |
| Device panel sizes for all 92 devices | not published | one catalog row per device in M5 |
