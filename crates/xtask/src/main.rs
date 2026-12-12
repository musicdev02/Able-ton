//! Repo checks and helpers, standard-library only so the build stays small.
//!
//! Run with `cargo xtask <command>`.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".into());
    let rest: Vec<String> = args.collect();
    let root = repo_root();

    let result = match cmd.as_str() {
        "fmt" => fmt(&root),
        "test" => cargo(&root, &["test", "--workspace"]),
        "clippy" => cargo(
            &root,
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        ),
        "layers" => layers(&root),
        "secrets" => secrets(&root),
        "screenshots" => screenshots(&root),
        "headless" => headless(&root),
        "a11y" => a11y(&root, &rest),
        "catalog" => catalog(&root, &rest),
        "plugin" => plugin(&root),
        "ci" => {
            let mut ok = true;
            ok &= run(fmt(&root));
            ok &= run(layers(&root));
            ok &= run(secrets(&root));
            ok &= run(cargo(&root, &["test", "--workspace"]));
            ok &= run(cargo(
                &root,
                &[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
            ));
            ok &= run(catalog(&root, &["--check".into()]));
            ok &= run(plugin(&root));
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => {
            println!("{}", HELP);
            ExitCode::SUCCESS
        }
    };
    result
}

const HELP: &str = "\
xtask commands:
  fmt            cargo fmt --all --check
  test           cargo test --workspace
  clippy         cargo clippy --workspace --all-targets -D warnings
  layers         check crate dependency rules
  secrets        scan tracked text files for token-like strings
  screenshots    render docs/images/session-*.png under Xvfb
  headless       render one frame under Xvfb and fail if no PNG appears
  a11y [set]     print the accessibility tree of the shell
  catalog        check docs/live12 catalogs; --check fails on an empty or unsourced catalog
  plugin         build the stub CLAP plugin and check load, state and crash isolation
  ci             run every check in order
";

fn run(code: ExitCode) -> bool {
    code == ExitCode::SUCCESS
}

fn repo_root() -> PathBuf {
    // xtask lives in crates/xtask; the workspace root is two levels up.
    let mut p = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if p.join("Cargo.toml").is_file() && p.join("crates").is_dir() {
        return p;
    }
    p.pop();
    p
}

fn cargo(root: &Path, args: &[&str]) -> ExitCode {
    let status = Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .expect("cargo must be on PATH");
    if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn fmt(root: &Path) -> ExitCode {
    cargo(root, &["fmt", "--all", "--", "--check"])
}

fn layers(root: &Path) -> ExitCode {
    let mut problems = Vec::new();
    let ui = read(root.join("crates/ui/Cargo.toml"));
    let theme = read(root.join("crates/theme/Cargo.toml"));
    let app = read(root.join("crates/app/Cargo.toml"));

    if !theme.contains("egui") {
        problems.push("theme must depend on egui".to_string());
    }
    if ui.contains("ableton-app") {
        problems.push("ui must not depend on app".to_string());
    }
    if theme.contains("ableton-ui") {
        problems.push("theme must not depend on ui".to_string());
    }
    if !app.contains("ableton-ui") {
        problems.push("app must depend on ui".to_string());
    }
    if app.contains("ableton-app") && ui.contains("ableton-app") {
        problems.push("app and ui are tangled".to_string());
    }
    for (name, forbidden) in [
        (
            "model",
            &["ableton-ui", "eframe", "egui", "ableton-audio"][..],
        ),
        ("audio", &["ableton-ui", "eframe", "egui"][..]),
        ("commands", &["eframe", "egui"][..]),
        (
            "midi",
            &["ableton-ui", "eframe", "egui", "ableton-audio"][..],
        ),
        (
            "devices",
            &["ableton-ui", "eframe", "egui", "ableton-audio"][..],
        ),
        ("link", &["ableton-ui", "eframe", "egui"][..]),
        ("push", &["ableton-ui", "eframe", "egui"][..]),
        ("ara", &["ableton-ui", "eframe", "egui"][..]),
    ] {
        let manifest = read(root.join(format!("crates/{name}/Cargo.toml")));
        for bad in forbidden {
            if manifest.contains(bad) {
                problems.push(format!("{name} must not depend on {bad}"));
            }
        }
    }

    for problem in &problems {
        eprintln!("layers: {problem}");
    }
    if problems.is_empty() {
        println!("layers: ok");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn secrets(root: &Path) -> ExitCode {
    let patterns = [
        "ghp_",
        "github_pat_",
        "sk-ant-",
        "AKIA",
        "-----BEGIN RSA PRIVATE KEY-----",
        "-----BEGIN OPENSSH PRIVATE KEY-----",
    ];
    let mut hits = Vec::new();
    for path in text_files(root) {
        let body = read(path.clone());
        for pattern in patterns {
            if body.contains(pattern) {
                hits.push(format!("{}: contains {}", path.display(), pattern));
            }
        }
    }
    for hit in &hits {
        eprintln!("secrets: {hit}");
    }
    if hits.is_empty() {
        println!("secrets: ok");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn text_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let skip = [".git", "target", "plan", "out", "xtask"];
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if skip.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            walk(&path, out);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(
            ext,
            "rs" | "toml" | "md" | "yml" | "yaml" | "json" | "txt" | "sh" | "lock"
        ) {
            out.push(path);
        }
    }
}

fn screenshots(root: &Path) -> ExitCode {
    let out = root.join("docs/images");
    if let Err(err) = std::fs::create_dir_all(&out) {
        eprintln!("screenshots: {err}");
        return ExitCode::FAILURE;
    }
    let mut ok = true;
    for (name, extra) in [
        (
            "session-dark.png",
            vec!["--theme", "dark", "--screen", "session"],
        ),
        (
            "session-light.png",
            vec!["--theme", "light", "--screen", "session"],
        ),
        (
            "arrangement-dark.png",
            vec!["--theme", "dark", "--screen", "arrangement"],
        ),
    ] {
        let target = out.join(name);
        let mut cmd = Command::new("xvfb-run");
        cmd.current_dir(root)
            .args([
                "-a",
                "-s",
                "-screen 0 1920x1080x24",
                "cargo",
                "run",
                "-q",
                "-p",
                "ableton-app",
                "--bin",
                "ableton",
                "--",
                "--screenshot",
            ])
            .arg(&target)
            .args(["--size", "1920x1080"])
            .args(extra);
        match cmd.status() {
            Ok(s) if s.success() => println!("screenshots: wrote {}", target.display()),
            Ok(s) => {
                eprintln!("screenshots: {} failed with {s}", name);
                ok = false;
            }
            Err(err) => {
                eprintln!("screenshots: cannot run xvfb-run: {err}");
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Print the accessibility tree of the shell, optionally for a saved Set.
fn a11y(root: &Path, rest: &[String]) -> ExitCode {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(root)
        .args(["run", "-q", "-p", "ableton-app", "--bin", "ableton", "--"])
        .arg("--a11y");
    if let Some(path) = rest.first() {
        cmd.args(["--set", path]);
    }
    match cmd.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => {
            eprintln!("a11y: app exited with {status}");
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("a11y: cannot run the app: {err}");
            ExitCode::FAILURE
        }
    }
}

fn headless(root: &Path) -> ExitCode {
    let out = root.join("out");
    if let Err(err) = std::fs::create_dir_all(&out) {
        eprintln!("headless: {err}");
        return ExitCode::FAILURE;
    }
    let target = out.join("headless.png");
    let _ = std::fs::remove_file(&target);
    let mut cmd = Command::new("xvfb-run");
    cmd.current_dir(root).args([
        "-a",
        "-s",
        "-screen 0 1920x1080x24",
        "cargo",
        "run",
        "-q",
        "-p",
        "ableton-app",
        "--bin",
        "ableton",
        "--",
        "--screenshot",
    ]);
    cmd.arg(&target).args(["--size", "1920x1080"]);
    match cmd.status() {
        Ok(status) if status.success() => {}
        Ok(status) => {
            eprintln!("headless: app exited with {status}");
            return ExitCode::FAILURE;
        }
        Err(err) => {
            eprintln!("headless: cannot run xvfb-run: {err}");
            return ExitCode::FAILURE;
        }
    }
    match std::fs::metadata(&target) {
        Ok(meta) if meta.len() > 0 => {
            println!(
                "headless: wrote {} bytes to {}",
                meta.len(),
                target.display()
            );
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("headless: no PNG at {}", target.display());
            ExitCode::FAILURE
        }
    }
}

fn plugin(root: &Path) -> ExitCode {
    let mut ok = true;
    ok &= run(cargo(root, &["build", "-q", "-p", "ableton-clap-stub"]));
    ok &= run(cargo(root, &["build", "-q", "-p", "ableton-clap-worker"]));
    if !ok {
        return ExitCode::FAILURE;
    }
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));
    let debug = target.join("debug");
    let lib = [
        "libableton_clap_stub.so",
        "libableton_clap_stub.dylib",
        "ableton_clap_stub.dll",
    ]
    .iter()
    .map(|name| debug.join(name))
    .find(|path| path.is_file());
    let Some(lib) = lib else {
        eprintln!("plugin: stub library not found in {}", debug.display());
        return ExitCode::FAILURE;
    };
    let worker = debug.join(if cfg!(windows) {
        "ableton-clap-worker.exe"
    } else {
        "ableton-clap-worker"
    });

    let gain = Command::new(&worker)
        .arg(&lib)
        .arg("dev.ableton.stub.gain")
        .output();
    match gain {
        Ok(out) if out.status.success() => print!("{}", String::from_utf8_lossy(&out.stdout)),
        Ok(out) => {
            eprintln!(
                "plugin: gain worker failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            ok = false;
        }
        Err(err) => {
            eprintln!("plugin: cannot run the worker: {err}");
            ok = false;
        }
    }

    let state = Command::new(&worker)
        .arg("state")
        .arg(&lib)
        .arg("dev.ableton.stub.gain")
        .output();
    match state {
        Ok(out) if out.status.success() => print!("{}", String::from_utf8_lossy(&out.stdout)),
        Ok(out) => {
            eprintln!(
                "plugin: state check failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            ok = false;
        }
        Err(err) => {
            eprintln!("plugin: cannot run the worker: {err}");
            ok = false;
        }
    }

    let crash = Command::new(&worker)
        .arg(&lib)
        .arg("dev.ableton.stub.crash")
        .output();
    match crash {
        Ok(out) if !out.status.success() => {
            println!(
                "plugin: crash isolated, worker exit {:?}",
                out.status.code()
            );
        }
        Ok(_) => {
            eprintln!("plugin: the crash plugin did not crash");
            ok = false;
        }
        Err(err) => {
            eprintln!("plugin: cannot run the worker: {err}");
            ok = false;
        }
    }

    // Chain check: the stub as a track device changes an export's peak.
    if ok {
        ok &= run(cargo(
            root,
            &["build", "-q", "-p", "ableton-app", "--bin", "ableton-cli"],
        ));
    }
    if ok {
        let cli = debug.join(if cfg!(windows) {
            "ableton-cli.exe"
        } else {
            "ableton-cli"
        });
        let work = debug.join("chain-test");
        if let Err(err) = std::fs::create_dir_all(&work) {
            eprintln!("plugin: {err}");
            ok = false;
        } else {
            let run_cli = |args: &[&str]| -> Option<String> {
                match Command::new(&cli).args(args).current_dir(&work).output() {
                    Ok(out) if out.status.success() => {
                        Some(String::from_utf8_lossy(&out.stdout).to_string())
                    }
                    Ok(out) => {
                        eprintln!(
                            "plugin: ableton-cli {args:?} failed: {}",
                            String::from_utf8_lossy(&out.stderr)
                        );
                        None
                    }
                    Err(err) => {
                        eprintln!("plugin: cannot run ableton-cli: {err}");
                        None
                    }
                }
            };
            let peak_of = |text: &str| -> Option<f32> {
                text.split("peak ")
                    .nth(1)?
                    .split(',')
                    .next()?
                    .trim()
                    .parse()
                    .ok()
            };
            let set = work.join("chain.ablt");
            let tone = work.join("tone.wav");
            let dry_wav = work.join("dry.wav");
            let wet_wav = work.join("wet.wav");
            let steps_ok = run_cli(&["new", set.to_str().unwrap()]).is_some()
                && run_cli(&["render", tone.to_str().unwrap(), "0.5", "440"]).is_some()
                && run_cli(&["exec", set.to_str().unwrap(), "clip.add", "1 Tone"]).is_some()
                && run_cli(&[
                    "exec",
                    set.to_str().unwrap(),
                    "clip.source",
                    &format!("2 {}", tone.display()),
                ])
                .is_some();
            if !steps_ok {
                ok = false;
            } else {
                let dry = run_cli(&[
                    "export",
                    set.to_str().unwrap(),
                    dry_wav.to_str().unwrap(),
                    "0.5",
                ])
                .and_then(|s| peak_of(&s));
                let added = run_cli(&[
                    "plugin-add",
                    set.to_str().unwrap(),
                    "1",
                    lib.to_str().unwrap(),
                    "dev.ableton.stub.gain",
                ]);
                let wet = run_cli(&[
                    "export",
                    set.to_str().unwrap(),
                    wet_wav.to_str().unwrap(),
                    "0.5",
                ])
                .and_then(|s| peak_of(&s));
                match (dry, added, wet) {
                    (Some(d), Some(_), Some(w)) if d > 0.0 && w > 0.0 && w < d * 0.75 => {
                        println!("plugin: chain export dry peak {d:.3} wet peak {w:.3}");
                    }
                    other => {
                        eprintln!(
                            "plugin: chain check failed: dry={dry:?} wet={wet:?} added={other:?}"
                        );
                        ok = false;
                    }
                }
            }
        }
    }

    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn catalog(root: &Path, args: &[String]) -> ExitCode {
    // The catalogs M1 must fill. `unknowns.md` and this README are not catalogs.
    const CATALOGS: &[&str] = &[
        "screens.md",
        "geometry.md",
        "menus.md",
        "shortcuts.md",
        "theme.md",
        "browser.md",
        "clip-view.md",
        "devices.md",
        "file-formats.md",
        "live13-delta.md",
        "preferences.md",
        "mixer-routing.md",
        "automation.md",
        "midi-tools.md",
        "modulators.md",
        "racks.md",
        "status-info-view.md",
    ];
    let check = args.iter().any(|a| a == "--check");
    let dir = root.join("docs/live12");
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if CATALOGS.contains(&name.as_str()) {
                files.push(path);
            }
        }
    }
    let mut problems = Vec::new();
    for path in &files {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let body = read(path.clone());
        if body.trim().len() < 200 {
            problems.push(format!("{name}: too short"));
        }
        if !body.to_lowercase().contains("source") {
            problems.push(format!("{name}: no source column"));
        }
        if body.contains("transcribed-from-app") {
            problems.push(format!("{name}: claims app transcription"));
        }
    }
    if check && files.is_empty() {
        println!("catalog: no catalogs yet (M1 target), nothing to check");
        return ExitCode::SUCCESS;
    }
    for problem in &problems {
        eprintln!("catalog: {problem}");
    }
    if problems.is_empty() {
        println!("catalog: {} file(s) ok", files.len());
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
