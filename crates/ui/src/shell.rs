//! The main window shell, built from `docs/live12/screens.md`.
//!
//! Regions: Control Bar (nine sections), Browser, Session or Arrangement View, detail view,
//! Info View, Status Bar. The Session mixer is a band inside the view, below the scenes.

use egui::{Align2, Color32, Context, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use ableton_audio::Transport;
use ableton_model::{ClipKind, LiveSet};
use ableton_theme::{Theme, ThemeKind};

use crate::geometry::{self, DetailPage, Regions, Screen};
use crate::shortcuts::{self, Action};

/// UI state of the shell. The Live Set model arrives in M3; until then this holds view state only.
pub struct Shell {
    pub theme: Theme,
    pub screen: Screen,
    pub detail_page: DetailPage,
    pub detail_open: bool,
    pub info_open: bool,
    pub mixer_open: bool,
    pub browser_open: bool,
    pub playing: bool,
    pub recording: bool,
    pub metronome: bool,
    pub tempo: f64,
    pub time: [u32; 4],
    pub info_text: String,
    pub selected: Option<(u16, u16)>,
    pub selected_track: usize,
    pub launched: Option<(u16, u16)>,
    pub status: String,
    pub last_command: Option<&'static str>,
    pub set: LiveSet,
    pub library: Vec<ableton_model::library::Item>,
    pub library_query: String,
    pub dirty: bool,
    pub transport: Transport,
}

impl Shell {
    pub fn new(kind: ThemeKind) -> Self {
        Self {
            theme: Theme::new(kind),
            screen: Screen::Session,
            detail_page: DetailPage::Clip,
            detail_open: true,
            info_open: true,
            mixer_open: true,
            browser_open: true,
            playing: false,
            recording: false,
            metronome: false,
            tempo: 120.0,
            time: [1, 1, 1, 0],
            info_text: "Hover a control to see its name and a short description.".to_string(),
            selected: None,
            selected_track: 0,
            launched: None,
            status: "Able-ton 0.1.0 · 1 track · no audio engine yet".to_string(),
            last_command: None,
            set: LiveSet::new(),
            library: Vec::new(),
            library_query: String::new(),
            dirty: false,
            transport: Transport::new(ableton_audio::SAMPLE_RATE),
        }
    }

    /// Start with a Set loaded from disk.
    pub fn with_set(mut self, set: LiveSet) -> Self {
        self.status = format!(
            "Able-ton 0.1.0 · {} · {} tracks",
            set.state().name,
            set.state().tracks.len()
        );
        self.tempo = set.state().tempo;
        self.set = set;
        self.dirty = false;
        self
    }

    /// Show library items in the Browser.
    pub fn with_library(mut self, items: Vec<ableton_model::library::Item>) -> Self {
        self.library = items;
        self
    }

    /// Advance the transport clock by `dt` seconds when playing.
    pub fn advance(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        let frames = (dt * ableton_audio::SAMPLE_RATE as f64).round() as usize;
        self.transport.advance(frames);
        let (bar, beat, sixteenth, tick) = self
            .transport
            .musical(self.tempo, self.set.state().signature);
        self.time = [bar, beat, sixteenth, tick];
    }

    pub fn ui(&mut self, ctx: &Context) {
        ableton_theme::apply(ctx, &self.theme);
        self.handle_input(ctx);
        let dt = ctx.input(|i| i.stable_dt.min(0.1) as f64);
        self.advance(dt);
        if self.playing {
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.theme.palette.window))
            .show(ctx, |ui| {
                let regions = geometry::layout(
                    ui.max_rect().size(),
                    &self.theme.metrics,
                    self.browser_open,
                    self.detail_open,
                    self.info_open,
                );
                let hits = self.hits(&regions);
                let mut clicked = None;
                for (i, hit) in hits.iter().enumerate() {
                    let response = ui.interact(
                        hit.rect,
                        egui::Id::new(("ableton-hit", i)),
                        egui::Sense::click(),
                    );
                    if response.clicked() {
                        clicked = Some(hit.action);
                    }
                }
                if let Some(action) = clicked {
                    self.apply(action);
                }

                let painter = ui.painter().with_clip_rect(ui.max_rect());
                self.draw(&painter, &regions);
            });
    }

    fn draw(&self, p: &Painter, r: &Regions) {
        let c = &self.theme.palette;

        self.draw_control_bar(p, r.control_bar);

        if self.browser_open {
            p.rect_filled(r.browser, 0.0, c.panel);
            p.line_segment(
                [r.browser.right_top(), r.browser.right_bottom()],
                Stroke::new(1.0_f32, c.line_strong),
            );
            self.draw_browser(p, r.browser);
        }

        p.rect_filled(r.view, 0.0, c.window);
        match self.screen {
            Screen::Session => self.draw_session(p, r),
            Screen::Arrangement => self.draw_arrangement(p, r.view),
        }

        if self.detail_open {
            p.rect_filled(r.detail, 0.0, c.panel);
            p.line_segment(
                [r.detail.left_top(), r.detail.right_top()],
                Stroke::new(1.0_f32, c.line_strong),
            );
            self.draw_detail(p, r.detail);
        }

        if self.info_open {
            p.rect_filled(r.info_view, 0.0, c.recessed);
            p.line_segment(
                [r.info_view.left_top(), r.info_view.right_top()],
                Stroke::new(1.0_f32, c.line),
            );
            p.text(
                r.info_view.left_center() + Vec2::new(12.0, 0.0),
                Align2::LEFT_CENTER,
                &self.info_text,
                FontId::proportional(self.theme.metrics.font_body),
                c.text_dim,
            );
        }

        self.draw_status_bar(p, r.status_bar);
    }

    /// Read the bindings in `docs/live12/shortcuts.md` and apply the first match.
    fn handle_input(&mut self, ctx: &Context) {
        let pressed = ctx.input_mut(|i| {
            let keys = [
                (egui::Key::Tab, egui::Modifiers::NONE),
                (egui::Key::Tab, egui::Modifiers::SHIFT),
                (egui::Key::Questionmark, egui::Modifiers::SHIFT),
                (egui::Key::Space, egui::Modifiers::NONE),
                (egui::Key::Enter, egui::Modifiers::NONE),
                (egui::Key::F9, egui::Modifiers::NONE),
                (egui::Key::O, egui::Modifiers::NONE),
                (
                    egui::Key::Num3,
                    egui::Modifiers::CTRL | egui::Modifiers::ALT,
                ),
                (
                    egui::Key::Num4,
                    egui::Modifiers::CTRL | egui::Modifiers::ALT,
                ),
                (egui::Key::B, egui::Modifiers::CTRL | egui::Modifiers::ALT),
                (egui::Key::M, egui::Modifiers::CTRL | egui::Modifiers::ALT),
                (egui::Key::Comma, egui::Modifiers::CTRL),
                (egui::Key::T, egui::Modifiers::CTRL),
                (egui::Key::T, egui::Modifiers::CTRL | egui::Modifiers::SHIFT),
                (egui::Key::T, egui::Modifiers::CTRL | egui::Modifiers::ALT),
                (egui::Key::Z, egui::Modifiers::CTRL),
                (egui::Key::Y, egui::Modifiers::CTRL),
            ];
            for (key, mods) in keys {
                if i.consume_key(mods, key) {
                    return shortcuts::action_for(key, mods);
                }
            }
            None
        });
        if let Some(action) = pressed {
            self.apply(action);
        }
    }

    /// Apply one action. This is the only place that changes view state from a command.
    pub fn apply(&mut self, action: Action) {
        self.last_command = Some(action.id());
        match action {
            Action::ToggleView => {
                self.screen = match self.screen {
                    Screen::Session => Screen::Arrangement,
                    Screen::Arrangement => Screen::Session,
                };
            }
            Action::ToggleDetailPage => {
                self.detail_page = match self.detail_page {
                    DetailPage::Clip => DetailPage::Device,
                    DetailPage::Device => DetailPage::Clip,
                };
            }
            Action::ShowClipView => {
                self.detail_page = DetailPage::Clip;
                self.detail_open = true;
            }
            Action::ShowDeviceView => {
                self.detail_page = DetailPage::Device;
                self.detail_open = true;
            }
            Action::ToggleMixer => self.mixer_open = !self.mixer_open,
            Action::ToggleBrowser => self.browser_open = !self.browser_open,
            Action::ToggleInfoView => self.info_open = !self.info_open,
            Action::TogglePlay => {
                self.playing = !self.playing;
                self.transport.playing = self.playing;
            }
            Action::ToggleRecord => self.recording = !self.recording,
            Action::ToggleMetronome => self.metronome = !self.metronome,
            Action::OpenSettings => {
                self.info_text = "Settings are not built yet (M14).".to_string();
            }
            Action::ShowScreen(screen) => self.screen = screen,
            Action::SetDetailPage(page) => {
                self.detail_page = page;
                self.detail_open = true;
            }
            Action::SelectSlot { track, scene } => {
                self.selected = Some((track, scene));
                self.selected_track = track as usize;
                self.info_text = format!(
                    "Clip slot {} / {} selected. Press Enter to launch.",
                    track + 1,
                    scene + 1
                );
            }
            Action::SelectTrack(track) => {
                self.info_text = format!("Track {} selected.", track + 1);
            }
            Action::LaunchSelected => {
                let Some((track, scene)) = self.selected else {
                    self.info_text = "No clip slot selected.".to_string();
                    return;
                };
                let clip = self
                    .set
                    .state()
                    .tracks
                    .get(track as usize)
                    .and_then(|t| t.clips.get(scene as usize));
                match clip {
                    Some(clip) => {
                        self.launched = Some((track, scene));
                        self.playing = true;
                        self.transport.playing = true;
                        self.info_text = format!("Launched {}", clip.name);
                    }
                    None => {
                        self.launched = None;
                        self.info_text = "That clip slot is empty.".to_string();
                    }
                }
            }
            Action::AddAudioTrack | Action::AddMidiTrack | Action::AddReturnTrack => {
                let command = action.id();
                match ableton_commands::apply(&mut self.set, command, None) {
                    Ok(note) => {
                        self.info_text = note;
                        self.dirty = true;
                        self.status = format!(
                            "Able-ton 0.1.0 · {} · {} tracks{}",
                            self.set.state().name,
                            self.set.state().tracks.len(),
                            if self.dirty { " *" } else { "" }
                        );
                    }
                    Err(err) => self.info_text = err,
                }
            }
            Action::Undo | Action::Redo => {
                let command = action.id();
                match ableton_commands::apply(&mut self.set, command, None) {
                    Ok(note) => {
                        self.info_text = note;
                        self.status = format!(
                            "Able-ton 0.1.0 · {} · {} tracks",
                            self.set.state().name,
                            self.set.state().tracks.len()
                        );
                    }
                    Err(err) => self.info_text = err,
                }
            }
        }
    }

    /// Clickable rectangles for this frame. The same helpers draw them, so hit and paint agree.
    fn hits(&self, r: &Regions) -> Vec<Hit> {
        let mut out = Vec::new();
        let [session, arrangement] = view_selector_rects(r.control_bar);
        out.push(Hit {
            rect: session,
            action: Action::ShowScreen(Screen::Session),
        });
        out.push(Hit {
            rect: arrangement,
            action: Action::ShowScreen(Screen::Arrangement),
        });

        let [clip, device] = detail_tab_rects(r.detail);
        out.push(Hit {
            rect: clip,
            action: Action::SetDetailPage(DetailPage::Clip),
        });
        out.push(Hit {
            rect: device,
            action: Action::SetDetailPage(DetailPage::Device),
        });

        if self.screen == Screen::Session {
            let grid = session_grid(r, &self.theme.metrics, self.mixer_open);
            let track_count = self.set.state().tracks.len();
            for (track, scene, rect) in grid.slots.iter().filter(|(t, _, _)| *t < track_count) {
                out.push(Hit {
                    rect: *rect,
                    action: Action::SelectSlot {
                        track: *track as u16,
                        scene: *scene as u16,
                    },
                });
            }
        }
        out
    }

    fn draw_control_bar(&self, p: &Painter, bar: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        p.rect_filled(bar, 0.0, c.chrome);
        p.line_segment(
            [bar.left_bottom(), bar.right_bottom()],
            Stroke::new(1.0_f32, c.line_strong),
        );

        let cy = bar.center().y;
        let mut x = bar.left() + 10.0;
        let dim = FontId::proportional(m.font_body);
        let body = FontId::proportional(m.font_label);
        let mono = FontId::monospace(m.font_label);

        // 1. Browser Options.
        let icon = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::new(16.0, 14.0));
        p.rect_stroke(
            icon,
            2.0,
            Stroke::new(1.0_f32, c.text_dim),
            egui::StrokeKind::Inside,
        );
        p.line_segment(
            [
                Pos2::new(icon.left() + 5.0, icon.top() + 2.0),
                Pos2::new(icon.left() + 5.0, icon.bottom() - 2.0),
            ],
            Stroke::new(1.0_f32, c.text_dim),
        );
        x += 26.0;
        x = separator(p, x, bar, c.line);

        // 2. Tempo Settings and Metronome.
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(x, cy - 6.0),
                Pos2::new(x, cy + 6.0),
                Pos2::new(x + 9.0, cy),
            ],
            c.text_dim,
            Stroke::NONE,
        ));
        x += 16.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            format!("{:.2}", self.tempo),
            mono.clone(),
            c.text,
        );
        x += 46.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "BPM",
            dim.clone(),
            c.text_dim,
        );
        x += 34.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "4/4",
            body.clone(),
            c.text,
        );
        x += 30.0;
        x = separator(p, x, bar, c.line);

        // 3. Scale Settings.
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "Scale Off",
            dim.clone(),
            c.text_dim,
        );
        x += 68.0;
        x = separator(p, x, bar, c.line);

        // 4. Follow and Arrangement Position.
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "Follow",
            dim.clone(),
            c.text_dim,
        );
        x += 44.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            format!(
                "{} . {} . {} . {}",
                self.time[0], self.time[1], self.time[2], self.time[3]
            ),
            mono.clone(),
            c.text,
        );
        x += 112.0;
        p.text(
            Pos2::new(x + 4.0, cy),
            Align2::LEFT_CENTER,
            seconds_text(self.transport.seconds()),
            FontId::monospace(m.font_body),
            c.text_dim,
        );
        x += 84.0;
        x = separator(p, x, bar, c.line);

        // 5. Transport Controls.
        p.rect_filled(
            Rect::from_center_size(Pos2::new(x + 6.0, cy), Vec2::new(10.0, 10.0)),
            0.0,
            c.text,
        );
        x += 24.0;
        let play = Pos2::new(x + 7.0, cy);
        p.add(egui::Shape::convex_polygon(
            vec![
                play + Vec2::new(-5.0, -6.0),
                play + Vec2::new(-5.0, 6.0),
                play + Vec2::new(6.0, 0.0),
            ],
            if self.playing { c.play } else { c.text },
            Stroke::NONE,
        ));
        x += 28.0;
        p.circle_filled(
            Pos2::new(x + 6.0, cy),
            5.5,
            if self.recording { c.record } else { c.text_dim },
        );
        x += 26.0;
        x = separator(p, x, bar, c.line);

        // 6. Automation and Capture MIDI.
        p.circle_stroke(
            Pos2::new(x + 6.0, cy),
            5.5,
            Stroke::new(1.0_f32, c.text_dim),
        );
        x += 20.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "MIDI",
            dim.clone(),
            c.text_dim,
        );
        x += 34.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "Automation",
            dim.clone(),
            c.text_dim,
        );
        x += 74.0;
        x = separator(p, x, bar, c.line);

        // 7. Arrangement Loop Settings.
        p.rect_stroke(
            Rect::from_center_size(Pos2::new(x + 10.0, cy), Vec2::new(22.0, 12.0)),
            2.0,
            Stroke::new(1.0_f32, c.text_dim),
            egui::StrokeKind::Inside,
        );
        x += 30.0;
        p.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            "Loop",
            dim.clone(),
            c.text_dim,
        );
        x += 40.0;
        separator(p, x, bar, c.line);

        // 8. MIDI and CPU Settings.
        let right_limit = bar.right() - 170.0;
        let cpu_x = (x + 8.0).min(right_limit);
        p.text(
            Pos2::new(cpu_x, cy),
            Align2::LEFT_CENTER,
            "CPU 5%",
            dim.clone(),
            c.text_dim,
        );

        // 9. View Selector.
        let [session, arrangement] = view_selector_rects(bar);
        p.rect_filled(session.union(arrangement), 3.0, c.recessed);
        let active = match self.screen {
            Screen::Session => session,
            Screen::Arrangement => arrangement,
        };
        p.rect_filled(active.shrink(2.0), 2.0, c.panel_alt);
        p.text(
            session.center(),
            Align2::CENTER_CENTER,
            "Session",
            FontId::proportional(m.font_small),
            if self.screen == Screen::Session {
                c.text
            } else {
                c.text_dim
            },
        );
        p.text(
            arrangement.center(),
            Align2::CENTER_CENTER,
            "Arrangement",
            FontId::proportional(m.font_small),
            if self.screen == Screen::Arrangement {
                c.text
            } else {
                c.text_dim
            },
        );
    }

    fn draw_browser(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let mut y = area.top() + 12.0;
        let x = area.left() + 12.0;

        p.text(
            Pos2::new(x, y),
            Align2::LEFT_TOP,
            "Sounds",
            FontId::proportional(m.font_label + 1.0),
            c.text,
        );
        y += 22.0;

        let search = Rect::from_min_size(Pos2::new(x, y), Vec2::new(area.width() - 24.0, 20.0));
        p.rect_filled(search, 3.0, c.recessed);
        p.rect_stroke(
            search,
            3.0,
            Stroke::new(1.0_f32, c.line),
            egui::StrokeKind::Inside,
        );
        p.text(
            search.left_center() + Vec2::new(7.0, 0.0),
            Align2::LEFT_CENTER,
            "Search",
            FontId::proportional(m.font_small),
            c.text_disabled,
        );
        y += 30.0;

        let rows = [
            ("Collections", 0),
            ("Sounds", 0),
            ("  Drums", 1),
            ("  Instruments", 1),
            ("  Audio Effects", 1),
            ("  MIDI Effects", 1),
            ("  Max for Live", 1),
            ("  Plug-Ins", 1),
            ("Samples", 0),
            ("Clips", 0),
            ("Packs", 0),
            ("User Library", 0),
            ("Current Project", 0),
            ("Cloud", 0),
            ("Tuning", 0),
            ("Groove Pool", 0),
        ];
        for (label, depth) in rows {
            let indent = x + depth as f32 * 12.0;
            if depth == 0 && y + 16.0 < area.bottom() {
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(area.left() + 2.0, y),
                        Vec2::new(area.width() - 4.0, 18.0),
                    ),
                    2.0,
                    c.panel,
                );
            }
            p.text(
                Pos2::new(indent, y + 6.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(m.font_body),
                if depth == 0 { c.text } else { c.text_dim },
            );
            y += 19.0;
        }

        if !self.library.is_empty() && y + 20.0 < area.bottom() {
            y += 6.0;
            p.text(
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                format!("User Library · {}", self.library.len()),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            y += 18.0;
            for item in self.library.iter().take(12) {
                if y + 16.0 > area.bottom() {
                    break;
                }
                p.text(
                    Pos2::new(x + 4.0, y + 6.0),
                    Align2::LEFT_CENTER,
                    format!("{}  {}", item.kind.label(), item.name),
                    FontId::proportional(m.font_small),
                    c.text,
                );
                y += 17.0;
            }
        }
    }

    fn draw_session(&self, p: &Painter, r: &Regions) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let area = r.view;
        let grid = session_grid(r, m, self.mixer_open);
        let scenes_bottom = grid.scenes_bottom;
        let track_w = m.track_width.max(44.0);
        let slot_h = m.clip_slot.max(24.0);
        let header_h = m.track_header;

        for (col, track) in self
            .set
            .state()
            .tracks
            .iter()
            .take(grid.columns)
            .enumerate()
        {
            let x0 = area.left() + col as f32 * track_w;
            let color = c.track[track.color as usize % c.track.len()];

            let header =
                Rect::from_min_size(Pos2::new(x0, area.top()), Vec2::new(track_w, header_h));
            p.rect_filled(header, 0.0, c.panel_alt);
            p.rect_filled(
                Rect::from_min_size(header.min, Vec2::new(track_w, 3.0)),
                0.0,
                color,
            );
            p.text(
                header.left_top() + Vec2::new(7.0, 12.0),
                Align2::LEFT_CENTER,
                &track.name,
                FontId::proportional(m.font_small),
                c.text,
            );
            p.line_segment(
                [header.right_top(), header.right_bottom()],
                Stroke::new(1.0_f32, c.line),
            );
            if col == self.selected_track {
                p.rect_stroke(
                    header,
                    0.0,
                    Stroke::new(1.0_f32, c.selection),
                    egui::StrokeKind::Inside,
                );
            }

            for (t, row, slot) in &grid.slots {
                if *t != col {
                    continue;
                }
                p.rect_filled(*slot, 2.0, c.recessed);
                if let Some(clip) = track.clips.get(*row) {
                    let clip_color = c.track[clip.color as usize % c.track.len()];
                    let clip_rect = slot.shrink2(Vec2::new(3.0, 3.0));
                    p.rect_filled(clip_rect, 2.0, clip_color.gamma_multiply(0.9));
                    p.text(
                        clip_rect.left_center() + Vec2::new(5.0, 0.0),
                        Align2::LEFT_CENTER,
                        &clip.name,
                        FontId::proportional(m.font_small),
                        c.window,
                    );
                }
                if self.selected == Some((*t as u16, *row as u16)) {
                    p.rect_stroke(
                        *slot,
                        2.0,
                        Stroke::new(1.0_f32, c.selection),
                        egui::StrokeKind::Inside,
                    );
                }
                if self.launched == Some((*t as u16, *row as u16)) {
                    let pos = Pos2::new(slot.right() - 10.0, slot.center().y);
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            pos + Vec2::new(-4.0, -4.0),
                            pos + Vec2::new(-4.0, 4.0),
                            pos + Vec2::new(4.0, 0.0),
                        ],
                        c.play,
                        Stroke::NONE,
                    ));
                }
            }

            // Track Status field, then the mixer strip.
            let status = Rect::from_min_size(
                Pos2::new(x0 + 2.0, scenes_bottom - 18.0),
                Vec2::new(track_w - 4.0, 16.0),
            );
            p.rect_filled(status, 2.0, c.panel);
            if self.mixer_open {
                let strip = Rect::from_min_max(
                    Pos2::new(x0, scenes_bottom),
                    Pos2::new(x0 + track_w, area.bottom()),
                );
                self.draw_channel(
                    p,
                    strip,
                    color,
                    ChannelView {
                        volume: track.volume,
                        pan: track.pan,
                        mute: track.mute,
                        solo: track.solo,
                        arm: track.arm,
                        main: false,
                    },
                );
            }
        }

        // Main column: scene launch buttons and scene numbers.
        let main = grid.main;
        p.rect_filled(main, 0.0, c.panel);
        p.line_segment(
            [main.left_top(), main.left_bottom()],
            Stroke::new(1.0_f32, c.line_strong),
        );
        p.text(
            Pos2::new(main.center().x, area.top() + header_h / 2.0),
            Align2::CENTER_CENTER,
            "Main",
            FontId::proportional(m.font_small),
            c.text,
        );

        let mut y = area.top() + header_h + 2.0;
        for row in 0..grid.rows {
            let scene = Rect::from_min_size(
                Pos2::new(main.left() + 6.0, y),
                Vec2::new(main.width() - 12.0, slot_h - 2.0),
            );
            p.rect_filled(scene, 2.0, c.recessed);
            let tri = Pos2::new(scene.left() + 12.0, scene.center().y);
            p.add(egui::Shape::convex_polygon(
                vec![
                    tri + Vec2::new(-4.0, -5.0),
                    tri + Vec2::new(-4.0, 5.0),
                    tri + Vec2::new(5.0, 0.0),
                ],
                c.text_dim,
                Stroke::NONE,
            ));
            p.text(
                Pos2::new(scene.right() - 6.0, scene.center().y),
                Align2::RIGHT_CENTER,
                format!("{}", row + 1),
                FontId::proportional(m.font_small),
                c.text_disabled,
            );
            y += slot_h;
        }

        if self.mixer_open {
            let strip = Rect::from_min_max(
                Pos2::new(main.left(), scenes_bottom),
                Pos2::new(main.right(), area.bottom()),
            );
            self.draw_channel(
                p,
                strip.shrink2(Vec2::new(4.0, 0.0)),
                c.text_dim,
                ChannelView {
                    volume: 0.85,
                    pan: 0.0,
                    mute: false,
                    solo: false,
                    arm: false,
                    main: true,
                },
            );
        }
    }

    fn draw_channel(&self, p: &Painter, strip: Rect, color: Color32, view: ChannelView) {
        let c = &self.theme.palette;
        p.rect_filled(strip, 0.0, c.panel);
        p.line_segment(
            [strip.left_top(), strip.right_top()],
            Stroke::new(1.0_f32, c.line_strong),
        );

        let inner = strip.shrink2(Vec2::new(5.0, 6.0));
        let meter = Rect::from_min_size(
            Pos2::new(inner.left(), inner.top()),
            Vec2::new(6.0, inner.height() - 46.0),
        );
        p.rect_filled(meter, 1.0, c.meter_bg);
        let level = (view.volume * 0.6).clamp(0.05, 1.0);
        let filled = Rect::from_min_max(
            Pos2::new(meter.left(), meter.bottom() - meter.height() * level),
            meter.max,
        );
        p.rect_filled(filled, 1.0, color);

        let fader = Rect::from_min_size(
            Pos2::new(meter.right() + 6.0, inner.top()),
            Vec2::new(6.0, inner.height() - 46.0),
        );
        p.rect_filled(fader, 2.0, c.meter_bg);
        let handle = Rect::from_center_size(
            Pos2::new(
                fader.center().x,
                fader.top() + (1.0 - view.volume.clamp(0.0, 1.0)) * fader.height(),
            ),
            Vec2::new(14.0, 10.0),
        );
        p.rect_filled(handle, 2.0, c.text_dim);

        let pan = Pos2::new(fader.right() + 9.0, inner.top() + 10.0);
        p.circle_stroke(pan, 6.0, Stroke::new(1.0_f32, c.text_dim));
        p.circle_filled(pan + Vec2::new(view.pan * 2.5, 0.0), 2.0, c.text_dim);

        let buttons_y = inner.bottom() - 20.0;
        for (i, (label, active)) in [("M", view.mute), ("S", view.solo), ("R", view.arm)]
            .iter()
            .enumerate()
        {
            let bx = inner.left() + i as f32 * 18.0;
            let button = Rect::from_min_size(Pos2::new(bx, buttons_y), Vec2::new(15.0, 14.0));
            let fill = if *active { c.accent } else { c.panel_alt };
            p.rect_filled(button, 2.0, fill);
            p.text(
                button.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::proportional(9.0),
                if *active { c.window } else { c.text_dim },
            );
        }

        p.text(
            Pos2::new(inner.left(), inner.bottom() - 4.0),
            Align2::LEFT_BOTTOM,
            if view.main { "Main" } else { "A" },
            FontId::proportional(9.0),
            c.text_disabled,
        );
    }

    fn draw_arrangement(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        p.rect_filled(area, 0.0, c.window);

        let overview_h = 16.0;
        let ruler_h = 24.0;
        let header_h = 26.0;
        let drop_h = 34.0;
        let header_w = 190.0;

        // Overview strip.
        let overview = Rect::from_min_size(area.min, Vec2::new(area.width(), overview_h));
        p.rect_filled(overview, 0.0, c.recessed);
        p.rect_stroke(
            Rect::from_min_size(
                Pos2::new(area.left() + 40.0, overview.top() + 3.0),
                Vec2::new(area.width() * 0.35, overview.height() - 6.0),
            ),
            2.0,
            Stroke::new(1.0_f32, c.line_strong),
            egui::StrokeKind::Inside,
        );

        // Beat-time ruler.
        let ruler = Rect::from_min_size(
            Pos2::new(area.left(), area.top() + overview_h),
            Vec2::new(area.width(), ruler_h),
        );
        p.rect_filled(ruler, 0.0, c.panel_alt);
        p.line_segment(
            [ruler.left_bottom(), ruler.right_bottom()],
            Stroke::new(1.0_f32, c.line),
        );
        let mut bx = ruler.left() + header_w;
        let mut bar = 1;
        while bx < ruler.right() {
            p.line_segment(
                [Pos2::new(bx, ruler.top()), Pos2::new(bx, area.bottom())],
                Stroke::new(1.0_f32, c.line),
            );
            p.text(
                Pos2::new(bx + 4.0, ruler.center().y),
                Align2::LEFT_CENTER,
                format!("{bar}"),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            bx += 96.0;
            bar += 1;
        }

        // Track headers and lanes, from the Set.
        let lanes_top = ruler.bottom() + header_h;
        let mut y = lanes_top;
        for (index, track) in self.set.state().tracks.iter().enumerate() {
            if y + 56.0 > area.bottom() - drop_h {
                break;
            }
            let header = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(header_w, 56.0));
            p.rect_filled(header, 0.0, c.panel);
            if index == self.selected_track {
                p.rect_filled(
                    Rect::from_min_size(header.min, Vec2::new(3.0, header.height())),
                    0.0,
                    c.selection,
                );
            }
            p.text(
                Pos2::new(header.left() + 10.0, header.top() + 14.0),
                Align2::LEFT_CENTER,
                track.name.clone(),
                FontId::proportional(m.font_body),
                c.text,
            );
            p.text(
                Pos2::new(header.left() + 10.0, header.top() + 32.0),
                Align2::LEFT_CENTER,
                db_text(track.volume),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            let lane = Rect::from_min_max(
                Pos2::new(area.left() + header_w, y),
                Pos2::new(area.right(), y + 56.0),
            );
            for clip in &track.clips {
                let rect = clip_rect(lane, clip.start, clip.length);
                if rect.left() > lane.right() {
                    continue;
                }
                let color = c.track[clip.color as usize % c.track.len()];
                p.rect_filled(rect, 2.0, color.gamma_multiply(0.85));
                p.text(
                    rect.left_center() + Vec2::new(5.0, 0.0),
                    Align2::LEFT_CENTER,
                    &clip.name,
                    FontId::proportional(m.font_small),
                    c.text,
                );
            }
            if let Some(auto) = track.automation.iter().find(|l| l.target == "volume") {
                let points: Vec<Pos2> = auto
                    .points
                    .iter()
                    .map(|point| {
                        let beats = point.time * self.tempo / 60.0;
                        let x = lane.left() + beats as f32 * PX_PER_BEAT;
                        let norm = (point.value.clamp(-60.0, 6.0) + 60.0) / 66.0;
                        let y = lane.bottom() - 6.0 - norm * (lane.height() - 12.0);
                        Pos2::new(x, y)
                    })
                    .collect();
                if points.len() >= 2 {
                    p.add(egui::Shape::line(points, Stroke::new(1.5_f32, c.accent)));
                }
            }
            p.line_segment(
                [
                    Pos2::new(area.left(), y + 56.0),
                    Pos2::new(area.right(), y + 56.0),
                ],
                Stroke::new(1.0_f32, c.line),
            );
            y += 56.0;
        }

        // Playhead at the transport position.
        let beats = self.transport.position as f64 / self.transport.sample_rate * self.tempo / 60.0;
        let play_x = area.left() + header_w + beats as f32 * PX_PER_BEAT;
        if play_x < area.right() {
            p.line_segment(
                [
                    Pos2::new(play_x, ruler.top()),
                    Pos2::new(play_x, area.bottom() - drop_h),
                ],
                Stroke::new(1.0_f32, c.play),
            );
        }

        // Mixer drop area.
        let drop = Rect::from_min_max(
            Pos2::new(area.left(), area.bottom() - drop_h),
            Pos2::new(area.right(), area.bottom()),
        );
        p.rect_filled(drop, 0.0, c.panel);
        p.text(
            drop.center(),
            Align2::CENTER_CENTER,
            "Drop an instrument or effect here to create a track",
            FontId::proportional(m.font_small),
            c.text_disabled,
        );
    }

    fn draw_detail(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;

        // Panel chooser: Clip and Device.
        let [clip_tab, device_tab] = detail_tab_rects(area);
        for (page, label, tab) in [
            (DetailPage::Clip, "Clip", clip_tab),
            (DetailPage::Device, "Device", device_tab),
        ] {
            if page == self.detail_page {
                p.rect_filled(tab, 2.0, c.panel_alt);
                p.line_segment(
                    [tab.left_bottom(), tab.right_bottom()],
                    Stroke::new(2.0_f32, c.accent),
                );
            }
            p.text(
                tab.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(m.font_body),
                if page == self.detail_page {
                    c.text
                } else {
                    c.text_dim
                },
            );
        }

        let body = Rect::from_min_max(
            Pos2::new(area.left(), area.top() + 30.0),
            Pos2::new(area.right(), area.bottom()),
        );
        p.rect_filled(body, 0.0, c.recessed);

        match self.detail_page {
            DetailPage::Clip => {
                let panel = Rect::from_min_size(body.min, Vec2::new(230.0, body.height()));
                p.rect_filled(panel, 0.0, c.panel);
                p.line_segment(
                    [panel.right_top(), panel.right_bottom()],
                    Stroke::new(1.0_f32, c.line),
                );
                let selected_clip = self.selected.and_then(|(t, s)| {
                    self.set
                        .state()
                        .tracks
                        .get(t as usize)
                        .and_then(|track| track.clips.get(s as usize))
                });
                let tempo = self.set.state().tempo;
                let start = selected_clip.map(|c| c.start).unwrap_or(0.0);
                let end = selected_clip.map(|c| c.start + c.length).unwrap_or(4.0);
                let fields = [
                    ("Start", bar_beat(beats_at(start, tempo))),
                    ("End", bar_beat(beats_at(end, tempo))),
                    (
                        "Warp",
                        if selected_clip.map(|c| c.warp).unwrap_or(false) {
                            "On".to_string()
                        } else {
                            "Off".to_string()
                        },
                    ),
                    (
                        "Mode",
                        selected_clip
                            .map(|c| c.warp_mode.label().to_string())
                            .unwrap_or_else(|| "Beats".to_string()),
                    ),
                    ("Loop", "On".to_string()),
                    ("Signature", "4/4".to_string()),
                    ("Groove", "None".to_string()),
                    ("Scale", "Off".to_string()),
                ];
                let mut fy = panel.top() + 10.0;
                for (label, value) in fields {
                    p.text(
                        Pos2::new(panel.left() + 10.0, fy + 6.0),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(m.font_body),
                        c.text_dim,
                    );
                    p.text(
                        Pos2::new(panel.right() - 10.0, fy + 6.0),
                        Align2::RIGHT_CENTER,
                        value,
                        FontId::proportional(m.font_body),
                        c.text,
                    );
                    fy += 22.0;
                }

                let editor = Rect::from_min_max(Pos2::new(panel.right(), body.top()), body.max);
                let tabs = ["Sample", "Envelopes", "MPE"];
                let mut tx = editor.left() + 10.0;
                for (i, label) in tabs.iter().enumerate() {
                    let tab = Rect::from_min_size(
                        Pos2::new(tx, editor.top() + 6.0),
                        Vec2::new(64.0, 18.0),
                    );
                    if i == 0 {
                        p.rect_filled(tab, 2.0, c.panel_alt);
                    }
                    p.text(
                        tab.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::proportional(m.font_small),
                        if i == 0 { c.text } else { c.text_dim },
                    );
                    tx += 68.0;
                }
                let wave = Rect::from_min_max(
                    Pos2::new(editor.left() + 10.0, editor.top() + 32.0),
                    Pos2::new(editor.right() - 10.0, editor.bottom() - 10.0),
                );
                p.rect_filled(wave, 2.0, c.panel);
                p.line_segment(
                    [wave.left_center(), wave.right_center()],
                    Stroke::new(1.0_f32, c.line),
                );
                let clip = self.selected.and_then(|(t, s)| {
                    self.set
                        .state()
                        .tracks
                        .get(t as usize)
                        .and_then(|track| track.clips.get(s as usize))
                });
                if let Some(clip) = clip {
                    if clip.kind == ClipKind::Midi && !clip.notes.is_empty() {
                        const TOP: u8 = 84;
                        const BOTTOM: u8 = 48;
                        let rows = (TOP - BOTTOM + 1) as f32;
                        let len = clip.length.max(0.25);
                        for pitch in (BOTTOM..=TOP).step_by(12) {
                            let row = TOP.saturating_sub(pitch) as f32;
                            let y = wave.top() + row / rows * wave.height();
                            p.line_segment(
                                [Pos2::new(wave.left(), y), Pos2::new(wave.right(), y)],
                                Stroke::new(1.0_f32, c.line),
                            );
                        }
                        for note in &clip.notes {
                            if note.pitch < BOTTOM || note.pitch > TOP {
                                continue;
                            }
                            let x = wave.left()
                                + ((note.start / len).clamp(0.0, 1.0) as f32) * wave.width();
                            let w = ((note.duration / len).clamp(0.0, 1.0) as f32) * wave.width();
                            let row = TOP.saturating_sub(note.pitch) as f32;
                            let rect = Rect::from_min_size(
                                Pos2::new(x, wave.top() + row / rows * wave.height()),
                                Vec2::new(w.max(3.0), (wave.height() / rows).max(3.0)),
                            );
                            p.rect_filled(rect, 1.0, c.accent);
                        }
                    } else {
                        p.text(
                            wave.center(),
                            Align2::CENTER_CENTER,
                            &clip.name,
                            FontId::proportional(m.font_body),
                            c.text,
                        );
                    }
                } else {
                    p.text(
                        wave.center(),
                        Align2::CENTER_CENTER,
                        "No clip selected",
                        FontId::proportional(m.font_body),
                        c.text_disabled,
                    );
                }
            }
            DetailPage::Device => {
                let devices = self
                    .set
                    .state()
                    .tracks
                    .get(self.selected_track)
                    .map(|t| t.devices.as_slice())
                    .unwrap_or(&[]);
                let macros = self
                    .set
                    .state()
                    .tracks
                    .get(self.selected_track)
                    .map(|t| t.macros.as_slice())
                    .unwrap_or(&[]);
                let strip_h = if macros.is_empty() { 0.0 } else { 54.0 };
                if devices.is_empty() {
                    let chain = Rect::from_min_size(
                        body.left_top() + Vec2::new(10.0, 10.0),
                        Vec2::new(180.0, 34.0),
                    );
                    p.rect_filled(chain, 3.0, c.panel_alt);
                    p.text(
                        chain.center(),
                        Align2::CENTER_CENTER,
                        "Drop an effect here",
                        FontId::proportional(m.font_small),
                        c.text_dim,
                    );
                } else {
                    let mut x = body.left() + 10.0;
                    for device in devices {
                        let cell = Rect::from_min_size(
                            Pos2::new(x, body.top() + 8.0),
                            Vec2::new(170.0, body.height() - 16.0 - strip_h),
                        );
                        p.rect_filled(cell, 3.0, c.panel);
                        p.rect_filled(
                            Rect::from_min_size(cell.min, Vec2::new(cell.width(), 20.0)),
                            3.0,
                            c.panel_alt,
                        );
                        p.text(
                            cell.left_top() + Vec2::new(8.0, 10.0),
                            Align2::LEFT_CENTER,
                            &device.name,
                            FontId::proportional(m.font_body),
                            if device.bypass {
                                c.text_disabled
                            } else {
                                c.text
                            },
                        );
                        p.circle_filled(
                            cell.right_top() + Vec2::new(-12.0, 10.0),
                            4.0,
                            if device.bypass {
                                c.text_disabled
                            } else {
                                c.accent
                            },
                        );
                        if let Some(spec) = ableton_devices::spec(&device.id) {
                            let mut py = cell.top() + 28.0;
                            for (index, param) in spec.params.iter().enumerate() {
                                if py + 20.0 > cell.bottom() {
                                    break;
                                }
                                let value =
                                    device.values.get(index).copied().unwrap_or(param.default);
                                let span = param.max - param.min;
                                let norm = if span > 0.0 {
                                    ((value - param.min) / span).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                p.text(
                                    Pos2::new(cell.left() + 8.0, py + 5.0),
                                    Align2::LEFT_CENTER,
                                    param.name,
                                    FontId::proportional(m.font_small),
                                    c.text_dim,
                                );
                                let bar = Rect::from_min_size(
                                    Pos2::new(cell.left() + 8.0, py + 12.0),
                                    Vec2::new(cell.width() - 16.0, 3.0),
                                );
                                p.rect_filled(bar, 1.0, c.recessed);
                                p.rect_filled(
                                    Rect::from_min_size(
                                        bar.min,
                                        Vec2::new(bar.width() * norm, 3.0),
                                    ),
                                    1.0,
                                    c.accent,
                                );
                                py += 22.0;
                            }
                        }
                        x += 178.0;
                    }
                }
                if !macros.is_empty() {
                    let strip = Rect::from_min_max(
                        Pos2::new(body.left(), body.bottom() - strip_h),
                        body.max,
                    );
                    p.rect_filled(strip, 0.0, c.panel_alt);
                    p.line_segment(
                        [strip.left_top(), strip.right_top()],
                        Stroke::new(1.0_f32, c.line),
                    );
                    let mut mx = strip.left() + 8.0;
                    for (index, mac) in macros.iter().take(8).enumerate() {
                        let cell = Rect::from_min_size(
                            Pos2::new(mx, strip.top() + 4.0),
                            Vec2::new(64.0, strip_h - 8.0),
                        );
                        p.rect_filled(cell, 2.0, c.panel);
                        p.text(
                            cell.left_top() + Vec2::new(4.0, 9.0),
                            Align2::LEFT_CENTER,
                            format!("{} {}", index + 1, mac.name),
                            FontId::proportional(m.font_small),
                            c.text_dim,
                        );
                        let bar = Rect::from_min_size(
                            Pos2::new(cell.left() + 4.0, cell.bottom() - 10.0),
                            Vec2::new(cell.width() - 8.0, 4.0),
                        );
                        p.rect_filled(bar, 1.0, c.recessed);
                        p.rect_filled(
                            Rect::from_min_size(
                                bar.min,
                                Vec2::new(bar.width() * mac.value.clamp(0.0, 1.0), 4.0),
                            ),
                            1.0,
                            c.accent,
                        );
                        mx += 70.0;
                    }
                }
            }
        }
    }

    fn draw_status_bar(&self, p: &Painter, bar: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        p.rect_filled(bar, 0.0, c.chrome);
        p.line_segment(
            [bar.left_top(), bar.right_top()],
            Stroke::new(1.0_f32, c.line),
        );
        p.text(
            bar.left_center() + Vec2::new(10.0, 0.0),
            Align2::LEFT_CENTER,
            &self.status,
            FontId::proportional(m.font_small),
            c.text_dim,
        );
        p.text(
            bar.right_center() - Vec2::new(10.0, 0.0),
            Align2::RIGHT_CENTER,
            "44.1 kHz · 512 samples",
            FontId::proportional(m.font_small),
            c.text_dim,
        );
    }
}

/// A clickable rectangle and the action it fires.
#[derive(Clone, Copy, Debug)]
struct Hit {
    rect: Rect,
    action: Action,
}

/// What one mixer strip shows.
#[derive(Clone, Copy, Debug)]
struct ChannelView {
    volume: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    arm: bool,
    main: bool,
}

/// Session grid geometry, shared by the painter and the hit map.
struct SessionGrid {
    columns: usize,
    rows: usize,
    slots: Vec<(usize, usize, Rect)>,
    main: Rect,
    scenes_bottom: f32,
}

fn session_grid(r: &Regions, m: &ableton_theme::Metrics, mixer_open: bool) -> SessionGrid {
    let area = r.view;
    let mixer_h = if mixer_open {
        r.session_mixer.height()
    } else {
        0.0
    };
    let scenes_bottom = area.bottom() - mixer_h;
    let grid_w = (area.width() - m.master_width).max(0.0);
    let track_w = m.track_width.max(44.0);
    let columns = ((grid_w / track_w).floor() as usize).clamp(1, 64);
    let slot_h = m.clip_slot.max(24.0);
    let header_h = m.track_header;
    let rows =
        (((scenes_bottom - area.top() - header_h - 20.0) / slot_h).floor() as usize).clamp(1, 64);

    let mut slots = Vec::with_capacity(columns * rows);
    for col in 0..columns {
        let x0 = area.left() + col as f32 * track_w;
        for row in 0..rows {
            let y = area.top() + header_h + 2.0 + row as f32 * slot_h;
            let rect = Rect::from_min_size(
                Pos2::new(x0 + 2.0, y),
                Vec2::new(track_w - 4.0, slot_h - 2.0),
            );
            slots.push((col, row, rect));
        }
    }

    SessionGrid {
        columns,
        rows,
        slots,
        main: Rect::from_min_max(
            Pos2::new(area.left() + grid_w, area.top()),
            Pos2::new(area.right(), area.bottom()),
        ),
        scenes_bottom,
    }
}

/// The two halves of the Control Bar view selector, at the top right.
fn view_selector_rects(bar: Rect) -> [Rect; 2] {
    let seg = Rect::from_center_size(
        Pos2::new(bar.right() - 84.0, bar.center().y),
        Vec2::new(150.0, 22.0),
    );
    let half = seg.width() / 2.0;
    [
        Rect::from_min_size(seg.min, Vec2::new(half, seg.height())),
        Rect::from_min_size(
            Pos2::new(seg.left() + half, seg.top()),
            Vec2::new(half, seg.height()),
        ),
    ]
}

/// The Clip and Device tabs of the detail view.
fn detail_tab_rects(area: Rect) -> [Rect; 2] {
    let clip = Rect::from_min_size(
        Pos2::new(area.left() + 8.0, area.top() + 5.0),
        Vec2::new(52.0, 20.0),
    );
    let device = Rect::from_min_size(
        Pos2::new(area.left() + 64.0, area.top() + 5.0),
        Vec2::new(52.0, 20.0),
    );
    [clip, device]
}

fn seconds_text(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    format!(
        "{:02}:{:02}:{:02}",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

/// Pixels per quarter note in the Arrangement lanes.
const PX_PER_BEAT: f32 = 24.0;

/// Clip rectangle inside an Arrangement lane.
fn clip_rect(lane: Rect, start: f64, length: f64) -> Rect {
    let x = lane.left() + start.max(0.0) as f32 * PX_PER_BEAT;
    let width = (length.max(0.0) as f32 * PX_PER_BEAT).max(6.0);
    Rect::from_min_size(
        Pos2::new(x, lane.top() + 8.0),
        Vec2::new(width, lane.height() - 16.0),
    )
}

/// Linear gain to a dB label, with silence shown as -inf.
fn db_text(gain: f32) -> String {
    if gain <= 0.0 {
        "-inf dB".to_string()
    } else {
        format!("{:.1} dB", 20.0 * gain.log10())
    }
}

/// Seconds at a tempo to quarter notes.
fn beats_at(seconds: f64, tempo: f64) -> f64 {
    seconds * tempo / 60.0
}

/// Quarter notes to Live's bar.beat.sixteenth text, one based.
fn bar_beat(beats: f64) -> String {
    let beats = beats.max(0.0);
    let bar = (beats / 4.0).floor() as u32 + 1;
    let beat = (beats % 4.0).floor() as u32 + 1;
    let sixteenth = ((beats % 1.0) * 4.0).floor() as u32 + 1;
    format!("{bar}.{beat}.{sixteenth}")
}

fn separator(p: &Painter, x: f32, bar: Rect, color: Color32) -> f32 {
    p.line_segment(
        [
            Pos2::new(x, bar.top() + 10.0),
            Pos2::new(x, bar.bottom() - 10.0),
        ],
        Stroke::new(1.0_f32, color),
    );
    x + 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_starts_with_dark_theme_and_session_view() {
        let s = Shell::new(ThemeKind::Dark);
        assert_eq!(s.screen, Screen::Session);
        assert!(s.detail_open);
        assert!(s.mixer_open);
        assert_eq!(s.tempo, 120.0);
    }

    #[test]
    fn actions_change_view_state() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::ToggleView);
        assert_eq!(s.screen, Screen::Arrangement);
        s.apply(Action::ToggleDetailPage);
        assert_eq!(s.detail_page, DetailPage::Device);
        s.apply(Action::ToggleBrowser);
        assert!(!s.browser_open);
        s.apply(Action::ToggleMixer);
        assert!(!s.mixer_open);
        s.apply(Action::TogglePlay);
        assert!(s.playing);
        s.apply(Action::SelectSlot { track: 2, scene: 3 });
        assert_eq!(s.selected, Some((2, 3)));
    }

    #[test]
    fn the_transport_clock_advances_in_musical_time() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.tempo = 120.0;
        s.apply(Action::TogglePlay);
        assert!(s.playing);
        s.advance(2.0);
        assert_eq!(s.time, [2, 1, 1, 0]);
        s.apply(Action::TogglePlay);
        s.advance(2.0);
        assert_eq!(s.time, [2, 1, 1, 0]);
        assert_eq!(seconds_text(61.0), "00:01:01");
    }

    #[test]
    fn library_items_reach_the_browser_and_the_tree() {
        let dir = std::env::temp_dir().join("ableton-ui-library");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("kick.wav");
        std::fs::write(&path, b"x").unwrap();
        let items = ableton_model::library::index(&dir);
        let shell = Shell::new(ThemeKind::Dark).with_library(items);
        assert_eq!(shell.library.len(), 1);
        let dump = ableton_ui_a11y_dump(&shell);
        assert!(dump.contains("kick.wav"), "{dump}");
    }

    fn ableton_ui_a11y_dump(shell: &Shell) -> String {
        crate::a11y::tree(shell).dump()
    }

    #[test]
    fn the_clock_uses_the_set_tempo() {
        let mut set = LiveSet::new();
        set.set_tempo(96.0).unwrap();
        let shell = Shell::new(ThemeKind::Dark).with_set(set);
        assert_eq!(shell.tempo, 96.0);
    }

    #[test]
    fn arrangement_clips_follow_start_and_length() {
        let lane = Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(800.0, 56.0));
        let rect = clip_rect(lane, 4.0, 2.0);
        assert_eq!(rect.left(), 100.0 + 4.0 * PX_PER_BEAT);
        assert_eq!(rect.width(), 2.0 * PX_PER_BEAT);
        assert_eq!(bar_beat(0.0), "1.1.1");
        assert_eq!(bar_beat(4.0), "2.1.1");
        assert_eq!(bar_beat(5.5), "2.2.3");
        assert_eq!(bar_beat(beats_at(1.875, 128.0)), "2.1.1");
    }

    #[test]
    fn launching_a_clip_starts_the_transport() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.apply(Action::SelectSlot { track: 0, scene: 0 });
        s.apply(Action::LaunchSelected);
        assert_eq!(s.launched, Some((0, 0)));
        assert!(s.playing);
        assert!(s.transport.playing);
        assert_eq!(s.last_command, Some(ableton_commands::id::SLOT_LAUNCH));
        s.apply(Action::SelectSlot { track: 0, scene: 5 });
        s.apply(Action::LaunchSelected);
        assert_eq!(s.launched, None);
    }

    #[test]
    fn adding_tracks_edits_the_model_and_undoes() {
        let mut s = Shell::new(ThemeKind::Dark);
        assert_eq!(s.set.state().tracks.len(), 1);
        s.apply(Action::AddMidiTrack);
        assert_eq!(s.set.state().tracks.len(), 2);
        assert!(s.dirty);
        assert_eq!(s.last_command, Some(ableton_commands::id::TRACK_ADD_MIDI));
        s.apply(Action::Undo);
        assert_eq!(s.set.state().tracks.len(), 1);
        assert_eq!(s.last_command, Some(ableton_commands::id::EDIT_UNDO));
    }

    #[test]
    fn hit_map_covers_the_navigation() {
        let mut s = Shell::new(ThemeKind::Dark);
        for _ in 0..4 {
            s.apply(Action::AddAudioTrack);
        }
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let hits = s.hits(&r);
        assert!(hits.len() > 10);
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::ShowScreen(Screen::Arrangement))));
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::SetDetailPage(DetailPage::Device))));
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::SelectSlot { .. })));
    }
}
