//! Headless screenshot: render a few frames, ask for an image, write a PNG, exit.

use std::path::PathBuf;

use egui::ColorImage;

pub struct Shot {
    path: PathBuf,
    requested: bool,
    done: bool,
    timeout: u32,
}

impl Shot {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            requested: false,
            done: false,
            timeout: 900,
        }
    }

    pub fn finished(&self) -> bool {
        self.done
    }

    pub fn tick(&mut self, ctx: &egui::Context, frame: u32) {
        if self.done {
            return;
        }
        if !self.requested && frame >= 3 {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        let image: Option<std::sync::Arc<ColorImage>> = ctx.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });

        if let Some(image) = image {
            match save(&self.path, &image) {
                Ok(()) => println!(
                    "ableton: screenshot {}x{} -> {}",
                    image.size[0],
                    image.size[1],
                    self.path.display()
                ),
                Err(err) => eprintln!("ableton: screenshot failed: {err}"),
            }
            self.done = true;
        } else if frame > self.timeout {
            eprintln!("ableton: screenshot timed out after {frame} frames");
            self.done = true;
        }
    }
}

fn save(path: &PathBuf, image: &ColorImage) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let (w, h) = (image.size[0] as u32, image.size[1] as u32);
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    for px in &image.pixels {
        bytes.extend_from_slice(&px.to_array());
    }

    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&bytes)?;
    Ok(())
}
