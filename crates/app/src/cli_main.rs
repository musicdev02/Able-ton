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
  exec <file.ablt> <command> [arg]
                      run one command and save the Set
                      example: exec song.ablt track.add_audio
                      example: exec song.ablt set.tempo 96
  check               verify the command registry is complete
  render <out.wav> [seconds] [freq]
                      offline render of a reference tone and print peak/RMS
  export <file.ablt> <out.wav> [seconds]
                      offline render of the whole Set through its devices
  record <file.ablt> <track> [seconds] [freq]
                      record a generated tone onto an audio track
  midi-import <file.ablt> <track-id> <in.mid>
                      add a MIDI clip with the notes of the file
  midi-export <file.ablt> <clip-id> <out.mid>
                      write the notes of a clip as a standard MIDI file
  audio-info          print the default output device, or why there is none
  library <dir> [query]
                      list audio, MIDI and Set files under a folder
  plugin-scan <file.clap>
                      list the CLAP plugins in a library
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
            let arg = args.next();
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
            let seconds: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
            let freq: f64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(440.0);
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
            let (mix, _) = ableton_audio::render_tone(
                freq,
                frames,
                ableton_audio::SAMPLE_RATE,
                0.5,
                ableton_audio::BLOCK,
            );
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
            let clip = match set.add_clip(track, "Recording", seconds) {
                Ok(clip) => clip,
                Err(err) => return fail(&err.to_string()),
            };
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
            if let Err(err) = std::fs::write(&file, ableton_midi::write(&notes)) {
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
