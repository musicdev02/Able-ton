# Screens catalog — Live 12

**Source of truth:** Ableton Live 12 Reference Manual, `https://www.ableton.com/en/live-manual/12/`.
**Coverage:** partial (main window, Session, Arrangement, Clip View, Mixer, Control Bar, Status Bar).
**Tags:** `documented` = a manual page states it; `inferred` = derived from a described layout.
**Rule:** labels are literal; all other prose is our own summary with a citation.

## 1. Main window

| Region | Role | Evidence | Tag |
|---|---|---|---|
| Control Bar | transport, tempo, scale, position, loop, MIDI/CPU, view selector; nine named sections | live-concepts §3.1 | documented |
| Status Bar | messages, analysis progress, selected note or marker details | live-concepts §3.2 | documented |
| Browser | library of sounds, packs, presets, samples, devices; show/hide from Control Bar | live-concepts §3.3 | documented |
| Session View | clip launching grid; scenes are horizontal rows | session-view §7.2 | documented |
| Arrangement View | linear timeline of clips | arrangement-view §6.1 | documented |
| Clip View | clip properties; title bar, panels on the left, editor on the right | clip-view §8.1 | documented |
| Device View | device chain of the selected track | live-concepts §3.12 | documented |
| Info View | help text for the hovered control; toggled with `Shift` `?` | live-keyboard-shortcuts §42.1 | documented |
| Mixer | volume, pan, sends, activator, solo, arm, meters | mixing §18.1 | documented |
| Groove Pool | grooves available to clips | clip-view §8.2.3 | documented |
| Settings (Preferences) | open with `Ctrl` `,` | live-keyboard-shortcuts §42.1 | documented |

## 2. Control Bar sections (left to right)

| # | Section label | Content | Evidence | Tag |
|---|---|---|---|---|
| 1 | Browser Options | Show/Hide Browser toggle, Browser Config Menu | live-concepts §3.1 | documented |
| 2 | Tempo Settings and Metronome | Link toggle, tempo, time signature, metronome settings, Tempo Follower | live-concepts §3.1 | documented |
| 3 | Scale Settings | scale mode, root note, scale name; follows the selected clip | live-concepts §3.1, §3.13 | documented |
| 4 | Follow and Arrangement Position | Follow toggle, arrangement position fields | live-concepts §3.1 | documented |
| 5 | Transport Controls | play, stop, arrangement record | live-concepts §3.1 | documented |
| 6 | Automation and Capture MIDI | MIDI overdub, automation arm, re-enable automation, Capture MIDI, session record | live-concepts §3.1 | documented |
| 7 | Arrangement Loop Settings | loop toggle, loop start, loop length, punch in/out | live-concepts §3.1, arrangement-view §6.6 | documented |
| 8 | MIDI and CPU Settings | Draw Mode, Computer MIDI Keyboard, Key/MIDI map, sample rate, CPU meter | live-concepts §3.1 | documented |
| 9 | View Selector | Session / Arrangement toggle, top right of the window | live-concepts §3.1, §3.6 | documented |

## 3. Session View

| Region | Detail | Evidence | Tag |
|---|---|---|---|
| Track title bar | name, colour, device chain access on double-click, resize by dragging its edge | session-view §7.2 | documented |
| Clip slot | triangular launch button at the left edge, clip name, stop square | session-view §7.1 | documented |
| Clip Stop button | square button in the slot, or in the Track Status field | session-view §7.1 | documented |
| Scene | horizontal row of slots; Scene Launch button in the rightmost column | session-view §7.2 | documented |
| Main track column | rightmost column, holds Scene Launch buttons and scene numbers | session-view §7.2 | documented |
| Scene tempo and time signature | hidden until the left edge of the Main track header is dragged | session-view §7.2.1 | documented |
| Track Status field | above the mixer controls of each track | session-view §7.3 | documented |
| Mixer section | appears below the track's scenes (not beside them) | mixing §18.1 | documented |
| Stop All Clips | Main track status field | session-view §7.5 | documented |

## 4. Arrangement View

| Region | Detail | Evidence | Tag |
|---|---|---|---|
| Overview | whole arrangement, draggable for scroll and zoom | arrangement-view §6.1 | documented |
| Beat-time ruler | bars-beats-sixteenths | arrangement-view §6.1 | documented |
| Scrub area | click to start playback from that point | arrangement-view §6.1 | documented |
| Locators | markers in the scrub area | arrangement-view §6.1 | documented |
| Main lane | clips of the track | arrangement-view §6.1 | documented |
| Arrangement Track Controls | volume, pan, I/O and more, chosen from the View menu | arrangement-view §6.1 | documented |
| Mixer Drop Area | below tracks; dropping a device creates a track | arrangement-view §6.1 | documented |
| Time ruler | minutes-seconds-milliseconds | arrangement-view §6.1 | documented |
| Loop brace | shows the loop range; editable | arrangement-view §6.6 | documented |
| Insert marker | flashing blue marker for the playback start | arrangement-view §6.3 | documented |
| Grid indicator | spacing shown above the time ruler, lower right | arrangement-view §6.10 | documented |

## 5. Clip View

| Region | Detail | Evidence | Tag |
|---|---|---|---|
| Title bar | name, colour, save default preset button for audio clips | clip-view §8.1.1 | documented |
| Clip panels (left) | Main, Extended, Audio Utilities, Pitch and Time Utilities | clip-view §8.1.2, §8.2, §8.3, §8.4, §8.5 | documented |
| Editor (right) | Sample Editor, MIDI Note Editor, Envelope Editor, MPE editor | clip-view §8.1.3 | documented |
| Editor tabs | Sample/Notes, Envelopes, MPE | live-keyboard-shortcuts §42.10 | documented |
| Transform / Generate | MIDI tools panels | clip-view §8.6 | documented |

## 6. Mixer channel strip

Order from top to bottom in the mixer (mixing §18.1):

| # | Control label | Behaviour (our words) | Evidence | Tag |
|---|---|---|---|---|
| 1 | Meter | peak and RMS output, or input while monitoring | mixing §18.1 | documented |
| 2 | Volume | track output level | mixing §18.1 | documented |
| 3 | Pan | stereo or split stereo mode | mixing §18.1 | documented |
| 4 | Track Activator | on = audible (mute switch) | mixing §18.1 | documented |
| 5 | Solo | mutes the other tracks, or cues them | mixing §18.1 | documented |
| 6 | Arm Recording | record-enables the track | mixing §18.1 | documented |
| 7 | Sends A/B | amount sent to the return tracks; pre/post toggle | mixing §18.4 | documented |
| 8 | Crossfader assign | A / off / B | mixing §18.5 | documented |
| 9 | I/O | routing in and out | live-concepts §3.16 | documented |
| 10 | Track Delay | delay or pre-delay in ms | mixing §18.7 | documented |

Return tracks and the Main track sit at the right of the Session mixer and at the bottom of the
Arrangement mixer (mixing §18.4). Live 12 calls the final bus the **Main track**.

## 7. Open questions

1. Exact widths of the Browser, detail view and mixer at 100% zoom. M1 geometry rows carry
   `inferred` until a published screenshot confirms them.
2. Whether the Browser and the detail view can be hidden independently of the Info View.
