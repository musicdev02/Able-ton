//! Able-ton desktop entry point.

mod cli;
mod screenshot;

use ableton_model::LiveSet;
use ableton_theme::ThemeKind;
use ableton_ui::{Screen, Shell};

use crate::cli::{Args, ParseError};

struct App {
    shell: Shell,
    shot: Option<screenshot::Shot>,
    frames: u32,
    audio: Option<ableton_audio::device::Output>,
    was_playing: bool,
    pending: Option<std::sync::mpsc::Receiver<ableton_audio::Mixdown>>,
    /// Live input while the transport records: the device, the captured
    /// mono samples and the transport time the take started.
    take: Option<(ableton_audio::device::InputMonitor, Vec<f32>, f64)>,
    takes: u32,
}

impl App {
    fn new(args: &Args) -> Self {
        let mut shell = Shell::new(args.theme);
        shell.screen = args.screen;
        shell.detail_page = args.detail;
        shell.detail_open = !args.no_detail;
        shell.info_open = !args.no_info;
        shell.selected = args.select;
        shell.selected_track = args.select.map(|(track, _)| track as usize).unwrap_or(0);
        if let Some(path) = &args.set {
            match open_set(path) {
                Ok((set, read_only)) => {
                    shell = shell.with_set(set);
                    shell.status = format!(
                        "{} · {} tracks · {}{}",
                        shell.set.state().name,
                        shell.set.state().tracks.len(),
                        path.display(),
                        if read_only { " · read-only" } else { "" }
                    );
                }
                Err(err) => shell.status = format!("cannot open {}: {err}", path.display()),
            }
        }
        // After the Set loads, so the selected slot can find its clip.
        if args.launch {
            shell.apply(ableton_ui::Action::LaunchSelected);
        }
        if let Some(output) = args.routing {
            shell.apply(ableton_ui::Action::OpenRouting { output });
        }
        if let Some(dir) = &args.library {
            let items = ableton_model::library::index(std::path::Path::new(dir));
            shell.library_query = args.library_query.clone();
            shell = shell.with_library(items);
        }
        if let Some(region) = args.focus {
            shell.apply(ableton_ui::Action::FocusRegion(region));
        }
        // Screenshots and the a11y dump stay deterministic: no sound card for them.
        let output = if args.screenshot.is_none() && !args.a11y {
            ableton_audio::device::Output::open()
        } else {
            Err("audio off for this run".to_string())
        };
        let audio = match &output {
            Ok(out) => format!("audio: {} {} Hz", out.info.name, out.info.sample_rate),
            Err(_) => "no audio device".to_string(),
        };
        shell.status = format!("{} · {audio}", shell.status);
        Self {
            shell,
            shot: args.screenshot.clone().map(screenshot::Shot::new),
            frames: 0,
            audio: output.ok(),
            was_playing: false,
            pending: None,
            take: None,
            takes: 0,
        }
    }

    /// Feed the output stream: on play, render the Set off the UI thread and
    /// start it at the transport position; on stop, silence it.
    fn drive_audio(&mut self) {
        self.drive_recording();
        let preview = self.shell.preview.take();
        let Some(out) = &self.audio else { return };
        // A Browser preview plays the file alone while the transport is stopped.
        if let Some(path) = preview.filter(|_| !self.shell.playing) {
            if let Ok(file) = ableton_audio::read_wav(&path) {
                let rate = out.info.sample_rate;
                let left = ableton_audio::resample_linear(&file.left, file.sample_rate, rate);
                let right = ableton_audio::resample_linear(&file.right, file.sample_rate, rate);
                if let Ok(mut player) = out.player.lock() {
                    player.set_loop(None);
                    player.load(left, right, 0);
                }
            }
        }
        let playing = self.shell.playing;
        if playing && !self.was_playing {
            let set = self.shell.set.clone();
            let sample_rate = out.info.sample_rate;
            let length = set
                .state()
                .tracks
                .iter()
                .flat_map(|t| t.clips.iter())
                .map(|c| c.start + c.length)
                .fold(1.0f64, f64::max)
                .max(self.shell.transport.seconds() + 1.0)
                .max(self.loop_seconds().map_or(0.0, |(_, end)| end));
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(ableton_audio::render_set(&set, length, sample_rate));
            });
            self.pending = Some(rx);
        } else if !playing && self.was_playing {
            self.pending = None;
            if let Ok(mut player) = out.player.lock() {
                player.stop();
            }
        }
        self.was_playing = playing;
        // The read head follows the loop brace, also when it moves during playback.
        let range = self.loop_seconds().map(|(start, end)| {
            let rate = out.info.sample_rate as f64;
            ((start * rate) as usize, (end * rate) as usize)
        });
        if let Ok(mut player) = out.player.lock() {
            player.set_loop(range);
        }
        let ready = self.pending.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(mix) = ready {
            self.pending = None;
            // Join the visual clock where it is now, since rendering took time.
            let seek = (self.shell.transport.seconds() * out.info.sample_rate as f64) as usize;
            if let Ok(mut player) = out.player.lock() {
                player.load(mix.left, mix.right, seek);
            }
        }
    }
}

