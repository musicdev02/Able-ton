# Clip View catalog — Live 12

**Source:** Ableton Live 12 Reference Manual chapter 8 “Clip View”,
`https://www.ableton.com/en/live-manual/12/clip-view/`, plus §42.10–42.12 for keys.
**Coverage:** documented for panel names and controls; pixel sizes `inferred`.

## 1. Layout

| Region | Detail | Evidence | Tag |
|---|---|---|---|
| Title bar | clip name, colour, save default preset (audio only) | §8.1.1 | documented |
| Clip panels (left column) | Main, Extended, Audio Utilities, Pitch and Time Utilities | §8.1.2 | documented |
| Editor (right) | Sample Editor or MIDI Note Editor, with Envelopes and MPE tabs | §8.1.3, §42.10 | documented |
| Transform panel | MIDI transformation tools | §8.6 | documented |
| Generate panel | MIDI generative tools | §8.6 | documented |

## 2. Main Clip Properties panel

| Control | Behaviour (our words) | Evidence | Tag |
|---|---|---|---|
| Start marker | start of the played region | §8.2.1 | documented |
| End marker | end of the played region | §8.2.1 | documented |
| Loop toggle | loops the region between the loop markers | §8.2.1 | documented |
| Loop start / Loop length | numeric loop region | §8.2.1 | documented |
| Clip Time Signature | signature for the clip | §8.2.2 | documented |
| Clip Groove chooser | groove from the Groove Pool | §8.2.3 | documented |
| Commit button | writes groove values into the clip | §8.2.3 | documented |
| Clip Scale | root note and scale name | §8.2.4 | documented |

## 3. Extended Clip Properties panel

| Control | Behaviour (our words) | Evidence | Tag |
|---|---|---|---|
| Launch Mode | trigger, gate, toggle, repeat | §8.3.1 | documented |
| Launch Quantization | when the clip starts | §8.3.1 | documented |
| Follow Action | what plays next | §8.3.1 | documented |
| Velocity | note velocity affects clip volume | §8.3.1 | documented |
| Legato | keeps the playback position when switching clips | §16.3 | documented |
| Bank / Program | MIDI bank and program change | §8.3.2 | documented |

## 4. Audio Utilities panel

| Control | Behaviour (our words) | Evidence | Tag |
|---|---|---|---|
| Warp toggle | plays the sample in sync with the Set tempo | §8.4.1 | documented |
| Warp Mode chooser | Beats, Tones, Texture, Re-Pitch, Complex, Complex Pro | §9.3 | documented |
| Reverse | reverses the sample | §8.4.2 | documented |
| Destructive editing | crop and edit the sample | §8.4.3 | documented |
| Clip Fade | short fades at clip edges | §8.4.4 | documented |
| RAM Mode | loads the sample into memory | §8.4.5 | documented |
| Hi-Q | high-quality interpolation | §8.4.6 | documented |
| Gain | clip gain in dB | §8.4.7 | documented |
| Pitch | semitones and cents | §8.4.7 | documented |

## 5. Pitch and Time Utilities (MIDI)

| Control | Behaviour (our words) | Evidence | Tag |
|---|---|---|---|
| Transpose | moves notes by semitones or scale degrees | §8.5.1 | documented |
| Stretch | changes note duration | §8.5.2 | documented |
| ×2 / /2 | doubles or halves durations | §8.5.2 | documented |

## 6. Editor tabs and keys

| Tab | Content | Key | Evidence | Tag |
|---|---|---|---|---|
| Sample / Notes | waveform or notes | `Alt` `Shift` `1` | §42.10 | documented |
| Envelopes | clip envelopes | `Alt` `Shift` `2` | §42.10 | documented |
| MPE | per-note expressions | `Alt` `Shift` `3` | §42.10 | documented |
| Next tab | cycles tabs | `Ctrl` `Tab` | §42.10 | documented |
| Full-size clip view | enlarges the editor | `Ctrl` `Alt` `E` | §42.12 | documented |

## 7. Open points

1. Exact panel width of the left column.
2. Whether the Clip View and Device View are stacked by default in Live 12.
