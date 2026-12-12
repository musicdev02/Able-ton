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
        if let Some(dir) = &args.library {
            let items = ableton_model::library::index(std::path::Path::new(dir));
            let found: Vec<_> = ableton_model::library::search(&items, &args.library_query)
                .into_iter()
                .cloned()
                .collect();
            shell.library_query = args.library_query.clone();
            shell = shell.with_library(found);
        }
        let audio = match ableton_audio::device::probe() {
            Ok(info) => format!("audio: {} {} Hz", info.name, info.sample_rate),
            Err(_) => "no audio device".to_string(),
        };
        shell.status = format!("{} · {audio}", shell.status);
        Self {
            shell,
            shot: args.screenshot.clone().map(screenshot::Shot::new),
            frames: 0,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shell.ui(ctx);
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