impl App {
    /// The enabled loop brace as (start, end) seconds at the Set tempo.
    fn loop_seconds(&self) -> Option<(f64, f64)> {
        let brace = self.shell.set.state().loop_brace;
        let tempo = self.shell.set.state().tempo;
        (brace.enabled && brace.length_beats > 0.0 && tempo > 0.0).then(|| {
            let beat = 60.0 / tempo;
            (
                brace.start_beats * beat,
                (brace.start_beats + brace.length_beats) * beat,
            )
        })
    }

    /// Capture live input while recording and playing; when either stops,
    /// write the take into a new clip on every armed audio track with a
    /// routed input.
    fn drive_recording(&mut self) {
        if self.shot.is_some() {
            return;
        }
        let active = self.shell.recording && self.shell.playing;
        if active && self.take.is_none() {
            match ableton_audio::device::InputMonitor::open() {
                Ok(monitor) => {
                    let _ = monitor.pull(monitor.buffered());
                    self.take = Some((monitor, Vec::new(), self.shell.transport.seconds()));
                }
                Err(reason) => {
                    self.shell.recording = false;
                    self.shell.status = format!("cannot record: no live input ({reason})");
                }
            }
        }
        if let Some((monitor, samples, _)) = &mut self.take {
            samples.extend(monitor.pull(monitor.buffered()));
        }
        if !active {
            if let Some((monitor, samples, start)) = self.take.take() {
                self.finish_take(&samples, monitor.info.sample_rate, start);
            }
        }
    }

    fn finish_take(&mut self, samples: &[f32], rate: u32, start: f64) {
        let targets: Vec<u64> = self
            .shell
            .set
            .state()
            .tracks
            .iter()
            .filter(|t| t.arm && t.kind == ableton_model::TrackKind::Audio && t.input != "None")
            .map(|t| t.id)
            .collect();
        if targets.is_empty() {
            self.shell.status = "take discarded: arm an audio track with an input".to_string();
            return;
        }
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("Able-ton Recordings");
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.shell.status = format!("cannot record into {}: {err}", dir.display());
            return;
        }
        self.takes += 1;
        let mut made = 0;
        let mut last_err = String::new();
        for track in targets {
            let path = dir.join(format!(
                "take-{}-{}-track{track}.wav",
                std::process::id(),
                self.takes
            ));
            match ableton_audio::record_live_clip(
                &mut self.shell.set,
                track,
                &format!("Take {}", self.takes),
                samples,
                rate,
                &path,
                start,
            ) {
                Ok(_) => made += 1,
                Err(err) => last_err = err,
            }
        }
        self.shell.dirty |= made > 0;
        self.shell.status = if made > 0 {
            format!(
                "recorded {:.2} s into {made} clip(s) in {}",
                samples.len() as f64 / rate.max(1) as f64,
                dir.display()
            )
        } else {
            format!("take not recorded: {last_err}")
        };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shell.ui(ctx);
        self.drive_audio();
        self.frames += 1;

        if let Some(shot) = &mut self.shot {
            shot.tick(ctx, self.frames);
            if shot.finished() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(ParseError::Help) => {
            println!("{}", cli::USAGE);
            return Ok(());
        }
        Err(err) => {
            eprintln!("ableton: {err}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };

    if args.a11y {
        let app = App::new(&args);
        print!("{}", ableton_ui::a11y_tree(&app.shell).dump());
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([args.width, args.height])
            .with_title("Able-ton")
            .with_decorations(false),
        ..Default::default()
    };

    let app = App::new(&args);
    eframe::run_native("Able-ton", options, Box::new(move |_cc| Ok(Box::new(app))))
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").field("frames", &self.frames).finish()
    }
}

/// Open an `.ablt` or a read-only `.als` Set.
fn open_set(path: &std::path::Path) -> Result<(LiveSet, bool), String> {
    if ableton_model::als::is_als_path(path) {
        let imported = ableton_model::als::open(path).map_err(|e| e.to_string())?;
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported");
        return Ok((imported.to_set(name), true));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let set = LiveSet::from_json(&text).map_err(|e| e.to_string())?;
    Ok((set, false))
}

/// Keep the theme and screen types referenced from the binary docs.
#[allow(dead_code)]
fn _types(_: ThemeKind, _: Screen) {}
