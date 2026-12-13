# Live 13 delta

Sources: [What's new in Live 13](https://www.ableton.com/en/live/),
[Live 13 Beta Release Notes](https://www.ableton.com/en/release-notes/live-13-beta/),
[What's coming in Live 13](https://www.ableton.com/en/blog/live-13-is-coming),
[Push 13 Beta Release Notes](https://www.ableton.com/en/release-notes/push-13-beta/).

Pinned beta: **13.0b30**, 9 December 2026. Release: early 2027. The base target stays Live 12
Suite; this file holds the delta only.

Status: `shipped` means our build has the behavior; `gap` means it is recorded and not built.
Target names the milestone that would close the gap.

| # | Delta | What Live 13 does | Status | Target |
|---|---|---|---|---|
| 1 | Step Sequencer | Step Sequencer clips with 8 to 128 steps, per-lane step count, playback rate, direction and swing, and per-step pitch, velocity, timing, chance, length and repeat | shipped: step clips (8–128 steps, 16ths under the tempo map) with per-step pitch/velocity/gate/repeat/chance/shift, clip swing, reverse and playback-rate multipliers, a step grid in Clip View, and click-to-toggle steps | M12 |
| 2 | ARA 2 | ARA 2 plug-ins edit audio inside Live; Suite includes Melodyne essential | partial: our own ARA-style host layer (`ableton-ara`: sources, musical context, selections, gain/mute edits, JSON document) shipped and demoed headlessly; no ARA SDK or plug-in exchange (licence-gated) | M11 |
| 3 | Drum Synth | Percussion instrument with more than 20 drum engines | partial: twenty-one engines shipped (own synthesis types/labels, unknown #9) with Decay/Tone/Volume/Engine — count reaches the catalog's 20+ but Live's engine identities/order are not verified from public material | M5 |
| 4 | Capture Automation | Turns recent control gestures into editable automation | shipped: with Capture Automation on (Settings), device-parameter drags and send-slider drags write automation points at the current transport position — successive tweaks during a pass become successive editable points, and captured `send:{i}` lanes render in the send stage | M9 |
| 5 | Contextual Browsing | Load devices and swap presets from the device chain and the mixer | shipped: Browser preset files (`<device>-preset.ablt`) load onto the selected track, swap the selected device in Device view, mixer device slots open the Device view, and Browser pack/tag filters cycle from the sidebar | M10 |
| 6 | Rack Macros | Up to 32 Macros per Rack | shipped: the model caps a track at 32 macros and the strip draws as many as fit | M9 |
| 7 | Mapping curves | Custom curve for each macro mapping | shipped: each mapping carries a curve exponent applied before the sweep (`macro.map ... [curve]`) | M9 |
| 8 | Macros as modulators | Macros can drive modulation targets | shipped: a modulation targeted at `macro:<index>` drives mapped parameters in the render | M9 |
| 9 | Macro buttons | Buttons for Macros | shipped: button macros snap to 0/1, draw filled when on, and expose a toggle in the accessibility tree | M9 |
| 10 | Macro order | Reorder Macros | shipped: `macro.move` reorders a track's macros and remaps its mappings | M9 |
| 11 | Round Robin | Cycle notes through chains | shipped: the `roundrobin` MIDI effect cycles successive notes through chains transposed by a per-chain interval; an Instrument Rack with Round Robin on cycles successive MIDI-clip and step-clip notes through its chain instruments in the render; an Audio Effect Rack with Round Robin on cycles successive time slices (RR Slice Beats at the host tempo) through its chain devices alone (RR Trigger=Notes segments at the track's MIDI and tempo-map-aware step-clip onsets, threaded into the rack processor; counting starts at the first onset like instrument RR rank) | M9 |
| 12 | Looplet | Layers and loops one sample with four playheads | shipped: four playheads loop the clip sample's Start-End region at the note pitch ratio with Spread detune (synth-voice fallback when the clip has no readable source) | M5 |
| 13 | Transient Shaper | Shapes attack and sustain separately | shipped: fast/slow envelope difference boosts onsets, Sustain scales the settled tail | M5 |
| 14 | Clipper | Tames peaks or drives into soft clip | shipped: tanh soft clip bounded by Threshold with Drive | M5 |
| 15 | Envelope Clips | Automate and modulate effects on return tracks | shipped: automation lanes on return tracks process the send bus in the render (clip-owned envelope clips remain a UI gap) | M9 |
| 16 | Multiband Rack | New Rack type that splits by band | shipped: three-band split (200 Hz / 2 kHz) with the chain run per band and recombined | M9 |
| 17 | Mid-Side Rack | New Rack type that splits mid and side | shipped: mid/side encode, chain per component as dual mono, decode | M9 |
| 18 | Device Slots | Shows each track's devices in the mixer | shipped: mixer strips list device names when Device Slots are on in Settings | M2 |
| 19 | Core Library updates | New Drum Racks, instrument presets, Audio Effect Racks, samples and MIDI clips | partial: `library-demo` generates an indexed demo library (105 files: synthesized two-kit drum samples, bass tone, drum/pad/arp/vinyl/riser loop renders and a sub drop; bass/chords/arp/drums/melody/progression/groove/pads plus swing/rush/layback groove-template MIDI clips; twenty-three device presets including two Audio Effect Racks, three 4-pad Drum Racks and three Instrument Racks; and twenty-seven demo Sets); a full shipped core library is pending | M10 |
| 20 | Softube Pack | Classic Dynamics & EQ Pack by Softube in Suite | gap: third-party content, no licence to ship | none |
| 21 | Link Arrangement Sync | Synchronizes arrangement playback positions over Link | gap | M13 |
| 22 | Tempo automation export | Exports tempo automation | shipped: tempo points (`set.tempo_point`) export as tempo meta events merged by tick; the offline render still plays at the single Set tempo | M8 |
| 23 | Signature export | Exports time signature changes | shipped: signature points (`set.signature_point`) export as signature meta events by tick | M8 |
| 24 | MIDI export timing | 480 ticks per quarter note, up from 96 | shipped: our SMF writer uses 480 PPQ | done |
| 25 | Send sliders | Sends use sliders in the mixer | shipped: send levels are slider bars with a thumb handle in Session mixer strips (the mixer surface), exposed as sliders in the accessibility tree; dragging previews the value live and commits one undoable command on drop | M2 |
| 26 | Mixer Configuration | Persistent menu for the mixer sections that are visible | shipped: Settings toggles mixer sections (sends, device slots, mixer, views) | M2 |
| 27 | Mixer resize | Smoother mixer resizing | shipped: mixer height scales 40–250% via Settings row or Ctrl+Alt+Arrow keys (project binding) | M2 |
| 28 | Unsolo | Unsolo button on the Main track | shipped: Unsolo button on the Main strip clears every solo | M2 |
| 29 | Phaser-Flanger | Updated interface | shipped: dedicated Phaser-Flanger panel in Device view — Rate/Depth needle knobs with value readouts plus Feedback/Dry-Wet slider bars with thumbs, all drag-editable (own layout; the exact Live 13 arrangement is not in our catalog) | M5 |
| 30 | Push Custom Layouts | Push 3 combines Session, note, XYZ and mixer controls on one page | gap | M13 |
| 31 | Push Step Sequencer | Step editing on Push 3 with Expressive Step Editing; Push 2 gets the layout without it | gap | M13 |
| 32 | Push Performance Mixer | Push 3 plays the mixer as an instrument | gap | M13 |
| 33 | Push Device Mode | Jog wheel navigation and 32 Rack Macros on Push 3; most on Push 2 without jog wheel | gap | M13 |

Rows 1 to 33 come from the four public pages above. No internals, class names or assets are
used. A row that only restates a Live 12 behavior is not a delta and stays out of this table.
