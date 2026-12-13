//! `ableton-cli`: the headless control surface. Every verb runs a registered command.

use std::path::PathBuf;
use std::process::ExitCode;

use ableton_commands as cmd;
use ableton_model::{LiveSet, TrackFlag, TrackKind};

const USAGE: &str = "\
Usage: ableton-cli <verb> [args]

  commands            list every command: id, shortcut, section, label
  new <file.ablt>     write an empty Live Set
  show <file.ablt|als>
                      print the Set as JSON (an .als file is read only)
  import <in.als> <out.ablt>
                      read an Ableton Live Set and write our own format
  exec <file.ablt> <command> [args...]
                      run one command and save the Set (args are joined with spaces)
                      example: exec song.ablt track.add_audio
                      example: exec song.ablt set.tempo 96
                      example: exec song.ablt device.param 1 0 0 -6
  check               verify the command registry is complete
  demo <file.ablt>    write a demo song: drums loop, MIDI bass, pad, return reverb
  render <out.wav> [seconds] [freq]
                      offline render of a reference tone and print peak/RMS
  stream-check <file.ablt> [seconds]
                      play the rendered Set in real time through the output
                      player (no sound card needed) and count underruns
  export <file.ablt> <out.wav> [seconds]
                      offline render of the whole Set through its devices
  record <file.ablt> <track> [seconds] [freq] [punch_in punch_out]
                      record a generated tone onto an audio track; the punch
                      pair keeps only that range and sets the Set punch points
  record-live <file.ablt> <track> [seconds] [punch_in punch_out]
                      record from the live input device into a clip (fails
                      honestly when no input device exists)
  midi-import <file.ablt> <track-id> <in.mid>
                      add a MIDI clip with the notes of the file
  midi-export <file.ablt> <clip-id> <out.mid>
                      write the notes of a clip as a standard MIDI file
  midi-effect <file.ablt> <clip-id> <effect> [numbers...]
                      apply a MIDI effect to a clip (arpeggiator, chord, delay,
                      length, pitch, random, scale, velocity)
  audio-info          print the default output device, or why there is none
  audio-input-info    print the default input device, or why there is none
  monitor-check       capture live input if present (else generated fallback) through pan + Utility
  link-check          sync two local sessions over loopback UDP and report
  push-map <note>     print the surface event for a pad note number
  ara-demo            apply an ARA-style gain edit to a generated tone and report
  library <dir> [query]
                      list audio, MIDI and Set files under a folder
  library-demo <dir>  generate our own demo content (samples, MIDI, a Set) into a folder
  plugin-scan <file.clap>
                      list the CLAP plugins in a library
  plugin-scan-folder <dir>
                      scan every plugin library file under a folder
  plugin-add <file.ablt> <track-id> <library> <plugin-id>
                      validate a CLAP plugin and add it to a track's chain
  plugin-render <file.clap> <plugin-id> <out.wav> [seconds]
                      run a 440 Hz tone through one CLAP plugin
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let verb = args.next().unwrap_or_default();
    match verb.as_str() {
        "commands" => {
            for command in cmd::COMMANDS {
                println!(
                    "{}\t{}\t{}\t{}",
                    command.id, command.shortcut, command.section, command.label
                );
            }
            println!("-- {} commands", cmd::COMMANDS.len());
            ExitCode::SUCCESS
        }
        "new" => match args.next() {
            Some(path) => match write_set(PathBuf::from(path), &LiveSet::new()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => fail(&err),
            },
            None => usage(),
        },
        "import" => {
            let (Some(src), Some(dst)) = (args.next(), args.next()) else {
                return usage();
            };
            let file = PathBuf::from(&src);
            let bytes = match std::fs::read(&file) {
                Ok(bytes) => bytes,
                Err(err) => return fail(&format!("{src}: {err}")),
            };
            let imported = match ableton_model::als::read_bytes(&bytes) {
                Ok(imported) => imported,
                Err(err) => return fail(&format!("{src}: {err}")),
            };
            let name = file
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported");
            let set = imported.to_set(name);
            match write_set(PathBuf::from(&dst), &set) {
                Ok(()) => {
                    println!(
                        "{dst}: {} tracks, {} clips, {} devices from {src} (read-only source)",
                        imported.tracks.len(),
                        imported.clip_count(),
                        imported.device_count()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "show" => match args.next() {
            Some(path) => match load(&path) {
                Ok(set) => {
                    println!("{}", set.to_json());
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            },
            None => usage(),
        },
        "exec" => {
            let (Some(path), Some(command)) = (args.next(), args.next()) else {
                return usage();
            };
            let rest: Vec<String> = args.collect();
            let arg = if rest.is_empty() {
                None
            } else {
                Some(rest.join(" "))
            };
            let mut set = match load(&path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            match cmd::apply(&mut set, &command, arg.as_deref()) {
                Ok(note) => {
                    if let Err(err) = write_set(PathBuf::from(path), &set) {
                        return fail(&err);
                    }
                    println!("{note}");
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "render" => {
            let Some(path) = args.next() else {
                return usage();
            };
            let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(3.0);
            let freq: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1000.0);
            let frames = (seconds * ableton_audio::SAMPLE_RATE as f64).round() as usize;
            let (mix, stats) = ableton_audio::render_tone(
                freq,
                frames,
                ableton_audio::SAMPLE_RATE,
                0.5,
                ableton_audio::BLOCK,
            );
            match ableton_audio::write_wav(&PathBuf::from(&path), &mix) {
                Ok(()) => {
                    println!(
                        "{path}: {:.2} s, {freq} Hz, peak {:.3}, rms {:.3}, blocks {}, underruns {}",
                        seconds,
                        mix.peak(),
                        mix.rms(),
                        stats.blocks,
                        stats.underruns
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err.to_string()),
            }
        }
        "stream-check" => {
            let Some(set_path) = args.next() else {
                return usage();
            };
            let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(10.0);
            let set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            let rendered = std::time::Instant::now();
            let mix = ableton_audio::render_set(&set, seconds, ableton_audio::SAMPLE_RATE);
            let render_s = rendered.elapsed().as_secs_f64();
            let report = ableton_audio::device::stream_check(
                mix.left,
                mix.right,
                ableton_audio::SAMPLE_RATE,
                ableton_audio::BLOCK,
                2,
            );
            println!(
                "stream-check: {seconds:.0} s played in {} blocks of {} (2-block device buffer), underruns {}, worst late {:.2} ms, render {render_s:.1} s",
                report.blocks,
                ableton_audio::BLOCK,
                report.underruns,
                report.worst_late_ms
            );
            if report.underruns == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "export" => {
            let (Some(set_path), Some(out)) = (args.next(), args.next()) else {
                return usage();
            };
            let seconds: Option<f64> = args.next().and_then(|s| s.parse().ok());
            let set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            let length = seconds.unwrap_or_else(|| {
                set.state()
                    .tracks
                    .iter()
                    .flat_map(|t| t.clips.iter())
                    .map(|c| c.start + c.length)
                    .fold(1.0f64, f64::max)
            });
            let mix = ableton_audio::render_set(&set, length, ableton_audio::SAMPLE_RATE);
            match ableton_audio::write_wav(&PathBuf::from(&out), &mix) {
                Ok(()) => {
                    println!(
                        "{out}: {length:.2} s, peak {:.3}, rms {:.3}",
                        mix.peak(),
                        mix.rms()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err.to_string()),
            }
        }
        "record" => {
            let (Some(set_path), Some(track)) = (args.next(), args.next()) else {
                return usage();
            };
            let track: u64 = match track.parse() {
                Ok(id) => id,
                Err(_) => return fail("track id must be a number"),
            };
            let rest: Vec<String> = args.collect();
            let num = |i: usize, fallback: f64| {
                rest.get(i)
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(fallback)
            };
            let seconds: f64 = num(0, 1.0);
            let freq: f64 = num(1, 440.0);
            let punch: Option<(f64, f64)> = if rest.len() >= 4 {
                match (rest[2].parse::<f64>(), rest[3].parse::<f64>()) {
                    (Ok(i), Ok(o)) => Some((i, o)),
                    _ => return fail("punch in/out must be numbers"),
                }
            } else {
                None
            };
            let mut set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            match set
                .state()
                .tracks
                .iter()
                .find(|t| t.id == track)
                .map(|t| t.kind)
            {
                Some(TrackKind::Audio) => {}
                Some(_) => return fail("record needs an audio track"),
                None => return fail(&format!("track {track} not found")),
            }
            let frames = (seconds * ableton_audio::SAMPLE_RATE as f64).round() as usize;
            let (mut mix, _) = ableton_audio::render_tone(
                freq,
                frames,
                ableton_audio::SAMPLE_RATE,
                0.5,
                ableton_audio::BLOCK,
            );
            if let Some((punch_in, punch_out)) = punch {
                if let Err(err) = set.set_punch(Some(punch_in), Some(punch_out)) {
                    return fail(&err.to_string());
                }
                // Slice the punched range out: the clip sits at punch_in on the
                // timeline and plays this segment from its own start.
                let sr = ableton_audio::SAMPLE_RATE as f64;
                let start = ((punch_in.max(0.0)) * sr).round() as usize;
                let end = ((punch_out.max(0.0)) * sr).round() as usize;
                let mut sliced = ableton_audio::Mixdown::with_capacity(
                    ableton_audio::SAMPLE_RATE,
                    end.saturating_sub(start),
                );
                for frame in start..end.min(mix.frames()) {
                    sliced.left.push(mix.left[frame]);
                    sliced.right.push(mix.right[frame]);
                }
                mix = sliced;
            }
            let source = PathBuf::from(&set_path).with_file_name(format!(
                "{}-track{track}.wav",
                PathBuf::from(&set_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("record")
            ));
            if let Err(err) = ableton_audio::write_wav(&source, &mix) {
                return fail(&err.to_string());
            }
            let clip_len = punch.map(|(i, o)| (o - i).max(0.0)).unwrap_or(seconds);
            let clip = match set.add_clip(track, "Recording", clip_len) {
                Ok(clip) => clip,
                Err(err) => return fail(&err.to_string()),
            };
            if let Some((punch_in, _)) = punch {
                if let Err(err) = set.set_clip_start(clip, punch_in) {
                    return fail(&err.to_string());
                }
            }
            if let Err(err) = set.set_clip_source(clip, Some(source.to_string_lossy().to_string()))
            {
                return fail(&err.to_string());
            }
            let _ = set.set_track_flag(track, TrackFlag::Arm, true);
            match write_set(PathBuf::from(&set_path), &set) {
                Ok(()) => {
                    println!(
                        "recorded {seconds:.2} s at {freq} Hz to track {track}: {}",
                        source.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "record-live" => {
            let (Some(set_path), Some(track)) = (args.next(), args.next()) else {
                return usage();
            };
            let track: u64 = match track.parse() {
                Ok(id) => id,
                Err(_) => return fail("track id must be a number"),
            };
            let rest: Vec<String> = args.collect();
            let seconds: f64 = rest.first().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let punch: Option<(f64, f64)> = if rest.len() >= 3 {
                match (rest[1].parse::<f64>(), rest[2].parse::<f64>()) {
                    (Ok(i), Ok(o)) => Some((i, o)),
                    _ => return fail("punch in/out must be numbers"),
                }
            } else {
                None
            };
            let monitor = match ableton_audio::device::InputMonitor::open() {
                Ok(m) => m,
                Err(reason) => {
                    return fail(&format!(
                        "no live input device available ({reason}); use `record` for the generated-tone path"
                    ))
                }
            };
            let want = (seconds * monitor.info.sample_rate as f64).round() as usize;
            let deadline =
                std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds + 1.0);
            let mut samples: Vec<f32> = Vec::new();
            while samples.len() < want && std::time::Instant::now() < deadline {
                samples.extend(monitor.pull(1024));
            }
            samples.truncate(want);
            let mut set = match load(&set_path) {
                Ok(s) => s,
                Err(err) => return fail(&err),
            };
            let (samples, clip_start) = match punch {
                Some((i, o)) => {
                    if let Err(err) = set.set_punch(Some(i), Some(o)) {
                        return fail(&err.to_string());
                    }
                    (
                        ableton_audio::slice_samples(&samples, monitor.info.sample_rate, i, o),
                        i,
                    )
                }
                None => (samples, 0.0),
            };
            let source = PathBuf::from(&set_path).with_file_name(format!(
                "{}-track{track}-live.wav",
                PathBuf::from(&set_path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("record")
            ));
            match ableton_audio::record_live_clip(
                &mut set,
                track,
                "Live Recording",
                &samples,
                monitor.info.sample_rate,
                &source,
                clip_start,
            ) {
                Ok(clip) => match write_set(PathBuf::from(&set_path), &set) {
                    Ok(()) => {
                        println!(
                            "recorded live {:.2} s from {} to clip {clip}: {}",
                            samples.len() as f64 / monitor.info.sample_rate as f64,
                            monitor.info.name,
                            source.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(err) => fail(&err),
                },
                Err(err) => fail(&err),
            }
        }
        "midi-import" => {
            let (Some(set_path), Some(track), Some(file)) = (args.next(), args.next(), args.next())
            else {
                return usage();
            };
            let track: u64 = match track.parse() {
                Ok(id) => id,
                Err(_) => return fail("track id must be a number"),
            };
            let bytes = match std::fs::read(&file) {
                Ok(bytes) => bytes,
                Err(err) => return fail(&format!("{file}: {err}")),
            };
            let notes = match ableton_midi::read(&bytes) {
                Ok(notes) => notes,
                Err(err) => return fail(&err.to_string()),
            };
            let mut set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            let length = notes
                .iter()
                .map(|n| n.start + n.duration)
                .fold(4.0f64, f64::max);
            let clip = match set.add_clip(track, &format!("MIDI ({})", file), length) {
                Ok(clip) => clip,
                Err(err) => return fail(&err.to_string()),
            };
            for note in &notes {
                if let Err(err) = set.add_note(clip, note.clone()) {
                    return fail(&err.to_string());
                }
            }
            match write_set(PathBuf::from(&set_path), &set) {
                Ok(()) => {
                    println!("clip {clip}: {} notes from {file}", notes.len());
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "midi-effect" => {
            let (Some(set_path), Some(clip), Some(effect)) =
                (args.next(), args.next(), args.next())
            else {
                return usage();
            };
            let rest: Vec<String> = args.collect();
            let mut arg = format!("{clip} {effect}");
            if !rest.is_empty() {
                arg.push(' ');
                arg.push_str(&rest.join(" "));
            }
            let mut set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            match cmd::apply(&mut set, cmd::id::MIDI_EFFECT, Some(&arg)) {
                Ok(note) => match write_set(PathBuf::from(&set_path), &set) {
                    Ok(()) => {
                        println!("{note}");
                        ExitCode::SUCCESS
                    }
                    Err(err) => fail(&err),
                },
                Err(err) => fail(&err),
            }
        }
        "midi-export" => {
            let (Some(set_path), Some(clip), Some(file)) = (args.next(), args.next(), args.next())
            else {
                return usage();
            };
            let clip: u64 = match clip.parse() {
                Ok(id) => id,
                Err(_) => return fail("clip id must be a number"),
            };
            let set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            let notes: Vec<_> = set
                .state()
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter())
                .find(|c| c.id == clip)
                .map(|c| c.notes.clone())
                .unwrap_or_default();
            let tempo_points: Vec<(f64, f64)> = set
                .state()
                .tempo_points
                .iter()
                .map(|p| (p.beat, p.bpm))
                .collect();
            let signature_points: Vec<(f64, (u8, u8))> = set
                .state()
                .signature_points
                .iter()
                .map(|p| (p.beat, p.signature))
                .collect();
            let bytes = ableton_midi::write_with_maps(
                &notes,
                set.state().tempo,
                set.state().signature,
                &tempo_points,
                &signature_points,
            );
            if let Err(err) = std::fs::write(&file, bytes) {
                return fail(&format!("{file}: {err}"));
            }
            println!("{file}: {} notes", notes.len());
            ExitCode::SUCCESS
        }
        "library" => {
            let Some(dir) = args.next() else {
                return usage();
            };
            let query = args.next().unwrap_or_default();
            let items = ableton_model::library::index(std::path::Path::new(&dir));
            let found = ableton_model::library::search(&items, &query);
            for item in &found {
                println!(
                    "{}\t{}\t{}",
                    item.kind.label(),
                    item.name,
                    item.path.display()
                );
            }
            println!("-- {} of {} items", found.len(), items.len());
            ExitCode::SUCCESS
        }
        "plugin-scan" => {
            let Some(path) = args.next() else {
                return usage();
            };
            match ableton_clap_host::HostedPlugin::scan(std::path::Path::new(&path)) {
                Ok(list) => {
                    for plugin in &list {
                        println!(
                            "{}\t{}\t{}\t{}",
                            plugin.id, plugin.name, plugin.vendor, plugin.version
                        );
                    }
                    println!("-- {} plugin(s)", list.len());
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&format!("{path}: {err}")),
            }
        }
        "plugin-render" => {
            let (Some(path), Some(id), Some(out)) = (args.next(), args.next(), args.next()) else {
                return usage();
            };
            let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let mut plugin =
                match ableton_clap_host::HostedPlugin::open(std::path::Path::new(&path), &id) {
                    Ok(plugin) => plugin,
                    Err(err) => return fail(&format!("{path}: {err}")),
                };
            let frames = (seconds * 44100.0).round() as usize;
            let mut left = vec![0.0f32; frames];
            let mut right = vec![0.0f32; frames];
            for frame in 0..frames {
                let sample =
                    (frame as f64 * 440.0 * std::f64::consts::TAU / 44100.0).sin() as f32 * 0.5;
                left[frame] = sample;
                right[frame] = sample;
            }
            if let Err(err) = plugin.process(&mut left, &mut right) {
                return fail(&err.to_string());
            }
            let mix = ableton_audio::Mixdown {
                sample_rate: 44100,
                left,
                right,
            };
            match ableton_audio::write_wav(&PathBuf::from(&out), &mix) {
                Ok(()) => {
                    println!(
                        "{out}: {seconds:.2} s through {} · peak {:.3}, rms {:.3}",
                        plugin.info().name,
                        mix.peak(),
                        mix.rms()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err.to_string()),
            }
        }
        "demo" => {
            let Some(path) = args.next() else {
                return usage();
            };
            match build_demo(PathBuf::from(&path)) {
                Ok(summary) => {
                    println!("{path}: {summary}");
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "plugin-scan-folder" => {
            let Some(dir) = args.next() else {
                return usage();
            };
            let root = std::path::Path::new(&dir);
            if !root.is_dir() {
                return fail(&format!("{dir} is not a folder"));
            }
            let items = ableton_model::library::index(root);
            let mut scanned = 0usize;
            let mut found = 0usize;
            for item in &items {
                let lower = item.name.to_ascii_lowercase();
                if !(lower.ends_with(".clap")
                    || lower.ends_with(".so")
                    || lower.ends_with(".dll")
                    || lower.ends_with(".dylib"))
                {
                    continue;
                }
                scanned += 1;
                match ableton_clap_host::HostedPlugin::scan(&item.path) {
                    Ok(list) => {
                        for plugin in &list {
                            println!(
                                "{}\t{}\t{}\t{}",
                                plugin.id, plugin.name, plugin.vendor, plugin.version
                            );
                            found += 1;
                        }
                    }
                    Err(err) => {
                        println!("skip {}\t{err}", item.path.display());
                    }
                }
            }
            println!("-- {found} plugin(s) in {scanned} file(s) under {dir}");
            ExitCode::SUCCESS
        }
        "plugin-add" => {
            let (Some(set_path), Some(track), Some(library), Some(plugin_id)) =
                (args.next(), args.next(), args.next(), args.next())
            else {
                return usage();
            };
            let track: u64 = match track.parse() {
                Ok(id) => id,
                Err(_) => return fail("track id must be a number"),
            };
            let info =
                match ableton_clap_host::HostedPlugin::scan(PathBuf::from(&library).as_path()) {
                    Ok(list) => match list.iter().find(|p| p.id == plugin_id) {
                        Some(found) => found.clone(),
                        None => return fail(&format!("plugin {plugin_id} not found in {library}")),
                    },
                    Err(err) => return fail(&format!("{library}: {err}")),
                };
            let mut set = match load(&set_path) {
                Ok(set) => set,
                Err(err) => return fail(&err),
            };
            let arg = format!("{track} {library} {plugin_id}");
            match cmd::apply(&mut set, cmd::id::DEVICE_ADD_PLUGIN, Some(&arg)) {
                Ok(note) => {
                    let index: usize = note
                        .split_whitespace()
                        .nth(1)
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0);
                    set.edit(|s| {
                        if let Some(found) = s.tracks.iter_mut().find(|t| t.id == track) {
                            if let Some(device) = found.devices.get_mut(index) {
                                device.name = info.name.clone();
                            }
                        }
                    });
                    match write_set(PathBuf::from(&set_path), &set) {
                        Ok(()) => {
                            println!("added {} ({}) as {note}", info.name, info.id);
                            ExitCode::SUCCESS
                        }
                        Err(err) => fail(&err),
                    }
                }
                Err(err) => fail(&err),
            }
        }
        "link-check" => {
            let mut a = match ableton_link::Session::bind("127.0.0.1:0") {
                Ok(s) => s,
                Err(err) => return fail(&err.to_string()),
            };
            let mut b = match ableton_link::Session::bind("127.0.0.1:0") {
                Ok(s) => s,
                Err(err) => return fail(&err.to_string()),
            };
            a.set_tempo(140.0);
            b.set_tempo(90.0);
            let Some(b_addr) = b.local_addr() else {
                return fail("no loopback address");
            };
            let sent = std::time::Instant::now();
            if let Err(err) = a.send_beat(b_addr, 32.0, true) {
                return fail(&err.to_string());
            }
            match b.recv_beat(std::time::Duration::from_millis(500)) {
                Some((packet, received)) => {
                    let transit_ms = received.duration_since(sent).as_secs_f64() * 1000.0;
                    let extrapolated = ableton_link::beat_at(
                        &packet,
                        received,
                        received + std::time::Duration::from_millis(500),
                    );
                    println!(
                        "link-check: tempo {:.0} (adopted {:.0}), beat {:.1} -> {:.3} after 0.5 s, transit {:.3} ms",
                        packet.tempo, b.tempo, packet.beat, extrapolated, transit_ms
                    );
                    ExitCode::SUCCESS
                }
                None => fail("no sync packet received on loopback"),
            }
        }
        "push-map" => {
            let Some(note) = args.next().and_then(|s| s.parse::<u8>().ok()) else {
                return usage();
            };
            match ableton_push::decode_midi(&[0x90, note, 100]) {
                Some(event) => {
                    println!("note {note}: {event:?} -> {}", event.command_id());
                    ExitCode::SUCCESS
                }
                None => {
                    println!("note {note}: no surface mapping");
                    ExitCode::SUCCESS
                }
            }
        }
        "library-demo" => {
            let Some(dir) = args.next() else {
                return usage();
            };
            let root = PathBuf::from(&dir);
            match write_library_demo(&root) {
                Ok(()) => {
                    let items = ableton_model::library::index(&root);
                    println!(
                        "library-demo: generated {} files under {dir} (samples, MIDI clips, presets, demo.ablt)",
                        items.len()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => fail(&err),
            }
        }
        "ara-demo" => {
            let mut doc = ableton_ara::Document::new();
            doc.add_source(ableton_ara::AudioSource {
                id: "take-1".to_string(),
                channels: 1,
                sample_rate: 44_100,
                length_samples: 44_100,
            });
            if let Err(err) = doc.add_edit(ableton_ara::Edit {
                source_id: "take-1".to_string(),
                start_sample: 0,
                end_sample: 22_050,
                kind: ableton_ara::EditKind::GainDb(-12.0),
            }) {
                return fail(&err.to_string());
            }
            let (mut mix, _) = ableton_audio::render_tone(
                440.0,
                44_100,
                ableton_audio::SAMPLE_RATE,
                0.5,
                ableton_audio::BLOCK,
            );
            let before = mix.peak();
            doc.apply_edits("take-1", &mut mix.left);
            let head = mix.left[..22_050]
                .iter()
                .fold(0.0f32, |a, x| a.max(x.abs()));
            let tail = mix.left[22_050..]
                .iter()
                .fold(0.0f32, |a, x| a.max(x.abs()));
            println!(
                "ara-demo: peak {before:.3}, first half after -12 dB edit {head:.3}, second half {tail:.3}"
            );
            if head < tail * 0.5 && tail > 0.4 {
                ExitCode::SUCCESS
            } else {
                fail("ARA edit did not apply as expected")
            }
        }
        "audio-input-info" => match ableton_audio::device::probe_input() {
            Ok(info) => {
                println!(
                    "{} · {} Hz · {} channels",
                    info.name, info.sample_rate, info.channels
                );
                ExitCode::SUCCESS
            }
            Err(reason) => {
                println!("no input device: {reason}");
                ExitCode::SUCCESS
            }
        },
        "monitor-check" => {
            // Build an armed track panned left with Utility at -6 dB, then
            // monitor either captured live input or the generated fallback.
            let mut set = LiveSet::new();
            let track = set.state().tracks[0].id;
            let _ = set.set_track_flag(track, ableton_model::TrackFlag::Arm, true);
            set.edit(|s| {
                if let Some(t) = s.tracks.iter_mut().find(|t| t.id == track) {
                    t.pan = -1.0;
                }
            });
            if let Some(state) = ableton_devices::default_state("utility") {
                let _ = set.add_device(track, state);
                let _ = set.set_device_param(track, 0, 0, -6.0);
            }
            match ableton_audio::device::InputMonitor::open() {
                Ok(monitor) => {
                    std::thread::sleep(std::time::Duration::from_millis(60));
                    let frames = 22_050usize;
                    let samples = monitor.pull(frames);
                    let captured = samples.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                    let mix = ableton_audio::render_set_with_input(
                        &set,
                        0.5,
                        ableton_audio::SAMPLE_RATE,
                        Some(&samples),
                    );
                    let peak_r = mix.right.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                    println!(
                        "monitor-check: live input {} captured peak {:.3}, rendered peak {:.3} (right {:.3})",
                        monitor.info.name,
                        captured,
                        mix.peak(),
                        peak_r
                    );
                    ExitCode::SUCCESS
                }
                Err(reason) => {
                    let mix = ableton_audio::render_set_with_input(
                        &set,
                        0.5,
                        ableton_audio::SAMPLE_RATE,
                        None,
                    );
                    let peak_r = mix.right.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                    println!(
                        "monitor-check: no live input ({reason}); generated fallback rendered peak {:.3} (right {:.3})",
                        mix.peak(),
                        peak_r
                    );
                    ExitCode::SUCCESS
                }
            }
        }
        "audio-info" => match ableton_audio::device::probe() {
            Ok(info) => {
                println!(
                    "{} · {} Hz · {} channels",
                    info.name, info.sample_rate, info.channels
                );
                ExitCode::SUCCESS
            }
            Err(reason) => {
                println!("no audio device: {reason}");
                ExitCode::SUCCESS
            }
        },
        "check" => {
            println!("{} commands registered", cmd::COMMANDS.len());
            for kind in [TrackKind::Audio, TrackKind::Midi, TrackKind::Return] {
                println!("track kind {}", kind.label());
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn fail(err: &str) -> ExitCode {
    eprintln!("ableton-cli: {err}");
    ExitCode::FAILURE
}

/// Generate the demo Core Library content (Live 13 delta row 19 v1):
/// our own synthesized drum/hat/clap/rim/shaker samples, MIDI clips
/// (bass line, chord stabs, arpeggio, drum pattern), device presets
/// (including an Audio Effect Rack and a Drum Rack with pad chains),
/// and the demo Set. Every file is generated content in formats the
/// Browser indexes; a full shipped library is still pending.
fn write_library_demo(root: &PathBuf) -> Result<(), String> {
    use std::f64::consts::TAU;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let sr = ableton_audio::SAMPLE_RATE;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let hash01_local = |i: usize| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x71aa;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        ((x >> 11) as f64 / (1u64 << 53) as f64) as f32
    };
    let write_mono = |name: &str, left: Vec<f32>| -> Result<(), String> {
        let mut m = ableton_audio::Mixdown::with_capacity(sr, left.len());
        m.right = left.clone();
        m.left = left;
        ableton_audio::write_wav(&root.join(name), &m).map_err(|e| format!("{name}: {e}"))
    };
    // Kick loop: decaying 150 Hz bursts on the beat.
    let frames = sr as usize;
    let mut kick = vec![0.0f32; frames];
    for beat in 0..2 {
        let at = beat * sr as usize / 2;
        for i in 0..(0.12 * sr as f64) as usize {
            let decay = (-(i as f64) / (0.04 * sr as f64)).exp() as f32;
            kick[at + i] = (TAU * 150.0 * i as f64 / sr as f64).sin() as f32 * 0.8 * decay;
        }
    }
    write_mono("kick.wav", kick)?;
    // Snare: noise burst + 180 Hz body.
    let snare: Vec<f32> = (0..(sr as f64 * 0.25) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            noise_at(i, 0x51a5) * (-t / 0.05).exp() * 0.7
                + (TAU as f32 * 180.0 * t).sin() * (-t / 0.04).exp() * 0.3
        })
        .collect();
    write_mono("snare.wav", snare)?;
    // Hi-hat: short differenced-noise burst.
    let hihat: Vec<f32> = (0..(sr as f64 * 0.08) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (noise_at(i, 0xaa7) - noise_at(i.saturating_sub(1), 0xaa7)) * (-t / 0.015).exp() * 0.6
        })
        .collect();
    write_mono("hihat.wav", hihat)?;
    // Clap: three noise bursts plus a decay tail.
    let clap: Vec<f32> = (0..(sr as f64 * 0.4) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let mut env = 0.0f32;
            for b in [0.0f32, 0.025, 0.05] {
                if t >= b {
                    env += (-(t - b) / 0.012).exp();
                }
            }
            if t > 0.05 {
                env += (-(t - 0.05) / 0.12).exp() * 0.5;
            }
            noise_at(i, 0xc1a9) * env * 0.5
        })
        .collect();
    write_mono("clap.wav", clap)?;
    // Rim: short high sine ping with a click transient.
    let rim: Vec<f32> = (0..(sr as f64 * 0.15) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (TAU as f32 * 1700.0 * t).sin() * (-t / 0.03).exp() * 0.6
                + noise_at(i, 0xc11c) * (-t / 0.002).exp() * 0.3
        })
        .collect();
    write_mono("rim.wav", rim)?;
    // Shaker loop: one second of smoothed noise.
    let shaker: Vec<f32> = (0..sr as usize)
        .map(|i| {
            (noise_at(i, 0x51a5)
                + noise_at(i.saturating_sub(1), 0x51a5)
                + noise_at(i.saturating_sub(2), 0x51a5))
                / 3.0
                * 0.35
        })
        .collect();
    write_mono("shaker-loop.wav", shaker)?;
    // Second kit: deeper kick, brighter snare, open hat, bass tone.
    let mut kick_deep = vec![0.0f32; frames];
    for beat in 0..2 {
        let at = beat * sr as usize / 2;
        for i in 0..(0.2 * sr as f64) as usize {
            let decay = (-(i as f64) / (0.07 * sr as f64)).exp() as f32;
            kick_deep[at + i] = (TAU * 90.0 * i as f64 / sr as f64).sin() as f32 * 0.85 * decay;
        }
    }
    write_mono("kick-deep.wav", kick_deep)?;
    let snare_bright: Vec<f32> = (0..(sr as f64 * 0.2) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            noise_at(i, 0x5eed) * (-t / 0.03).exp() * 0.8
                + (TAU as f32 * 240.0 * t).sin() * (-t / 0.025).exp() * 0.2
        })
        .collect();
    write_mono("snare-bright.wav", snare_bright)?;
    let hat_open: Vec<f32> = (0..(sr as f64 * 0.4) as usize)
        .map(|i| {
            let t = i as f32 / sr as f32;
            (noise_at(i, 0xaa7) - noise_at(i.saturating_sub(1), 0xaa7)) * (-t / 0.18).exp() * 0.5
        })
        .collect();
    write_mono("hat-open.wav", hat_open)?;
    let (bass_tone, _) =
        ableton_audio::render_tone(55.0, sr as usize, sr, 0.3, ableton_audio::BLOCK);
    ableton_audio::write_wav(&root.join("bass-tone.wav"), &bass_tone).map_err(|e| e.to_string())?;
    // Loop pack: synthesized 4-bar drum loop, chord pad, stereo arp, sub drop.
    let beat124 = 60.0 / 124.0;
    let mut drum_loop = vec![0.0f32; (beat124 * 4.0 * sr as f64).round() as usize];
    let add_hit =
        |buf: &mut Vec<f32>, at: f64, dur: f64, freq: f64, amp: f32, tau: f64, noise_amt: f32| {
            let s0 = (at * sr as f64) as usize;
            let n = (dur * sr as f64) as usize;
            for i in 0..n {
                if s0 + i >= buf.len() {
                    break;
                }
                let t = i as f64 / sr as f64;
                buf[s0 + i] += (TAU * freq * t).sin() as f32 * amp * (-t / tau).exp() as f32
                    + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            }
        };
    for bar_beat in 0..4 {
        add_hit(
            &mut drum_loop,
            bar_beat as f64 * beat124,
            0.15,
            150.0,
            0.8,
            0.05,
            0.0,
        );
        if bar_beat % 2 == 1 {
            add_hit(
                &mut drum_loop,
                bar_beat as f64 * beat124,
                0.18,
                180.0,
                0.3,
                0.04,
                0.7,
            );
        }
        for eighth in 0..2 {
            add_hit(
                &mut drum_loop,
                (bar_beat * 2 + eighth) as f64 * beat124 / 2.0,
                0.05,
                0.0,
                0.0,
                0.015,
                0.5,
            );
        }
    }
    write_mono("drum-loop.wav", drum_loop)?;
    let pad_loop: Vec<f32> = (0..sr as usize * 4)
        .map(|i| {
            let t = i as f64 / sr as f64;
            let edge = (t / 0.5).min(1.0) * (((4.0 - t) / 0.5).min(1.0));
            let trem = 0.7 + 0.3 * (TAU * 0.25 * t).sin();
            ([110.0, 164.81, 261.63, 329.63]
                .iter()
                .map(|f| (TAU * f * t).sin())
                .sum::<f64>()
                * 0.11
                * trem
                * edge) as f32
        })
        .collect();
    write_mono("pad-loop.wav", pad_loop)?;
    let mut arp_mix = ableton_audio::Mixdown::with_capacity(sr, sr as usize * 2);
    arp_mix.left.resize(sr as usize * 2, 0.0);
    arp_mix.right.resize(sr as usize * 2, 0.0);
    let arp_pattern = [57u8, 60, 64, 69, 72, 69, 64, 60];
    for step_idx in 0..16usize {
        let pitch = arp_pattern[step_idx % arp_pattern.len()];
        let freq = 440.0 * 2f64.powf((pitch as f64 - 69.0) / 12.0);
        let (gl, gr) = if step_idx % 2 == 0 {
            (0.9f32, 0.6f32)
        } else {
            (0.6, 0.9)
        };
        let s0 = (step_idx as f64 * beat124 / 4.0 * sr as f64) as usize;
        for i in 0..(0.1 * sr as f64) as usize {
            let t = i as f64 / sr as f64;
            let v = (TAU * freq * t).sin() as f32 * 0.3 * (-t / 0.06).exp() as f32;
            arp_mix.left[s0 + i] += v * gl;
            arp_mix.right[s0 + i] += v * gr;
        }
    }
    ableton_audio::write_wav(&root.join("arp-loop.wav"), &arp_mix).map_err(|e| e.to_string())?;
    let sub_drop: Vec<f32> = (0..(sr as f64 * 0.6) as usize)
        .map(|i| {
            let t = i as f64 / sr as f64;
            let cycles = 40.0 * t + 160.0 * 0.15 * (1.0 - (-t / 0.15).exp());
            ((TAU * cycles).sin() * 0.7 * (-t / 0.2).exp()) as f32
        })
        .collect();
    write_mono("sub-drop.wav", sub_drop)?;
    // Vinyl loop: 2 s of sparse crackle over smoothed noise, faded ends.
    let vinyl_loop: Vec<f32> = (0..sr as usize * 2)
        .map(|i| {
            let t = i as f32 / sr as f32;
            let fade = (t / 0.25).min(1.0) * (((2.0 - t) / 0.25).min(1.0));
            let crackle = if hash01_local(i) > 0.995 { 0.5 } else { 0.0 };
            let hiss = (noise_at(i, 0x71aa)
                + noise_at(i.saturating_sub(1), 0x71aa)
                + noise_at(i.saturating_sub(2), 0x71aa))
                / 3.0
                * 0.08;
            (crackle + hiss) * fade
        })
        .collect();
    write_mono("vinyl-loop.wav", vinyl_loop)?;
    // Riser: 2 s of rising differenced noise with a hard cut at the top.
    let riser: Vec<f32> = (0..sr as usize * 2)
        .map(|i| {
            let t = i as f64 / sr as f64;
            let d = (noise_at(i, 0x51a5) - noise_at(i.saturating_sub(1), 0x51a5)) as f64;
            (d * (t / 2.0).powi(2) * 0.7) as f32
        })
        .collect();
    write_mono("riser.wav", riser)?;
    let (pad, _) = ableton_audio::render_tone(220.0, sr as usize, sr, 0.35, ableton_audio::BLOCK);
    ableton_audio::write_wav(&root.join("pad.wav"), &pad).map_err(|e| e.to_string())?;
    // MIDI clips (starts in seconds at the writer's tempo, as bass did).
    let note = |pitch: u8, start: f64, duration: f64, velocity: u8| ableton_model::Note {
        pitch,
        start,
        duration,
        velocity,
    };
    let bass: Vec<ableton_model::Note> = [36u8, 39, 41, 43]
        .iter()
        .enumerate()
        .map(|(i, p)| note(*p, i as f64 * 0.5, 0.45, 100))
        .collect();
    std::fs::write(root.join("bass.mid"), ableton_midi::write(&bass))
        .map_err(|e| format!("bass.mid: {e}"))?;
    let mut chords = Vec::new();
    for (bar, chord) in [[57u8, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]]
        .iter()
        .enumerate()
    {
        for p in chord {
            chords.push(note(*p, bar as f64 * 2.0, 1.8, 90));
        }
    }
    std::fs::write(root.join("chords.mid"), ableton_midi::write(&chords))
        .map_err(|e| format!("chords.mid: {e}"))?;
    let arp: Vec<ableton_model::Note> = [57u8, 60, 64, 69, 64, 60]
        .iter()
        .enumerate()
        .map(|(i, p)| note(*p, i as f64 * 0.125, 0.11, 80))
        .collect();
    std::fs::write(root.join("arp.mid"), ableton_midi::write(&arp))
        .map_err(|e| format!("arp.mid: {e}"))?;
    let mut drums = Vec::new();
    for beat in 0..4 {
        drums.push(note(36, beat as f64 * 0.5, 0.1, 127));
    }
    for beat in [1u32, 3] {
        drums.push(note(38, beat as f64 * 0.5, 0.1, 110));
    }
    for eighth in 0..8 {
        drums.push(note(42, eighth as f64 * 0.25, 0.05, 70));
    }
    std::fs::write(root.join("drums.mid"), ableton_midi::write(&drums))
        .map_err(|e| format!("drums.mid: {e}"))?;
    let melody: Vec<ableton_model::Note> = [
        (69u8, 0.0f64),
        (72, 0.25),
        (76, 0.5),
        (79, 0.75),
        (76, 1.0),
        (72, 1.25),
        (69, 1.5),
        (67, 1.75),
        (69, 2.0),
    ]
    .iter()
    .map(|(p, t)| note(*p, *t, 0.22, 95))
    .collect();
    std::fs::write(root.join("melody.mid"), ableton_midi::write(&melody))
        .map_err(|e| format!("melody.mid: {e}"))?;
    let mut progression = Vec::new();
    for (bar, root) in [45u8, 41, 48, 43].iter().enumerate() {
        for interval in [0u8, 7, 12] {
            progression.push(note(root + interval, bar as f64 * 2.0, 1.8, 85));
        }
    }
    std::fs::write(
        root.join("progression.mid"),
        ableton_midi::write(&progression),
    )
    .map_err(|e| format!("progression.mid: {e}"))?;
    let groove: Vec<ableton_model::Note> = (0..16usize)
        .map(|i| note(38, i as f64 * 0.125, 0.05, [100u8, 40, 60, 40][i % 4]))
        .collect();
    std::fs::write(root.join("groove.mid"), ableton_midi::write(&groove))
        .map_err(|e| format!("groove.mid: {e}"))?;
    let pads: Vec<ableton_model::Note> = [45u8, 52, 59, 64]
        .iter()
        .map(|p| note(*p, 0.0, 3.9, 70))
        .collect();
    std::fs::write(root.join("pads.mid"), ableton_midi::write(&pads))
        .map_err(|e| format!("pads.mid: {e}"))?;
    // Groove templates: 16th-note timing patterns encoded in note
    // starts (swing delays odd 16ths, rush pulls them early, layback
    // drags progressively). The Browser indexes them as MIDI clips.
    let groove_template = |name: &str, offset: &dyn Fn(usize) -> f64| -> Result<(), String> {
        let notes: Vec<ableton_model::Note> = (0..16usize)
            .map(|i| note(60, i as f64 * 0.125 + offset(i), 0.08, 100))
            .collect();
        std::fs::write(root.join(name), ableton_midi::write(&notes))
            .map_err(|e| format!("{name}: {e}"))
    };
    groove_template("groove-swing.mid", &|i| {
        if i % 2 == 1 {
            0.0375
        } else {
            0.0
        }
    })?;
    groove_template("groove-rush.mid", &|i| if i % 2 == 0 { 0.02 } else { 0.0 })?;
    groove_template("groove-layback.mid", &|i| i as f64 * 0.0025)?;
    // Device presets in a Presets pack (`<device>-preset.ablt`).
    let presets = root.join("Presets");
    std::fs::create_dir_all(&presets).map_err(|e| e.to_string())?;
    let write_preset = |file: &str, state: &ableton_model::DeviceState| -> Result<(), String> {
        let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
        std::fs::write(presets.join(file), text).map_err(|e| format!("{file}: {e}"))
    };
    let preset_state = |id: &str| -> Result<ableton_model::DeviceState, String> {
        ableton_devices::default_state(id).ok_or_else(|| format!("no preset source for {id}"))
    };
    let mut utility = preset_state("utility")?;
    utility.values[0] = -6.0;
    write_preset("utility-preset.ablt", &utility)?;
    let mut eq = preset_state("eq8")?;
    eq.values = vec![3.0, 0.0, 0.0, 2.0, 0.0, 0.0, -2.0, 0.0];
    write_preset("eq-eight-preset.ablt", &eq)?;
    let mut meld = preset_state("meld")?;
    meld.values[0] = 1.0;
    meld.values[33] = 1.0;
    meld.values[35] = 30.0;
    write_preset("meld-preset.ablt", &meld)?;
    let mut wavetable = preset_state("wavetable")?;
    wavetable.values[0] = 65.0;
    write_preset("wavetable-preset.ablt", &wavetable)?;
    let mut operator = preset_state("operator")?;
    operator.values[1] = 4.0;
    write_preset("operator-preset.ablt", &operator)?;
    let mut compressor = preset_state("compressor")?;
    compressor.values[0] = -18.0;
    compressor.values[1] = 3.0;
    write_preset("compressor-preset.ablt", &compressor)?;
    let mut reverb = preset_state("reverb")?;
    reverb.values[0] = 4.5;
    reverb.values[1] = 45.0;
    write_preset("reverb-preset.ablt", &reverb)?;
    // Audio Effect Rack preset: Utility -> EQ Eight chain.
    let mut rack = preset_state("rack")?;
    let mut rack_eq = preset_state("eq8")?;
    rack_eq.values = vec![2.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, 0.0];
    rack.chain.push(utility);
    rack.chain.push(rack_eq);
    write_preset("rack-preset.ablt", &rack)?;
    // Drum Rack preset: four pads (chirp / noise / click / hat engines).
    let mut drumrack = preset_state("drumrack")?;
    for (engine, decay, tone) in [
        (0.0f32, 0.25f32, 120.0f32),
        (1.0, 0.18, 180.0),
        (3.0, 0.08, 900.0),
        (6.0, 0.06, 8000.0),
    ] {
        let mut pad = preset_state("drumsynth")?;
        pad.values[0] = decay;
        pad.values[1] = tone;
        pad.values[3] = engine;
        drumrack.chain.push(pad);
    }
    write_preset("drumrack-preset.ablt", &drumrack)?;
    // Second kit (deep kick / snare body / hat / rimshot engines).
    let mut drumrack_b = preset_state("drumrack")?;
    for (engine, decay, tone) in [
        (4.0f32, 0.35f32, 100.0f32),
        (15.0, 0.2, 190.0),
        (6.0, 0.08, 8000.0),
        (13.0, 0.06, 1700.0),
    ] {
        let mut pad = preset_state("drumsynth")?;
        pad.values[0] = decay;
        pad.values[1] = tone;
        pad.values[3] = engine;
        drumrack_b.chain.push(pad);
    }
    write_preset("drumrack-b-preset.ablt", &drumrack_b)?;
    // Parametric tweaks for the remaining preset categories: set the
    // named parameter to a normalized position within its spec range.
    let tweak01 = |state: &mut ableton_model::DeviceState, index: usize, frac: f64| {
        if let Some(param) =
            ableton_devices::spec(&state.id).and_then(|spec| spec.params.get(index))
        {
            state.values[index] = param.min + (param.max - param.min) * frac as f32;
        }
    };
    let mut delay = preset_state("delay")?;
    tweak01(&mut delay, 0, 0.6);
    write_preset("delay-preset.ablt", &delay)?;
    let mut chorus = preset_state("chorus")?;
    tweak01(&mut chorus, 0, 0.5);
    write_preset("chorus-preset.ablt", &chorus)?;
    let mut saturator = preset_state("saturator")?;
    tweak01(&mut saturator, 0, 0.7);
    write_preset("saturator-preset.ablt", &saturator)?;
    let mut limiter = preset_state("limiter")?;
    tweak01(&mut limiter, 0, 0.4);
    write_preset("limiter-preset.ablt", &limiter)?;
    let mut analog = preset_state("analog")?;
    tweak01(&mut analog, 0, 0.3);
    write_preset("analog-preset.ablt", &analog)?;
    let mut tension = preset_state("tension")?;
    tweak01(&mut tension, 0, 0.6);
    write_preset("tension-preset.ablt", &tension)?;
    // Vocal chain rack preset: EQ -> Compressor -> Limiter.
    let mut vocal_rack = preset_state("rack")?;
    vocal_rack.chain.push(eq.clone());
    vocal_rack.chain.push(compressor.clone());
    vocal_rack.chain.push(limiter);
    write_preset("rack-vocal-preset.ablt", &vocal_rack)?;
    let mut electric = preset_state("electric")?;
    tweak01(&mut electric, 0, 0.4);
    write_preset("electric-preset.ablt", &electric)?;
    let mut drift = preset_state("drift")?;
    tweak01(&mut drift, 0, 0.5);
    write_preset("drift-preset.ablt", &drift)?;
    // Instrument Rack preset: Operator (FM) -> Utility chain.
    let mut instrrack = preset_state("instrrack")?;
    let mut ir_op = preset_state("operator")?;
    ir_op.values[1] = 3.0;
    instrrack.chain.push(ir_op);
    instrrack.chain.push(preset_state("utility")?);
    write_preset("instrrack-preset.ablt", &instrrack)?;
    // Keys instrument rack: Wavetable (position 65) -> Utility.
    let mut keys_rack = preset_state("instrrack")?;
    let mut keys_wt = preset_state("wavetable")?;
    keys_wt.values[0] = 65.0;
    keys_rack.chain.push(keys_wt);
    keys_rack.chain.push(preset_state("utility")?);
    write_preset("instrrack-keys-preset.ablt", &keys_rack)?;
    // Bass instrument rack: Operator (ratio 0.5, index 2) -> Utility.
    let mut bass_rack = preset_state("instrrack")?;
    let mut bass_op = preset_state("operator")?;
    bass_op.values[0] = 0.5;
    bass_op.values[1] = 2.0;
    bass_rack.chain.push(bass_op);
    bass_rack.chain.push(preset_state("utility")?);
    write_preset("instrrack-bass-preset.ablt", &bass_rack)?;
    // Third drum kit: long-sub kick / metallic FM / spray / crackle pads.
    let mut drumrack_c = preset_state("drumrack")?;
    for (engine, decay, tone) in [
        (14.0f32, 0.5f32, 90.0f32),
        (16.0, 0.15, 300.0),
        (17.0, 0.25, 6000.0),
        (18.0, 0.4, 2000.0),
    ] {
        let mut pad = preset_state("drumsynth")?;
        pad.values[0] = decay;
        pad.values[1] = tone;
        pad.values[3] = engine;
        drumrack_c.chain.push(pad);
    }
    write_preset("drumrack-c-preset.ablt", &drumrack_c)?;
    build_demo(root.join("demo.ablt"))?;
    build_second_demo(root.join("second-demo.ablt"))?;
    build_third_demo(root.join("third-demo.ablt"))?;
    build_fourth_demo(root.join("fourth-demo.ablt"))?;
    build_fifth_demo(root.join("fifth-demo.ablt"))?;
    build_sixth_demo(root.join("sixth-demo.ablt"))?;
    build_seventh_demo(root.join("seventh-demo.ablt"))?;
    build_eighth_demo(root.join("eighth-demo.ablt"))?;
    build_ninth_demo(root.join("ninth-demo.ablt"))?;
    build_tenth_demo(root.join("tenth-demo.ablt"))?;
    build_eleventh_demo(root.join("eleventh-demo.ablt"))?;
    build_twelfth_demo(root.join("twelfth-demo.ablt"))?;
    build_thirteenth_demo(root.join("thirteenth-demo.ablt"))?;
    build_fourteenth_demo(root.join("fourteenth-demo.ablt"))?;
    build_fifteenth_demo(root.join("fifteenth-demo.ablt"))?;
    build_sixteenth_demo(root.join("sixteenth-demo.ablt"))?;
    build_seventeenth_demo(root.join("seventeenth-demo.ablt"))?;
    build_eighteenth_demo(root.join("eighteenth-demo.ablt"))?;
    build_nineteenth_demo(root.join("nineteenth-demo.ablt"))?;
    build_twentieth_demo(root.join("twentieth-demo.ablt"))?;
    build_twenty_first_demo(root.join("twenty-first-demo.ablt"))?;
    build_twenty_second_demo(root.join("twenty-second-demo.ablt"))?;
    build_twenty_third_demo(root.join("twenty-third-demo.ablt"))?;
    build_twenty_fourth_demo(root.join("twenty-fourth-demo.ablt"))?;
    build_twenty_fifth_demo(root.join("twenty-fifth-demo.ablt"))?;
    build_twenty_sixth_demo(root.join("twenty-sixth-demo.ablt"))?;
    build_twenty_seventh_demo(root.join("twenty-seventh-demo.ablt"))?;
    build_twenty_eighth_demo(root.join("twenty-eighth-demo.ablt"))?;
    build_twenty_ninth_demo(root.join("twenty-ninth-demo.ablt"))?;
    build_thirtieth_demo(root.join("thirtieth-demo.ablt"))?;
    build_thirty_first_demo(root.join("thirty-first-demo.ablt"))?;
    build_thirty_second_demo(root.join("thirty-second-demo.ablt"))?;
    build_thirty_third_demo(root.join("thirty-third-demo.ablt"))?;
    build_thirty_fourth_demo(root.join("thirty-fourth-demo.ablt"))?;
    build_thirty_fifth_demo(root.join("thirty-fifth-demo.ablt"))?;
    build_thirty_sixth_demo(root.join("thirty-sixth-demo.ablt"))?;
    build_thirty_seventh_demo(root.join("thirty-seventh-demo.ablt"))?;
    build_thirty_eighth_demo(root.join("thirty-eighth-demo.ablt"))?;
    build_thirty_ninth_demo(root.join("thirty-ninth-demo.ablt"))?;
    build_fortieth_demo(root.join("fortieth-demo.ablt"))?;
    build_forty_first_demo(root.join("forty-first-demo.ablt"))?;
    build_forty_second_demo(root.join("forty-second-demo.ablt"))?;
    build_forty_third_demo(root.join("forty-third-demo.ablt"))?;
    build_forty_fourth_demo(root.join("forty-fourth-demo.ablt"))?;
    build_forty_fifth_demo(root.join("forty-fifth-demo.ablt"))?;
    build_forty_sixth_demo(root.join("forty-sixth-demo.ablt"))?;
    build_forty_seventh_demo(root.join("forty-seventh-demo.ablt"))?;
    build_forty_eighth_demo(root.join("forty-eighth-demo.ablt"))?;
    build_forty_ninth_demo(root.join("forty-ninth-demo.ablt"))?;
    build_fiftieth_demo(root.join("fiftieth-demo.ablt"))?;
    build_fifty_first_demo(root.join("fifty-first-demo.ablt"))?;
    build_fifty_second_demo(root.join("fifty-second-demo.ablt"))?;
    Ok(())
}

/// Second demo Set (Core Library depth): a club groove built from
/// the second generated kit (deep kick, bright snare, open hat),
/// an Operator bass, a Wavetable keys rack, and a vocal-chain return
/// rack. All audio is synthesized here like the first demo.
fn build_second_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 126.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for b in 0..4 {
        add_burst(&mut drums, b as f64 * beat, 0.2, 90.0, 0.85, 0.07, 0.0);
        if b % 2 == 1 {
            add_burst(&mut drums, b as f64 * beat, 0.18, 240.0, 0.2, 0.03, 0.8);
        }
        add_burst(
            &mut drums,
            b as f64 * beat + beat / 2.0,
            0.4,
            0.0,
            0.0,
            0.18,
            0.5,
        );
    }
    let drums_path = dir.join("club-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Club Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Kit B Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Club Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Sub Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Bass Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [41u8, 41, 48, 45].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat,
                duration: beat * 0.9,
                velocity: 100,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Keys").map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Am9 Pad", loop_seconds)
        .map_err(|e| e.to_string())?;
    for p in [45u8, 52, 59, 64] {
        set.add_note(
            keys_clip,
            Note {
                pitch: p,
                start: 0.0,
                duration: loop_seconds,
                velocity: 70,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut rack) = ableton_devices::default_state("instrrack") {
        if let Some(mut wt) = ableton_devices::default_state("wavetable") {
            if !wt.values.is_empty() {
                wt.values[0] = 65.0;
            }
            rack.chain.push(wt);
        }
        if let Some(u) = ableton_devices::default_state("utility") {
            rack.chain.push(u);
        }
        set.add_device(keys, rack).map_err(|e| e.to_string())?;
    }

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Vocal").map_err(|e| e.to_string())?;
    if let Some(mut rack) = ableton_devices::default_state("rack") {
        if let Some(mut eq) = ableton_devices::default_state("eq8") {
            eq.values = vec![2.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, 0.0];
            rack.chain.push(eq);
        }
        if let Some(comp) = ableton_devices::default_state("compressor") {
            rack.chain.push(comp);
        }
        if let Some(lim) = ableton_devices::default_state("limiter") {
            rack.chain.push(lim);
        }
        set.add_device(ret, rack).map_err(|e| e.to_string())?;
    }
    set.set_send(bass, 0, 0.25).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "second demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Third demo Set (Core Library depth): a downtempo ambient piece
/// assembled from the loop-pack renders written by
/// write_library_demo (pad/arp/vinyl loops) plus a Meld pad track
/// and a reverb return. The loop files must already exist in the
/// same folder (write_library_demo writes them before calling this).
fn build_third_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let tempo = 90.0;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Ambient Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let add_loop_track =
        |set: &mut LiveSet, name: &str, file: &str, seconds: f64| -> Result<u64, String> {
            let track = set.add_track(TrackKind::Audio);
            set.rename_track(track, name).map_err(|e| e.to_string())?;
            let clip = set
                .add_clip(track, name, seconds)
                .map_err(|e| e.to_string())?;
            set.set_clip_source(clip, Some(dir.join(file).to_string_lossy().to_string()))
                .map_err(|e| e.to_string())?;
            set.set_clip_warp(clip, tempo).map_err(|e| e.to_string())?;
            Ok(track)
        };
    let _pad = add_loop_track(&mut set, "Pad Loop", "pad-loop.wav", 4.0)?;
    let _arp = add_loop_track(&mut set, "Arp Loop", "arp-loop.wav", 2.0)?;
    let texture = add_loop_track(&mut set, "Vinyl Texture", "vinyl-loop.wav", 2.0)?;
    set.add_automation_point(texture, "volume", 0.0, 0.0)
        .map_err(|e| e.to_string())?;
    set.add_automation_point(texture, "volume", 4.0, -12.0)
        .map_err(|e| e.to_string())?;

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Meld Pad")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Am9 Chords", 4.0)
        .map_err(|e| e.to_string())?;
    for p in [45u8, 52, 59, 64] {
        set.add_note(
            keys_clip,
            Note {
                pitch: p,
                start: 0.0,
                duration: 4.0,
                velocity: 70,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut meld) = ableton_devices::default_state("meld") {
        meld.values[0] = 1.0;
        meld.values[33] = 1.0;
        meld.values[35] = 30.0;
        set.add_device(keys, meld).map_err(|e| e.to_string())?;
    }

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Ambient Reverb")
        .map_err(|e| e.to_string())?;
    if let Some(mut reverb) = ableton_devices::default_state("reverb") {
        reverb.values[0] = 6.0;
        reverb.values[1] = 60.0;
        set.add_device(ret, reverb).map_err(|e| e.to_string())?;
    }
    set.set_send(keys, 0, 0.35).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "third demo song, {} tracks, written to {}",
        set.state().tracks.len(),
        path.display()
    ))
}

/// Fourth demo Set (Core Library depth): a downtempo groove built
/// from the generated kit-B/clap content (half-time drums with
/// swung hats and layered claps synthesized here), an Operator
/// sub bass, a Wavetable melody, the vinyl-loop texture render,
/// and a delay return.
fn build_fourth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 84.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        add_burst(&mut drums, bar_start, 0.2, 100.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            100.0,
            0.7,
            0.07,
            0.0,
        );
        if bar % 2 == 1 {
            for b in [0.0f64, 0.02, 0.04] {
                add_burst(
                    &mut drums,
                    bar_start + beat + b,
                    0.1,
                    240.0,
                    0.15,
                    0.012,
                    0.7,
                );
            }
        }
        for eighth in 0..8 {
            let delay = if eighth % 2 == 1 { 0.03 } else { 0.0 };
            let open = bar == 3 && eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + delay,
                if open { 0.4 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.18 } else { 0.015 },
                0.5,
            );
        }
    }
    let drums_path = dir.join("downtempo-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Downtempo Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Downtempo Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Sub Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Root Groove", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, (pitch, vel)) in [
        (41u8, 110u8),
        (41, 70),
        (44, 90),
        (41, 70),
        (39, 95),
        (41, 70),
        (45, 90),
        (41, 80),
    ]
    .iter()
    .enumerate()
    {
        set.add_note(
            bass_clip,
            Note {
                pitch: *pitch,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: *vel,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let melody_track = set.add_track(TrackKind::Midi);
    set.rename_track(melody_track, "Melody")
        .map_err(|e| e.to_string())?;
    let melody_clip = set
        .add_clip(melody_track, "Pentatonic Phrase", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (pitch, start) in [
        (69u8, 0.0f64),
        (72, 0.25),
        (76, 0.5),
        (79, 0.75),
        (76, 1.0),
        (72, 1.25),
        (69, 1.5),
        (67, 1.75),
        (69, 2.0),
    ] {
        set.add_note(
            melody_clip,
            Note {
                pitch,
                start: start * (60.0 / tempo) / 0.5,
                duration: beat * 0.45,
                velocity: 95,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(melody_track, wt)
            .map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;
    set.add_automation_point(texture, "volume", 0.0, -6.0)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Dub Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(bass, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fourth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fifth demo Set (Core Library depth): a 128 BPM techno piece
/// built from four-on-the-floor synthesized drums, offbeat
/// Operator bass, a step-sequencer lead line (Wavetable), the
/// riser render as a texture track, and a delay return.
fn build_fifth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 128.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        add_burst(&mut drums, bar_start, 0.22, 55.0, 0.9, 0.09, 0.0);
        if bar % 2 == 1 {
            add_burst(&mut drums, bar_start + beat, 0.18, 240.0, 0.2, 0.03, 0.8);
            add_burst(
                &mut drums,
                bar_start + beat * 3.0,
                0.18,
                240.0,
                0.2,
                0.03,
                0.8,
            );
        }
        for sixteenth in 0..16 {
            let at = bar_start + sixteenth as f64 * beat / 4.0;
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                at,
                if open { 0.35 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.2 } else { 0.015 },
                0.45,
            );
        }
    }
    let drums_path = dir.join("techno-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Techno Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Techno Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Offbeat Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Offbeat Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [41u8, 41, 44, 39].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat + beat / 2.0,
                duration: beat * 0.4,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Lead").map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Lead Steps", 16)
        .map_err(|e| e.to_string())?;
    for (i, pitch) in [69u8, 0, 72, 0, 74, 0, 72, 0, 69, 0, 72, 0, 76, 0, 74, 0]
        .iter()
        .enumerate()
    {
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if *pitch == 0 { None } else { Some(*pitch) },
                velocity: 100,
                gate: 0.8,
                repeat: 1,
                chance: 1.0,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 80.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Techno Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(bass, 0, 0.15).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fifth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Sixth demo Set (Core Library depth): a generative ambient piece
/// at 100 BPM — soft four-on-the-floor kick with shaker 16ths and
/// sparse rim pings synthesized here, a Meld pad, a chance-driven
/// step-sequencer lead (Wavetable), the riser texture render, and
/// a delay return.
fn build_sixth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 100.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.22,
                90.0,
                0.55,
                0.09,
                0.0,
            );
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.06,
                0.0,
                0.0,
                0.02,
                0.25,
            );
        }
        if bar % 2 == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 2.5,
                0.15,
                1700.0,
                0.25,
                0.03,
                0.2,
            );
        }
    }
    let drums_path = dir.join("generative-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Generative Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Generative Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Soft Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Meld Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Am9 Long", loop_seconds)
        .map_err(|e| e.to_string())?;
    for p in [45u8, 52, 59, 64] {
        set.add_note(
            pad_clip,
            Note {
                pitch: p,
                start: 0.0,
                duration: loop_seconds,
                velocity: 65,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut meld) = ableton_devices::default_state("meld") {
        meld.values[33] = 1.0;
        meld.values[35] = 0.0;
        meld.values[10] = 2000.0;
        set.add_device(pad, meld).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Generative Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Chance Steps", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [69u8, 72, 76, 79, 76, 72, 69, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 85,
                gate: 0.5,
                repeat: if i % 8 == 7 { 2 } else { 1 },
                chance: 0.7,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 30.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Generative Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "sixth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Seventh demo Set (Core Library depth): a 75 BPM dub piece —
/// half-time synthesized drums (deep kick, rimshot pings, shaker
/// 16ths), long Operator sub-bass notes, a sparse chance-driven
/// step lead (Wavetable), the vinyl-loop texture render, and a
/// delay return fed by the bass.
fn build_seventh_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 75.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        add_burst(&mut drums, bar_start, 0.3, 60.0, 0.85, 0.12, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.25,
            60.0,
            0.6,
            0.12,
            0.0,
        );
        if bar % 2 == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0,
                0.12,
                1700.0,
                0.3,
                0.03,
                0.25,
            );
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.02,
                0.18,
            );
        }
    }
    let drums_path = dir.join("dub-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Dub Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Dub Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Dub", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Deep Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [42u8, 42, 45, 40].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat,
                duration: beat * 0.95,
                velocity: 105,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Echo Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Sparse Steps", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [66u8, 69, 73, 71, 69, 66, 64, 66][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 80,
                gate: 0.4,
                repeat: if i % 8 == 6 { 3 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 20.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Dub Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.4).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "seventh demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Eighth demo Set (Core Library depth): a 174 BPM jungle piece —
/// synthesized two-bar drum loop (kick syncopation, half-time
/// snares, 16th hats), Reese-style Operator bass roots, a
/// chance-driven 32-step Wavetable lead, the riser texture render,
/// and a delay return.
fn build_eighth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 174.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Kick on 1 and the "and" of 3; snare on 2 and 4 (half-time).
        add_burst(&mut drums, bar_start, 0.18, 110.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            110.0,
            0.7,
            0.08,
            0.0,
        );
        add_burst(&mut drums, bar_start + beat, 0.15, 200.0, 0.25, 0.035, 0.75);
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.15,
            200.0,
            0.25,
            0.035,
            0.75,
        );
        for sixteenth in 0..16 {
            let accent = sixteenth % 4 == 0;
            let open = sixteenth == 15;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if accent { 0.55 } else { 0.35 },
            );
        }
    }
    let drums_path = dir.join("dnb-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Jungle Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Jungle Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Two-Bar Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Reese Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Reese Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [38u8, 38, 41, 36, 38, 38, 43, 41].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat,
                duration: beat * 0.9,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Lead Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Jungle Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [69u8, 72, 74, 76, 79, 76, 74, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 90,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 45.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Jungle Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "eighth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Ninth demo Set (Core Library depth): a 130 BPM electro piece —
/// synthesized four-on-the-floor drums with ride pings, driving
/// 16th-note Operator bass, a chance-driven step lead (Wavetable),
/// the riser texture render, and a delay return.
fn build_ninth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 130.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                120.0,
                0.85,
                0.08,
                0.0,
            );
            // Ride ping on every eighth.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.08,
                6000.0,
                0.12,
                0.04,
                0.1,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.08,
                6000.0,
                0.08,
                0.04,
                0.1,
            );
        }
        if bar % 2 == 1 {
            add_burst(&mut drums, bar_start + beat, 0.16, 200.0, 0.22, 0.035, 0.75);
            add_burst(
                &mut drums,
                bar_start + beat * 3.0,
                0.16,
                200.0,
                0.22,
                0.035,
                0.75,
            );
        }
        for sixteenth in 0..16 {
            let open = sixteenth == 10;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                0.4,
            );
        }
    }
    let drums_path = dir.join("electro-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Electro Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Electro Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Driving Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Sixteenth Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 38, 41, 38, 43, 38, 41, 36][i % 8];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 4.0,
                duration: beat * 0.22,
                velocity: if i % 4 == 0 { 115 } else { 85 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 1.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Electro Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Lead Steps", 16)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let pitch = [69u8, 0, 0, 72, 0, 74, 0, 72, 69, 0, 0, 71, 0, 69, 0, 67][i];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 95,
                gate: 0.7,
                repeat: if i % 4 == 0 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 55.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Electro Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "ninth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Tenth demo Set (Core Library depth): an 80 BPM lofi piece —
/// synthesized dusty half-time drums (syncopated kick, soft snares,
/// swung 8th hats, sparse crackle), long Operator sub-bass roots,
/// Wavetable chord stabs, the vinyl-loop texture render, and a
/// delay return.
fn build_tenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 80.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        add_burst(&mut drums, bar_start, 0.25, 80.0, 0.8, 0.1, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.22,
            80.0,
            0.6,
            0.1,
            0.0,
        );
        add_burst(&mut drums, bar_start + beat, 0.18, 190.0, 0.18, 0.05, 0.55);
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.18,
            190.0,
            0.18,
            0.05,
            0.55,
        );
        for eighth in 0..8 {
            let delay = if eighth % 2 == 1 { 0.02 } else { 0.0 };
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + delay,
                0.05,
                0.0,
                0.0,
                0.02,
                0.35,
            );
        }
        // Sparse crackle ticks over the bar.
        for tick in 0..6 {
            let at = bar_start + (tick as f64 * 0.61 + bar as f64 * 0.13) % (beat * 4.0);
            add_burst(&mut drums, at, 0.01, 0.0, 0.0, 0.002, 0.2);
        }
    }
    let drums_path = dir.join("lofi-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Lofi Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Lofi Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Dusty Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Deep Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [41u8, 41, 44, 39].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat,
                duration: beat * 0.95,
                velocity: 100,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 1.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Keys").map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for beat_idx in [0.0f64, 2.5] {
        for p in [57u8, 60, 64] {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: beat_idx * beat,
                    duration: beat * 0.4,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 15.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Lofi Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(keys, 0, 0.35).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "tenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Eleventh demo Set (Core Library depth): a 140 BPM breakbeat
/// piece reworking the jungle content at a new tempo — synthesized
/// two-bar break (syncopated kick, ghost snares, 16th hats), Reese
/// bass roots, a chance-driven step lead (Wavetable), the riser
/// texture render, and a delay return.
fn build_eleventh_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Kick on 1 and the "and" of 3; snare on 2 and 4, ghost before 4.
        add_burst(&mut drums, bar_start, 0.2, 100.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            100.0,
            0.7,
            0.08,
            0.0,
        );
        add_burst(&mut drums, bar_start + beat, 0.16, 200.0, 0.22, 0.035, 0.8);
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            200.0,
            0.22,
            0.035,
            0.8,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.75,
            0.08,
            200.0,
            0.08,
            0.02,
            0.4,
        );
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.55 } else { 0.35 },
            );
        }
    }
    let drums_path = dir.join("breakbeat-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Breakbeat Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Break Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Two-Bar Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Reese Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Reese Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [38u8, 38, 41, 36, 38, 38, 43, 41].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat,
                duration: beat * 0.9,
                velocity: 108,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Lead Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Break Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 76, 79, 76, 0, 74, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 3 { 2 } else { 1 },
                chance: 0.75,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Break Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "eleventh demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twelfth demo Set (Core Library depth): a 124 BPM house piece —
/// synthesized four-on-the-floor drums with offbeat open hats and
/// ride pings, offbeat Operator bass, Wavetable chord stabs, the
/// vinyl-loop texture render, and a delay return.
fn build_twelfth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 124.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.0,
            );
            // Open hat on the offbeat, ride ping on the eighth grid.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.08,
                6000.0,
                0.1,
                0.04,
                0.08,
            );
        }
        if bar % 2 == 1 {
            add_burst(&mut drums, bar_start + beat, 0.16, 220.0, 0.2, 0.03, 0.75);
            add_burst(
                &mut drums,
                bar_start + beat * 3.0,
                0.16,
                220.0,
                0.2,
                0.03,
                0.75,
            );
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                0.3,
            );
        }
    }
    let drums_path = dir.join("house-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "House Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "House Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Offbeat Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Offbeat Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (i, root) in [41u8, 41, 44, 43].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *root,
                start: i as f64 * beat + beat / 2.0,
                duration: beat * 0.45,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Stab Keys")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for beat_idx in [2.5f64, 3.5] {
        for p in [57u8, 60, 64] {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: beat_idx * beat,
                    duration: beat * 0.4,
                    velocity: 85,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "House Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(keys, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twelfth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirteenth demo Set (Core Library depth): a 100 BPM synthwave
/// piece — synthesized four-on-the-floor drums with offbeat open
/// hats and ride pings, driving eighth-note Operator bass, a
/// chance-driven step lead (Wavetable), the riser texture render,
/// and a delay return.
fn build_thirteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 100.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..4 {
        let bar_start = bar as f64 * beat;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                90.0,
                0.85,
                0.08,
                0.0,
            );
            // Offbeat open hat + ride ping on the eighth grid.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.08,
                6000.0,
                0.1,
                0.04,
                0.08,
            );
        }
        if bar % 2 == 1 {
            add_burst(&mut drums, bar_start + beat, 0.16, 210.0, 0.2, 0.03, 0.75);
            add_burst(
                &mut drums,
                bar_start + beat * 3.0,
                0.16,
                210.0,
                0.2,
                0.03,
                0.75,
            );
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                0.3,
            );
        }
    }
    let drums_path = dir.join("synthwave-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Synthwave Demo".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Synthwave Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Driving Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Eighth Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..8usize {
        let root = [38u8, 38, 41, 38, 43, 38, 41, 36][i % 8];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 110 } else { 85 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Lead Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Synth Arp", 16)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let pitch = [69u8, 72, 76, 79, 76, 72, 69, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 90,
                gate: 0.7,
                repeat: if i % 4 == 0 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 50.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Synth Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twelfth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fourteenth demo Set (Core Library depth): a 132 BPM UK garage
/// piece — synthesized shuffled two-bar drums (syncopated kick,
/// clap-snares, swung 16th hats), syncopated Operator sub bass,
/// Wavetable chord stabs, a chance-driven step arp, the vinyl-loop
/// texture render, and a delay return.
fn build_fourteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 132.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Syncopated kick: downbeat and the "and" of 2; second bar
        // adds a ghost kick before the last beat.
        add_burst(&mut drums, bar_start, 0.2, 95.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            95.0,
            0.7,
            0.08,
            0.0,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                95.0,
                0.45,
                0.06,
                0.0,
            );
        }
        // Clap-snares on 2 and 4.
        add_burst(&mut drums, bar_start + beat, 0.16, 210.0, 0.2, 0.03, 0.75);
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.2,
            0.03,
            0.75,
        );
        // Shuffled 16th hats: odd 16ths delayed, accents on quarters,
        // an open hat closing each bar.
        for sixteenth in 0..16 {
            let swing = if sixteenth % 2 == 1 {
                beat * 0.045
            } else {
                0.0
            };
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0 + swing,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
        // Offbeat ride/shaker pings.
        for eighth in (0..8).step_by(2) {
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + beat / 4.0,
                0.07,
                6000.0,
                0.08,
                0.04,
                0.06,
            );
        }
    }
    let drums_path = dir.join("garage-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Garage Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Garage Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Shuffled Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Sub Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Syncopated Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, root) in [
        (0.0f64, 41u8),
        (1.5, 41),
        (3.0, 44),
        (4.5, 41),
        (6.0, 39),
        (7.0, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: beat * 0.8,
                velocity: 108,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Garage Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 60, 64]), (6.5, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 85,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Arp Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Garage Arp", 16)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let pitch = [69u8, 0, 72, 76, 72, 0, 69, 67][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.6,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 55.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Garage Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(keys, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(lead, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fourteenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fifteenth demo Set (Core Library depth): a 138 BPM trance
/// piece — synthesized four-on-the-floor drums with offbeat open
/// hats and claps, driving 16th-note Operator bass, sustained
/// Wavetable chord pads, a chance-driven 32-step arp lead, the
/// riser texture render, and a delay return.
fn build_fifteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 138.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                95.0,
                0.85,
                0.08,
                0.0,
            );
            // Offbeat open hat.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.16,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("trance-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Trance Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Trance Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Driving Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Driving Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Sixteenth Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let root = [38u8, 38, 38, 41, 38, 38, 43, 41][(i / 4) % 8];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 4.0,
                duration: beat * 0.22,
                velocity: if i % 4 == 0 { 110 } else { 82 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Pad Chords")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 45.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Arp Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Trance Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 77, 74, 0, 76, 79][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.7,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Trance Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fifteenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Sixteenth demo Set (Core Library depth): a 140 BPM trap piece
/// — synthesized half-time drums (deep kick, snare on 2, end-of-bar
/// hat rolls), long Operator 808-style bass notes, a chance-driven
/// step pluck arp, sustained Wavetable pads, the riser texture
/// render, and a delay return.
fn build_sixteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Half-time trap pattern: kick on 1 (plus a ghost pickup in
        // bar 2), snare on 3.
        add_burst(&mut drums, bar_start, 0.25, 85.0, 0.9, 0.1, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.0,
            0.18,
            205.0,
            0.22,
            0.035,
            0.8,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.5,
                0.16,
                85.0,
                0.55,
                0.07,
                0.0,
            );
        }
        // Eighth-note hats with an open hat on the last offbeat...
        for eighth in 0..8 {
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        // ...and a hat roll (32nds) across the last beat of each bar.
        for roll in 0..8 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 8.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.35,
            );
        }
    }
    let drums_path = dir.join("trap-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Trap Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Trap Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "808 Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long 808s", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 2.0f64, 36u8),
        (3.0, 1.0, 36),
        (4.0, 2.0, 39),
        (7.0, 1.0, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 115,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Dark Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Minor Pad", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 65,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 30.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Pluck Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Trap Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 74, 0, 77, 76, 0, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 88,
                gate: 0.5,
                repeat: if i % 4 == 3 { 2 } else { 1 },
                chance: 0.75,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Trap Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "sixteenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Seventeenth demo Set (Core Library depth): a 174 BPM liquid
/// drum-and-bass piece — synthesized rolling two-bar drums
/// (syncopated kick, half-time snares, 16th hats), long Operator
/// sub-bass roots, sustained Wavetable pads, a chance-driven
/// 32-step arp lead, the vinyl-loop texture render, and a delay
/// return.
fn build_seventeenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 174.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Rolling DnB kick: downbeat and the "and" of 3; bar 2 adds
        // a ghost pickup before beat 4.
        add_burst(&mut drums, bar_start, 0.18, 95.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            95.0,
            0.7,
            0.07,
            0.0,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.12,
                95.0,
                0.45,
                0.05,
                0.0,
            );
        }
        // Half-time snares on 2 and 4, with a quiet ghost before 4.
        add_burst(&mut drums, bar_start + beat, 0.14, 205.0, 0.22, 0.03, 0.75);
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.14,
            205.0,
            0.22,
            0.03,
            0.75,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.75,
            0.07,
            205.0,
            0.07,
            0.015,
            0.35,
        );
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
    }
    let drums_path = dir.join("liquid-dnb-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Drum and Bass Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Liquid Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Rolling Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Liquid Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 2.0f64, 38u8),
        (3.0, 1.0, 38),
        (4.0, 2.0, 41),
        (7.0, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Liquid Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [53, 57, 60])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 68,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Liquid Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Rolling Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 81, 79, 0, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.6,
                repeat: if i % 8 == 3 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Liquid Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "seventeenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Eighteenth demo Set (Core Library depth): a 135 BPM acid
/// piece — synthesized four-on-the-floor drums with offbeat open
/// hats and claps, a driving 16th-note Operator acid bassline with
/// octave jumps and rests, Wavetable chord stabs, a chance-driven
/// step lead, the riser texture render, and a delay return.
fn build_eighteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 135.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                95.0,
                0.85,
                0.08,
                0.0,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.16,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("acid-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Acid Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Acid Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Acid Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "16th Acidline", loop_seconds)
        .map_err(|e| e.to_string())?;
    // 303-style pattern over two bars: 0 = rest, otherwise a MIDI
    // pitch with octave jumps and accents on the off-16ths.
    let acid_pattern: [u8; 32] = [
        38, 0, 38, 50, 0, 38, 41, 0, 38, 0, 43, 38, 0, 41, 50, 41, 38, 0, 38, 50, 0, 43, 41, 0, 36,
        0, 38, 41, 43, 0, 46, 50,
    ];
    for (i, pitch) in acid_pattern.iter().enumerate() {
        if *pitch == 0 {
            continue;
        }
        set.add_note(
            bass_clip,
            Note {
                pitch: *pitch,
                start: i as f64 * beat / 4.0,
                duration: beat * 0.22,
                velocity: if i % 4 == 3 { 118 } else { 92 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Acid Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 60, 64]), (6.5, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 85,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Acid Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Acid Lead Steps", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 74, 77, 0, 81, 79, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 95,
                gate: 0.6,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.7,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Acid Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(bass, 0, 0.15).map_err(|e| e.to_string())?;
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "eighteenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Nineteenth demo Set (Core Library depth): a 110 BPM
/// moombahton piece — synthesized dembow drums (syncopated kick,
/// snare on 3, eighth hats with end-of-bar rolls), long Operator
/// bass notes, sustained Wavetable pads, a chance-driven step
/// pluck lead, the vinyl-loop texture render, and a delay return.
fn build_nineteenth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 110.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Dembow core: kick on 1 and the "and" before 3, snare on 3;
        // bar 2 adds a ghost kick pickup into the loop.
        add_burst(&mut drums, bar_start, 0.22, 90.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            90.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                90.0,
                0.45,
                0.06,
                0.0,
            );
        }
        // Eighth hats, open on the last offbeat, plus a 16th roll
        // across the final beat of each bar.
        for eighth in 0..8 {
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        for roll in 0..4 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 4.0 + beat / 8.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.3,
            );
        }
    }
    let drums_path = dir.join("moombahton-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Moombahton Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Moombahton Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Dembow Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Moombah Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Dembow Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 1.5f64, 36u8),
        (2.5, 1.0, 39),
        (4.0, 2.0, 41),
        (6.5, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Moombah Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 52, 55]), (4.0, [50, 53, 57])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Pluck Steps")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Moombah Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 74, 79, 0, 77, 74, 0][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.55,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Moombah Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "nineteenth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twentieth demo Set (Core Library depth): a 160 BPM hardcore
/// piece — synthesized four-on-the-floor drums with punchy kicks,
/// offbeat open hats and claps, driving eighth-note Operator bass,
/// bright Wavetable chord stabs, a chance-driven 32-step lead arp,
/// the riser texture render, and a delay return.
fn build_twentieth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 160.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            // Punchy four-on-the-floor kick with a click transient.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.18,
                150.0,
                0.9,
                0.07,
                0.2,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.25,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.14,
                    220.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("hardcore-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Hardcore Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Hardcore Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Hardcore Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 38, 41, 43][(i / 4) % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Hardcore Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Bright Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 61, 64]), (6.5, [56, 59, 63])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 95,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Hardcore Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Fast Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 77, 74, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.65,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Hardcore Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(keys, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(lead, 0, 0.25).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twentieth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-first demo Set (Core Library depth): a 150 BPM future
/// bass piece — synthesized half-time drums (deep kick, layered
/// clap-snare on 3, eighth hats with a last-beat roll), long
/// Operator sub-bass roots, bright sustained Wavetable pads, a
/// chance-driven 32-step pluck lead, the riser texture render,
/// and a delay return.
fn build_twenty_first_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 150.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Half-time pulse: kick on 1, layered clap-snare on 3, and a
        // ghost kick pickup in the second bar.
        add_burst(&mut drums, bar_start, 0.22, 95.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.0,
            0.18,
            210.0,
            0.22,
            0.035,
            0.8,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 2.0,
            0.12,
            1800.0,
            0.08,
            0.02,
            0.3,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.5,
                0.16,
                95.0,
                0.5,
                0.07,
                0.0,
            );
        }
        for eighth in 0..8 {
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        // 16th hat roll across the last beat.
        for roll in 0..4 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.32,
            );
        }
    }
    let drums_path = dir.join("futurebass-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Future Bass Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Future Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Future Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Half-Time Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 1.5f64, 38u8),
        (2.5, 1.0, 41),
        (4.0, 1.5, 43),
        (6.5, 1.0, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Future Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Bright Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [53, 57, 60])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 72,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Future Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Pluck Melody", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 79, 81, 79, 0, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.55,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Future Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-first demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-second demo Set (Core Library depth): a 145 BPM
/// psytrance piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, rolling 16th-note Operator
/// psy-bass with octave jumps, Wavetable chord stabs, a
/// chance-driven 32-step arp lead, the riser texture render,
/// and a delay return.
fn build_twenty_second_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 145.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                95.0,
                0.85,
                0.08,
                0.0,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.16,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.05,
                0.0,
                0.0,
                0.015,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("psytrance-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Psytrance Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Psy Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Rolling Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Psy Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Rolling Sixteenths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [38u8, 38, 50, 38, 41, 38, 50, 43][i % 8];
        set.add_note(
            bass_clip,
            Note {
                pitch,
                start: i as f64 * beat / 4.0,
                duration: beat * 0.22,
                velocity: if i % 4 == 2 { 115 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Psy Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 60, 64]), (6.5, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 88,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 55.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Psy Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Rolling Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 81, 79, 84, 81, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Psy Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-second demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-third demo Set (Core Library depth): a 160 BPM
/// footwork piece — synthesized triplet-grid drums (syncopated
/// kick, off-kilter claps, triplet hats), syncopated Operator sub
/// bass, sustained Wavetable pads, a chance-driven step pluck
/// lead, the vinyl-loop texture render, and a delay return.
fn build_twenty_third_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 160.0;
    let beat = 60.0 / tempo;
    let triplet = beat / 3.0;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Triplet grid (12 steps/bar): syncopated kick pattern with
        // the second bar shifting its last hit a triplet earlier.
        let kicks: [usize; 4] = if bar == 0 { [0, 4, 6, 9] } else { [0, 4, 7, 9] };
        for step in kicks {
            add_burst(
                &mut drums,
                bar_start + step as f64 * triplet,
                0.16,
                100.0,
                0.85,
                0.07,
                0.0,
            );
        }
        // Off-kilter claps against the kick pattern.
        for step in [3usize, 7, 10] {
            add_burst(
                &mut drums,
                bar_start + step as f64 * triplet,
                0.14,
                215.0,
                0.2,
                0.03,
                0.75,
            );
        }
        add_burst(&mut drums, bar_start + beat, 0.12, 215.0, 0.12, 0.02, 0.5);
        for step in 0..12 {
            let open = step == 11;
            add_burst(
                &mut drums,
                bar_start + step as f64 * triplet,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                if step % 3 == 0 { 0.5 } else { 0.3 },
            );
        }
    }
    let drums_path = dir.join("footwork-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Footwork Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Footwork Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Triplet Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Footwork Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Syncopated Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.8f64, 38u8),
        (1.5, 0.6, 41),
        (2.5, 0.8, 38),
        (4.0, 0.8, 39),
        (5.5, 0.6, 43),
        (6.5, 0.8, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Footwork Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Footwork Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Syncopated Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 0, 81, 79, 0, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.55,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.75,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Footwork Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-third demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-fourth demo Set (Core Library depth): a 140 BPM jersey
/// club piece — synthesized bouncing drums (syncopated kick,
/// layered clap-snares, eighth hats with a last-beat roll), long
/// Operator sub-bass roots, sustained Wavetable pads, a
/// chance-driven step pluck lead, the vinyl-loop texture render,
/// and a delay return.
fn build_twenty_fourth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Bounce kick: 1, the "and" of 3 layered under the clap,
        // and (bar 2) a ghost pickup before the loop repeats.
        add_burst(&mut drums, bar_start, 0.2, 95.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            95.0,
            0.65,
            0.08,
            0.0,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                95.0,
                0.45,
                0.06,
                0.0,
            );
        }
        // Layered clap-snares on 2 and 4.
        for b in [1.0f64, 3.0] {
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.16,
                210.0,
                0.22,
                0.03,
                0.75,
            );
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.12,
                1800.0,
                0.08,
                0.02,
                0.3,
            );
        }
        for eighth in 0..8 {
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        for roll in 0..4 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.32,
            );
        }
    }
    let drums_path = dir.join("jersey-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Jersey Club Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Jersey Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Bounce Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Jersey Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Bounce Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 1.0f64, 38u8),
        (2.5, 0.5, 41),
        (4.0, 1.0, 39),
        (6.5, 0.5, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Jersey Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 45.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Jersey Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Bounce Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 81, 0, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.55,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Jersey Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-fourth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-fifth demo Set (Core Library depth): a 140 BPM grime
/// piece — synthesized sparse half-time drums (syncopated kick,
/// snare on 3, sparse hats), short Operator square-bass stabs,
/// sustained Wavetable pads, a chance-driven step pluck lead,
/// the vinyl-loop texture render, and a delay return.
fn build_twenty_fifth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Sparse half-time pattern: kick on 1 and the "and" of 3,
        // snare on 3, ghost pickup in bar 2.
        add_burst(&mut drums, bar_start, 0.2, 95.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            95.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                95.0,
                0.45,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            if eighth % 2 == 1 {
                continue;
            }
            let open = eighth == 6;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                0.4,
            );
        }
        // One offbeat tick per bar for the grime skip.
        add_burst(
            &mut drums,
            bar_start + beat * 1.75,
            0.05,
            0.0,
            0.0,
            0.015,
            0.35,
        );
    }
    let drums_path = dir.join("grime-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Grime Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Grime Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Sparse Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Grime Square")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Bass Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.4f64, 38u8),
        (1.5, 0.4, 38),
        (2.5, 0.8, 41),
        (4.0, 0.4, 39),
        (5.5, 0.4, 43),
        (6.5, 0.8, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 115,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Grime Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [49, 52, 56])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 62,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 30.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Grime Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Sparse Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 0, 77, 0, 81, 0, 79][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 94,
                gate: 0.45,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.75,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Grime Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-fifth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-sixth demo Set (Core Library depth): a 125 BPM
/// electro-swing piece — synthesized swung drums (syncopated
/// kick, brush-snare bursts, swung eighth hats, ride pings),
/// walking eighth-note Operator bass, bright Wavetable brass
/// stabs, a chance-driven step lead, the vinyl-loop texture
/// render, and a delay return.
fn build_twenty_sixth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 125.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.2, 95.0, 0.85, 0.08, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            95.0,
            0.65,
            0.08,
            0.0,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                95.0,
                0.45,
                0.06,
                0.0,
            );
        }
        // Brushy snare bursts on 2 and 4.
        for b in [1.0f64, 3.0] {
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.18,
                190.0,
                0.18,
                0.05,
                0.7,
            );
        }
        // Swung eighth hats (odd eighths delayed) with an open close.
        for eighth in 0..8 {
            let swing = if eighth % 2 == 1 { beat * 0.06 } else { 0.0 };
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + swing,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        // Ride pings on the swung offbeats.
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0 + beat * 0.06,
                0.07,
                6000.0,
                0.08,
                0.04,
                0.06,
            );
        }
    }
    let drums_path = dir.join("electroswing-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Electro Swing Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Swing Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Swung Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Walking Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Walking Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 108 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Brass Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 60, 64]), (6.5, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 92,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 80.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Swing Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Clarinet Steps", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 79, 0, 81, 79, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 88,
                gate: 0.55,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 50.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Swing Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.25).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-sixth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-seventh demo Set (Core Library depth): a 140 BPM
