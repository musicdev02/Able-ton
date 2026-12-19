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
| 1 | Analog | v2: one oscillator (Wave sine/saw/rectangle, Detune, Volume) plus Pulse Width (100% square), Sub Level (sine or square one octave down), 12 dB low-pass Filter Freq/Reso (bypassed at 18 kHz), Osc 2 (Level, Shape sine/saw/rectangle/noise, Semi ±24, Detune ±300 ct) and white Noise Level; Filter 2 (Type off/LP/HP/BP/notch, Freq, Reso) in series or parallel (Filter Routing); Noise Color (6 dB/oct), Sync Ratio (Osc 1 restarts per hidden cycle); Filter 1 Type low-pass/high-pass/band-pass/notch/formant (vowels A E I O U by Reso, textbook formant frequencies), F1/F2 Balance in parallel; 4th-order slopes, per-source balance and Drive and filter types, amps, envelopes, LFOs, vibrato/unison/glide are gaps; amp envelope Attack/Decay/Sustain/Release (linear, shared with Sampler) with Env Loop (Attack+Decay repeat while held); one LFO to amp level and filter cutoff (Rate 0.01-30 Hz, Amount, LFO to Filter ±4 oct), LFO to Pitch vibrato up to 100 cents (flat first); filter envelope F.Env Attack/Decay/Amount (±8 oct; Analog's filter must be below 18 kHz to engage) | §1e (facts; most ranges not stated) | documented |
| 2 | Collision | v2: one modal resonator (six partials) struck by a mallet — Type Beam/Marimba/String/Membrane/Plate/Pipe/Tube (our textbook ratio tables), Decay, Material, Inharm, Stiffness, Hit (Position), Tune, Fine ±50 ct, Volume; two-value Sets keep the v1 pluck; Noise exciter, second resonator and Structure, Brightness/Opening/Radius/listening points, LFOs, MIDI/MPE are gaps | §1g (facts; most ranges not stated) | documented |
| 3 | Drift | v2: Osc 1 with seven waves (Sine, Triangle, Shark Tooth, Saturated, Saw, Pulse, Rectangle as our own shapes), fixed sine sub, white Noise, one-pole low-pass Cutoff, Drift (per-note ±25 ct and ±3 st cutoff), Transpose ±48 st, Volume; Osc 2 choice, resonance/Type II/HP, envelopes, LFO, Mod slots and voice modes are gaps; amp envelope Attack/Decay/Sustain/Release (linear, shared with Sampler) with Env Loop (Attack+Decay repeat while held); one LFO to amp level and pitch (Rate 0.01-30 Hz, Amount, LFO to Pitch up to 100 cents) | §1f (facts; most ranges not stated) | documented |
| 4 | Drum Rack | partial | partial | documented |
| 5 | Electric | v2: additive tine model plus hammer Stiffness (overtone level), Tine Decay, pickup Symmetry (even harmonics), Semi, Detune ±50 ct, Volume; one-value Sets ring on as before; fork Color/tone bar, noise, damper, R/W pickup types are gaps | §1h (facts; most ranges not stated) | documented |
| 6 | External Instrument | v1: MIDI To Track N plays this track's notes through track N's instrument and returns its audio at Return Gain; MIDI To 0 (hardware port) is silent offline because no device is present; real MIDI ports, Audio From inputs and Hardware Latency are gaps | §1m | documented |
| 7 | Impulse | v2: one slot playing the loaded sample like Simpler over Start..Start+Length, Volume; eight slots, transpose/stretch, filter, saturator, decay modes, slot link are gaps | §1j (facts; most ranges not stated) | documented |
| 8 | Instrument Rack | partial: parallel chains, key/velocity zones, Round Robin | racks.md Instrument Rack rows | documented |
| 9 | Meld | v94: dual engines (every named osc type; Swarm variants share one engine type), per-engine filter bank (17 types incl. 32-mode Plate/Membrane resonator banks, modes 9–32 generated — see unknown #8; per-type Macro2: Q/feedback/damp/rate/threshold/tilt) + ADSR (Trigger/Loop/AD Loop modes, slope curves) + modulation envelopes (Initial/Peak/Final with Trigger/Loop/AD Loop modes and slopes; cross-engine and own-engine matrix targets) + LFO1 named waveforms (Wander/Alternate/Euclid/Pulsate) and serial FX slots (slew/lag → soft clip/fold/rectify) + refined osc macros (7-voice Swarm, Chip Tone/Rate sample-hold, endpoint-exact Basic Shapes morph (square Shape curve, quadratic-ease Tone pulse 5%..95%), true phase-reset Square Sync, normalized Sub, shaped-modulator wavefolding Fold Fm (effective-morph pulse, square Amount curve), true-feedback Squelch (square Amount + Feedback curves), quantized-ratio Harmonic/Simple Fm (square Harmonic/Simple Amount curves), stateful Tarp lag (square Tone grit curve), square-curve Extratone Env Amount, log Density + density-derived decay for Crackle, spacing-adaptive Rain overlap (log Rate + Tone sweeps), square-Spread Bubble envelopes (log Density sweep), overlapping Crackle/Rain/Bubble droplets, minimum-width Filtered Noise (square Width curve, reachable 100 Hz endpoint), log-swept crossfading pitched Noise-Loop grains (square Amount fade), bit-crushing Bitgrunge (log Freq sweep + fractional Mult blend + depth-derived sub pulses), quadratic-ease timer-quantized Chip Tone, square morph curve + morph-derived Sub pulse, normalized Noisy Shapes (effective-morph pulse, square Rough curve), square-Octaves/Rate/LFO-coupling span-matched Shepard's Pi, direction-fixed Bitgrunge subs, log pitch-morphing Square 5th (quadratic-ease endpoint-safe P Width), quantized-ratio Square Sync (multiplier-derived osc1 + ratio-derived osc2 duty), bipolar Dual detune, smoothed Noisy Shapes noise, LFO-tracked Swarm wobble (square Amount + spacing curves, quadratic spacing-coupled depth, square spacing-shaped voice weights, effective-morph Dual main/copy pulses) and Shepard bell (width from Octaves and LFO depth), square-curve crossfading Chord shapes + fractional Inversion) + 2 LFOs each (6 waveforms incl. random S&H) + matrix (Level/Detune/Cutoff/Morph destinations; LFO + mod-env + per-note Velocity/Pitch/Random sources), scale awareness (engine snap + resonator filter snap), stacked voices with spread and per-voice filters/envelopes/phase, Mono/Poly voice management (2–12 voices, oldest-voice steal, Mono Legato), key tracking, glide, drive + limiter | see §1b | documented |
| 10 | Operator | v3: 4 oscillators A-D (B by Mod Ratio/Index, C and D by Ratio/Level) in five project Algorithms (unknown #11), Feedback, Transpose, Tone, carrier Wave sine/saw/square/triangle; per-oscillator envelopes for B, C, D (Attack, Decay, Sustain, Release; envelope loop modes and slopes are gaps), fixed frequency, filter are gaps; amp envelope Attack/Decay/Sustain/Release (linear, shared with Sampler) with Env Loop modes Off/Loop (Attack+Decay repeat while held)/Beat (restart every Env Repeat beats)/Sync (on the song beat grid)/Trigger (loops through note-off) (restart from zero, not from the current level) and Env Loop Time (Loop/Trigger fall linearly from Sustain to zero before the next Attack); one LFO to amp level and pitch (Rate 0.01-30 Hz, Amount, LFO to Pitch up to 100 cents) | §1c (facts; most ranges not stated) | documented |
| 11 | Sampler | v2: plays its loaded sample (`device.sample`) pitched from Root Key (default C3) plus Detune ±50 ct over Start..End, Reverse, Sustain Mode none/loop (default)/back-and-forth past End to Loop Start, Volume, Filter (off/low-pass/high-pass/band-pass/notch, Freq, Res, 12 or 24 dB; one clean circuit), volume envelope Attack/Decay/Sustain/Release (linear) with Env Loop modes Off/Loop (Attack+Decay repeat while held)/Beat (restart every Env Repeat beats)/Sync (on the song beat grid)/Trigger (loops through note-off) (restart from zero, not from the current level) and Env Loop Time (Loop/Trigger fall linearly from Sustain to zero before the next Attack); key zones (`sampler.zone track low high root path`: each zone plays its own sample from its own Root Key; overlapping zones layer); velocity zones (`sampler.zone_vel track zone low high`); without a sample the v1 sine window; the panel lists zones (click edits velocity); Sample Select zones (`sampler.zone_select`, Sample Selector param; a playing sound is not switched since selection happens per note); key zone fades (`sampler.zone_fade`, velocity scaling with Fade Mode Lin or Pow; velocity and Sample Select fades with `sampler.zone_fade track zone below above vel|sel`, all fades multiply before the curve), zone Round Robin Forward/Backward/Random (each note, in time order, plays one of the zones holding it; Other and the reset interval are gaps), Loop End and Release Mode stay-in-loop/release/release loop/back-and-forth with Release Loop (at note-off the read leaves the sustain loop forward and plays on to End, then loops Release Loop..End), constant-power loop Crossfade (% of the loop, from audio before Loop Start; linear option is a gap), Link, Pitch/Osc, Morph filter and other circuits, Drive, envelope slopes, pitch envelope, a second LFO and the MIDI tab are gaps; one LFO to amp level and filter cutoff (Rate 0.01-30 Hz, Amount, LFO to Filter ±4 oct), LFO to Pitch vibrato up to 100 cents (flat first); filter envelope F.Env Attack/Decay/Amount (±8 oct; Analog's filter must be below 18 kHz to engage) | §1l (facts; most ranges not stated) | documented |
| 12 | Simpler | v2: plays its loaded sample (`device.sample`, Browser audio onto a MIDI track) pitched from C3 with linear interpolation, Start/End as fractions of the sample, Volume; without a sample it plays the v1 sine. Modes, loop, warp, filter, envelopes, LFO, global are gaps | §1k (facts; most ranges not stated) | documented |
| 13 | Tension | v2: Karplus-Strong string with Exciter Bow/Hammer/Hammer (bouncing)/Plectrum (our own excitation shapes), Damping (loop low-pass), Semi, Position (decay), Volume; two-value Sets keep the plectrum; damper, termination, vibrato, pickup, body, filter, unison are gaps | §1i (facts; most ranges not stated) | documented |
| 14 | Wavetable | v2: one harmonic-morph oscillator (Position, Volume) plus Transpose, Sub Gain and Sub Octave (1–2 down), Classic unison (1–8 voices, ±50 ct at full Amount); second oscillator, oscillator effects, filters and routing, envelopes, LFOs, matrix and other unison modes are gaps; amp envelope Attack/Decay/Sustain/Release (linear, shared with Sampler) with Env Loop (Attack+Decay repeat while held); one LFO to amp level and pitch (Rate 0.01-30 Hz, Amount, LFO to Pitch up to 100 cents) | §1d (facts; most ranges not stated) | documented |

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

## 1c. Operator catalog (manual §32.9, observer synthesis in own words)

Read 2026-12-18 from the Live 12 instrument reference, verbatim slices covering all of §32.9 (the
page now numbers the instrument chapter 32; rows above cite 31). Numeric ranges and defaults are
not given in the text for most controls; those are recorded as `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Four oscillators A–D usable as carriers or FM modulators, one LFO, one filter with a shaper, a pitch envelope and a global section; seven envelopes in total (one per oscillator, filter, pitch, LFO) | §32.9 | documented |
| Algorithms | Eleven fixed routings of the four oscillators; the topologies are drawn, not described in text | §32.9 | documented (topology `not stated`) |
| Oscillator controls | Osc On, Coarse (whole-number ratio), Fine (fractional ratio), Fixed with Freq (Hz) and Multi, Level, Wave, Feedback (only on an oscillator no other oscillator modulates), Phase (one cycle across its range), Retrigger, Repeat, Osc < Vel, Q, 16/32/64 partial switches; level follows velocity and key (key centred on C3) | §32.9 | documented (ranges `not stated`; Fixed reaches 0.1 Hz) |
| Waveforms | Sine, sawtooth, square, triangle, noise, Sine 4 Bit, Sine 8 Bit, Saw D, Square D, Noise Looped, Noise White, User; numbered variants set the resynthesis harmonic count; User partials over 16/32/64 | §32.9 | documented |
| Envelopes | Attack/Decay/Release rates, Initial/Peak/Sustain levels, End level on LFO/filter/pitch envelopes; loop modes Off, Loop, Beat, Sync, Trigger; Repeat, loop Time, Time < Vel; filter and pitch envelopes add attack/decay/release slopes; oscillator release falls to silence | §32.9 | documented (ranges `not stated`) |
| Envelope loop modes | Loop: after Decay a held note's envelope starts again. Beat: restarts every Repeat of beat time while held. Sync: as Beat, quantized to song time. Trigger: note-off is ignored. Repeat is the Beat/Sync interval; it climbs back to Peak at the Attack rate. Loop Time sets how long the return from Sustain to Initial takes. Ranges `not stated` | §32.9.10.7 | documented |
| LFO | On, waveform (classic shapes plus sample-and-hold and noise), Range Low (50 s period to 30 Hz) or Hi (8 Hz to 12 kHz) or Sync, Retrigger, Rate, Amount, Rate < Key, Amount < Vel, destination A (oscillators, filter) and B with amount | §32.9 | documented |
| Filter | Types low-pass, high-pass, band-pass, notch, Morph; circuits Clean and OSR for all, MS2/SMP/PRD for low/high-pass; 12 or 24 dB slopes; Freq, Res, Freq < Vel, Freq < Key (100% doubles per octave around C3), Freq < Envelope (100% about nine octaves), Drive on non-Clean circuits, Morph, Shaper with drive and Dry/Wet (0% bypasses it); Play By Key sets 466 Hz and 100% key tracking | §32.9 | documented (Freq/Res ranges `not stated`) |
| Pitch | Pitch envelope with amount from -100% (inverted) to 100%, destinations A–D, LFO and B; Spread (two detuned voices panned apart, costly); Transpose; polyphonic Glide with Glide Time | §32.9 | documented (ranges `not stated`) |
| Global | Time (scales every envelope rate), Tone (brightness vs aliasing), Volume, Algorithm, Voices (up to 32; 1 is legato; oldest note is stolen), Retrigger, Interpolation, Antialias (on for new patches), Time < Key, PB Range, Pan with Pan < Key and Pan < Random; per-note pitch bend on by default | §32.9 | documented |
| Modulation routing | Velocity, Key, Aftertouch, Pitch Bend and Mod Wheel each drive two destinations with amounts; targets include oscillator volumes and crossfades, feedback, FM drive, filter frequency/resonance/morph/drive, shaper drive, LFO rate/amount, pitch envelope amount, volume, pan, tone, time | §32.9 | documented |

## 1d. Wavetable catalog (manual §32.13, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference (§32.13.1–32.13.9). Ranges the text omits are
recorded as `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Two wavetable oscillators plus a sub oscillator, two filters, and a modulation area (Matrix, Mod Sources and MIDI tabs) | §32.13 | documented |
| Oscillator controls | On switch, Gain, Pan, Semi and Detune (relative to global Transpose), category and table choosers, Wave Position (slider or drag on a linear or polar display), user import of WAV/AIFF with a Raw switch | §32.13.2 | documented (category names and ranges `not stated`) |
| Oscillator effects | One of three modes, each with two controls kept across mode changes: FM (Amt; Tune, where ±50% is one octave up/down and ±100% two, inharmonic between), Classic (PW; Sync via a hidden phase-resetting oscillator), Modern (Warp, like pulse width; Fold, wavefolding) | §32.13.2 | documented |
| Sub oscillator | On switch, Gain, Tone (0% is a pure sine, higher adds harmonics), Octave switch for one or two octaves down; follows note and Transpose | §32.13.3 | documented |
| Filters | Two; types low-pass, high-pass, band-pass, notch, Morph (LP→BP→HP→notch→LP); 12 or 24 dB slopes; circuits Clean and OSR for all types, MS2/SMP/PRD for low/high-pass; Frequency, Resonance, Drive (non-Clean LP/HP/BP), Morph | §32.13.4 | documented (ranges `not stated`) |
| Filter routing | Serial (all oscillators into Filter 1, then Filter 2; sub to both), Parallel (Osc 1 → Filter 1, Osc 2 → Filter 2; sub to both), Split (as Parallel with the sub halved between filters; a switched-off filter passes its oscillator) | §32.13.4 | documented |
| Envelopes | Amp, Env 2, Env 3; Attack/Decay/Sustain/Release with attack/decay/release slopes (0 is linear); Env 2/3 add Initial, Peak, Final; loop modes None, Trigger, Loop | §32.13.6 | documented |
| LFOs | Two; shapes Sine, Saw, Triangle, Square, Random with a Shape control; Sync (Hz or beat divisions), Rate, Amount, Offset (start phase), Attack (fade-in), Retrigger | §32.13.6.1 | documented (ranges `not stated`) |
| Modulation | Matrix of sources (envelopes, LFOs) against targets; additive and multiplicative targets (multiplicative neutral 1, floor 0); global Time and Amount scalers; MIDI sources Velocity, Note (centred on C3, 100% on filter tracks the note), Pitch Bend, Aftertouch, Mod Wheel, Random per note | §32.13.5, §32.13.7 | documented |
| Global and unison | Transpose (semitones), Volume, Poly/Mono, Poly Voices, Glide (Mono only); Unison none or Classic, Shimmer, Noise, Phase Sync, Position Spread, Random Note, with Voices and Amount | §32.13.8 | documented (ranges `not stated`) |
| Hi-Quality | Context-menu toggle; off computes modulation every 32 samples with lighter filters; new instances default to off | §32.13.9 | documented |

## 1e. Analog catalog (manual §32.1, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference (§32.1, read in full). Ranges the text omits
are recorded as `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Two oscillators and a noise generator, each sent to two multi-mode filters through an F1/F2 balance; each filter feeds an amplifier; filters in series or parallel; two LFOs; an envelope per filter and per amp; global and MPE sections | §32.1 | documented |
| Oscillators | On switch and Level; Shape sine, sawtooth, rectangular, white noise; Pulse Width on rectangular (100% is square, low values thin), LFO-modulatable; Octave, Semi, Detune (cent steps, up to 300 cents either way); pitch LFO and Key amount (default 100%, 0% no tracking); pitch envelope Initial and Time | §32.1 | documented |
| Sub/Sync | Mode Sub adds a sub one octave down with its own Level (square for saw/rectangle, sine for sine, none for noise); Mode Sync uses a Ratio (0% no effect) on a hidden resetting oscillator | §32.1 | documented |
| Noise | On switch, Level, F1/F2 balance, built-in 6 dB/oct low-pass set by Color | §32.1 | documented |
| Filters | Two; Type 2nd/4th-order low-pass, band-pass, notch, high-pass, and formant (Reso steps through vowels); Freq, Reso; Filter 1 To F2 amount; Filter 2 Follow (tracks Filter 1 with an offset); cutoff and resonance modulation from LFO, key and envelope; Drive Off, three symmetric and asymmetric modes | §32.1 | documented (ranges `not stated`) |
| Amplifiers | Two; On, Level, Pan, with level and pan modulation from LFO, key (middle C unchanged) and envelope | §32.1 | documented |
| Envelopes | Four (per filter and amp): Attack, Att < Vel, Decay, Sustain, S.Time, Env < Vel, Release, Slope (linear/exponential), Legato, Free; Loop Off, AD-R, ADR-R, ADS-R | §32.1 | documented (ranges `not stated`) |
| LFOs | Two; Rate in Hz or synced; Wave sine, triangle, rectangle, stepped and smooth noise; Width for triangle/rectangle (50% symmetric); Delay, Attack, Retrig, Offset | §32.1 | documented |
| Global | Volume; Vibrato with Rate, Delay, Attack, Error, Amt < MW; Unison with Detune and 2 or 4 voices plus Delay; Glide with Time, Legato, Const/Prop mode; four Quick Routing presets; keyboard Octave, Semi, Detune (up to 50 cents), PB Range, Stretch (0% equal temperament), Error, Voices, Priority High/Low/Last | §32.1 | documented |
| MPE | Pressure and Slide each to two destinations with amounts; per-note pitch bend range | §32.1 | documented |

## 1f. Drift catalog (manual §32.3, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference (§32.3.1–32.3.7). Ranges the text omits are
recorded as `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | MPE-capable subtractive synth: oscillators, filter, envelopes, LFO, Mod and global sections | §32.3 | documented |
| Oscillator 1 | Waveforms Sine, Triangle, Shark Tooth, Saturated, Saw, Pulse, Rectangle; Oct; Shape (waveform-dependent, PWM-like) with a modulation source and amount -100..100% | §32.3 | documented |
| Oscillator 2 | Waveforms Sine, Triangle, Saturated, Saw, Rectangle; Oct; Detune in semitones | §32.3 | documented (Detune range `not stated`) |
| Pitch modulation | Two sources, each -100..100%, acting on both oscillators | §32.3 | documented |
| Mixer and noise | On switches and Gain for Osc 1, Osc 2 and white noise (oscillator default -6.0 dB; above 0 dB drives the filter's second saturation stage); per-source filter bypass toggles; R oscillator retrigger | §32.3 | documented |
| Filter | Low-pass Type I (12 dB/oct) or Type II (24 dB/oct); Freq, Res, HP (high-pass cutoff), Key tracking 0.00–1.00, two frequency modulation sources -100..100%, X/Y pad | §32.3 | documented (Freq/Res ranges `not stated`) |
| Envelopes | Env 1 ADSR drives amplitude; Env 2 ADSR is a free modulation source or a Cycling envelope with Tilt, Hold and Rate/Ratio/Time/Sync timing | §32.3 | documented (ranges `not stated`) |
| LFO | Timing Rate (Hz), Ratio, Time (ms) or Sync; nine shapes Sine, Triangle, Saw Up, Saw Down, Square, Sample & Hold, Wander, Linear Envelope, Exponential Envelope; Retrigger; Amount with its own modulation source | §32.3 | documented (rate range `not stated`) |
| Mod section | Three source/destination pairs, -100..100%; sources Env 1, Env 2/Cyc, LFO, Key, Velocity, Modwheel, Pressure, Slide; destinations oscillator gains, Osc 1 Shape, Osc 2 Detune, noise gain, LP freq/res, HP freq, LFO rate, cycling envelope rate, main volume | §32.3 | documented |
| Voice modes | Poly (one voice per note, up to 32 voices), Mono (four voices per note with Thickness for the extra three, Legato, Glide), Stereo (two voices panned, Spread), Unison (four detuned voices, Strength); Voices sets the maximum | §32.3 | documented |
| Global | Drift (per-voice random pitch and cutoff offsets), Transpose -48..48 st, Volume, Vel > Vol, Note PB, PB Range | §32.3 | documented (Drift/Volume ranges `not stated`) |

## 1g. Collision catalog (manual §32.2, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference (§32.2.1–32.2.7). Ranges the text omits are
recorded as `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Two exciters (Mallet, Noise) drive two stereo resonators; with both exciters or both resonators off there is no sound; LFO, MIDI/MPE and Global sections | §32.2.1 | documented |
| Mallet | On, Volume, Stiffness (soft and long vs hard and bright impact), Noise (impact noise amount), Color (noise pitch; inert at Noise 0); Key/Vel modulation | §32.2.2 | documented (ranges `not stated`) |
| Noise exciter | On, filter LP, HP, BP or LP+HP, Freq, Res (bandwidth in LP+HP), Env Amt, Volume, ADSR (S 0 skips sustain, S 100 skips decay) | §32.2.3 | documented (ranges `not stated`) |
| Resonator types | Beam, Marimba, String, Membrane, Plate, Pipe, Tube; Quality Eco..High (not for Pipe/Tube); copy 1→2 / 2→1; X/Y pad for Decay and Material/Radius | §32.2.4 | documented |
| Resonator controls | Decay, Material (wood/rubber low, glass/metal high) or Radius (Pipe/Tube), Ratio (Membrane/Plate), Brightness, Inharm (negative compresses, positive stretches partials), Opening (Pipe: 0% one end closed, 100% both open), Hit with Rnd (0% centre), Note Off (0% ignore, 100% mute), Pos. L/Pos. R listening points | §32.2.4 | documented (ranges `not stated`) |
| Tuning | Tune in semitones, Fine up to ±50 cents, Key tracking (default 100%; 200% doubles intervals; negative inverts), pitch envelope start and Time | §32.2.4.1 | documented |
| Mixer | Gain, Pan (key-modulatable), Bleed (adds the dry exciter) | §32.2.4.2 | documented |
| LFOs | Two; sine, square, triangle, saw up, saw down, stepped and smooth noise; Offset, Retrigger, two destinations with amounts, Rate in Hz or synced, Amount; LFOs can modulate each other | §32.2.5 | documented (ranges `not stated`) |
| MIDI/MPE | Pitch bend, mod wheel, pressure and slide each to two destinations with amounts; Key and Vel sliders on mallet, noise, resonator and LFO parameters | §32.2.6 | documented |
| Global | Voices, Retrig. (reuse a sounding voice), Structure 1 > 2 (serial: resonator 1 summed to mono into resonator 2) or 1 + 2 (parallel), Volume | §32.2.6.1 | documented |

## 1h. Electric catalog (manual §32.5, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference. Ranges the text omits are `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Physical model of an electric piano: a hammer strikes a fork (tine plus tone bar) read by a magnetic pickup; sections Hammer, Fork, Damper/Pickup, Global | §32.5 | documented |
| Hammer | Stiffness (hardness, Vel/Key), Noise with Pitch, Decay and Key, Force Amount (Vel/Key) | §32.5 | documented (ranges `not stated`) |
| Fork | Tine Color (harmonic balance), Tine Decay, Tine Key level; Tone as the secondary resonance; Release for tine and tone | §32.5 | documented |
| Pickup | Symmetry, Distance, type R (electro-dynamic) or W (electro-static), Input, Output, Key on output | §32.5 | documented |
| Damper | Tone (stiffness), Level (damper noise), Att/Rel -100 (attack only) .. 100 (release only) | §32.5 | documented |
| Global | Volume, Voices, Semi, Detune (cent steps, up to ±50), Stretch (0% equal temperament), Pitch Bend range, Note PB range | §32.5 | documented |

## 1i. Tension catalog (manual §32.12, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference. Ranges the text omits are `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Physical string model: exciter, damper, string, vibrato, termination, pickup and body on the String tab; filter, MPE, keyboard, portamento, unison and volume on the Filter/Global tab; all but String and Keyboard can be switched off | §32.12 | documented |
| Exciter | Bow (Force, Friction), Hammer and Hammer (bouncing) (Mass, Stiffness), Plectrum (Protrusion, Stiffness); shared Velocity, Position (0% at the termination, 50% mid-string), Damping, Fix. Pos | §32.12 | documented (ranges `not stated`) |
| Damper | Mass, Stiffness, Velocity (Gated only), Position, Damping, with Key modulation | §32.12 | documented |
| String | Decay with key scaling, Ratio (0% same decay at onset and release), Inharm, Damping with key scaling | §32.12 | documented |
| Vibrato and termination | Vibrato Delay, Attack, Rate, Amount, mod-wheel depth, Error; termination Finger Mass, Finger Stiff, Fret Stiff | §32.12 | documented |
| Pickup and body | Pickup Position (low brighter and thinner, high fuller); Body Type, Size XS–XL (larger is lower), Decay, Str/Body balance, Low Cut, High Cut, Volume | §32.12 | documented (body type list `not stated`) |
| Filter | 2nd/4th-order low-pass, band-pass, notch, high-pass, formant; Freq, Res; LFO/Env/Key modulation; ADSR filter envelope; LFO with sine, triangle, rectangle and two random shapes | §32.12 | documented |
| Keyboard and voices | Octave, Semi, Detune up to ±50 cents, Voices, Stretch, Error, Priority High/Low/Last; Portamento Time, Legato, Prop.; Unison 2 or 4 voices with Detune and Delay; MPE Pressure/Slide routes | §32.12 | documented |

## 1j. Impulse catalog (manual §32.7, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference. Ranges the text omits are `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | Drum sampler with eight slots, each with stretch, filter, saturator/envelope, pan and volume stages, mostly modulatable by velocity and random; slots map from C3 upward to C4; per-slot changes apply from the next note | §32.7.1 | documented |
| Slot controls | Start (up to 100 ms into the sample), Transp ±48 st (velocity/random), Stretch -100..100% with Mode A (low sounds) or B (high sounds), Filter Frequency/Resonance (types `not stated`), Saturator on/off with Drive, Decay up to 10.0 s in Trigger or Gate mode, Pan (velocity/random), Volume (velocity) | §32.7.2–32.7.5 | documented |
| Slot 8 link | Link button pairs slot 8 with slot 7 so each chokes the other | §32.7.1 | documented |
| Global | Volume, Transp (all slots), Time (stretch and decay of all slots); per-slot outputs routable to tracks | §32.7.6–32.7.7 | documented (ranges `not stated`) |

## 1k. Simpler catalog (manual §32.11, observer synthesis in own words)

Read 2026-12-19 from the Live 12 instrument reference. Ranges the text omits are `not stated`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Architecture | One voice plays a region of a sample through envelopes, filter, LFO, volume and pitch; warping supported; Sample and Controls tabs | §32.11 | documented |
| Classic mode (default) | Polyphonic; Start and Length as percentages of the flagged region; Loop amount with Loop switch; Snap to zero crossings; Fade (loop crossfade); Gain; Voices (oldest stolen); Retrig | §32.11.1 | documented (ranges `not stated`) |
| One-Shot mode | Monophonic; Trigger (plays on after release) or Gate (fade out from release); Fade In, Fade Out; no loop, length or voices | §32.11.1 | documented |
| Slicing mode | Slice By Transient (Sensitivity, up to 64 slices), Beat (Division), Region (count), Manual; Playback Mono, Poly, Thru; Trigger/Gate and fades per slice | §32.11.1 | documented |
| Warp | Off: pitch changes speed; on: follows tempo; Warp as bars/beats, ÷2, ×2 | §32.11.2 | documented |
| Filter | Low-pass, high-pass, band-pass, notch, Morph; 12 or 24 dB; circuits Clean, OSR (all), MS2, SMP, PRD (LP/HP); Frequency, Resonance, Drive on non-Clean; frequency from Vel, Key, envelope and LFO | §32.11.3 | documented |
| Envelopes | Amplitude, filter and pitch ADSR, each switchable; amplitude Loop Mode with Time or Rate | §32.11.4 | documented (ranges `not stated`) |
| LFO | Sine, square, triangle, saw down, saw up, random; 0.01–30 Hz or synced; Attack, Retrigger with Offset, Key; depths Volume, Pan, Pitch (0–100) and Filter (0–24) | §32.11.5 | documented |
| Global | Pan, Spread (two detuned voices panned apart), Volume with Velocity > Volume, Transpose ±48 st (original pitch C3), Detune ±50 ct, pitch bend ±5 st, Glide or Portamento with Time | §32.11.6 | documented |

## 1l. Sampler catalog (manual §32.10, observer synthesis in own words)

Read 2026-12-19. The MIDI tab and most LFO detail came from a tool summary,
not verbatim text; those rows are tagged `inferred`.

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Tabs | Zone, Sample, Pitch/Osc, Filter/Global, Modulation, MIDI | §32.10.4 | documented |
| Zone editor | Key, Velocity and Sample Select editors (Key/Vel/Sel); Auto Select; Lin/Pow fade mode; Round Robin Forward/Backward/Other/Random with a reset interval | §32.10.5 | documented |
| Key zones | each sample spans one key up to all 128; drag edges to resize, corners to fade; Distribute Ranges Equally spans C-2..G8 | §32.10.5.2–3 | documented |
| Velocity zones | Note On velocity 1-127, with fades | §32.10.5.4 | documented |
| Sample Select zones | 0-127 with a selector; it only chooses which samples can trigger, playing sounds are not switched | §32.10.5.5 | documented |
| Sample tab | Sample, Root Key, Detune ±50 ct, Volume (silent to +24 dB), Pan, Reverse, Snap | §32.10.6 | documented |
| Playback | Sample Start, Sample End; Sustain Mode none / loop / back-and-forth; Link (Start = Loop Start); Loop Start, Loop End; Release Mode stay-in-loop / release / release loop / back-and-forth; Release Loop start (ends at Sample End); loop crossfade constant-power by default, linear by option | §32.10.6.1 | documented |
| Envelopes | ADSR with Initial/Peak/End, loop modes Loop/Beat/Sync/Trigger, Repeat, slopes; volume envelope (global), filter envelope, pitch envelope; time ranges not stated | §32.10.6.1, §32.10.8.2 | documented |
| Envelope loop modes | Same modes as Operator. With Loop or Trigger a held note restarts from Initial after Decay, and Time sets how long the return takes. With Beat or Sync it restarts after Repeat. Time and Repeat matter only when a loop mode is on. Ranges `not stated` | §32.10.6.1 | documented |
| Pitch/Osc | FM/AM modulation oscillator, 21 waveforms, Coarse 0.125-48, Fine 0-1000; pitch envelope amount in semitones; Transpose, Detune, Spread, Key Zone Shift, Glide, Time | §32.10.7 | documented |
| Filter | low-pass, high-pass, band-pass, notch, Morph; 12 or 24 dB; circuits Clean, OSR, MS2, SMP, PRD; Drive off Clean; waveshaper Soft/Hard/Sine/4bit | §32.10.8.1 | documented |
| Global | up to 32 voices, Retrigger, Pan and Pan < Rnd, Time and Time < Key | §32.10.8.2 | documented |
| Modulation | one auxiliary envelope (29 destinations, A/B), three LFOs (Sine, Square, Triangle, Saw Down, Saw Up, S&H), 0.01-30 Hz or synced 1/64 to 8 bars; LFOs 2-3 stereo | §32.10.9 | documented |
| MIDI tab | Key, Velocity, Release Velocity, Aftertouch, Mod Wheel, Foot, Pitch Bend each to two destinations; Pitch Bend range 0-24 | §32.10.10 | inferred |

## 1m. External Instrument catalog (manual §32.6, observer synthesis in own words)

| Fact | Detail | Source | Tag |
|---|---|---|---|
| Purpose | a routing utility, not a sound source: sends MIDI out and returns audio, for hardware synths or multitimbral plug-ins | §32.6 | documented |
| MIDI To | two choosers: a MIDI port or plug-in track, then a MIDI channel or plug-in channel | §32.6 | documented |
| Audio From | audio return: interface inputs for hardware, auxiliary outputs for a plug-in | §32.6 | documented |
| Gain | level of the returning audio | §32.6 | documented |
| Hardware Latency | compensates latency Live cannot detect, in ms or samples; off for internal routing or without Delay Compensation | §32.6 | documented |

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
| 2 | Utility | gain, pan, mid/side width, DC offset, right-channel phase invert | Gain, Pan, Width, DC, Phase bars |
| 3 | EQ Eight | one peaking biquad per band (Q=1), cascaded | 8 gain bars |
| 4 | Compressor | peak detector, attack, release, makeup | 5 bars |
| 5 | Glue Compressor | same detector with its own defaults | 3 bars |
| 6 | Limiter | ceiling clamp | Ceiling bar |
| 7 | Saturator | tanh drive | 2 bars |
| 8 | Auto Filter | resonant biquad low-pass, Resonance sets Q | Frequency, Resonance |
| 9 | Delay | stereo delay with feedback | 3 bars |
| 10 | Chorus-Ensemble | two modulated taps, 90 degrees apart | 3 bars |
| 11 | Reverb | two-tap stereo tail | 2 bars |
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

## 5. Unknowns

5. The exact Suite instrument list (20) is not enumerated on one manual page. Resolve from the
   edition comparison page in M1 follow-up, one row per instrument.
6. Exact panel pixel sizes per device are not published; each device's panel is `inferred` in M5.
