//! Runs one CLAP plugin in its own process, so a crash cannot take the main app down.
//!
//! Usage:
//!   ableton-clap-worker <plugin> <plugin-id> [frames]
//!   ableton-clap-worker state <plugin> <plugin-id>

use std::path::Path;
use std::process::ExitCode;

use ableton_clap_host::HostedPlugin;

const SAMPLE_RATE: f64 = 44100.0;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    let result = if args[0] == "state" {
        if args.len() < 3 {
            usage();
            return ExitCode::from(2);
        }
        state(&args[1], &args[2])
    } else {
        if args.len() < 2 {
            usage();
            return ExitCode::from(2);
        }
        let frames = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(11025);
        run(&args[0], &args[1], frames)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("clap-worker: {err}");
            ExitCode::FAILURE
        }
    }
}

fn usage() {
    eprintln!(
        "usage: ableton-clap-worker <plugin> <plugin-id> [frames]\n       ableton-clap-worker state <plugin> <plugin-id>"
    );
}

fn run(path: &str, id: &str, frames: usize) -> Result<(), String> {
    let mut plugin = HostedPlugin::open(Path::new(path), id).map_err(|e| e.to_string())?;
    let info = plugin.info().clone();
    let peak = render(&mut plugin, frames)?;
    println!(
        "{} {} · {} · peak {:.3}",
        info.name, info.version, info.vendor, peak
    );
    Ok(())
}

fn state(path: &str, id: &str) -> Result<(), String> {
    let mut first = HostedPlugin::open(Path::new(path), id).map_err(|e| e.to_string())?;
    let bytes = first.save_state().map_err(|e| e.to_string())?;
    let mut second = HostedPlugin::open(Path::new(path), id).map_err(|e| e.to_string())?;
    second.load_state(&bytes).map_err(|e| e.to_string())?;
    let a = render(&mut first, 11025)?;
    let b = render(&mut second, 11025)?;
    if (a - b).abs() > 1e-6 {
        return Err(format!("state did not restore: peak {a:.3} vs {b:.3}"));
    }
    println!("state restored: {} bytes, peak {:.3}", bytes.len(), b);
    Ok(())
}

fn render(plugin: &mut HostedPlugin, frames: usize) -> Result<f32, String> {
    let mut left = vec![0.0f32; frames];
    let mut right = vec![0.0f32; frames];
    for frame in 0..frames {
        let sample =
            (frame as f64 * 440.0 * std::f64::consts::TAU / SAMPLE_RATE).sin() as f32 * 0.5;
        left[frame] = sample;
        right[frame] = sample;
    }
    plugin
        .process(&mut left, &mut right)
        .map_err(|e| e.to_string())?;
    Ok(left
        .iter()
        .chain(right.iter())
        .fold(0.0f32, |peak, sample| peak.max(sample.abs())))
}