/// phonk piece — synthesized dark half-time drums (syncopated
/// kick, snare on 3, sparse hats, cowbell pings), long Operator
/// sub-bass roots, sustained Wavetable pads, a chance-driven
/// sparse step pluck lead, the vinyl-loop texture render, and
/// a delay return.
fn build_twenty_seventh_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.22, 90.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            90.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                90.0,
                0.45,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            if eighth % 2 == 1 {
                continue;
            }
            let open = eighth == 6;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                0.4,
            );
        }
        // Cowbell-style pings (800/540 Hz pair) on offbeats.
        for eighth in [1.0f64, 5.0] {
            let at = bar_start + eighth * beat / 2.0;
            add_burst(&mut drums, at, 0.09, 800.0, 0.1, 0.05, 0.0);
            add_burst(&mut drums, at, 0.09, 540.0, 0.08, 0.05, 0.0);
        }
    }
    let drums_path = dir.join("phonk-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Phonk Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Phonk Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Phonk Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Dark Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 1.5f64, 36u8),
        (2.5, 1.0, 39),
        (4.0, 1.5, 41),
        (6.5, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Phonk Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 64,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 30.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Phonk Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Dark Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 0, 75, 0, 79, 0, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.45,
                repeat: if i % 8 == 3 { 2 } else { 1 },
                chance: 0.7,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Phonk Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-seventh demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-eighth demo Set (Core Library depth): a 130 BPM UK
/// funky piece — synthesized syncopated drums (off-grid kicks,
/// claps, pitched percussive bursts, swung 16th hats), syncopated
/// Operator sub-bass roots, Wavetable chord stabs, a
/// chance-driven step pluck lead, the vinyl-loop texture render,
/// and a delay return.
fn build_twenty_eighth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 130.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        let sixteenth = beat / 4.0;
        // Syncopated kicks on the 16th grid; bar 2 shifts the last
        // kick one step later.
        let kicks: [usize; 3] = if bar == 0 { [0, 6, 10] } else { [0, 6, 11] };
        for step in kicks {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.18,
                100.0,
                0.85,
                0.07,
                0.0,
            );
        }
        for step in [4usize, 12] {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.14,
                215.0,
                0.2,
                0.03,
                0.75,
            );
        }
        // Pitched percussive bursts filling the off-grid gaps.
        for (step, freq) in [(2usize, 300.0f64), (7, 260.0), (9, 340.0), (14, 300.0)] {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.09,
                freq,
                0.18,
                0.04,
                0.15,
            );
        }
        // Swung 16th hats (odd 16ths delayed), open at the bar end.
        for step in 0..16 {
            let swing = if step % 2 == 1 { beat * 0.03 } else { 0.0 };
            let open = step == 15;
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth + swing,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                if step % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("ukfunky-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "UK Funky Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Funky Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Syncopated Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Funky Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Syncopated Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.8f64, 38u8),
        (1.5, 0.5, 41),
        (2.75, 0.8, 38),
        (4.0, 0.8, 39),
        (5.5, 0.5, 43),
        (6.75, 0.8, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 110,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Funky Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Chord Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 60, 64]), (6.75, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.4,
                    velocity: 88,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 55.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Funky Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Funky Pluck Steps", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 0, 77, 79, 0, 81, 79, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.55,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.8,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Funky Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-eighth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Twenty-ninth demo Set (Core Library depth): a 95 BPM
/// chillwave piece — synthesized soft half-time drums (gentle
/// kick, brush snare, swung hats), long Operator sub-bass roots,
/// sustained Wavetable pads, a chance-driven step arp lead, the
/// vinyl-loop texture render, and a delay return.
fn build_twenty_ninth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 95.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.22, 95.0, 0.7, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            95.0,
            0.5,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            200.0,
            0.16,
            0.04,
            0.6,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                95.0,
                0.35,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            let swing = if eighth % 2 == 1 { beat * 0.04 } else { 0.0 };
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + swing,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.35 } else { 0.22 },
            );
        }
    }
    let drums_path = dir.join("chillwave-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Chillwave Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Chill Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Chill Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 2.0f64, 41u8),
        (3.0, 1.0, 44),
        (4.0, 2.0, 46),
        (7.0, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 100,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Chill Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dreamy Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 68,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 25.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Chill Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Dreamy Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 79, 77, 74, 72, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 82,
                gate: 0.8,
                repeat: if i % 8 == 7 { 2 } else { 1 },
                chance: 0.65,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Chill Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.35).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.25).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "twenty-ninth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirtieth demo Set (Core Library depth): an 80 BPM vaporwave
