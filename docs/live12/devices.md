# Devices catalog — Live 12 Suite

**Source:** Ableton Live 12 Reference Manual, `https://www.ableton.com/en/live-manual/12/`,
chapters 29 “Live Audio Effect Reference”, 30 “Live MIDI Effect Reference”, 31 “Live Instrument
Reference”, and the Suite edition comparison page.
**Coverage:** stub. Names below are confirmed by the manual table of contents. Parameter lists are
filled per device in M5, one commit per device.
**Rule:** no Ableton preset, artwork or parameter mapping file is used. Panels are drawn from the
manual's description of each control.

## 1. Instruments (named in chapter 31)

| # | Device | Panel state | Parameter catalog | Tag |
|---|---|---|---|---|
| 1 | Analog | stub | §1c (manual §31.1) | documented |
| 2 | Collision | stub | §1i (manual §31.2) | documented |
| 3 | Drift | stub | §1d (manual §31.3) | documented |
| 4 | Drum Rack | stub | not started | documented |
| 5 | Electric | stub | §1j (manual §31.5) | documented |
| 6 | External Instrument | stub | not started | documented |
| 7 | Impulse | stub | §1k (manual §31.7) | documented |
| 8 | Instrument Rack | stub | not started | documented |
| 9 | Meld | v94: dual engines (every named osc type; Swarm variants share one engine type), per-engine filter bank (17 types incl. 32-mode Plate/Membrane resonator banks, modes 9–32 generated — see unknown #8; per-type Macro2: Q/feedback/damp/rate/threshold/tilt) + ADSR (Trigger/Loop/AD Loop modes, slope curves) + modulation envelopes (Initial/Peak/Final with Trigger/Loop/AD Loop modes and slopes; cross-engine and own-engine matrix targets) + LFO1 named waveforms (Wander/Alternate/Euclid/Pulsate) and serial FX slots (slew/lag → soft clip/fold/rectify) + refined osc macros (7-voice Swarm, Chip Tone/Rate sample-hold, endpoint-exact Basic Shapes morph (square Shape curve, quadratic-ease Tone pulse 5%..95%), true phase-reset Square Sync, normalized Sub, shaped-modulator wavefolding Fold Fm (effective-morph pulse, square Amount curve), true-feedback Squelch (square Amount + Feedback curves), quantized-ratio Harmonic/Simple Fm (square Harmonic/Simple Amount curves), stateful Tarp lag (square Tone grit curve), square-curve Extratone Env Amount, log Density + density-derived decay for Crackle, spacing-adaptive Rain overlap (log Rate + Tone sweeps), square-Spread Bubble envelopes (log Density sweep), overlapping Crackle/Rain/Bubble droplets, minimum-width Filtered Noise (square Width curve, reachable 100 Hz endpoint), log-swept crossfading pitched Noise-Loop grains (square Amount fade), bit-crushing Bitgrunge (log Freq sweep + fractional Mult blend + depth-derived sub pulses), quadratic-ease timer-quantized Chip Tone, square morph curve + morph-derived Sub pulse, normalized Noisy Shapes (effective-morph pulse, square Rough curve), square-Octaves/Rate/LFO-coupling span-matched Shepard's Pi, direction-fixed Bitgrunge subs, log pitch-morphing Square 5th (quadratic-ease endpoint-safe P Width), quantized-ratio Square Sync (multiplier-derived osc1 + ratio-derived osc2 duty), bipolar Dual detune, smoothed Noisy Shapes noise, LFO-tracked Swarm wobble (square Amount + spacing curves, quadratic spacing-coupled depth, square spacing-shaped voice weights, effective-morph Dual main/copy pulses) and Shepard bell (width from Octaves and LFO depth), square-curve crossfading Chord shapes + fractional Inversion) + 2 LFOs each (6 waveforms incl. random S&H) + matrix (Level/Detune/Cutoff/Morph destinations; LFO + mod-env + per-note Velocity/Pitch/Random sources), scale awareness (engine snap + resonator filter snap), stacked voices with spread and per-voice filters/envelopes/phase, Mono/Poly voice management (2–12 voices, oldest-voice steal, Mono Legato), key tracking, glide, drive + limiter | see §1b | documented |
| 10 | Operator | stub | §1e (manual §31.9) | documented |
| 11 | Sampler | stub | §1h (manual §31.10) | documented |
| 12 | Simpler | stub | §1g (manual §31.11, inferred) | documented |
| 13 | Tension | stub | §1l (manual §31.12) | documented |
| 14 | Wavetable | stub | §1f (manual §31.13) | documented |

The Suite count is 20 instruments on the edition comparison page; the manual's chapter 31 names 14
plus the CV tools. The gap is recorded as unknown #5 below.

## 1b. Meld catalog (manual §31.8, observer synthesis in own words)

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Two independent macro-oscillator engines (A and B) in one device; each engine has its own filter, envelopes, LFOs and modulation matrix; engines toggle independently, and disabling an engine disables its filter | §31.8.1–31.8.2 | documented |
| Pitch controls | Each engine has Octaves, Semitones and Cents controls; with Use Current Scale on, semitone indications become scale degrees | §31.8.2 | documented |
| Oscillator types | The manual counts 24 types per engine (its list names Basic Shapes, Dual Basic Shapes, Noisy Shapes, Square Sync, Square 5th, Sub, Swarm Sine/Triangle/Saw/Square, Harmonic Fm, Fold Fm, Squelch, Simple Fm, Chip, Shepard's Pi, Tarp, Extratone, Noise Loop, Filtered Noise, Bitgrunge, Crackle, Rain, Bubble, Chord); six are scale-aware (Dual Basic Shapes, the four Swarms, Chip) | §31.8.2–31.8.3 | documented |
| Oscillator macros | Each type has two macro knobs whose meanings change per type (e.g. Basic Shapes: Shape morphs sine/triangle/saw/square, Tone is pulse width; Harmonic Fm: Amount and Ratio; Chip: Tone and Rate) | §31.8.3 | documented |
| Envelopes | Per-engine amplitude and modulation envelopes with Attack/Decay/Sustain/Release, slope controls, and loop modes Trigger, Loop and AD Loop; the modulation envelope adds Initial/Peak/Final; Link Envelopes ties the engines | §31.8.4 | documented |
| LFOs | Two per engine; LFO 1 types include Basic Shapes, Ramp, Wander, Alternate, Euclid, Pulsate plus two serial FX slots; LFO 2 is classic (sine/triangle/saw up/down/rectangle/random S&H) | §31.8.5 | documented |
| Modulation matrix | Sources across the top (envelopes, LFOs, MIDI/MPE), targets down the side; MIDI tab sources are Velocity, Pitch and Random per-note, plus hardware Pitch Bend/Press/Modwheel and MPE Note Pitch Bend/Slide/Press | §31.8.6–31.8.7 | documented |
| Settings per engine | Osc Key Tracking (off = constant C3, or scale root in the C3 octave), Phase Reset with optional Phase Spread, Oscillator/Filter Scale Awareness, Glide with Porta and Glissando modes plus Glide Time | §31.8.8 | documented |
| Filters | One per engine, on/off independently, 17 types including SVF 12/24 dB with an L-B-H-N morph macro, MS2 low/high-pass with soft clipping, OSR band-pass, LP Crunch, LP Switched Res (Lofi macro), Filther, Eq Peak/Notch, six-stage Phaser, Redux resampler, Vowel formant morph, Comb + and Comb − (Feedback/Damp macros), Plate Resonator and Membrane Resonator (32 modes); Q and Drive are the common macros | §31.8.9 | documented |
| Mix/global | Per-engine Volume, Pan and Tone Filter (positive reduces lows, negative reduces highs); a per-voice limiter after the global Mixer Drive; Mono/Poly (2–12 voices) with Legato in Mono, Spread, Stacked Voices, Mixer Drive, Volume, Use Current Scale | §31.8.10–31.8.11 | documented |

Unknowns for Meld: exact per-type macro ranges and the other 18 oscillator
types' algorithms beyond their macro names are not in this catalog pass;
a clean-room v1 can only implement the types whose behaviour the manual
describes in enough detail (Basic Shapes morph, FM amount/ratio, Sub,
Swarm, Noise Loop, Chip), with the rest recorded as gaps in §2b.

## 1c. Analog parameter catalog (manual §31.1, observer synthesis in own words)

Captured 2026-12-13 with `craft-anything-cli` (`web_site_open` + `web_site_capture`, clean room:
visible text only) from `https://www.ableton.com/en/live-manual/12/live-instrument-reference/`.
Labels are the short on-screen names; descriptions are ours.

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | Two oscillators and a noise source feed two multi-mode filters, each followed by an amplifier; filters run in series or parallel; two LFOs; one envelope per filter and per amplifier | documented |
| Osc 1/2 | Osc 1, Osc 2 (switch) + level | on/off, level | Enables the oscillator; slider sets its output level | documented |
| Osc 1/2 | F1/F2 | balance | Splits the oscillator between Filter 1 and Filter 2; centre feeds both equally | documented |
| Osc 1/2 | Shape | sine, saw, rectangle, white noise | Waveform; modelled, not wavetable, so no aliasing | documented |
| Osc 1/2 | Width (+ LFO amount) | narrow..100% | Pulse width, rectangle only; 100% is a square; LFO amount enabled only with the LFO on | documented |
| Osc 1/2 | Octave, Semi, Detune | Detune ±300 cents in 1-cent steps | Coarse and fine tuning | documented |
| Osc 1/2 | Pitch Mod: LFO, Key | Key default 100% | LFO pitch depth; Key scales note tracking (100% equal temperament, 0% fixed pitch; C3 constant) | documented |
| Osc 1/2 | Pitch Env: Initial, Time | — | Starting pitch offset gliding to the note over Time | documented |
| Osc 1/2 | Sub/Sync Mode, Level, Ratio | Sub or Sync | Sub: octave-down square (sine for sine shape), off for noise; Sync: hard sync to an internal oscillator, Ratio 0% = no effect | documented |
| Noise | Noise (switch) + level, F1/F2, Color | — | White noise through its own 6 dB/oct low-pass; Color sets that cutoff | documented |
| Fil 1/2 | Fil 1, Fil 2 (switch), Type | LP/BP/notch/HP 2nd and 4th order, formant | Filter on/off and mode | documented |
| Fil 1/2 | Freq, Reso | — | Cutoff and resonance; in formant mode Reso morphs between vowels | documented |
| Fil 1 | To F2 | amount | Sends Filter 1 output into Filter 2 (serial) | documented |
| Fil 2 | Follow | on/off | Filter 2 cutoff tracks Filter 1 (and its modulation); Freq becomes an offset | documented |
| Fil 1/2 | Freq Mod, Res Mod: LFO, Key, Env | bipolar | Cutoff and resonance modulation depths | documented |
| Fil 1/2 | Drive | Off, Sym 1–3, Asym 1–3 | Output saturation, symmetric or asymmetric, higher number = more | documented |
| Amp 1/2 | Amp 1, Amp 2 (switch), Level, Pan | — | Amplifier on/off, level and stereo position | documented |
| Amp 1/2 | Pan Mod, Level Mod: LFO, Key, Env | bipolar | Modulation depths; key-to-level is neutral at C3 | documented |
| Envelopes (×4) | Attack, Decay, Sustain, Release | — | ADSR per filter and per amp | documented |
| Envelopes | Att < Vel, Env < Vel | — | Velocity shortens attack; velocity scales envelope depth | documented |
| Envelopes | S.Time | — | Sustain level decays while the key is held; lower = faster | documented |
| Envelopes | Slope | linear/exponential | Segment shape | documented |
| Envelopes | Legato, Free | on/off | Legato continues the held note's envelope; Free skips sustain (trigger mode) | documented |
| Envelopes | Loop | Off, AD-R, ADR-R, ADS-R | Repeat attack+decay, or attack+decay+release, while held; ADS-R replays attack and release on key up | documented |
| LFO 1/2 | LFO 1, LFO 2 (switch), Rate, Hz/sync toggle | — | LFO on/off and speed, free or tempo-synced | documented |
| LFO 1/2 | Wave | sine, triangle, rectangle, stepped noise, smooth noise | Waveform | documented |
| LFO 1/2 | Width | — | Triangle skews to saw, rectangle to pulses; 50% symmetric; off for sine/noise | documented |
| LFO 1/2 | Delay, Attack, Retrig, Offset | — | Start delay, fade-in, phase restart per note, phase offset | documented |
| Global | Volume | — | Overall instrument level | documented |
| Global | Vib, amount, Rate, Delay, Attack, Error, Amt < MW | — | Vibrato LFO wired to both oscillators' pitch; Error randomises per voice; mod wheel scales amount | documented |
| Global | Uni, Detune, Voices, Delay | Voices 2 or 4 | Unison stack with detune and per-voice onset lag | documented |
| Global | Gli, Time, Legato, Mode | Const or Prop | Glide on/off and time; Prop scales time with interval | documented |
| Global | Quick Routing | 4 presets | Parallel, split, both-to-Filter-1, serial | documented |
| Global | Octave, Semi, Detune, PB Range, Stretch, Error | Detune ±50 cents | Instrument tuning, pitch-bend range, stretch tuning (±), random tuning error | documented |
| Global | Voices, Priority | Priority High, Low, Last | Polyphony and voice-steal order | documented |
| MPE | Pressure ×2, Slide ×2 (destination + amount), Note PB | — | Two pressure and two slide routings; per-note bend range in semitones | documented |

## 1d. Drift parameter catalog (manual §31.3, observer synthesis in own words)

Read 2026-12-13 from the public manual page (chapter 31) through a fetch agent, paraphrased;
labels only are as shown on screen.

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | Two oscillators plus noise into a switchable low-pass (two characters) and a high-pass; Envelope 1 drives level, Envelope 2 modulates and can cycle; one LFO; three-slot mod matrix; per-voice random drift | documented |
| Osc 1 | Osc 1 (wave), Oct, Shape | Sine, Triangle, Shark Tooth, Saturated, Saw, Pulse, Rectangle | Waveform, octave, harmonic morph of the shape | documented |
| Osc 1 | Shape mod source + amount | Env 1, Env 2/Cyc, LFO, Key, Velocity, Modwheel, Pressure, Slide; ±100% | Modulates Shape | documented |
| Osc 2 | Osc 2 (wave), Oct, Detune | Sine, Triangle, Saturated, Saw, Rectangle | Second oscillator, octave and semitone offset | documented |
| Pitch Mod | two sources + amounts | sources as above; ±100% | Pitch modulation of both oscillators | documented |
| Mixer | Osc 1, Osc 2, Noise gain + on switches + filter-bypass arrows, R | — | Per-source level, enable, through-filter or bypass; R restarts phase per note | documented |
| Filter | Freq, Type, Key, Res, HP | Type I 12 dB, Type II 24 dB; Key 0..1 | Low-pass cutoff, character, key tracking, resonance; high-pass cutoff | documented |
| Filter | two cutoff mod sources + amounts | ±100% | Cutoff modulation | documented |
| Envelopes | Env 1 and Env 2 Attack, Decay, Sustain, Release | — | Env 1 shapes level; Env 2 is a mod source | documented |
| Envelopes | Env 2 cycling switch, Tilt, Hold, Rate (Rate/Ratio/Time/Sync) | — | Turns Env 2 into a repeating shape with movable midpoint and peak hold | documented |
| LFO | Wave, Rate (Rate/Ratio/Time/Sync), R, Amount, mod source + amount | Sine, Triangle, Saw Up, Saw Down, Square, Sample & Hold, Wander, Linear Env, Exponential Env | LFO shape, speed, retrigger, depth, and its own modulation | documented |
| Mod matrix | 3 × (source, destination, amount) | destinations: Osc 1 Gain/Shape, Osc 2 Gain/Detune, Noise Gain, LP Freq/Res, HP Freq, LFO Rate, Cyc Env Rate, Main Volume; ±100% | Free modulation slots | documented |
| Global | Mode + Thickness/Spread/Strength, Voices | Poly, Mono, Stereo, Unison; up to 32 | Voice architecture and polyphony | documented |
| Global | Drift, Legato, Glide, Volume, Vel > Vol, Transpose, Note PB, PB Range | Transpose ±48 st | Random per-voice detune, mono legato and glide, level, velocity to level, tuning, bend | documented |

## 1e. Operator parameter catalog (manual §31.9, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | Four oscillators A–D in one of 11 fixed modulation algorithms, a filter with waveshaper, an LFO, a pitch envelope, one envelope per oscillator plus filter/LFO/pitch envelopes | documented |
| Global | Time, Tone, Volume, Algorithm, Voices, R, Interpolation, Antialias | 11 algorithms; up to 32 voices | Envelope time scale, brightness, level, routing, polyphony and quality | documented |
| Global | Time < Key, PB Range, Pan, Pan < Key, Pan < Random | — | Key-scaled envelope speed, bend, per-note pan spreads | documented |
| Global | MIDI routing (Velocity, Key, Aftertouch, Pitch Bend, Mod Wheel → 2 destinations each) | many destinations (osc volumes, crossfades, feedback, filter, LFO, pitch env, volume, pan, tone, time) | Source-to-parameter routing with amounts | documented |
| Oscillators A–D | On, Coarse, Fine, Fixed, Freq, Multi, Level | Coarse integer ratio; Fine fractional | Ratio or fixed frequency and output level | documented |
| Oscillators A–D | Wave | Sine, 4/8-bit sines, Saw D, Square D, harmonic-limited Saw/Square, Triangle, looped and white noise, User | Waveform, User draws 16/32/64 partials | documented |
| Oscillators A–D | Feedback, Phase, R, Repeat | — | Self-modulation, start phase, phase reset, partial repetition | documented |
| Oscillators A–D | Osc < Vel, Q, Time < Vel, Level < Vel, Level < Key | — | Velocity/key scaling of pitch, envelope time and level | documented |
| Envelopes | Attack, Decay, Release, Initial, Peak, Sustain, End, Loop, Repeat, Time, Time < Vel, A/D/R Slope | Loop: Loop, Beat, Sync, Trigger | Multi-level envelope with looping and segment curves | documented |
| Pitch | Pitch Env on + Amount, Spread, Transpose, G + Time, destinations A–D/LFO | Amount ±100% | Pitch envelope, two-voice spread, glide | documented |
| Filter | On, Type, Circuit, Freq, Res, Freq < Vel, Freq < Key, Envelope, Flt. Drive, Morph | LP, HP, BP, Notch, Morph; Clean, OSR, MS2, SMP, PRD | Filter with key/velocity/envelope cutoff modulation | documented |
| Filter | Shaper, Shp. Drive, Dry/Wet | — | Post-filter waveshaper | documented |
| LFO | On, Waveform, Range, R, Rate, Amount, destinations A–D/FIL, Rate < Key, Amt < Vel | Range Low (50 s–30 Hz), Hi (8 Hz–12 kHz), Sync | LFO to oscillators and cutoff | documented |

## 1f. Wavetable parameter catalog (manual §31.13, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | Two wavetable oscillators each with an effect, a sub oscillator, two filters with routing, three envelopes, two LFOs, a mod matrix and unison | documented |
| Osc 1/2 | On, Gain, Pan, Semi, Detune, wavetable choosers, Raw, Wave Position | — | Level, pan, tuning, table choice, position in the table | documented |
| Osc effect | FM (Amt, Tune), Classic (PW, Sync), Modern (Warp, Fold) | — | Per-oscillator FM, pulse/sync, warp/fold | documented |
| Sub | Sub, Gain, Tone, Octave | −1 or −2 octaves | Sub oscillator from sine to brighter | documented |
| Filters 1/2 | Type, Slope, Circuit, Freq, Res, Drive, Morph | LP, HP, BP, Notch, Morph; 12/24 dB; Clean, OSR, MS2, SMP, PRD | Two filters | documented |
| Filters | Routing | Serial, Parallel, Split | How oscillators feed the filters | documented |
| Matrix | Time, Amount, per-cell amounts | — | Global modulation time and depth scaling, routing grid | documented |
| Envelopes (Amp, Env 2, Env 3) | Attack, Decay, Sustain, Release, slopes, Initial/Peak/Final (Env 2/3), Loop mode | None, Trigger, Loop | Multi-segment envelopes | documented |
| LFO 1/2 | Waveform, Shape, Sync, Rate, Amount, Offset, Attack, Retrigger | Sine, Saw, Triangle, Square, Random | LFOs | documented |
| MIDI | Velocity, Note, Random, Pitch Bend, Aftertouch, Mod Wheel | — | Per-note sources in the matrix | documented |
| Global | Transpose, Volume, Poly/Mono, Poly Voices, Glide, Unison mode, Voices, Amount | Unison: None, Classic, Shimmer, Noise, Phase Sync, Position Spread, Random Note | Voicing and unison stacking | documented |

## 1g. Simpler parameter catalog (manual §31.11, observer synthesis in own words)

Read from a fetch-agent summary of the page, not a verbatim read: rows are tagged `inferred`
until re-read.

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Mode | Classic, One-Shot, Slicing | Classic default | How the one sample is played | inferred |
| Classic | Start, Length, Loop (amount + switch), Snap, Fade, Gain, Voices, Retrig | — | Region, held-note looping with crossfade, pre-filter gain, polyphony, same-note cut | inferred |
| One-Shot | Trigger, Gate, Fade In, Fade Out | — | Monophonic; plays to the end or fades out on release | inferred |
| Slicing | Slice By, Sensitivity, Division, Regions, Playback | Transient, Beat, Region, Manual; up to 64 slices; Mono, Poly, Thru | Splits the sample over notes | inferred |
| Warp | Warp, Warp as, ÷2, ×2 | — | Follows the Set tempo | inferred |
| Filter | Type, Slope, Circuit, Frequency, Resonance, Drive, Morph, Vel/Key/Env amounts | LP, HP, BP, Notch, Morph; 12/24 dB | Filter with modulation | inferred |
| Envelopes | Attack, Decay, Sustain, Release, Loop Mode | Loop, Trigger, Beat, Sync | Amp, filter and pitch envelopes | inferred |
| LFO | Waveform, Rate, Attack, R, Offset, Key, Volume/Pitch/Pan/Filter depth | Sine, Square, Triangle, Saw down, Saw up, Random; 0.01–30 Hz | LFO | inferred |
| Global | Pan, Random > Pan, Spread, Volume, Velocity > Volume, Transpose, Detune, Glide/Time | Transpose ±48 st; Detune ±50 ct | Output, tuning, glide | inferred |

## 1h. Sampler parameter catalog (manual §31.10, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | Multisampler: each sample is a layer with key, velocity and sample-select zones; global amp/filter envelopes, filter with shaper, aux envelope, three LFOs, MIDI routing | documented |
| Zone | Auto, Lin/Pow, RR, Round Robin Mode, Reset Interval, Key/Vel/Sel zones | RR: Forward, Backward, Other, Random; Vel 1–127; Sel 0–127 | Which layer plays a note, with fades and round robin | documented |
| Sample | Reverse, Snap, Root Key, Detune, Volume, Pan, Sample Start/End | Detune ±50 ct; Volume to +24 dB | Per-layer playback region and tuning | documented |
| Sample | Sustain Mode, Link, Loop Start/End, Release Mode, Release Loop, Crossfade, Interpol, RAM | Sustain: Off, Loop, Back-and-forth; Release: Off, Release, Release Loop, Back-and-forth Release Loop | Looping during sustain and release | documented |
| Pitch/Osc | Mod oscillator Type, Volume, Vol < Vel, FM/AM, Fixed, Freq, Multi, Coarse, Fine | Coarse 0.125–48; Fine 0–1000 | Modulation oscillator for FM or AM | documented |
| Pitch/Osc | Pitch Env Amount, Spread, Transp, Detune, Zn Shft, Glide, Time | — | Tuning, two-voice spread, zone shift, glide | documented |
| Filter/Global | Type, Slope, Circuit, Frequency, Resonance, Drive, Morph, F. Env + Amount | LP, HP, BP, Notch, Morph; 12/24 dB | Filter with envelope | documented |
| Filter/Global | Shaper Type + Amount | Soft, Hard, Sine, 4bit | Waveshaper | documented |
| Filter/Global | Volume envelope (A, D, S, R, Loop, Time, Repeat), Pan, Pan < Rnd, Time, Time < Key, Voices, R | Voices up to 32 | Amp envelope, pan, envelope time scale, polyphony | documented |
| Modulation | Aux envelope A/B destinations, LFO 1–3 Type, Rate, Freq, Beats, Attack, Retrigger, Offset | LFO: Sine, Square, Triangle, Saw down, Saw up, S&H; 0.01–30 Hz | Modulation sources | documented |
| MIDI | Key, Velocity, Release Velocity, Aftertouch, Mod Wheel, Foot Controller, Pitch Bend → two destinations each; PB range | 0–24 st | Controller routing | inferred |

## 1i. Collision parameter catalog (manual §31.2, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | Mallet, Noise, Resonator 1/2 | — | Two excitors feed two stereo resonators; Structure sets how the resonators connect; no sound with both excitors or both resonators off | documented |
| Mallet | Mallet, Volume, Stiffness, Noise, Color | on/off; ranges not stated | Strike level, hardness (harder = shorter, brighter impact), impact-noise amount, noise colour (higher drops lows) | documented |
| Noise | Noise, filter type, Freq, Res, Volume, Env Amt, A/D/S/R | LP, HP, BP, LP+HP | Filtered white noise with its own filter envelope | documented |
| Resonator | Resonance Type | Beam, Marimba, String, Membrane, Plate, Pipe, Tube | Physical object modelled; Marimba is a Beam with marimba partial tuning | documented |
| Resonator | Quality, Decay, Material / Radius, Ratio, Brightness, Inharm, Opening, Hit, Rnd, Note Off, Pos. L/R | Eco–High; Opening and Note Off in %; others not stated | Partial count, damping, frequency-dependent damping (low = lows ring, high = highs ring), size ratio (Membrane/Plate), high-partial level, partial stretch, pipe opening, strike point, its randomness, how much key-up mutes, listening points | documented |
| Tuning | Tune, Fine, Key, Pitch Env, Time | semitones; Fine ±50 ct; Key 100% = equal temperament | Coarse/fine pitch, key tracking, start-pitch glide | documented |
| Mixer | Gain, Pan, Bleed | not stated | Resonator level, position, dry excitor mixed in | documented |
| LFO | LFO 1/2, wave, Offs., Retrigger, two destinations, Rate, Amount | sine, square, triangle, saw up, saw down, two noise types | Modulation sources | documented |
| MIDI/MPE | Pitch Bend, Mod Wheel, Pressure, Slide; Key, Vel | two destinations each | Controller routing | documented |
| Global | Voices, Retrig., Structure, Volume | Structure "1 > 2" or "1 + 2" | Polyphony, same-note voice reuse, serial or parallel resonators, output | documented |

## 1j. Electric parameter catalog (manual §31.5, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | Hammer → Fork (Tine, Tone) → Pickup; Damper on release | — | Hammer strikes a tine bar coupled to a tuned tone bar; a magnetic pickup reads the fork; key-up applies a damper | documented |
| Hammer | Stiffness, Force, Noise (Pitch, Decay, Key) | not stated | Brightness of strike, impact strength, impact noise colour, length and key scaling | documented |
| Fork | Tine Color, Tine Decay, Tone (Decay), Release | not stated | Partial balance of the tine, held decay, tone-bar resonance, decay after key-up | documented |
| Pickup | Symmetry, Distance, Type R / W, Input, Output | Symmetry 50% = centred and brightest | Pickup height, distance (closer = more drive), electro-dynamic or electro-static, drive into pickup, level | documented |
| Damper | Tone, Level, Att/Rel | Att/Rel -100..100 | Damper hardness, noise amount, at attack, release or both | documented |
| Global | Volume, Voices, Semi, Detune, Stretch, Pitch Bend, Note PB | Detune ±50 ct; Stretch 0% = equal temperament | Output, polyphony, tuning, stretch tuning, bend ranges | documented |

## 1k. Impulse parameter catalog (manual §31.7, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Slots | eight sample slots | slot 1 on C3, then the white and black keys up to C4 | Drum sampler; changes apply at the next note | documented |
| Slots | Link (slot 8) | on/off | Slots 7 and 8 cut each other (open/closed hat) | documented |
| Sample | Start, Transp, Stretch | Start 0–100 ms; Transp ±48 st; Stretch -100..100% (modes A, B) | Playback start, per-slot pitch, time stretch | documented |
| Filter | type, Frequency, Resonance | types not listed | Per-slot filter | documented |
| Saturator | Saturator, Drive | on/off | Per-slot saturation | documented |
| Envelope | Decay, Trigger / Gate | Decay up to 10 s | Trigger decays from note-on; Gate holds until key-up then decays | documented |
| Output | Pan, Volume | not stated | Per-slot position and level (velocity and random modulation) | documented |
| Global | Volume, Transp, Time | not stated | Output, transpose all slots, scale all stretch and decay times | documented |

## 1l. Tension parameter catalog (manual §31.12, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | Exciter → String (Damper, Termination) → Pickup → Filter → Body | — | Physical string model; each section but String switches off | documented |
| Exciter | Exciter Type | Bow, Hammer, Hammer (bouncing), Plectrum | Sustained friction, single strike, bouncing strike, pluck | documented |
| Exciter | Force, Friction, Mass, Stiffness, Protrusion, Velocity, Position, Fix. Pos, Damping | Position 0% = termination, 50% = middle | Per-type contact controls and contact point | documented |
| Damper | Damper, Mass, Stiffness, Velocity, Gated, Position, Damping | on/off | Mutes the string, gated on key-up or always on | documented |
| String | Decay, Ratio, Inharm, Damping, Key | not stated | Decay time, release-vs-onset decay, partial stretch, high-partial loss, key scaling | documented |
| Vibrato | Vibrato, Delay, Attack, Rate, Amount, Mod, Error | not stated | Pitch LFO with fade-in and randomness | documented |
| Termination | Finger Mass, Finger Stiff, Fret Stiff | not stated | Fret/finger model | documented |
| Pickup | Position | 0% = termination | Where the string is read | documented |
| Body | Body Type, Body Size, Decay, Str/Body, Low Cut, High Cut, Volume | Size XS–XL | Instrument body resonance and dry/body balance | inferred |
| Filter | type, Freq, Res, envelope (ADSR), LFO | LP/BP/notch/HP 2nd or 4th order, formant | Filter between string and body | inferred |
| Keyboard | Octave, Semi, Detune, Voices, Stretch, Error, Priority; Portamento; Unison 2/4 | Detune ±50 ct | Tuning, polyphony, glide, stacked voices | inferred |

## 2. Audio effects (named in chapter 29)

| Device | Notes | Tag |
|---|---|---|
| Amp | guitar amplifier model | documented |
| Auto Filter | filter with LFO | documented |
| Auto Pan | panning modulation | documented |
| Auto Shift | real-time pitch tracking/correction to a scale or MIDI notes, pitch/formant shifting, vibrato and LFO (§29.4) | documented |
| Beat Repeat | buffer repeat | documented |
| Cabinet | speaker cabinet | documented |
| Channel EQ | Live 12 EQ | documented |
| Chorus-Ensemble | chorus | documented |
| Compressor | dynamics | documented |
| Corpus | resonator | documented |
| Delay | delay | documented |
| Drum Buss | drum bus processor | documented |
| Dynamic Tube | tube saturation | documented |
| Echo | delay with character | documented |
| EQ Eight | 8-band EQ | documented |
| EQ Three | 3-band DJ EQ | documented |
| Erosion | noise and ring modulation | documented |
| External Audio Effect | outboard send/return | documented |
| Filter Delay | three-band delay | documented |
| Flanger | flanger | documented |
| Frequency Shifter | frequency shifting | documented |
| Gate | noise gate | documented |
| Glue Compressor | bus compressor | documented |
| Grain Delay | granular delay | documented |
| Hybrid Reverb | convolution and algorithmic reverb | documented |
| Limiter | peak limiter | documented |
| Looper | loop recorder | documented |
| Multiband Dynamics | multiband compressor | documented |
| Overdrive | distortion | documented |
| Pedal | pedal distortion | documented |
| Phaser-Flanger | modulation | documented |
| Pitch Hack | pitch-shifting delay | documented |
| Redux | bit and sample reduction | documented |
| Resonators | tuned resonators | documented |
| Roar | saturation/coloration with up to three shaper/filter stages, seven routing modes (Single/Serial/Parallel/Multi Band/Mid Side/Feedback/Delay), twelve shaper curves, nine filter types, feedback and built-in compression (§29.33) | documented |
| Reverb | reverb | documented |
| Saturator | saturation | documented |
| Shifter | pitch and frequency shifter | documented |
| Spectral Blur | spectral smear | documented |
| Spectral Resonator | spectral resonator | documented |
| Spectral Time | spectral freeze (manual/onset/sync retrigger, crossfade/envelope fades) plus spectral delay (per-frequency Tilt/Spray/Mask, Shift per repeat) (§29.37) | documented |
| Spectrum | analyser | documented |
| Tuner | tuner | documented |
| Utility | gain, pan, mono, DC, phase | documented |
| Vinyl Distortion | vinyl simulation | documented |
| Vocoder | vocoder | documented |

The Suite count is 58 audio effects on the edition comparison page. Names above are the ones the
manual chapter names; the rest are Live 12 additions to be added per device in M5.

## 2b. Implemented devices (M5 and after)

| # | Device | DSP | Panel |
|---|---|---|---|
| 1 | Audio Effect Rack | runs its chain, then Volume | chain cells |
| 2 | Utility | channel mode, phase L/R, DC blocker, mid/side width, Mono, Bass Mono below Bass Freq, gain, balance, mute (§2l) | Channel, Stereo, Level sections |
| 3 | EQ Eight | eight bands with On, Type (low cut 48/12, low shelf, peak, notch, high shelf, high cut 12/48), Freq, Gain, Q; Adaptive Q, Scale, Output (§2g) | Bands 1-4, Bands 5-8, Global |
| 4 | Compressor | Peak/RMS/Expand detector, soft knee, Lin/Log envelope, auto release, 0/1/10 ms look-ahead, auto makeup, Dry/Wet (§2e) | Dynamics, Timing, Detection, Output |
| 5 | Glue Compressor | fixed knee that hardens with ratio, Range floor, auto release, soft clip near -0.5 dB, Dry/Wet (§2h) | Dynamics, Timing, Output |
| 6 | Limiter | look-ahead (1.5/3/6 ms) gain limiter, Maximize, auto or set release, Standard/Soft Clip/True Peak ceilings, L/R or M/S, Link (§2i) | Level, Timing, Mode |
| 7 | Saturator | eight curves (Analog Clip … Waveshaper with six controls), Color pre-filters, Bass Shaper Base, output soft/hard clip, Dry/Wet (§2k) | Shaper, Color, Waveshaper, Output |
| 8 | Auto Filter | ten filter types, 6–48 dB slopes, four circuit flavours, drive, envelope follower, eight-shape stereo LFO, clip, Dry/Wet (§2c) | Filter, Drive, Envelope, LFO, Global |
| 9 | Delay | per-channel time or sixteenth sync with offsets, Link, Freeze, Ping Pong, band-pass in the loop, LFO on time and filter, Repitch/Fade/Jump smoothing (§2f) | Time, Feedback, Filter, LFO, Global |
| 10 | Chorus-Ensemble | Chorus (1–2 taps), Ensemble (3 taps) and Vibrato (sine–triangle shape, stereo offset) modes, feedback with invert, high-pass, width, warmth, output (§2d) | Mode, Modulation, Chorus, Feedback, Global |
| 11 | Reverb | input filters, spun early reflections, diffusion all-passes, eight-line feedback network with shelf damping and chorus, predelay, size, decay, freeze/flat/cut, stereo, density, reflect/diffuse levels (§2j) | Input, Early, Diffusion, Global, Output |
| 12 | Drum Rack | decaying hit per note | Chain Volume |
| 13 | Simpler | sine voice with Start, End, Volume | 3 bars |
| 14 | Gate | envelope follower gate, Threshold/Attack/Release | 3 bars |
| 15 | Auto Pan | LFO pan sweep, Rate/Amount | 2 bars |
| 16 | EQ Three | low/mid/high split at 200 Hz and 2 kHz, three gains | 3 bars |
| 17 | Drum Buss | tanh drive with Crunch mix and Trim | 3 bars |
| 18 | Redux | bit reduction plus sample-and-hold downsampling | 3 bars |
| 19 | Flanger | modulated delay 2-7 ms with feedback | 4 bars |
| 20 | Erosion | deterministic noise blend, Frequency/Amount | 2 bars |
| 21 | Phaser-Flanger | three cascaded allpass stages, LFO coefficient | 4 bars |

| 22 | Transient Shaper | fast/slow envelope difference boosts onsets; Sustain scales the tail | 2 bars |
| 23 | Clipper | tanh soft clip bounded by Threshold, with Drive | 2 bars |
| 24 | Drum Synth | twenty-one engines (pitch-drop chirp, noise burst, square blip, click, sub sine, FM bell, hat, triangle body, saw buzz, clap bursts, sine ping, paired-square cowbell, shaker, rimshot, long sub, snare body, metallic FM, granular spray, vinyl crackle, sweep noise, echo tom — own labels, see unknown #9), Decay/Tone/Volume/Engine | instrument |
| 25 | Looplet | up to four detuned playheads of one voice, Spread/Volume | instrument |
| 26 | Patcher | our own serial node-chain host (the Max-for-Live equivalent) between Input/Output gains | chain cells |
| 27 | Multiband Rack | three-band split (200 Hz / 2 kHz), chain per band, recombined | chain cells |
| 28 | Mid-Side Rack | mid/side encode, chain per component as dual mono, decode | chain cells |
| 29 | Operator | FM voice: carrier modulated at Mod Ratio with Mod Index | instrument |
| 30 | Wavetable | harmonic morph sine-to-saw by Position | instrument |
| 31 | Analog | sine/saw/square oscillator with Detune | instrument |
| 32 | Amp | tanh drive, then bass/treble split with flat mid | 3 bars |
| 33 | Overdrive | asymmetric soft clip into a Tone low-pass, blended by Mix | 3 bars |
| 34 | Corpus | feedback comb resonator tuned by Frequency, Decay feedback | 2 bars |
| 35 | Sampler | Start/End window with a Loop Start that repeats to the note end | instrument |
| 36 | Beat Repeat | freeze-frame stutter: each Interval chunk repeats the previous output chunk | 2 bars |
| 37 | Echo | cross-fed ping-pong taps (Time and Time*3/4) with feedback | 3 bars |
| 38 | Cabinet | speaker rolloff: resonant low-pass at Frequency with Resonance peak | 2 bars |
| 39 | Channel EQ | three-band gain split at 200 Hz / 2 kHz (same split as EQ Three) | 3 bars |
| 40 | Frequency Shifter | ring modulation by a Frequency carrier, blended by Mix | 2 bars |
| 41 | Tuner | meter device (passthrough audio; pitch display pending) | Reference bar |
| 42 | Looper | records Length seconds, then loops it back mixed over the dry signal | 2 bars |
| 43 | Vinyl Distortion | wear low-pass, hiss and deterministic crackle pops by Amount | 2 bars |
| 44 | Dynamic Tube | asymmetric biased tanh tube curve by Drive/Tube | 2 bars |
| 45 | Filter Delay | three-band feedback delays with per-band times (snapshot v1) | 5 bars |
| 46 | Multiband Dynamics | per-band peak compression over the 200 Hz / 2 kHz split (snapshot v1) | 3 bars |
| 47 | Pitch Hack | delay read time sawtooths with Depth, bending pitch | 3 bars |
| 48 | Tension | Karplus-Strong plucked string, Position sets feedback decay | instrument |
| 49 | Collision | brighter Karplus-Strong struck beam (shorter default ring) | instrument |
| 50 | Electric | tine voice: fixed fundamental with inharmonic partials decaying at different rates | instrument |
| 51 | Drift | saw through a low-pass with a sub-octave sine | instrument |
| 52 | External Instrument | MIDI channel + return gain routing device (no local sound) | 2 bars |
| 53 | Instrument Rack | chain host for instruments; playback descends to the first instrument in the chain, or cycles successive MIDI notes through chain instruments when Round Robin is on | chain cells |
| 54 | Grain Delay | overlap-add grains at Pitch with deterministic Spray offsets | 4 bars |
| 55 | Hybrid Reverb | generated-noise convolution (capped taps) blended with the algorithmic tail | 3 bars |
| 56 | Vocoder | four-band ring modulation by internal carriers (no sidechain in this engine) | 2 bars |
| 57 | Shifter | dual-tap crossfading delay harmonizer by Pitch semitones | 3 bars |
| 58 | Pedal | cubic soft clip into a Tone low-pass with Level trim | 3 bars |
| 59 | Resonators | bank of four feedback combs at f/2f/3f/4f (snapshot v1) | 3 bars |
| 60 | Spectral Blur | three bands delayed by increasing Blur amounts (smear v1) | 2 bars |
| 61 | Spectral Resonator | feedback comb tuned to Frequency transposed by Pitch | 4 bars |
| 62 | Spectrum | analyser meter (passthrough audio) | Tilt bar |
| 63 | External Audio Effect | outboard-loop staging gains (transparent headlessly) | 2 bars |
| 64 | Impulse | one-shot slice voice over Start..Start+Length, like Simpler | instrument |
| 65 | Meld | dual macro-oscillator engines (22 implementations covering every type named in §31.8.3, Swarm variants sharing one engine type), per-engine filters (one-pole LP, SVF L-B-H-N morph, MS2 LP/HP soft-clip, 6-stage Phaser, Comb+/-, EQ Peak/Notch, OSR BP, LP Crunch, LP Switched Res, Filther, Redux resampling, Vowel formant morph, Plate/Membrane modal banks) with Morph + Drive macros, ADSR envelopes with release tails + sine LFOs (level/detune) + cross-engine matrix + link envelopes, key tracking (0% = C3 drone), portamento glide, drive + limiter | instrument |
| 66 | Auto Shift | zero-crossing pitch estimate corrected to the nearest major-scale tone (Quantizer) or to MIDI notes from a source track (Mono latest-note / Poly highest-note, Note Latch, Attack/Release smoothing), dual-tap pitch/formant shifting, vibrato | 14 bars |
| 67 | Roar | tone shelf into two shaper stages (12 curves) with all seven routings (Single/Serial/Parallel/Multi Band/Mid Side/Feedback/Delay), Blend, per-stage Amount, Bias, Feedback, optional color compensation, plus modulation section: two LFOs (sine/triangle/square/ramp up/down) and an envelope follower driving Amount and Bias, plus per-stage filter types (9 RBJ biquads, our v1 mapping — see unknown #7) and a built-in compressor (threshold/ratio/attack/release/makeup, off by default), with tempo-synced LFO rates (1 bar–1/32, dotted/triplet) and LFO Morph/Smooth shaping | 41 bars |
| 68 | Spectral Time | freezer loop (0.5 s capture, smoothed blend; Manual/Onset envelope/Sync-period retrigger) feeding 3/6/12-band delays (Resolution) with Tilt, Spray, Mask-gated wet taps and per-repeat Shift ring modulation | 13 bars |

Also fixed in this pass: Utility Width now applies a mid/side stage (0% is mono),
EQ Eight runs one peaking biquad per band instead of a broadband tilt, and
Auto Filter is a resonant biquad low-pass whose Resonance sets Q.

## 2c. Auto Filter parameter catalog (manual §29.2, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Filter | Filter Type, Freq, Res, Morph, Slope | Low-pass, High-pass, Band-pass, Notch, Morph, DJ, Comb, Resampling, Notch + LP, Vowel; slopes 12/24 dB (Morph 6/12/24/48) | Response type, cutoff, resonance peak, type reshaping; DJ swaps Freq for a bipolar Control, Vowel swaps Freq/Res for Pitch/Formant | documented |
| Drive | Drive, Circuit | SVF, DFM, MS2, PRD; Drive 0% = clean | Input gain before the filter and the analogue-style circuit model (circuits only for LP/HP/BP/Notch/Morph) | documented |
| Envelope | Attack, Release, Hold, S&H, Envelope (amount) | amount is bipolar | Follower of the input level that moves the cutoff | documented |
| LFO | Amt, Rate, Wave, Morph/Smooth, Phase/Spin, Offset, Steps/S&H | Sine, Triangle, Saw, Square, Ramp Up, Ramp Down, Wander, S&H | Periodic cutoff modulation with stereo phase or rate spread | documented |
| Global | Clip, Output, Dry/Wet | not stated | Output soft clip, level and blend | documented |
| Sidechain | External, Source, Tap point, Mix, SC Gain, Listen, SC Filter (Type, Freq, Q, Gain) | Pre FX, Post FX, Post Mixer | Lets another track drive the envelope follower | documented |

## 2d. Chorus-Ensemble parameter catalog (manual §29.8, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Mode | Chorus, Ensemble, Vibrato | three buttons | Two modulated taps, three-tap ensemble, or pitch vibrato without dry signal | documented |
| Modulation | Rate, Amount, Shape, Offset | Shape 0% sine..100% triangle; Offset 180° = opposite | Speed and depth of the delay-time sweep; Shape and Offset only in Vibrato | documented |
| Chorus | Delay Time, Taps | Auto or fixed; one or two taps | Base delay of the taps in Chorus mode | documented |
| Feedback | Feedback, Invert | not stated | Signal fed back into the delay lines, optionally phase-inverted (off in Vibrato) | documented |
| Global | High-Pass, Width, Warmth, Output, Dry/Wet | High-Pass 20 Hz..2 kHz; Width 0..200% | Keeps lows unmodulated, stereo spread, mild colour, level and blend | documented |

## 2e. Compressor parameter catalog (manual §29.9, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Dynamics | Threshold, Ratio, Knee | Ratio 1 = no compression; Knee 0 dB = hard | Level where gain reduction starts, its strength and the width of the transition | documented |
| Timing | Attack, Release, Auto Release, Lookahead | Lookahead 0, 1 or 10 ms | How fast reduction engages and recovers | documented |
| Detection | Peak, RMS, Expand; Lin/Log | three modes | Level detector type (Expand turns it into an upward expander) and envelope curve | documented |
| Output | Out, Makeup, Dry/Wet | Dry/Wet 0% = bypass | Output level, automatic level compensation, parallel blend | documented |
| Sidechain | Sidechain, Source, Gain, Dry/Wet, EQ (type, Freq, Q), Listen | not stated | External or filtered trigger | documented |

## 2f. Delay parameter catalog (manual §29.11, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Time | Sync/Time, beat buttons, Time, Offset, Link | Time 1 ms..5 s; beat buttons in sixteenths | Per-channel delay time, free or tempo-synced, with swing offset; Link ties L and R | documented |
| Feedback | Feedback, Freeze, Ping Pong | not stated | Repeats, endless buffer loop, alternating sides | documented |
| Filter | Filter, Freq, Width | band-pass | Band-pass inside the feedback path | documented |
| LFO | Delay, Filter, Rate, Wave, Morph | Sine, Triangle, Ramp Up, Ramp Down, Square, S&H, Wander | Modulates the delay time and filter frequency | documented |
| Global | Smoothing, Dry/Wet | Repitch (default), Fade, Jump | How time changes are heard; blend | documented |

## 2g. EQ Eight parameter catalog (manual §29.15, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Bands | On, Type, Freq, Gain, Q (per band, eight bands) | Low cut 48/12, Low shelf, Peak, Notch, High shelf, High cut 12/48 | Each band shapes one region; cuts and notch have no Gain | documented |
| Mode | Stereo, L/R, M/S, Edit | three modes | Process both channels alike, or each side/mid separately | documented |
| Global | Adaptive Q, Scale, Gain, Analyze, Audition, Oversampling | not stated | Q follows gain, scales every band gain, output level, spectrum display | documented |

## 2h. Glue Compressor parameter catalog (manual §29.21, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Dynamics | Threshold, Ratio, Range | Range 0 dB = no compression | Start level, strength (knee hardens with ratio), deepest reduction allowed | documented |
| Timing | Attack, Release | Attack in ms; Release in s or A (Auto) | Bus-compressor style timing | documented |
| Output | Makeup, Soft clip, Dry/Wet | Soft clip caps near -0.5 dB | Level, fixed output clipper, blend | documented |
| Sidechain | Sidechain, Source, Gain, Dry/Wet, EQ, Listen | not stated | External or filtered trigger | documented |

## 2i. Limiter parameter catalog (manual §29.24, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Level | Input Gain, Ceiling, Maximize | Maximize turns Ceiling into Threshold and Gain into Output | Gain before limiting and the output peak bound | documented |
| Timing | Release, Auto, Lookahead | Lookahead 1.5, 3 or 6 ms | Recovery speed; look-ahead adds latency | documented |
| Mode | Ceiling Mode, Routing, Link | Standard, Soft Clip, True Peak; L/R, M/S; Link 0..100% | Ceiling behaviour, channel pair, shared gain reduction | documented |

## 2j. Reverb parameter catalog (manual §29.32, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Input | Lo Cut, Hi Cut (on, frequency, width) | each switchable | Filters the signal before the room | documented |
| Early | Spin (on, Amount, Rate), Shape | not stated | Modulated first reflections and how they blend into the tail | documented |
| Diffusion | High shelf, Low shelf, Diffusion, Scale, Chorus (Amount, Rate) | shelves switchable | Frequency-dependent decay, density and coarseness of the tail | documented |
| Global | Predelay, Size, Decay, Smooth, Freeze, Flat, Cut, Stereo, Density | Smooth None/Slow/Fast; Stereo up to 120° | Room size and 60 dB decay time, infinite hold, width and CPU quality | documented |
| Output | Reflect, Diffuse, Dry/Wet | not stated | Levels of early and late parts, blend | documented |

## 2k. Saturator parameter catalog (manual §29.34, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Shaper | Drive, Type, Base | Analog Clip, Soft Sine, Bass Shaper, Medium Curve, Hard Curve, Sinoid Fold, Digital Clip, Waveshaper; Base 0..-50 dB (Bass Shaper) | Input gain into the chosen transfer curve | documented |
| Color | Color, Amt Lo, Amt Hi, Frequency, Width | Amt bipolar | Pre-shaper tilt filters that change what saturates | documented |
| Waveshaper | Drive, Curve, Depth, Linear, Damp, Period | percent | Parametric curve, only with the Waveshaper type | documented |
| Output | Output, Soft Clip, Dry/Wet | clip off/soft/hard | Level after the curve, optional output clip, blend | documented |

## 2l. Utility parameter catalog (manual §29.40, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Channel | Phase L, Phase R, Channel Mode, Mute, DC | Left, Right (Stereo, Swap `inferred`) | Polarity flips, which input channel is used, silence, DC filter | documented |
| Stereo | Width (or Mid/Side), Mono, Bass Mono, Bass Freq | Width 0% mono, above 100% wider; Bass Freq 50..500 Hz | Image width, full mono, mono below a frequency | documented |
| Level | Gain, Balance | Gain -inf..+35 dB | Level and left/right balance | documented |

## 2m. Auto Pan parameter catalog (manual §29.3, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Mode | Panning, Tremolo | two toggles | Move the signal across the field, or its level up and down | documented |
| LFO | Waveform, Amount, Rate (Freq/Time), time mode, Shape, Invert | Sine, Triangle, Shark Tooth, Saw Up, Saw Down, Square, Random, Wander, S&H; modes Rate, Time (100 ms–200 s), Synced, Dotted, Triplet, 16th | Modulation shape, depth and speed | documented |
| Stereo | Phase or Spin, Phase Offset | Phase up to 180° | Left/right offset or rate spread; start point in synced modes | documented |
| Tremolo | Harmonic, Vintage | Harmonic splits at 600 Hz | Alternate low and high bands; non-linear level curve | documented |
| Dynamics | Attack Time, Dynamic Frequency Modulation | not stated | Fade-in of the modulation after a transient; input level bends the rate | documented |

## 2n. Beat Repeat parameter catalog (manual §29.5, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Trigger | Interval, Offset, Chance, Gate, Repeat | Interval 1/32–4 bars; Chance 0–100%; Gate in sixteenths | When a capture starts, how likely, how long repeats last; Repeat forces it | documented |
| Grid | Grid, No Triplets, Variation, Variation mode | Trigger, 1/4, 1/8, 1/16, Auto | Slice size and its random variation | documented |
| Pitch | Pitch, Pitch Decay | not stated | Lower repeats by resampling, dropping further each repeat | documented |
| Filter | Filter, Freq, Width | band-pass | Band of the repeats that passes | documented |
| Mix | Mix mode, Volume, Decay | Mix, Insert, Gate | Keep, mute while repeating, or only repeats | documented |

## 2o. Channel EQ parameter catalog (manual §29.7, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Filter | HP 80 Hz | on/off | Fixed high-pass at 80 Hz | documented |
| Bands | Low, Mid, Mid Freq, High | Low ±15 dB shelf at 100 Hz; Mid ±12 dB, 120 Hz–7.5 kHz; High up to +15 dB, cuts move a low-pass 20 kHz–8 kHz | Three-band tone shaping | documented |
| Output | Output | not stated | Level after EQ | documented |

## 2p. Drum Buss parameter catalog (manual §29.12, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Input | Trim, Comp | Comp on/off | Lower the input; a fixed drum compressor | documented |
| Distortion | Type, Drive | Soft, Medium, Hard | Waveshaping, limiting, or clipping with a bass lift | documented |
| Shaping | Crunch, Damp, Transients | Transients bipolar | Mid-high grit, post low-pass, attack against sustain above 100 Hz | documented |
| Low End | Boom, Freq, Force To Note, Decay, Audition | not stated | Resonant low boost tuned to Freq | documented |
| Output | Dry/Wet, Output Gain | not stated | Blend and level | documented |

## 2q. Echo parameter catalog (manual §29.14, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Delay | Channel Mode, Left, Right, Sync, Sync Mode, Offset, Link | Stereo, Ping Pong, Mid/Side; Notes, Triplet, Dotted, 16th | Two delay lines, free or synced | documented |
| Feedback | Input, D, Feedback, Ø | not stated | Input level and drive, repeats, inverted repeats | documented |
| Filter | Filter, HP, HP Res, LP, LP Res | not stated | High- and low-pass in the loop | documented |
| Modulation | Rate/Freq, Waveform, Phase, Mod Delay, x4, Mod Filter, Env Mix | sine, triangle, saw up, saw down, square, noise | LFO or envelope on time and filter | documented |
| Character | Gate, Ducking, Noise, Wobble, Repitch | not stated | Input gate, wet ducking, noise and tape wobble, pitch on time change | documented |
| Global | Reverb, Reverb Location, Decay, Stereo, Output, Dry/Wet | pre, post, in feedback | Built-in reverb, width, level, blend | documented |

## 2r. EQ Three parameter catalog (manual §29.16, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Bands | Low, Mid, High, band on/off | -inf to +6 dB | Level of each band, or kill it | documented |
| Crossover | FreqLo, FreqHi, Slope | 24 or 48 dB | Split points and steepness | documented |

## 2s. Erosion parameter catalog (manual §29.17, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Modulation | Frequency, Amount, Noise Blend | Blend 0% sine..100% noise | Degrades by modulating a short delay | documented |
| Noise | Filter Width | not stated | Bandwidth of the noise | documented |
| Output | Stereo Width | 0..100% | Mono to stereo modulation | documented |

## 2t. Gate parameter catalog (manual §29.20, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Threshold | Threshold, Return, Flip, Lookahead | Lookahead 0, 1, 10 ms | Open level, hysteresis, inverted gating | documented |
| Envelope | Attack, Hold, Release, Floor | Floor -inf..0 dB | Open speed, minimum open time, close speed, closed level | documented |
| Sidechain | Sidechain, Gain, Dry/Wet, EQ, Listen | not stated | External or filtered trigger | documented |

## 2u. Multiband Dynamics parameter catalog (manual §29.26, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Bands | High/Low on, crossovers, per-band Input, Output, Solo | three bands | Split into up to three bands with their own levels | documented |
| Dynamics | per-band Below/Above Threshold and Ratio, Attack, Release, Soft Knee | Below: upward compression or expansion; Above: compression | Upward and downward processing per band | documented |
| Global | RMS/Peak, Output, Time, Amount | Amount 0% = no processing | Detector, level, timing and depth scaling | documented |
| Sidechain | Sidechain, Gain, Dry/Wet, Listen | not stated | External trigger | documented |

## 2v. Overdrive parameter catalog (manual §29.27, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Filter | Frequency, Width | band-pass | Band that is driven | documented |
| Drive | Drive, Tone, Dynamics | not stated | Distortion amount, brightness, how much compression it brings | documented |
| Output | Dry/Wet | not stated | Blend | documented |

## 2w. Phaser-Flanger parameter catalog (manual §29.29, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Mode | Phaser, Flanger, Doubler; Notches, Center, Spread, Blend, Time | three modes | All-pass notches, or a short modulated delay | documented |
| LFO | Freq/Rate, Sync, Waveform, Phase/Spin, Duty Cycle, LFO2 Mix, LFO2 Rate | Sine, Triangle, Saw Up, Saw Down, Rectangle, Random, Random S&H, Triangle Analog, Triangle 8, Triangle 16; Duty ±100% | Two LFOs move the notches or delay | documented |
| Envelope | Env Fol, Amount, Attack, Release | Amount bipolar | Input level moves the modulation | documented |
| Global | Amount, Feedback, Ø, Safe Bass, Warmth, Output, Dry/Wet | Safe Bass 5 Hz–3 kHz | Depth, resonance, low-end bypass, colour, level, blend | documented |

## 2x. Redux parameter catalog (manual §29.30, observer synthesis in own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Downsampling | Rate, Jitter, Pre, Post, Octave | not stated | Lower sample rate with clock noise and optional filters | documented |
| Bit Reduction | Bits, Shape, DC Shift | not stated | Fewer bits, curved quantizer, offset before quantizing | documented |
| Output | Dry/Wet | not stated | Blend | documented |

## 3. MIDI effects (chapter 30)

| Device | Tag |
|---|---|
| Arpeggiator | documented |
| Chord | documented |
| Delay | documented |
| Note Length | documented |
| Pitch | documented |
| Random | documented |
| Scale | documented |
| Velocity | documented |

The Suite count is 14 MIDI effects. The manual names 8; the difference is Max for Live MIDI effects
and Live 12 MIDI tools, counted separately on the edition page.

## 4. Racks and modulators

| Device | Tag |
|---|---|
| Audio Effect Rack | documented |
| Instrument Rack | documented |
| Drum Rack | documented |
| MIDI Effect Rack | documented |
| LFO (Max for Live) | documented |
| Envelope Follower | documented |
| Shaper | documented |
| Align Delay | documented |


### 4b. Drum Rack (manual chapter "Instrument, Drum and Effect Racks", own words)

| Section | Control (label) | Range or choices | Behaviour | Tag |
|---|---|---|---|---|
| Architecture | — | — | An instrument rack whose chains each answer one MIDI note; up to six return chains | documented |
| Pad View | Pad grid | 128 notes, 16 shown at a time | One pad per note; empty pads show their note; a pad with several chains shows "Multi" | documented |
| Pad View | First pad note | not stated | Our default puts the first pad on C1 (MIDI 36), see unknown 10 | inferred |
| Chain list | Activator, Solo, Hot-Swap, Volume, Pan | — | Per-chain mixer and state | documented |
| Chain list | Receive, Play, Choke | Receive: a note or All Notes; Choke: 16 groups | Note in, note sent on to the chain's devices, mutually-silencing groups | documented |
| Chain list | Preview, Send sliders | — | Audition a chain; post-fader sends to return chains | documented |
| Returns | Return chains, Audio To | up to 6 | Effect chains fed by sends, routed to the rack output or Set returns | documented |

## 5. Unknowns

5. The exact Suite instrument list (20) is not enumerated on one manual page. Resolve from the
   edition comparison page in M1 follow-up, one row per instrument.
6. Exact panel pixel sizes per device are not published; each device's panel is `inferred` in M5.
10. The manual does not state which MIDI note the first Drum Rack pad plays. We use C1 (MIDI 36)
    as the first pad, recorded `inferred`.
