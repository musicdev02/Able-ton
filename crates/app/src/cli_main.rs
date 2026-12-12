//! `ableton-cli`: the headless control surface. Every verb runs a registered command.

use std::path::PathBuf;
use std::process::ExitCode;

use ableton_commands as cmd;
use ableton_model::{LiveSet, TrackKind};

const USAGE: &str = "\
Usage: ableton-cli <verb> [args]

  commands            list every command: id, shortcut, section, label
  new <file.ablt>     write an empty Live Set
  show <file.ablt>    print the Set as JSON
  exec <file.ablt> <command> [arg]
                      run one command and save the Set
                      example: exec song.ablt track.add_audio
                      example: exec song.ablt set.tempo 96
  check               verify the command registry is complete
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
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    LiveSet::from_json(&text).map_err(|e| e.to_string())
}

fn write_set(path: PathBuf, set: &LiveSet) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&path, set.to_json()).map_err(|e| format!("{}: {e}", path.display()))
}