/// piece — synthesized soft half-time drums (gentle syncopated
/// kick, brush snare, swung hats), long Operator sub-bass roots,
/// sustained Wavetable pads, a chance-driven slow step arp lead,
/// the vinyl-loop texture render, and a delay return.
fn build_thirtieth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 80.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.25, 90.0, 0.7, 0.1, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.2,
            90.0,
            0.5,
            0.09,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.18,
            200.0,
            0.16,
            0.04,
            0.6,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.16,
                90.0,
                0.35,
                0.07,
                0.0,
            );
        }
        for eighth in 0..8 {
            let swing = if eighth % 2 == 1 { beat * 0.05 } else { 0.0 };
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0 + swing,
                if open { 0.35 } else { 0.06 },
                0.0,
                0.0,
                if open { 0.18 } else { 0.015 },
                if eighth % 2 == 0 { 0.35 } else { 0.22 },
            );
        }
    }
    let drums_path = dir.join("vaporwave-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Vaporwave Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Vapor Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Slow Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Vapor Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 2.0f64, 41u8),
        (3.0, 1.0, 44),
        (4.0, 2.0, 46),
        (7.0, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 100,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 2.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Vapor Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Lush Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 20.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Vapor Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Slow Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 79, 77, 74, 72, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 82,
                gate: 0.9,
                repeat: if i % 8 == 7 { 2 } else { 1 },
                chance: 0.6,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Vapor Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.35).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.25).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirtieth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-first demo Set (Core Library depth): a 180 BPM
