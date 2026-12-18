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
    audio: Playback,
    recorder: Recorder,
}

/// Session/Arrangement recording: while Record and Play are both on, input
/// from the default device is captured; when either stops, the take becomes
/// a clip at the record start on every armed audio track with an input.
#[derive(Default)]
struct Recorder {
    monitor: Option<ableton_audio::device::InputMonitor>,
    samples: Vec<f32>,
    start_sec: f64,
    dir: std::path::PathBuf,
    takes: u32,
}

impl Recorder {
    fn tick(&mut self, shell: &mut Shell) {
        let want = shell.recording && shell.playing;
        if want && self.monitor.is_none() {
            match ableton_audio::device::InputMonitor::open() {
                Ok(monitor) => {
                    monitor.pull(monitor.buffered()); // drop pre-roll
                    self.monitor = Some(monitor);
                    self.samples.clear();
                    self.start_sec =
                        shell.transport.position as f64 / ableton_audio::SAMPLE_RATE as f64;
                }
                Err(reason) => {
                    shell.recording = false;
                    shell.status = format!("cannot record: {reason}");
                    return;
                }
            }
        }
        let Some(monitor) = &self.monitor else { return };
        self.samples.extend(monitor.pull(monitor.buffered()));
        if !want {
            let rate = monitor.info.sample_rate;
            self.monitor = None;
            let samples =
                ableton_audio::resample_linear(&self.samples, rate, ableton_audio::SAMPLE_RATE);
            self.samples.clear();
            self.takes += 1;
            shell.status = commit_take(shell, &samples, self.start_sec, &self.dir, self.takes);
        }
    }
}

