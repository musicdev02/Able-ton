# Mixer and routing catalog — Live 12

**Source:** synthesized from `screens.md` §3/§6 (mixing §18.1/§18.4/§18.5/§18.7)
and `shortcuts.md` §42.19/§42.20 in an observer step. "This build" notes say
what our model does today; they are not target claims.

| Control / rule | Behaviour (our words) | Source | Confidence |
|---|---|---|---|
| Mixer position | below the Session scenes, not beside them; at the Arrangement bottom as a drop area | screens.md §3, §4 | documented |
| Meter | peak/RMS output, or input while monitoring | screens.md §6 row 1 | documented |
| Volume | track output level | screens.md §6 row 2 | documented |
| Pan | stereo position | screens.md §6 row 3 | documented |
| Track Activator | on = audible (mute switch); `F1`–`F8` toggle tracks 1–8 | screens.md §6 row 4; shortcuts.md §42.20 | documented |
| Solo | mutes the other tracks, or cues them; `S` solos the selected track | screens.md §6 row 5; shortcuts.md §42.19 | documented |
| Arm Recording | record-enables the track; `C` arms the selected track | screens.md §6 row 6; shortcuts.md §42.19 | documented |
| Sends A/B | amount sent to return tracks, with a pre/post toggle | screens.md §6 row 7 | documented |
| Crossfader assign | A / off / B | screens.md §6 row 8 | documented |
| I/O | routing in and out | screens.md §6 row 9 | documented |
| Track Delay | delay or pre-delay in ms | screens.md §6 row 10 | documented |
| Return tracks | sit at the right of the Session mixer, bottom of the Arrangement mixer | screens.md §6 note | documented |
| Main track | final bus; holds scene launch buttons; Stop All Clips lives in its status field | screens.md §3, §6 note | documented |
| Delete track | from the track title bar with `Delete` | shortcuts.md §42.19 | documented |

## This build

- Sends are per-return levels (`send.set`); a send feeds that return's bus in
  the offline render, and return devices process the bus. Pre/post-fader
  placement is not modelled yet.
- Input/output routing labels are stored per track (`track.route`); output
  `None` removes the direct path while sends still feed returns. Input labels
  do not yet select a live device (no live input in this container).
- Mixer M/S/R buttons are clickable and undo through the model; send bars and
  device-slot names draw in the strips; the Main strip carries Unsolo.

## Unknowns

- Crossfader groups and track-delay editing have no model fields yet; both are
  documented target controls with no committed parameter ranges.