/// breakcore piece — synthesized chopped drums (irregular kick
/// and snare bursts on a 16th grid, pitched percussion), staccato
/// Operator sub-bass stabs, sustained Wavetable pads, a
/// chance-driven glitchy step arp lead, the riser texture render,
/// and a delay return.
fn build_thirty_first_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 180.0;
    let beat = 60.0 / tempo;
    let sixteenth = beat / 4.0;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Chopped kick/snare patterns; bar 2 adds extra hits.
        let kicks: &[usize] = if bar == 0 {
            &[0, 3, 7, 10]
        } else {
            &[0, 3, 6, 11, 14]
        };
        for step in kicks {
            add_burst(
                &mut drums,
                bar_start + *step as f64 * sixteenth,
                0.14,
                100.0,
                0.85,
                0.06,
                0.05,
            );
        }
        let snares: &[usize] = if bar == 0 {
            &[4, 12, 14]
        } else {
            &[4, 8, 12, 15]
        };
        for step in snares {
            add_burst(
                &mut drums,
                bar_start + *step as f64 * sixteenth,
                0.12,
                210.0,
                0.22,
                0.03,
                0.75,
            );
        }
        for step in 0..16 {
            let open = step == 15;
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                if open { 0.2 } else { 0.04 },
                0.0,
                0.0,
                if open { 0.1 } else { 0.012 },
                if step % 4 == 0 { 0.4 } else { 0.25 },
            );
        }
        // Pitched chopped bursts in the gaps.
        for (step, freq) in [(2usize, 320.0f64), (9, 280.0), (13, 380.0)] {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.07,
                freq,
                0.16,
                0.03,
                0.2,
            );
        }
    }
    let drums_path = dir.join("breakcore-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Breakcore Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Breakcore Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Chopped Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Breakcore Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Staccato Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.5f64, 38u8),
        (1.5, 0.4, 41),
        (2.75, 0.6, 38),
        (4.0, 0.5, 39),
        (5.5, 0.4, 43),
        (6.75, 0.6, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Breakcore Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Glitch Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Chopped Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 0, 81, 79, 0, 84, 81][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.5,
                repeat: if i % 8 == 4 { 3 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Breakcore Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-first demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-second demo Set (Core Library depth): a 170 BPM
/// nightcore piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, driving eighth-note Operator
/// bass, bright sustained Wavetable pads, a chance-driven
/// high 32-step arp lead with repeats, the riser texture render,
/// and a delay return.
fn build_thirty_second_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 170.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.18,
                100.0,
                0.85,
                0.07,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.25,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.14,
                    220.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("nightcore-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Nightcore Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Nightcore Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Nightcore Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 110 } else { 86 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Nightcore Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Bright Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [57u8, 61, 64]), (4.0, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 72,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Nightcore Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "High Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [86u8, 89, 93, 91, 89, 86, 84, 86][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 90,
                gate: 0.65,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Nightcore Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-second demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-third demo Set (Core Library depth): a 140 BPM riddim
/// piece — synthesized half-time drums (syncopated kick, snare
/// on 3, sparse eighth hats), staccato Operator sub-bass stabs,
/// sustained Wavetable pads, a chance-driven sparse step pluck
/// lead, the vinyl-loop texture render, and a delay return.
fn build_thirty_third_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.22, 90.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            90.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                90.0,
                0.45,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            if eighth % 2 == 1 {
                continue;
            }
            let open = eighth == 6;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                0.4,
            );
        }
        for roll in 0..4 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.3,
            );
        }
    }
    let drums_path = dir.join("riddim-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Riddim Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Riddim Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Riddim Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Staccato Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.4f64, 36u8),
        (1.5, 0.3, 39),
        (2.5, 0.6, 36),
        (4.0, 0.4, 41),
        (5.5, 0.3, 43),
        (6.5, 0.6, 39),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 115,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Riddim Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 64,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Riddim Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Sparse Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 0, 75, 79, 0, 77, 0][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.45,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.7,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Riddim Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-third demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-fourth demo Set (Core Library depth): a 128 BPM
/// complextro piece — synthesized four-on-the-floor drums with
/// chopped pitched bursts, syncopated Operator sub-bass stabs,
/// short Wavetable chord chops, a chance-driven step arp lead
/// with triple repeats, the riser texture render, and a delay
/// return.
fn build_thirty_fourth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 128.0;
    let beat = 60.0 / tempo;
    let sixteenth = beat / 4.0;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.28,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        // Chopped pitched bursts jumping around the 16th grid.
        for (step, freq) in [(3usize, 660.0f64), (6, 880.0), (11, 740.0), (14, 990.0)] {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.08,
                freq,
                0.14,
                0.04,
                0.05,
            );
        }
        for step in 0..16 {
            add_burst(
                &mut drums,
                bar_start + step as f64 * sixteenth,
                0.04,
                0.0,
                0.0,
                0.012,
                if step % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("complextro-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Complextro Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Complextro Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Chopped Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Complextro Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Syncopated Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.4f64, 38u8),
        (1.5, 0.3, 41),
        (2.5, 0.4, 38),
        (3.75, 0.3, 43),
        (4.0, 0.4, 39),
        (5.5, 0.3, 42),
        (6.5, 0.4, 46),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Chop Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Short Chops", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [
        (2.5f64, [57u8, 60, 64]),
        (3.75, [59, 62, 66]),
        (6.5, [55, 59, 62]),
    ] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.18,
                    velocity: 96,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 80.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Complextro Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Chopped Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 81, 79, 84, 81, 0, 79, 77][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 92,
                gate: 0.5,
                repeat: if i % 8 == 3 {
                    3
                } else if i % 8 == 6 {
                    2
                } else {
                    1
                },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Complextro Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-fourth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-fifth demo Set (Core Library depth): a 140 BPM
/// chiptune piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, driving eighth-note Operator
/// bass square stabs, sustained Wavetable chord tones, a
/// chance-driven high 32-step arp lead with repeats, the riser
/// texture render, and a delay return.
fn build_thirty_fifth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.18,
                110.0,
                0.85,
                0.07,
                0.1,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.25,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.14,
                    220.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("chiptune-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Chiptune Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Chip Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Chip Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Square Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Chip Chords")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Square Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [57u8, 60, 64]), (4.0, [55, 59, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 76,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 85.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Chip Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "High Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [86u8, 89, 93, 96, 93, 89, 86, 84][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 94,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.95,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 90.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Chip Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-fifth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-sixth demo Set (Core Library depth): a 150 BPM
/// hardstyle piece — synthesized four-on-the-floor drums with
/// reverse-bass bursts, offbeat open hats and claps, driving
/// eighth-note Operator bass, bright Wavetable screech stabs,
/// a chance-driven 32-step arp lead, the riser texture render,
/// and a delay return.
fn build_thirty_sixth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 150.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                120.0,
                0.9,
                0.08,
                0.15,
            );
            // Reverse-bass ghost: pitched burst on the offbeat.
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.12,
                220.0 + b as f64 * 45.0,
                0.22,
                0.05,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat * 0.75,
                0.25,
                0.0,
                0.0,
                0.18,
                0.4,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    220.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("hardstyle-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Hardstyle Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Hardstyle Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Hardstyle Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Screech Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Bright Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [57u8, 61, 64]), (6.5, [56, 59, 63])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.35,
                    velocity: 96,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 85.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Hardstyle Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Fast Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 77, 74, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Hardstyle Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-sixth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-seventh demo Set (Core Library depth): a 175 BPM
/// drumstep piece — synthesized half-time drums (rolling kicks,
/// snare on 3, 16th hats), staccato Operator wobble-bass stabs,
/// sustained Wavetable pads, a chance-driven step arp lead, the
/// riser texture render, and a delay return.
fn build_thirty_seventh_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 175.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        // Rolling kicks with half-time snare on 3 and a ghost
        // pickup in bar 2.
        add_burst(&mut drums, bar_start, 0.18, 95.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            95.0,
            0.7,
            0.07,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.14,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.12,
                95.0,
                0.5,
                0.06,
                0.0,
            );
        }
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.25 } else { 0.04 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.012 },
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("drumstep-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Drumstep Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Drumstep Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Drumstep Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Wobble Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 0.5f64, 38u8),
        (1.5, 0.4, 41),
        (2.5, 0.7, 38),
        (4.0, 0.5, 39),
        (5.5, 0.4, 43),
        (6.5, 0.7, 41),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Drumstep Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Drumstep Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Fast Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.55,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Drumstep Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-seventh demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-eighth demo Set (Core Library depth): a 174 BPM
/// neurofunk piece — synthesized rolling drums (syncopated
/// kick, half-time snares, 16th hats, ride pings), long Operator
/// reese-style sub roots, sustained Wavetable pads, a
/// chance-driven sparse step arp lead, the riser texture render,
/// and a delay return.
fn build_thirty_eighth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 174.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.18, 95.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            95.0,
            0.7,
            0.07,
            0.0,
        );
        for b in [1.0f64, 3.0] {
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.14,
                205.0,
                0.22,
                0.03,
                0.75,
            );
        }
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.07,
                205.0,
                0.07,
                0.015,
                0.35,
            );
        }
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.07,
                6000.0,
                0.08,
                0.04,
                0.06,
            );
        }
    }
    let drums_path = dir.join("neurofunk-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Neurofunk Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Neuro Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Rolling Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Neuro Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Long Reese Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, root) in [
        (0.0f64, 2.0f64, 36u8),
        (3.0, 1.0, 39),
        (4.0, 2.0, 41),
        (7.0, 1.0, 43),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Neuro Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 64,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Neuro Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Dark Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 75, 79, 0, 77, 74, 0][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.5,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.7,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Neuro Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-eighth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Thirty-ninth demo Set (Core Library depth): a 120 BPM
/// darksynth piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, driving eighth-note Operator
/// bass stabs, short Wavetable minor chord stabs, a
/// chance-driven 32-step arp lead, the riser texture render,
/// and a delay return.
fn build_thirty_ninth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 120.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("darksynth-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Darksynth Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Dark Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Dark Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 112 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Dark Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Minor Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(2.5f64, [50u8, 53, 57]), (6.5, [48, 52, 55])] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.35,
                    velocity: 92,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Dark Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Minor Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Dark Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "thirty-ninth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fortieth demo Set (Core Library depth): a 115 BPM synthpop
/// piece — synthesized four-on-the-floor drums with offbeat open
/// hats and claps, driving eighth-note Operator bass, bright
/// sustained Wavetable pads, a sung-style MIDI pluck melody, the
/// riser texture render, and a delay return.
fn build_fortieth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 115.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("synthpop-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Synthpop Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Synthpop Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Synthpop Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [41u8, 44, 46, 43][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: if i % 2 == 0 { 108 } else { 86 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Synthpop Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Bright Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 72,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Pop Melody")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_clip(lead, "Sung Pluck", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, pitch) in [
        (0.0f64, 1.0f64, 74u8),
        (1.0, 0.5, 77),
        (1.5, 0.5, 81),
        (2.0, 1.0, 79),
        (3.0, 1.0, 77),
        (4.0, 1.0, 74),
        (5.0, 0.5, 72),
        (5.5, 0.5, 74),
        (6.0, 2.0, 77),
    ] {
        set.add_note(
            lead_clip,
            Note {
                pitch,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.9,
                velocity: 94,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Synthpop Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fortieth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-first demo Set (Core Library depth): a 120 BPM Italo
/// disco piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, octave-jumping 16th-note
/// Operator bass, sustained Wavetable pads, a chance-driven
/// 32-step arp lead, the riser texture render, and a delay return.
fn build_forty_first_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 120.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("italo-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Italo Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Italo Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Italo Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Octave Sixteenths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let bar_root = [38u8, 41][(i / 16) % 2];
        let pitch = bar_root + if i % 2 == 1 { 12 } else { 0 };
        set.add_note(
            bass_clip,
            Note {
                pitch,
                start: i as f64 * beat / 4.0,
                duration: beat * 0.22,
                velocity: if i % 4 == 0 { 112 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Italo Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [53, 57, 60])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 55.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Italo Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Disco Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.65,
                repeat: if i % 8 == 6 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Italo Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-first demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-second demo Set (Core Library depth): a 128 BPM
/// Melbourne bounce piece — synthesized four-on-the-floor
/// drums with offbeat open hats and claps, offbeat pumping
/// eighth-note Operator bass, sustained Wavetable pads, a
/// chance-driven 32-step pluck arp lead, the riser texture
/// render, and a delay return.
fn build_forty_second_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 128.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.28,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("melbourne-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Melbourne Bounce Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Melbourne Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Bounce Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Melbourne Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Offbeat Pump", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: (i as f64 + 0.5) * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Melbourne Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [53, 57, 60])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Melbourne Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Bounce Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Melbourne Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-second demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-third demo Set (Core Library depth): a 128 BPM
/// progressive house piece — synthesized four-on-the-floor
/// drums with offbeat open hats and claps, offbeat pumping
/// eighth-note Operator bass, sustained Wavetable pads, a
/// sung-style MIDI pluck melody, the riser texture render,
/// and a delay return.
fn build_forty_third_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 128.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("progressivehouse-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Progressive House Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Progressive Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Progressive Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Offbeat Pump", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [41u8, 44, 46, 43][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: (i as f64 + 0.5) * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 108 } else { 86 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Progressive Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 70,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Progressive Lead")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_clip(lead, "Sung Melody", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, dur_beats, pitch) in [
        (0.0f64, 1.0f64, 74u8),
        (1.0, 0.5, 77),
        (1.5, 0.5, 81),
        (2.0, 1.0, 79),
        (3.0, 1.0, 77),
        (4.0, 1.0, 75),
        (5.0, 0.5, 79),
        (5.5, 0.5, 81),
        (6.0, 2.0, 79),
    ] {
        set.add_note(
            lead_clip,
            Note {
                pitch,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.9,
                velocity: 92,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Progressive Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-third demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-fourth demo Set (Core Library depth): a 128 BPM
/// big room piece — synthesized four-on-the-floor drums with
/// punchy kicks, offbeat open hats and claps, offbeat pumping
/// eighth-note Operator bass, bright Wavetable drop stabs,
/// a chance-driven 32-step arp lead, the riser texture render,
/// and a delay return.
fn build_forty_fourth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 128.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.22,
                80.0,
                0.95,
                0.09,
                0.1,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.3,
                0.0,
                0.0,
                0.2,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("bigroom-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Big Room Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Big Room Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Big Room Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Offbeat Pump", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 41, 43, 46][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: (i as f64 + 0.5) * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let keys = set.add_track(TrackKind::Midi);
    set.rename_track(keys, "Drop Stabs")
        .map_err(|e| e.to_string())?;
    let keys_clip = set
        .add_clip(keys, "Bright Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [
        (0.0f64, [57u8, 61, 64]),
        (2.5, [57, 61, 64]),
        (4.0, [56, 59, 63]),
        (6.5, [56, 59, 63]),
    ] {
        for p in chord {
            set.add_note(
                keys_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 0.35,
                    velocity: 96,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 85.0;
        }
        set.add_device(keys, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Big Room Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Drop Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Big Room Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(keys, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-fourth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-fifth demo Set (Core Library depth): a 174 BPM
/// techstep piece — synthesized sparse rolling drums
/// (syncopated kick, half-time snares, 16th hats, ride pings),
/// pulsing eighth-note Operator sub-bass, sustained dark
/// Wavetable pads, a chance-driven sparse step arp lead, the
/// riser texture render, and a delay return.
fn build_forty_fifth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 174.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.18, 95.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            95.0,
            0.7,
            0.07,
            0.0,
        );
        for b in [1.0f64, 3.0] {
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.14,
                205.0,
                0.22,
                0.03,
                0.75,
            );
        }
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.07,
                205.0,
                0.07,
                0.015,
                0.35,
            );
        }
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.07,
                6000.0,
                0.08,
                0.04,
                0.06,
            );
        }
    }
    let drums_path = dir.join("techstep-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Techstep Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Techstep Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Rolling Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Tech Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Pulsing Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [36u8, 36, 39, 41][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 4 == 0 { 112 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Tech Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 64,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Tech Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Dark Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 75, 79, 0, 77, 74, 0][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.5,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.65,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Tech Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-fifth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-sixth demo Set (Core Library depth): a 185 BPM
/// crossbreed piece — synthesized hardcore-meets-drum-and-bass
/// drums (four-on-the-floor kicks, snares on 2 and 4, 16th hats),
/// driving eighth-note Operator bass stabs, sustained dark
/// Wavetable pads, a chance-driven 32-step arp lead, the riser
/// texture render, and a delay return.
fn build_forty_sixth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 185.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.16,
                120.0,
                0.9,
                0.06,
                0.25,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.13,
                    215.0,
                    0.22,
                    0.03,
                    0.75,
                );
            }
        }
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.14,
            120.0,
            0.6,
            0.06,
            0.2,
        );
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.25 } else { 0.04 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.012 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
    }
    let drums_path = dir.join("crossbreed-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Crossbreed Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Crossbreed Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Hardcore Breaks", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Crossbreed Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [36u8, 39, 41, 44][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 114 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Crossbreed Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 45.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Crossbreed Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Fast Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 75, 79, 82, 79, 77, 74, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.55,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Crossbreed Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-sixth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-seventh demo Set (Core Library depth): a 175 BPM
/// jump-up piece — synthesized rolling drums (syncopated kick,
/// half-time snares with ghost hit, 16th hats, ride pings),
/// driving eighth-note Operator bass stabs, sustained dark
/// Wavetable pads, a chance-driven 32-step arp lead, the riser
/// texture render, and a delay return.
fn build_forty_seventh_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 175.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.18, 95.0, 0.85, 0.07, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.16,
            95.0,
            0.7,
            0.07,
            0.0,
        );
        for b in [1.0f64, 3.0] {
            add_burst(
                &mut drums,
                bar_start + b * beat,
                0.14,
                205.0,
                0.22,
                0.03,
                0.75,
            );
        }
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.07,
                205.0,
                0.07,
                0.015,
                0.35,
            );
        }
        for sixteenth in 0..16 {
            let open = sixteenth == 14;
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if sixteenth % 4 == 0 { 0.5 } else { 0.3 },
            );
        }
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.07,
                6000.0,
                0.08,
                0.04,
                0.06,
            );
        }
    }
    let drums_path = dir.join("jumpup-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Jump-Up Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Jump-Up Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Rolling Break", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Jump-Up Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [36u8, 39, 41, 44][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 2 == 0 { 112 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Jump-Up Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 64,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Jump-Up Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Fast Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 75, 79, 82, 79, 77, 75, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.55,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Jump-Up Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-seventh demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-eighth demo Set (Core Library depth): a 135 BPM
/// bassline piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, syncopated eighth-note Operator
/// sub-bass, sustained Wavetable pads, a chance-driven 32-step
/// pluck arp lead, the riser texture render, and a delay return.
fn build_forty_eighth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 135.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.28,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("bassline-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Bassline Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Bassline Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Bassline Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Syncopated Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [38u8, 38, 41, 43][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.44,
                velocity: if i % 4 == 2 { 115 } else { 92 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 4.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Bassline Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Sustained Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [50u8, 53, 57]), (4.0, [53, 57, 60])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 68,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 45.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Bassline Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Pluck Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Bassline Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-eighth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Forty-ninth demo Set (Core Library depth): a 140 BPM UK
/// drill piece — synthesized sparse half-time drums (syncopated
/// kick, snare on 3, eighth hats with a triplet roll), sliding
/// Operator sub-bass notes, sustained dark Wavetable pads, a
/// chance-driven sparse step pluck lead, the vinyl-loop texture
/// render, and a delay return.
fn build_forty_ninth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.22, 90.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            90.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                90.0,
                0.45,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            if eighth % 2 == 1 {
                continue;
            }
            let open = eighth == 6;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.25 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.12 } else { 0.015 },
                0.4,
            );
        }
        // Triplet hat roll across the last beat.
        for roll in 0..3 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 3.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.32,
            );
        }
    }
    let drums_path = dir.join("ukdrill-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "UK Drill Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Drill Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Drill Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Sliding Roots", loop_seconds)
        .map_err(|e| e.to_string())?;
    // Stepwise pitch moves stand in for 808 slides between notes.
    for (start_beat, dur_beats, pitch) in [
        (0.0f64, 1.0f64, 36u8),
        (1.0, 0.5, 38),
        (1.5, 1.0, 39),
        (2.5, 0.5, 41),
        (3.0, 1.0, 43),
        (4.0, 1.0, 38),
        (5.0, 0.5, 39),
        (5.5, 1.0, 41),
        (6.5, 0.5, 43),
        (7.0, 1.0, 44),
    ] {
        set.add_note(
            bass_clip,
            Note {
                pitch,
                start: start_beat * beat,
                duration: dur_beats * beat * 0.95,
                velocity: 112,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Drill Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 62,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 35.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Drill Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Sparse Pluck", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 0, 75, 0, 79, 77, 0, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: if pitch == 0 { None } else { Some(pitch) },
                velocity: 90,
                gate: 0.5,
                repeat: if i % 8 == 5 { 2 } else { 1 },
                chance: 0.65,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 60.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Vinyl Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Vinyl Loop", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("vinyl-loop.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Drill Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "forty-ninth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fiftieth demo Set (Core Library depth): a 135 BPM Eurodance
/// piece — synthesized four-on-the-floor drums with offbeat
/// open hats and claps, octave-jumping eighth-note Operator
/// bass, sustained bright Wavetable pads, a chance-driven
/// 32-step arp lead, the riser texture render, and a delay return.
fn build_fiftieth_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 135.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.2,
                100.0,
                0.85,
                0.08,
                0.05,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.28,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.15,
                    215.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("eurodance-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Eurodance Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Eurodance Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Eurodance Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Octave Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let bar_root = [41u8, 44][(i / 8) % 2];
        let root = bar_root + if i % 2 == 1 { 12 } else { 0 };
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.44,
                velocity: if i % 4 == 0 { 112 } else { 92 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.5;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Eurodance Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Bright Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 72,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 70.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Eurodance Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Hands-Up Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [74u8, 77, 81, 84, 81, 79, 77, 74][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.65,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.9,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 75.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Eurodance Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fiftieth demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fifty-first demo Set (Core Library depth): a 140 BPM
/// dubstep piece — synthesized half-time drums (syncopated
/// kick, snare on 3, eighth hats with last-beat roll), driving
/// eighth-note Operator wobble-bass stabs, sustained dark
/// Wavetable pads, a chance-driven 32-step arp lead, the riser
/// texture render, and a delay return.
fn build_fifty_first_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 140.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        add_burst(&mut drums, bar_start, 0.22, 90.0, 0.85, 0.09, 0.0);
        add_burst(
            &mut drums,
            bar_start + beat * 2.5,
            0.18,
            90.0,
            0.65,
            0.08,
            0.0,
        );
        add_burst(
            &mut drums,
            bar_start + beat * 3.0,
            0.16,
            210.0,
            0.22,
            0.03,
            0.75,
        );
        if bar == 1 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.75,
                0.14,
                90.0,
                0.45,
                0.06,
                0.0,
            );
        }
        for eighth in 0..8 {
            let open = eighth == 7;
            add_burst(
                &mut drums,
                bar_start + eighth as f64 * beat / 2.0,
                if open { 0.3 } else { 0.05 },
                0.0,
                0.0,
                if open { 0.15 } else { 0.015 },
                if eighth % 2 == 0 { 0.45 } else { 0.3 },
            );
        }
        for roll in 0..4 {
            add_burst(
                &mut drums,
                bar_start + beat * 3.0 + roll as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                0.32,
            );
        }
    }
    let drums_path = dir.join("dubstep-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Dubstep Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Dubstep Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Half-Time Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Dubstep Sub")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Wobble Stabs", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [36u8, 36, 39, 41][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.42,
                velocity: if i % 4 == 0 { 114 } else { 90 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 5.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Dubstep Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Dark Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [48u8, 51, 55]), (4.0, [46, 50, 53])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 66,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 40.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Dubstep Arp")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "Wobble Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [72u8, 75, 79, 82, 79, 77, 75, 72][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.55,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.85,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 65.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Dubstep Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fifty-first demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Fifty-second demo Set (Core Library depth): a 160 BPM
/// hyperpop piece — synthesized four-on-the-floor drums with
/// offbeat open hats and claps, driving eighth-note Operator
/// sub-bass, sustained bright Wavetable pads, a chance-driven
/// high 32-step pluck arp lead, the riser texture render, and
/// a delay return.
fn build_fifty_second_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, Step, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 160.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let noise_at = |i: usize, seed: u64| -> f32 {
        let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (((x >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0) as f32
    };
    let loop_seconds = beat * 8.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    let add_burst = |drums: &mut ableton_audio::Mixdown,
                     at: f64,
                     dur: f64,
                     freq: f64,
                     amp: f32,
                     tau: f64,
                     noise_amt: f32| {
        let s0 = (at * sr as f64) as usize;
        let n = (dur * sr as f64) as usize;
        for i in 0..n {
            if s0 + i >= drums.left.len() {
                break;
            }
            let t = i as f64 / sr as f64;
            let v = (2.0 * std::f64::consts::PI * freq * t).sin() as f32
                * amp
                * (-t / tau).exp() as f32
                + noise_at(s0 + i, 0x51a5) * noise_amt * (-t / (tau * 0.6)).exp() as f32;
            drums.left[s0 + i] += v;
            drums.right[s0 + i] += v;
        }
    };
    for bar in 0..2 {
        let bar_start = bar as f64 * beat * 4.0;
        for b in 0..4 {
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat,
                0.18,
                110.0,
                0.85,
                0.07,
                0.1,
            );
            add_burst(
                &mut drums,
                bar_start + b as f64 * beat + beat / 2.0,
                0.25,
                0.0,
                0.0,
                0.18,
                0.45,
            );
            if b == 1 || b == 3 {
                add_burst(
                    &mut drums,
                    bar_start + b as f64 * beat,
                    0.14,
                    220.0,
                    0.2,
                    0.03,
                    0.75,
                );
            }
        }
        for sixteenth in 0..16 {
            add_burst(
                &mut drums,
                bar_start + sixteenth as f64 * beat / 4.0,
                0.04,
                0.0,
                0.0,
                0.012,
                if sixteenth % 4 == 0 { 0.45 } else { 0.28 },
            );
        }
    }
    let drums_path = dir.join("hyperpop-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Hyperpop Demo".to_string());
    set.set_loop(true, 0.0, 32.0).map_err(|e| e.to_string())?;

    let drums_track = set.add_track(TrackKind::Audio);
    set.rename_track(drums_track, "Hyperpop Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Four Floor", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Hyperpop Bass")
        .map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Driving Eighths", loop_seconds)
        .map_err(|e| e.to_string())?;
    for i in 0..16usize {
        let root = [41u8, 44, 46, 48][i % 4];
        set.add_note(
            bass_clip,
            Note {
                pitch: root,
                start: i as f64 * beat / 2.0,
                duration: beat * 0.44,
                velocity: if i % 2 == 0 { 110 } else { 88 },
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut op) = ableton_devices::default_state("operator") {
        op.values[0] = 0.5;
        op.values[1] = 3.0;
        set.add_device(bass, op).map_err(|e| e.to_string())?;
    }

    let pad = set.add_track(TrackKind::Midi);
    set.rename_track(pad, "Hyperpop Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad, "Bright Chords", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (start_beat, chord) in [(0.0f64, [53u8, 57, 60]), (4.0, [55, 58, 62])] {
        for p in chord {
            set.add_note(
                pad_clip,
                Note {
                    pitch: p,
                    start: start_beat * beat,
                    duration: beat * 3.8,
                    velocity: 72,
                },
            )
            .map_err(|e| e.to_string())?;
        }
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 80.0;
        }
        set.add_device(pad, wt).map_err(|e| e.to_string())?;
    }

    let lead = set.add_track(TrackKind::Midi);
    set.rename_track(lead, "Hyperpop Pluck")
        .map_err(|e| e.to_string())?;
    let lead_clip = set
        .add_step_clip(lead, "High Pluck Arp", 32)
        .map_err(|e| e.to_string())?;
    for i in 0..32usize {
        let pitch = [86u8, 89, 93, 96, 93, 91, 89, 86][i % 8];
        set.set_step(
            lead_clip,
            i,
            Step {
                pitch: Some(pitch),
                velocity: 92,
                gate: 0.6,
                repeat: if i % 8 == 4 { 2 } else { 1 },
                chance: 0.95,
                shift_beats: 0.0,
            },
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(mut wt) = ableton_devices::default_state("wavetable") {
        if !wt.values.is_empty() {
            wt.values[0] = 85.0;
        }
        set.add_device(lead, wt).map_err(|e| e.to_string())?;
    }

    let texture = set.add_track(TrackKind::Audio);
    set.rename_track(texture, "Riser Texture")
        .map_err(|e| e.to_string())?;
    let texture_clip = set
        .add_clip(texture, "Riser", 2.0)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(
        texture_clip,
        Some(dir.join("riser.wav").to_string_lossy().to_string()),
    )
    .map_err(|e| e.to_string())?;
    set.set_clip_warp(texture_clip, tempo)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Hyperpop Delay")
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("delay") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(lead, 0, 0.3).map_err(|e| e.to_string())?;
    set.set_send(pad, 0, 0.2).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "fifty-second demo song, {} tracks, written to {} (drums {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display()
    ))
}

/// Build the demo song: a generated drums loop, a MIDI bass line, a pad tone,
/// a return reverb send, a volume fade and a 4-bar loop brace. All audio is
/// synthesised here; no samples ship with the project.
fn build_demo(path: PathBuf) -> Result<String, String> {
    use ableton_model::{Note, TrackKind};
    let sr = ableton_audio::SAMPLE_RATE;
    let tempo = 124.0;
    let beat = 60.0 / tempo;
    let dir = path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // Drums loop: decaying kick sine on every beat, short tick offbeat.
    let loop_seconds = beat * 4.0;
    let frames = (loop_seconds * sr as f64).round() as usize;
    let mut drums = ableton_audio::Mixdown::with_capacity(sr, frames);
    drums.left.resize(frames, 0.0);
    drums.right.resize(frames, 0.0);
    for b in 0..8 {
        let at = ((b as f64 * beat / 2.0) * sr as f64).round() as usize;
        let kick = b % 2 == 0;
        let len = if kick {
            (0.12 * sr as f64) as usize
        } else {
            (0.03 * sr as f64) as usize
        };
        let freq = if kick { 150.0 } else { 6000.0 };
        let amp = if kick { 0.8 } else { 0.3 };
        for i in 0..len {
            let idx = at + i;
            if idx >= frames {
                break;
            }
            let decay = (-(i as f64) / (0.04 * sr as f64)).exp() as f32;
            let sample = (2.0 * std::f64::consts::PI * freq * i as f64 / sr as f64).sin() as f32
                * amp
                * decay;
            drums.left[idx] += sample;
            drums.right[idx] += sample;
        }
    }
    let drums_path = dir.join("demo-drums.wav");
    ableton_audio::write_wav(&drums_path, &drums).map_err(|e| e.to_string())?;

    let (pad, _) = ableton_audio::render_tone(
        220.0,
        (loop_seconds * sr as f64).round() as usize,
        sr,
        0.35,
        ableton_audio::BLOCK,
    );
    let pad_path = dir.join("demo-pad.wav");
    ableton_audio::write_wav(&pad_path, &pad).map_err(|e| e.to_string())?;

    let mut set = LiveSet::new();
    set.set_tempo(tempo).map_err(|e| e.to_string())?;
    set.edit(|s| s.name = "Demo Song".to_string());
    set.set_loop(true, 0.0, 16.0).map_err(|e| e.to_string())?;

    let drums_track = set.state().tracks[0].id;
    set.rename_track(drums_track, "Drums")
        .map_err(|e| e.to_string())?;
    let drums_clip = set
        .add_clip(drums_track, "Drums Loop", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(drums_clip, Some(drums_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.set_clip_warp(drums_clip, tempo)
        .map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("utility") {
        set.add_device(drums_track, state)
            .map_err(|e| e.to_string())?;
        set.set_device_param(drums_track, 0, 0, -3.0)
            .map_err(|e| e.to_string())?;
    }

    let bass = set.add_track(TrackKind::Midi);
    set.rename_track(bass, "Bass").map_err(|e| e.to_string())?;
    let bass_clip = set
        .add_clip(bass, "Bass Line", loop_seconds)
        .map_err(|e| e.to_string())?;
    for (step, pitch) in [36u8, 36, 39, 41, 36, 36, 43, 41].iter().enumerate() {
        set.add_note(
            bass_clip,
            Note {
                pitch: *pitch,
                start: step as f64 * beat / 2.0,
                duration: beat * 0.45,
                velocity: 100,
            },
        )
        .map_err(|e| e.to_string())?;
    }

    let pad_track = set.add_track(TrackKind::Audio);
    set.rename_track(pad_track, "Pad")
        .map_err(|e| e.to_string())?;
    let pad_clip = set
        .add_clip(pad_track, "Pad Tone", loop_seconds)
        .map_err(|e| e.to_string())?;
    set.set_clip_source(pad_clip, Some(pad_path.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())?;
    set.add_automation_point(pad_track, "volume", 0.0, 0.0)
        .map_err(|e| e.to_string())?;
    set.add_automation_point(pad_track, "volume", loop_seconds, -12.0)
        .map_err(|e| e.to_string())?;

    let ret = set.add_track(TrackKind::Return);
    set.rename_track(ret, "Reverb").map_err(|e| e.to_string())?;
    if let Some(state) = ableton_devices::default_state("reverb") {
        set.add_device(ret, state).map_err(|e| e.to_string())?;
    }
    set.set_send(pad_track, 0, 0.3).map_err(|e| e.to_string())?;

    write_set(path.clone(), &set)?;
    Ok(format!(
        "demo song, {} tracks, written to {} (drums {}, pad {})",
        set.state().tracks.len(),
        path.display(),
        drums_path.display(),
        pad_path.display()
    ))
}

fn load(path: &str) -> Result<LiveSet, String> {
    let file = PathBuf::from(path);
    let bytes = std::fs::read(&file).map_err(|e| format!("{path}: {e}"))?;
    if ableton_model::als::is_als_path(&file) || ableton_model::als::is_gzip(&bytes) {
        let imported =
            ableton_model::als::read_bytes(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let name = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported");
        return Ok(imported.to_set(name));
    }
    let text = String::from_utf8(bytes).map_err(|e| format!("{path}: {e}"))?;
    LiveSet::from_json(&text).map_err(|e| e.to_string())
}

fn write_set(path: PathBuf, set: &LiveSet) -> Result<(), String> {
    if ableton_model::als::is_als_path(&path) {
        return Err(format!(
            "{}: an .als file is read only; import it first",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&path, set.to_json()).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_demo_generates_indexed_content() {
        let dir =
            std::env::temp_dir().join(format!("ableton-library-demo-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_library_demo(&dir).unwrap();
        let items = ableton_model::library::index(&dir);
        let count = |kind: ableton_model::library::ItemKind| {
            items.iter().filter(|i| i.kind == kind).count()
        };
        use ableton_model::library::ItemKind;
        // Samples: kick, pad, snare, hihat, clap, rim, shaker loop.
        assert!(
            count(ItemKind::Audio) >= 17,
            "audio {}",
            count(ItemKind::Audio)
        );
        // MIDI clips: bass, chords, arp, drums.
        assert!(
            count(ItemKind::Midi) >= 11,
            "midi {}",
            count(ItemKind::Midi)
        );
        // Presets: utility, eq-eight, meld, wavetable, operator,
        // compressor, reverb, rack, drumrack.
        assert!(
            count(ItemKind::Preset) >= 23,
            "presets {}",
            count(ItemKind::Preset)
        );
        assert!(count(ItemKind::Set) >= 52, "sets {}", count(ItemKind::Set));
        // Rack preset carries a two-device chain; drum rack four pads.
        let rack_text = std::fs::read_to_string(dir.join("Presets/rack-preset.ablt")).unwrap();
        let rack: ableton_model::DeviceState = serde_json::from_str(&rack_text).unwrap();
        assert_eq!(rack.id, "rack");
        assert_eq!(rack.chain.len(), 2);
        let drums_text = std::fs::read_to_string(dir.join("Presets/drumrack-preset.ablt")).unwrap();
        let drumrack: ableton_model::DeviceState = serde_json::from_str(&drums_text).unwrap();
        assert_eq!(drumrack.chain.len(), 4);
        assert_eq!(drumrack.chain[2].values[3], 3.0);
        let vocal_text =
            std::fs::read_to_string(dir.join("Presets/rack-vocal-preset.ablt")).unwrap();
        let vocal: ableton_model::DeviceState = serde_json::from_str(&vocal_text).unwrap();
        assert_eq!(vocal.chain.len(), 3);
        assert_eq!(vocal.chain[2].id, "limiter");
        let kit_b_text =
            std::fs::read_to_string(dir.join("Presets/drumrack-b-preset.ablt")).unwrap();
        let kit_b: ableton_model::DeviceState = serde_json::from_str(&kit_b_text).unwrap();
        assert_eq!(kit_b.chain[0].values[3], 4.0);
        // MIDI clips parse back with the expected note counts.
        let chords = ableton_midi::read(&std::fs::read(dir.join("chords.mid")).unwrap()).unwrap();
        assert_eq!(chords.len(), 12);
        let drums = ableton_midi::read(&std::fs::read(dir.join("drums.mid")).unwrap()).unwrap();
        assert_eq!(drums.len(), 14);
        let melody = ableton_midi::read(&std::fs::read(dir.join("melody.mid")).unwrap()).unwrap();
        assert_eq!(melody.len(), 9);
        // Second demo Set exists and parses as a Set JSON document
        // naming the Club Demo with its Keys track.
        let second_text = std::fs::read_to_string(dir.join("second-demo.ablt")).unwrap();
        let second: serde_json::Value = serde_json::from_str(&second_text).unwrap();
        assert!(second_text.contains("Club Demo"), "second demo named");
        assert!(second_text.contains("Keys"), "second demo has Keys track");
        let third_text = std::fs::read_to_string(dir.join("third-demo.ablt")).unwrap();
        assert!(third_text.contains("Ambient Demo"), "third demo named");
        assert!(
            third_text.contains("Pad Loop"),
            "third demo has Pad Loop track"
        );
        let fourth_text = std::fs::read_to_string(dir.join("fourth-demo.ablt")).unwrap();
        assert!(fourth_text.contains("Downtempo Demo"), "fourth demo named");
        assert!(
            fourth_text.contains("Melody"),
            "fourth demo has Melody track"
        );
        let fifth_text = std::fs::read_to_string(dir.join("fifth-demo.ablt")).unwrap();
        assert!(fifth_text.contains("Techno Demo"), "fifth demo named");
        assert!(fifth_text.contains("Lead"), "fifth demo has Lead track");
        let sixth_text = std::fs::read_to_string(dir.join("sixth-demo.ablt")).unwrap();
        assert!(sixth_text.contains("Generative Demo"), "sixth demo named");
        assert!(
            sixth_text.contains("Generative Lead"),
            "sixth demo has Generative Lead track"
        );
        let seventh_text = std::fs::read_to_string(dir.join("seventh-demo.ablt")).unwrap();
        assert!(seventh_text.contains("Dub Demo"), "seventh demo named");
        assert!(
            seventh_text.contains("Echo Lead"),
            "seventh demo has Echo Lead track"
        );
        let eighth_text = std::fs::read_to_string(dir.join("eighth-demo.ablt")).unwrap();
        assert!(eighth_text.contains("Jungle Demo"), "eighth demo named");
        assert!(
            eighth_text.contains("Reese Bass"),
            "eighth demo has Reese Bass track"
        );
        let ninth_text = std::fs::read_to_string(dir.join("ninth-demo.ablt")).unwrap();
        assert!(ninth_text.contains("Electro Demo"), "ninth demo named");
        assert!(
            ninth_text.contains("Driving Bass"),
            "ninth demo has Driving Bass track"
        );
        let tenth_text = std::fs::read_to_string(dir.join("tenth-demo.ablt")).unwrap();
        assert!(tenth_text.contains("Lofi Demo"), "tenth demo named");
        assert!(tenth_text.contains("Keys"), "tenth demo has Keys track");
        let eleventh_text = std::fs::read_to_string(dir.join("eleventh-demo.ablt")).unwrap();
        assert!(
            eleventh_text.contains("Breakbeat Demo"),
            "eleventh demo named"
        );
        assert!(
            eleventh_text.contains("Reese Bass"),
            "eleventh demo has Reese Bass track"
        );
        let twelfth_text = std::fs::read_to_string(dir.join("twelfth-demo.ablt")).unwrap();
        assert!(twelfth_text.contains("House Demo"), "twelfth demo named");
        assert!(
            twelfth_text.contains("Offbeat Bass"),
            "twelfth demo has Offbeat Bass track"
        );
        let twelfth_text = std::fs::read_to_string(dir.join("thirteenth-demo.ablt")).unwrap();
        assert!(
            twelfth_text.contains("Synthwave Demo"),
            "twelfth demo named"
        );
        assert!(
            twelfth_text.contains("Driving Bass"),
            "twelfth demo has Driving Bass track"
        );
        let fourteenth_text = std::fs::read_to_string(dir.join("fourteenth-demo.ablt")).unwrap();
        assert!(
            fourteenth_text.contains("Garage Demo"),
            "fourteenth demo named"
        );
        assert!(
            fourteenth_text.contains("Sub Bass"),
            "fourteenth demo has Sub Bass track"
        );
        let fifteenth_text = std::fs::read_to_string(dir.join("fifteenth-demo.ablt")).unwrap();
        assert!(
            fifteenth_text.contains("Trance Demo"),
            "fifteenth demo named"
        );
        assert!(
            fifteenth_text.contains("Pad Chords"),
            "fifteenth demo has Pad Chords track"
        );
        let sixteenth_text = std::fs::read_to_string(dir.join("sixteenth-demo.ablt")).unwrap();
        assert!(sixteenth_text.contains("Trap Demo"), "sixteenth demo named");
        assert!(
            sixteenth_text.contains("808 Bass"),
            "sixteenth demo has 808 Bass track"
        );
        let seventeenth_text = std::fs::read_to_string(dir.join("seventeenth-demo.ablt")).unwrap();
        assert!(
            seventeenth_text.contains("Drum and Bass Demo"),
            "seventeenth demo named"
        );
        assert!(
            seventeenth_text.contains("Liquid Sub"),
            "seventeenth demo has Liquid Sub track"
        );
        let eighteenth_text = std::fs::read_to_string(dir.join("eighteenth-demo.ablt")).unwrap();
        assert!(
            eighteenth_text.contains("Acid Demo"),
            "eighteenth demo named"
        );
        assert!(
            eighteenth_text.contains("Acid Bass"),
            "eighteenth demo has Acid Bass track"
        );
        let nineteenth_text = std::fs::read_to_string(dir.join("nineteenth-demo.ablt")).unwrap();
        assert!(
            nineteenth_text.contains("Moombahton Demo"),
            "nineteenth demo named"
        );
        assert!(
            nineteenth_text.contains("Moombah Bass"),
            "nineteenth demo has Moombah Bass track"
        );
        let twentieth_text = std::fs::read_to_string(dir.join("twentieth-demo.ablt")).unwrap();
        assert!(
            twentieth_text.contains("Hardcore Demo"),
            "twentieth demo named"
        );
        assert!(
            twentieth_text.contains("Hardcore Bass"),
            "twentieth demo has Hardcore Bass track"
        );
        let twenty_first_text =
            std::fs::read_to_string(dir.join("twenty-first-demo.ablt")).unwrap();
        assert!(
            twenty_first_text.contains("Future Bass Demo"),
            "twenty-first demo named"
        );
        assert!(
            twenty_first_text.contains("Future Sub"),
            "twenty-first demo has Future Sub track"
        );
        let twenty_second_text =
            std::fs::read_to_string(dir.join("twenty-second-demo.ablt")).unwrap();
        assert!(
            twenty_second_text.contains("Psytrance Demo"),
            "twenty-second demo named"
        );
        assert!(
            twenty_second_text.contains("Psy Bass"),
            "twenty-second demo has Psy Bass track"
        );
        let twenty_third_text =
            std::fs::read_to_string(dir.join("twenty-third-demo.ablt")).unwrap();
        assert!(
            twenty_third_text.contains("Footwork Demo"),
            "twenty-third demo named"
        );
        assert!(
            twenty_third_text.contains("Footwork Sub"),
            "twenty-third demo has Footwork Sub track"
        );
        let twenty_fourth_text =
            std::fs::read_to_string(dir.join("twenty-fourth-demo.ablt")).unwrap();
        assert!(
            twenty_fourth_text.contains("Jersey Club Demo"),
            "twenty-fourth demo named"
        );
        assert!(
            twenty_fourth_text.contains("Jersey Sub"),
            "twenty-fourth demo has Jersey Sub track"
        );
        let twenty_fifth_text =
            std::fs::read_to_string(dir.join("twenty-fifth-demo.ablt")).unwrap();
        assert!(
            twenty_fifth_text.contains("Grime Demo"),
            "twenty-fifth demo named"
        );
        assert!(
            twenty_fifth_text.contains("Grime Square"),
            "twenty-fifth demo has Grime Square track"
        );
        let twenty_sixth_text =
            std::fs::read_to_string(dir.join("twenty-sixth-demo.ablt")).unwrap();
        assert!(
            twenty_sixth_text.contains("Electro Swing Demo"),
            "twenty-sixth demo named"
        );
        assert!(
            twenty_sixth_text.contains("Walking Bass"),
            "twenty-sixth demo has Walking Bass track"
        );
        let twenty_seventh_text =
            std::fs::read_to_string(dir.join("twenty-seventh-demo.ablt")).unwrap();
        assert!(
            twenty_seventh_text.contains("Phonk Demo"),
            "twenty-seventh demo named"
        );
        assert!(
            twenty_seventh_text.contains("Phonk Sub"),
            "twenty-seventh demo has Phonk Sub track"
        );
        let twenty_eighth_text =
            std::fs::read_to_string(dir.join("twenty-eighth-demo.ablt")).unwrap();
        assert!(
            twenty_eighth_text.contains("UK Funky Demo"),
            "twenty-eighth demo named"
        );
        assert!(
            twenty_eighth_text.contains("Funky Sub"),
            "twenty-eighth demo has Funky Sub track"
        );
        let twenty_ninth_text =
            std::fs::read_to_string(dir.join("twenty-ninth-demo.ablt")).unwrap();
        assert!(
            twenty_ninth_text.contains("Chillwave Demo"),
            "twenty-ninth demo named"
        );
        assert!(
            twenty_ninth_text.contains("Chill Sub"),
            "twenty-ninth demo has Chill Sub track"
        );
        let thirtieth_text = std::fs::read_to_string(dir.join("thirtieth-demo.ablt")).unwrap();
        assert!(
            thirtieth_text.contains("Vaporwave Demo"),
            "thirtieth demo named"
        );
        assert!(
            thirtieth_text.contains("Vapor Sub"),
            "thirtieth demo has Vapor Sub track"
        );
        let thirty_first_text =
            std::fs::read_to_string(dir.join("thirty-first-demo.ablt")).unwrap();
        assert!(
            thirty_first_text.contains("Breakcore Demo"),
            "thirty-first demo named"
        );
        assert!(
            thirty_first_text.contains("Breakcore Sub"),
            "thirty-first demo has Breakcore Sub track"
        );
        let thirty_second_text =
            std::fs::read_to_string(dir.join("thirty-second-demo.ablt")).unwrap();
        assert!(
            thirty_second_text.contains("Nightcore Demo"),
            "thirty-second demo named"
        );
        assert!(
            thirty_second_text.contains("Nightcore Bass"),
            "thirty-second demo has Nightcore Bass track"
        );
        let thirty_third_text =
            std::fs::read_to_string(dir.join("thirty-third-demo.ablt")).unwrap();
        assert!(
            thirty_third_text.contains("Riddim Demo"),
            "thirty-third demo named"
        );
        assert!(
            thirty_third_text.contains("Riddim Sub"),
            "thirty-third demo has Riddim Sub track"
        );
        let thirty_fourth_text =
            std::fs::read_to_string(dir.join("thirty-fourth-demo.ablt")).unwrap();
        assert!(
            thirty_fourth_text.contains("Complextro Demo"),
            "thirty-fourth demo named"
        );
        assert!(
            thirty_fourth_text.contains("Complextro Sub"),
            "thirty-fourth demo has Complextro Sub track"
        );
        let thirty_fifth_text =
            std::fs::read_to_string(dir.join("thirty-fifth-demo.ablt")).unwrap();
        assert!(
            thirty_fifth_text.contains("Chiptune Demo"),
            "thirty-fifth demo named"
        );
        assert!(
            thirty_fifth_text.contains("Chip Bass"),
            "thirty-fifth demo has Chip Bass track"
        );
        let thirty_sixth_text =
            std::fs::read_to_string(dir.join("thirty-sixth-demo.ablt")).unwrap();
        assert!(
            thirty_sixth_text.contains("Hardstyle Demo"),
            "thirty-sixth demo named"
        );
        assert!(
            thirty_sixth_text.contains("Hardstyle Bass"),
            "thirty-sixth demo has Hardstyle Bass track"
        );
        let thirty_seventh_text =
            std::fs::read_to_string(dir.join("thirty-seventh-demo.ablt")).unwrap();
        assert!(
            thirty_seventh_text.contains("Drumstep Demo"),
            "thirty-seventh demo named"
        );
        assert!(
            thirty_seventh_text.contains("Drumstep Sub"),
            "thirty-seventh demo has Drumstep Sub track"
        );
        let thirty_eighth_text =
            std::fs::read_to_string(dir.join("thirty-eighth-demo.ablt")).unwrap();
        assert!(
            thirty_eighth_text.contains("Neurofunk Demo"),
            "thirty-eighth demo named"
        );
        assert!(
            thirty_eighth_text.contains("Neuro Sub"),
            "thirty-eighth demo has Neuro Sub track"
        );
        let thirty_ninth_text =
            std::fs::read_to_string(dir.join("thirty-ninth-demo.ablt")).unwrap();
        assert!(
            thirty_ninth_text.contains("Darksynth Demo"),
            "thirty-ninth demo named"
        );
        assert!(
            thirty_ninth_text.contains("Dark Bass"),
            "thirty-ninth demo has Dark Bass track"
        );
        let fortieth_text = std::fs::read_to_string(dir.join("fortieth-demo.ablt")).unwrap();
        assert!(
            fortieth_text.contains("Synthpop Demo"),
            "fortieth demo named"
        );
        assert!(
            fortieth_text.contains("Synthpop Bass"),
            "fortieth demo has Synthpop Bass track"
        );
        let forty_first_text = std::fs::read_to_string(dir.join("forty-first-demo.ablt")).unwrap();
        assert!(
            forty_first_text.contains("Italo Demo"),
            "forty-first demo named"
        );
        assert!(
            forty_first_text.contains("Italo Bass"),
            "forty-first demo has Italo Bass track"
        );
        let forty_second_text =
            std::fs::read_to_string(dir.join("forty-second-demo.ablt")).unwrap();
        assert!(
            forty_second_text.contains("Melbourne Bounce Demo"),
            "forty-second demo named"
        );
        assert!(
            forty_second_text.contains("Melbourne Bass"),
            "forty-second demo has Melbourne Bass track"
        );
        let forty_third_text = std::fs::read_to_string(dir.join("forty-third-demo.ablt")).unwrap();
        assert!(
            forty_third_text.contains("Progressive House Demo"),
            "forty-third demo named"
        );
        assert!(
            forty_third_text.contains("Progressive Bass"),
            "forty-third demo has Progressive Bass track"
        );
        let forty_fourth_text =
            std::fs::read_to_string(dir.join("forty-fourth-demo.ablt")).unwrap();
        assert!(
            forty_fourth_text.contains("Big Room Demo"),
            "forty-fourth demo named"
        );
        assert!(
            forty_fourth_text.contains("Big Room Bass"),
            "forty-fourth demo has Big Room Bass track"
        );
        let forty_fifth_text = std::fs::read_to_string(dir.join("forty-fifth-demo.ablt")).unwrap();
        assert!(
            forty_fifth_text.contains("Techstep Demo"),
            "forty-fifth demo named"
        );
        assert!(
            forty_fifth_text.contains("Tech Sub"),
            "forty-fifth demo has Tech Sub track"
        );
        let forty_sixth_text = std::fs::read_to_string(dir.join("forty-sixth-demo.ablt")).unwrap();
        assert!(
            forty_sixth_text.contains("Crossbreed Demo"),
            "forty-sixth demo named"
        );
        assert!(
            forty_sixth_text.contains("Crossbreed Bass"),
            "forty-sixth demo has Crossbreed Bass track"
        );
        let forty_seventh_text =
            std::fs::read_to_string(dir.join("forty-seventh-demo.ablt")).unwrap();
        assert!(
            forty_seventh_text.contains("Jump-Up Demo"),
            "forty-seventh demo named"
        );
        assert!(
            forty_seventh_text.contains("Jump-Up Bass"),
            "forty-seventh demo has Jump-Up Bass track"
        );
        let forty_eighth_text =
            std::fs::read_to_string(dir.join("forty-eighth-demo.ablt")).unwrap();
        assert!(
            forty_eighth_text.contains("Bassline Demo"),
            "forty-eighth demo named"
        );
        assert!(
            forty_eighth_text.contains("Bassline Sub"),
            "forty-eighth demo has Bassline Sub track"
        );
        let forty_ninth_text = std::fs::read_to_string(dir.join("forty-ninth-demo.ablt")).unwrap();
        assert!(
            forty_ninth_text.contains("UK Drill Demo"),
            "forty-ninth demo named"
        );
        assert!(
            forty_ninth_text.contains("Drill Sub"),
            "forty-ninth demo has Drill Sub track"
        );
        let fiftieth_text = std::fs::read_to_string(dir.join("fiftieth-demo.ablt")).unwrap();
        assert!(
            fiftieth_text.contains("Eurodance Demo"),
            "fiftieth demo named"
        );
        assert!(
            fiftieth_text.contains("Eurodance Bass"),
            "fiftieth demo has Eurodance Bass track"
        );
        let fifty_first_text = std::fs::read_to_string(dir.join("fifty-first-demo.ablt")).unwrap();
        assert!(
            fifty_first_text.contains("Dubstep Demo"),
            "fifty-first demo named"
        );
        assert!(
            fifty_first_text.contains("Dubstep Sub"),
            "fifty-first demo has Dubstep Sub track"
        );
        let fifty_second_text =
            std::fs::read_to_string(dir.join("fifty-second-demo.ablt")).unwrap();
        assert!(
            fifty_second_text.contains("Hyperpop Demo"),
            "fifty-second demo named"
        );
        assert!(
            fifty_second_text.contains("Hyperpop Bass"),
            "fifty-second demo has Hyperpop Bass track"
        );
        let _ = &second;
        // Groove template: swing stretches the first interval and
        // compresses the second (odd 16ths delayed by 37.5 ms).
        let swing =
            ableton_midi::read(&std::fs::read(dir.join("groove-swing.mid")).unwrap()).unwrap();
        assert_eq!(swing.len(), 16);
        let d0 = swing[1].start - swing[0].start;
        let d1 = swing[2].start - swing[1].start;
        assert!(d0 > d1 + 0.03, "swing intervals {d0} {d1}");
        let keys_text =
            std::fs::read_to_string(dir.join("Presets/instrrack-keys-preset.ablt")).unwrap();
        let keys: ableton_model::DeviceState = serde_json::from_str(&keys_text).unwrap();
        assert_eq!(keys.chain[0].id, "wavetable");
        let kit_c_text =
            std::fs::read_to_string(dir.join("Presets/drumrack-c-preset.ablt")).unwrap();
        let kit_c: ableton_model::DeviceState = serde_json::from_str(&kit_c_text).unwrap();
        assert_eq!(kit_c.chain[0].values[3], 14.0);
        let groove = ableton_midi::read(&std::fs::read(dir.join("groove.mid")).unwrap()).unwrap();
        assert_eq!(groove.len(), 16);
        let ir_text = std::fs::read_to_string(dir.join("Presets/instrrack-preset.ablt")).unwrap();
        let instrrack: ableton_model::DeviceState = serde_json::from_str(&ir_text).unwrap();
        assert_eq!(instrrack.id, "instrrack");
        assert_eq!(instrrack.chain.len(), 2);
        assert_eq!(instrrack.chain[0].id, "operator");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