/// Write `samples` (mono at SAMPLE_RATE) as a clip at `start_sec` on each
/// armed audio track with an input; returns a status line.
fn commit_take(
    shell: &mut Shell,
    samples: &[f32],
    start_sec: f64,
    dir: &std::path::Path,
    take: u32,
) -> String {
    let targets: Vec<u64> = shell
        .set
        .state()
        .tracks
        .iter()
        .filter(|t| t.arm && t.kind == ableton_model::TrackKind::Audio && t.input != "None")
        .map(|t| t.id)
        .collect();
    if targets.is_empty() {
        return "nothing recorded: arm an audio track with an input".to_string();
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for id in &targets {
        let path = dir.join(format!("recording-{stamp}-track{id}-take{take}.wav"));
        if let Err(err) = ableton_audio::record_live_clip(
            &mut shell.set,
            *id,
            &format!("Take {take}"),
            samples,
            &path,
            start_sec,
        ) {
            return format!("record failed: {err}");
        }
    }
    shell.dirty = true;
    format!(
        "recorded {:.2} s into {} clip(s)",
        samples.len() as f64 / ableton_audio::SAMPLE_RATE as f64,
        targets.len()
    )
}

/// Sound for the transport: when Play starts, the Set renders offline on a
/// worker thread and the take streams to the output device from the
/// transport's current frame. An edit while playing renders a fresh take
/// (one render in flight at a time); the old take plays until it lands.
#[derive(Default)]
struct Playback {
    player: Option<ableton_audio::device::Player>,
    take: Option<std::sync::Arc<ableton_audio::Mixdown>>,
    pending: Option<std::sync::mpsc::Receiver<ableton_audio::Mixdown>>,
    /// The Set state of the pending or playing take.
    rendered: Option<ableton_model::SetState>,
    was_playing: bool,
    last_pos: u64,
}

impl Playback {
    fn render(&mut self, shell: &Shell) {
        let set = shell.set.clone();
        let from = shell.transport.position as f64 / ableton_audio::SAMPLE_RATE as f64;
        let end = set
            .state()
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| c.start + c.length)
            .fold(from + 1.0, f64::max)
            .min(from + 600.0);
        self.rendered = Some(set.state().clone());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(ableton_audio::render_set(
                &set,
                end,
                ableton_audio::SAMPLE_RATE,
            ));
        });
        self.pending = Some(rx);
    }

    fn tick(&mut self, shell: &Shell) {
        if self.player.is_none() {
            return;
        }
        let pos = shell.transport.position;
        if self.was_playing && !shell.playing {
            if let Some(player) = &self.player {
                player.stop();
            }
            self.take = None;
            self.pending = None;
            self.rendered = None;
        }
        if shell.playing
            && self.pending.is_none()
            && self.rendered.as_ref() != Some(shell.set.state())
        {
            self.render(shell);
        }
        let Some(player) = &self.player else { return };
        if let Some(rx) = &self.pending {
            if let Ok(mix) = rx.try_recv() {
                let take = std::sync::Arc::new(mix);
                player.play(take.clone(), pos);
                self.take = Some(take);
                self.pending = None;
            }
        }
        // Loop wrap or Return to Start moved the clock back: seek.
        if let Some(take) = &self.take {
            if shell.playing && pos < self.last_pos {
                player.play(take.clone(), pos);
            }
        }
        self.was_playing = shell.playing;
        self.last_pos = pos;
    }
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
                    shell.set_path = Some(path.clone());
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
        if let Some(dir) = &args.library {
            let items = ableton_model::library::index(std::path::Path::new(dir));
            shell.library_query = args.library_query.clone();
            shell = shell.with_library(items);
        }
        let recorder = Recorder {
            dir: args
                .set
                .as_ref()
                .and_then(|p| p.parent())
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| std::path::PathBuf::from(".")),
            ..Recorder::default()
        };
        // Screenshot and a11y runs stay silent.
        let mut audio = Playback::default();
        let label = if args.screenshot.is_some() || args.a11y {
            "audio off".to_string()
        } else {
            match ableton_audio::device::Player::open() {
                Ok(player) => {
                    let label =
                        format!("audio: {} {} Hz", player.info.name, player.info.sample_rate);
                    audio.player = Some(player);
                    label
                }
                Err(_) => "no audio device".to_string(),
            }
        };
        shell.status = format!("{} · {label}", shell.status);
        Self {
            shell,
            shot: args.screenshot.clone().map(screenshot::Shot::new),
            frames: 0,
            audio,
            recorder,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shell.ui(ctx);
        self.recorder.tick(&mut self.shell);
        self.audio.tick(&self.shell);
        if self.shell.quit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_take_records_on_armed_routed_audio_tracks_only() {
        let mut shell = Shell::new(ThemeKind::Dark);
        let dir = std::env::temp_dir().join("able-ton-commit-take-test");
        std::fs::create_dir_all(&dir).unwrap();
        let samples = vec![0.25f32; 22_050];
        // Nothing armed: no clip, a hint.
        let msg = commit_take(&mut shell, &samples, 0.0, &dir, 1);
        assert!(msg.starts_with("nothing recorded"), "{msg}");
        let audio = shell.set.add_track(ableton_model::TrackKind::Audio);
        let midi = shell.set.add_track(ableton_model::TrackKind::Midi);
        for id in [audio, midi] {
            shell
                .set
                .set_track_flag(id, ableton_model::TrackFlag::Arm, true)
                .unwrap();
        }
        shell.set.set_routing(audio, "Ext-In", "Master").unwrap();
        let msg = commit_take(&mut shell, &samples, 2.0, &dir, 2);
        assert_eq!(msg, "recorded 0.50 s into 1 clip(s)");
        assert!(shell.dirty);
        let tracks = &shell.set.state().tracks;
        let clip = &tracks.iter().find(|t| t.id == audio).unwrap().clips[0];
        assert_eq!(clip.start, 2.0);
        assert!((clip.length - 0.5).abs() < 1e-9);
        let src = clip.source.clone().unwrap();
        assert!(std::path::Path::new(&src).exists());
        assert!(tracks
            .iter()
            .find(|t| t.id == midi)
            .unwrap()
            .clips
            .is_empty());
        let _ = std::fs::remove_file(src);
    }
}
