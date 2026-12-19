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

/// Which region keyboard focus sits in (shortcuts §42.2 Alt+digit regions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusArea {
    ControlBar,
    Session,
    Arrangement,
    Clip,
    Device,
    Browser,
}

/// Open an `.ablt` Set, or import an `.als` read-only (the bool).
pub fn open_set(path: &std::path::Path) -> Result<(LiveSet, bool), String> {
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

/// What the floating text entry is editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPurpose {
    RenameTrack,
    Tempo,
    LibraryTag,
    OpenSet,
    SaveSetAs,
    /// Key and velocity zone of this Instrument Rack chain.
    ChainZone(u16),
    /// Velocity range of this Sampler zone.
    SamplerZone(u16),
}

/// An in-progress value entry (rename field or typed-in tempo).
#[derive(Clone, Debug)]
pub struct TextEntry {
    pub purpose: TextPurpose,
    pub buffer: String,
}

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
    /// The file the Set was opened from or last saved to.
    pub set_path: Option<std::path::PathBuf>,
    /// Set by File > Quit Live; the app closes the window when it sees it.
    pub quit_requested: bool,
    /// New/Quit pressed once with unsaved changes; a second press discards.
    discard_armed: Option<Action>,
    pub library: Vec<ableton_model::library::Item>,
    pub library_all: Vec<ableton_model::library::Item>,
    pub library_query: String,
    /// None = all packs, Some("") = loose files only, Some(name) = that pack.
    pub library_pack: Option<String>,
    /// Empty = no tag filter.
    pub library_tag: String,
    pub filter_view_open: bool,
    pub tag_editor_open: bool,
    pub selected_library: Option<std::path::PathBuf>,
    /// Session-only tags added in the tag editor, keyed by item path.
    pub library_tag_overrides: std::collections::HashMap<std::path::PathBuf, Vec<String>>,
    pub selected_device: Option<usize>,
    pub dirty: bool,
    pub transport: Transport,
    pub settings_open: bool,
    pub show_sends: bool,
    pub show_device_slots: bool,
    pub focus: Option<FocusArea>,
    pub mixer_scale: f32,
    pub capture_automation: bool,
    pub text_entry: Option<TextEntry>,
    text_focus_pending: bool,
    /// Live preview of a send slider being dragged (track, send,
    /// fraction); committed as one undoable command on drop.
    send_drag_preview: Option<(u16, u8, f32)>,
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
            set_path: None,
            quit_requested: false,
            discard_armed: None,
            library: Vec::new(),
            library_all: Vec::new(),
            library_query: String::new(),
            library_pack: None,
            library_tag: String::new(),
            filter_view_open: true,
            tag_editor_open: false,
            selected_library: None,
            library_tag_overrides: std::collections::HashMap::new(),
            selected_device: None,
            dirty: false,
            transport: Transport::new(ableton_audio::SAMPLE_RATE),
            settings_open: false,
            show_sends: true,
            show_device_slots: true,
            focus: None,
            mixer_scale: 1.0,
            capture_automation: false,
            text_entry: None,
            text_focus_pending: false,
            send_drag_preview: None,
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

    /// Show library items in the Browser (the full index; pack/tag/query
    /// filters are applied on top).
    pub fn with_library(mut self, items: Vec<ableton_model::library::Item>) -> Self {
        self.library_all = items;
        self.apply_library_filters();
        self
    }

    pub fn library_pack_label(&self) -> String {
        match &self.library_pack {
            None => "All".to_string(),
            Some(pack) if pack.is_empty() => "Loose".to_string(),
            Some(pack) => pack.clone(),
        }
    }

    /// An item's tags including session overrides from the tag editor.
    pub fn effective_tags(&self, item: &ableton_model::library::Item) -> Vec<String> {
        let mut out = item.tags.clone();
        if let Some(extra) = self.library_tag_overrides.get(&item.path) {
            for tag in extra {
                if !out.contains(tag) {
                    out.push(tag.clone());
                }
            }
        }
        out
    }

    fn selected_library_item(&self) -> Option<&ableton_model::library::Item> {
        let path = self.selected_library.as_ref()?;
        self.library_all.iter().find(|i| &i.path == path)
    }

    /// Height in px of the tag-editor section (0 when closed).
    fn tag_editor_height(&self) -> f32 {
        if !self.tag_editor_open || !self.filter_view_open {
            return 0.0;
        }
        let shown = ableton_model::library::tags(&self.library_all)
            .len()
            .min(12);
        let mut rows = shown;
        if let Some(item) = self.selected_library_item() {
            // Item line + one line per effective tag + the add-tag line.
            rows += 2 + self.effective_tags(item).len();
        }
        rows as f32 * 18.0
    }

    fn pack_rows(&self) -> usize {
        if self.filter_view_open {
            ableton_model::library::packs(&self.library_all).len()
        } else {
            0
        }
    }

    /// Total extra Browser height before the User Library list, shared by
    /// the painter and the hit map so they cannot drift apart.
    fn browser_extra_px(&self) -> f32 {
        let filter = if self.filter_view_open { 36.0 } else { 0.0 };
        filter + self.tag_editor_height() + self.pack_rows() as f32 * 18.0
    }

    /// Recompute the visible Browser list from pack, tag and query filters.
    pub fn apply_library_filters(&mut self) {
        use ableton_model::library;
        let mut items: Vec<library::Item> = match &self.library_pack {
            None => self.library_all.clone(),
            Some(pack) => library::filter_pack(&self.library_all, pack)
                .into_iter()
                .cloned()
                .collect(),
        };
        if !self.library_tag.is_empty() {
            let wanted = self.library_tag.trim().to_ascii_lowercase();
            items.retain(|item| {
                self.effective_tags(item)
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case(&wanted))
            });
        }
        self.library = library::search(&items, &self.library_query)
            .into_iter()
            .cloned()
            .collect();
    }

    /// Where Save writes: the open file, an `.ablt` beside an imported
    /// read-only `.als`, or `<Set name>.ablt` in the working directory.
    fn save_path(&self) -> std::path::PathBuf {
        match &self.set_path {
            Some(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("als")) => {
                p.with_extension("ablt")
            }
            Some(p) => p.clone(),
            None => {
                let name: String = self
                    .set
                    .state()
                    .name
                    .chars()
                    .map(|c| {
                        if c.is_alphanumeric() || c == ' ' || c == '-' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let name = if name.trim().is_empty() {
                    "Untitled".to_string()
                } else {
                    name
                };
                std::path::PathBuf::from(format!("{}.ablt", name.trim()))
            }
        }
    }

    /// File > Save Live Set. Returns the status line.
    pub fn save_set(&mut self) -> String {
        let path = self.save_path();
        match std::fs::write(&path, self.set.to_json()) {
            Ok(()) => {
                self.dirty = false;
                self.set_path = Some(path.clone());
                format!("saved {}", path.display())
            }
            Err(err) => format!("cannot save {}: {err}", path.display()),
        }
    }

    /// File > Export Audio/Video: render the whole Set (to the end of its
    /// last clip, at least one second) to a WAV beside the Set file.
    pub fn export_audio(&mut self) -> String {
        let path = self.save_path().with_extension("wav");
        let length = self
            .set
            .state()
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter())
            .map(|c| c.start + c.length)
            .fold(1.0f64, f64::max);
        let mix = ableton_audio::render_set(&self.set, length, ableton_audio::SAMPLE_RATE);
        match ableton_audio::write_wav(&path, &mix) {
            Ok(()) => format!("exported {length:.2} s to {}", path.display()),
            Err(err) => format!("cannot export {}: {err}", path.display()),
        }
    }

    /// File > Export MIDI File: the selected MIDI clip, with the Set's
    /// tempo and signature maps, to `<Set>-<clip>.mid` beside the Set.
    pub fn export_midi(&mut self) -> String {
        let clip = self.selected.and_then(|(t, s)| {
            self.set
                .state()
                .tracks
                .get(t as usize)
                .and_then(|track| track.clips.get(s as usize))
        });
        let Some(clip) = clip.filter(|c| c.kind == ClipKind::Midi) else {
            return "Export MIDI File needs a selected MIDI clip.".to_string();
        };
        let state = self.set.state();
        let tempo: Vec<(f64, f64)> = state.tempo_points.iter().map(|p| (p.beat, p.bpm)).collect();
        let signature: Vec<(f64, (u8, u8))> = state
            .signature_points
            .iter()
            .map(|p| (p.beat, p.signature))
            .collect();
        let bytes = ableton_midi::write_with_maps(
            &clip.notes,
            state.tempo,
            state.signature,
            &tempo,
            &signature,
        );
        let base = self.save_path();
        let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("Set");
        let name: String = clip
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = base.with_file_name(format!("{stem}-{}.mid", name.trim()));
        let count = clip.notes.len();
        match std::fs::write(&path, bytes) {
            Ok(()) => format!("exported {count} notes to {}", path.display()),
            Err(err) => format!("cannot export {}: {err}", path.display()),
        }
    }

    /// Advance the transport clock by `dt` seconds when playing.
    pub fn advance(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        let frames = (dt * ableton_audio::SAMPLE_RATE as f64).round() as usize;
        self.transport.advance(frames);
        let brace = self.set.state().loop_brace;
        if brace.enabled && brace.length_beats > 0.0 && self.tempo > 0.0 {
            let sr = ableton_audio::SAMPLE_RATE as f64;
            let start = (brace.start_beats * 60.0 / self.tempo * sr) as u64;
            let len = (brace.length_beats * 60.0 / self.tempo * sr) as u64;
            if len > 0 && self.transport.position >= start + len {
                self.transport.position = start + (self.transport.position - start) % len;
            }
        }
        let (bar, beat, sixteenth, tick) = self
            .transport
            .musical(self.tempo, self.set.state().signature);
        self.time = [bar, beat, sixteenth, tick];
    }

    pub fn ui(&mut self, ctx: &Context) {
        ableton_theme::apply(ctx, &self.theme);
        if self.text_entry.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cancel_text_entry();
        }
        self.handle_input(ctx);
        let dt = ctx.input(|i| i.stable_dt.min(0.1) as f64);
        self.advance(dt);
        if self.playing {
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.theme.palette.window))
            .show(ctx, |ui| {
                let regions = geometry::layout_with_mixer(
                    ui.max_rect().size(),
                    &self.theme.metrics,
                    self.browser_open,
                    self.detail_open,
                    self.info_open,
                    self.mixer_scale,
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
                        clicked = Some(match hit.action {
                            Action::WaveClick(_) => {
                                let fraction = response
                                    .interact_pointer_pos()
                                    .map(|pos| {
                                        ((pos.x - hit.rect.left()) / hit.rect.width().max(1.0))
                                            .clamp(0.0, 1.0)
                                    })
                                    .unwrap_or(0.0);
                                Action::WaveClick(fraction)
                            }
                            other => other,
                        });
                    }
                }
                let drag_hits = self.drag_hits(&regions);
                for (i, hit) in drag_hits.iter().enumerate() {
                    let response = ui.interact(
                        hit.rect,
                        egui::Id::new(("ableton-drag", i)),
                        egui::Sense::drag(),
                    );
                    let Some(pos) = response.interact_pointer_pos() else {
                        continue;
                    };
                    let fraction =
                        ((pos.x - hit.span.left()) / hit.span.width().max(1.0)).clamp(0.0, 1.0);
                    match hit.kind {
                        DragKind::WarpMarker(index) => {
                            if response.dragged() {
                                self.info_text =
                                    format!("Warp marker {}… release to move.", index + 1);
                            }
                            if response.drag_stopped() {
                                clicked = Some(Action::MoveWarpMarkerAt { index, fraction });
                            }
                        }
                        DragKind::Send { track, send } => {
                            if response.drag_stopped() {
                                clicked = Some(Action::SetSendFromDrag {
                                    track,
                                    send,
                                    fraction,
                                });
                                self.send_drag_preview = None;
                            } else if response.dragged() {
                                self.info_text = format!(
                                    "Send {}: {:.0}%",
                                    if send == 0 { "A" } else { "B" },
                                    fraction * 100.0
                                );
                                self.send_drag_preview = Some((track, send, fraction));
                            } else if matches!(
                                self.send_drag_preview,
                                Some((t, s, _)) if t == track && s == send
                            ) {
                                // Drag ended without a stop on this hit
                                // (cancelled/released elsewhere): drop
                                // the stale preview without committing.
                                self.send_drag_preview = None;
                            }
                        }
                        DragKind::ArrangementClip { clip } => {
                            let start = fraction * hit.span.width() / PX_PER_BEAT;
                            if response.dragged() {
                                self.info_text = format!("Clip at {start:.2}… release to place.");
                            }
                            if response.drag_stopped() {
                                clicked = Some(Action::DragClipTo { clip, start });
                            }
                        }
                        DragKind::DeviceParam {
                            track,
                            device,
                            param,
                        } => {
                            if response.dragged() {
                                self.info_text =
                                    format!("Parameter {}: {:.0}%…", param + 1, fraction * 100.0);
                            }
                            if response.drag_stopped() {
                                clicked = Some(Action::SetDeviceParamDrag {
                                    track,
                                    device,
                                    param,
                                    fraction,
                                });
                            }
                        }
                    }
                }
                if let Some(action) = clicked {
                    self.apply(action);
                }

                let painter = ui.painter().with_clip_rect(ui.max_rect());
                self.draw(&painter, &regions);
            });
        if self.text_entry.is_some() {
            self.show_text_entry(ctx);
        }
    }

    fn show_text_entry(&mut self, ctx: &Context) {
        let Some(mut entry) = self.text_entry.take() else {
            return;
        };
        let title = match entry.purpose {
            TextPurpose::RenameTrack => "Rename Track",
            TextPurpose::Tempo => "Tempo (BPM)",
            TextPurpose::LibraryTag => "Add Tag",
            TextPurpose::OpenSet => "Open Live Set (path)",
            TextPurpose::SaveSetAs => "Save Live Set As (path)",
            TextPurpose::ChainZone(_) => "Chain Zone (low key, high key, low vel, high vel)",
            TextPurpose::SamplerZone(_) => "Sampler Zone Velocity (low, high)",
        };
        let mut submit = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let response =
                    ui.add(egui::TextEdit::singleline(&mut entry.buffer).desired_width(220.0));
                if self.text_focus_pending {
                    response.request_focus();
                    self.text_focus_pending = false;
                }
                if response.lost_focus() {
                    submit = true;
                }
                ui.label("Enter confirms, Esc cancels.");
            });
        self.text_entry = Some(entry);
        if submit {
            self.submit_text_entry();
        }
    }

    pub fn begin_text_entry(&mut self, purpose: TextPurpose, initial: String) {
        self.text_entry = Some(TextEntry {
            purpose,
            buffer: initial,
        });
        self.text_focus_pending = true;
    }

    pub fn submit_text_entry(&mut self) {
        let Some(entry) = self.text_entry.take() else {
            return;
        };
        match entry.purpose {
            TextPurpose::RenameTrack => match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let arg = format!("{} {}", track.id, entry.buffer);
                    self.run_model(ableton_commands::id::TRACK_RENAME, Some(&arg));
                }
                None => self.info_text = "No track selected to rename.".to_string(),
            },
            TextPurpose::Tempo => {
                let arg = entry.buffer.trim().to_string();
                self.run_model(ableton_commands::id::SET_TEMPO, Some(&arg));
            }
            TextPurpose::LibraryTag => {
                let token = entry.buffer.trim().to_ascii_lowercase();
                let token = token.split_whitespace().next().unwrap_or("").to_string();
                match self.selected_library.clone() {
                    Some(path) if !token.is_empty() => {
                        let entry = self.library_tag_overrides.entry(path).or_default();
                        if !entry.contains(&token) {
                            entry.push(token.clone());
                        }
                        self.apply_library_filters();
                        self.info_text = format!("Tagged item with '{token}'.");
                    }
                    _ => self.info_text = "No library item selected for tagging.".to_string(),
                }
            }
            TextPurpose::ChainZone(chain) => {
                // Empty clears the zone (the chain plays every note).
                match self.set.state().tracks.get(self.selected_track) {
                    Some(track) => {
                        let arg = format!("{} {chain} {}", track.id, entry.buffer.trim());
                        self.run_model(ableton_commands::id::RACK_ZONE, Some(arg.trim()));
                    }
                    None => self.info_text = "No track selected.".to_string(),
                }
            }
            TextPurpose::SamplerZone(zone) => {
                match self.set.state().tracks.get(self.selected_track) {
                    Some(track) => {
                        let arg = format!("{} {zone} {}", track.id, entry.buffer.trim());
                        self.run_model(ableton_commands::id::SAMPLER_ZONE_VEL, Some(&arg));
                    }
                    None => self.info_text = "No track selected.".to_string(),
                }
            }
            TextPurpose::OpenSet => {
                let path = std::path::PathBuf::from(entry.buffer.trim());
                match open_set(&path) {
                    Ok((set, read_only)) => {
                        self.replace_set(set, Some(path.clone()));
                        self.status = format!(
                            "opened {}{}",
                            path.display(),
                            if read_only { " · read-only" } else { "" }
                        );
                    }
                    Err(err) => self.status = format!("cannot open: {err}"),
                }
            }
            TextPurpose::SaveSetAs => {
                let mut path = std::path::PathBuf::from(entry.buffer.trim());
                if path.as_os_str().is_empty() {
                    self.status = "Save As needs a file name.".to_string();
                    return;
                }
                if path.extension().is_none() {
                    path.set_extension("ablt");
                }
                self.set_path = Some(path);
                self.status = self.save_set();
            }
        }
    }

    /// Swap in another Set (New / Open), keeping the theme and the
    /// Browser index; everything else starts fresh.
    fn replace_set(&mut self, set: LiveSet, path: Option<std::path::PathBuf>) {
        let mut fresh = Shell::new(self.theme.kind).with_set(set);
        fresh.library_all = std::mem::take(&mut self.library_all);
        fresh.library_query = std::mem::take(&mut self.library_query);
        fresh.apply_library_filters();
        fresh.set_path = path;
        *self = fresh;
    }

    pub fn cancel_text_entry(&mut self) {
        self.text_entry = None;
        self.info_text = "Value entry cancelled.".to_string();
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

        if self.settings_open {
            self.draw_settings(p, r.window);
        }
    }

    pub fn settings_rows(&self) -> Vec<(String, String, Action)> {
        let on_off = |on: bool| if on { "On" } else { "Off" }.to_string();
        vec![
            (
                "Theme".to_string(),
                self.theme.kind.name().to_string(),
                Action::ToggleTheme,
            ),
            (
                "Browser".to_string(),
                on_off(self.browser_open),
                Action::ToggleBrowser,
            ),
            (
                "Detail View".to_string(),
                on_off(self.detail_open),
                Action::ToggleDetailView,
            ),
            (
                "Mixer".to_string(),
                on_off(self.mixer_open),
                Action::ToggleMixer,
            ),
            (
                "Info View".to_string(),
                on_off(self.info_open),
                Action::ToggleInfoView,
            ),
            (
                "Metronome".to_string(),
                on_off(self.metronome),
                Action::ToggleMetronome,
            ),
            (
                "Loop Brace".to_string(),
                format!(
                    "{} {} + {} beats",
                    on_off(self.set.state().loop_brace.enabled),
                    self.set.state().loop_brace.start_beats,
                    self.set.state().loop_brace.length_beats
                ),
                Action::ToggleLoop,
            ),
            (
                "Sends in Mixer".to_string(),
                on_off(self.show_sends),
                Action::ToggleSends,
            ),
            (
                "Device Slots in Mixer".to_string(),
                on_off(self.show_device_slots),
                Action::ToggleDeviceSlots,
            ),
            (
                "Mixer Height".to_string(),
                format!("{:.0}%", self.mixer_scale * 100.0),
                Action::ResizeMixer(1),
            ),
            (
                "Capture Automation".to_string(),
                on_off(self.capture_automation),
                Action::ToggleCapture,
            ),
        ]
    }

    fn draw_settings(&self, p: &Painter, window: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let (panel, rows, close) = settings_rects(window, self.settings_rows().len());
        p.rect_filled(panel, 4.0, c.panel);
        p.rect_stroke(
            panel,
            4.0,
            Stroke::new(1.0_f32, c.line_strong),
            egui::StrokeKind::Inside,
        );
        p.text(
            panel.left_top() + Vec2::new(14.0, 16.0),
            Align2::LEFT_CENTER,
            "Settings",
            FontId::proportional(m.font_label + 2.0),
            c.text,
        );
        for (rect, (label, value, _)) in rows.iter().zip(self.settings_rows().iter()) {
            p.rect_filled(*rect, 2.0, c.panel_alt);
            p.text(
                rect.left_center() + Vec2::new(8.0, 0.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(m.font_body),
                c.text,
            );
            p.text(
                rect.right_center() - Vec2::new(8.0, 0.0),
                Align2::RIGHT_CENTER,
                value,
                FontId::proportional(m.font_body),
                c.text_dim,
            );
        }
        p.rect_filled(close, 2.0, c.accent);
        p.text(
            close.center(),
            Align2::CENTER_CENTER,
            "Close (Esc)",
            FontId::proportional(m.font_body),
            c.window,
        );
    }

    /// Read the bindings in `docs/live12/shortcuts.md` and apply the first match.
    fn handle_input(&mut self, ctx: &Context) {
        // While a value entry is open, keys belong to the text field.
        if self.text_entry.is_some() {
            return;
        }
        let focus_control = self.focus == Some(FocusArea::ControlBar);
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
                (egui::Key::ArrowUp, egui::Modifiers::NONE),
                (egui::Key::ArrowDown, egui::Modifiers::NONE),
                (egui::Key::ArrowLeft, egui::Modifiers::NONE),
                (egui::Key::ArrowRight, egui::Modifiers::NONE),
                (egui::Key::PageUp, egui::Modifiers::NONE),
                (egui::Key::PageDown, egui::Modifiers::NONE),
                (egui::Key::Delete, egui::Modifiers::NONE),
                (egui::Key::Escape, egui::Modifiers::NONE),
                (egui::Key::Home, egui::Modifiers::NONE),
                (egui::Key::F12, egui::Modifiers::NONE),
                (egui::Key::S, egui::Modifiers::NONE),
                (egui::Key::C, egui::Modifiers::NONE),
                (egui::Key::F1, egui::Modifiers::NONE),
                (egui::Key::F2, egui::Modifiers::NONE),
                (egui::Key::F3, egui::Modifiers::NONE),
                (egui::Key::F4, egui::Modifiers::NONE),
                (egui::Key::F5, egui::Modifiers::NONE),
                (egui::Key::F6, egui::Modifiers::NONE),
                (egui::Key::F7, egui::Modifiers::NONE),
                (egui::Key::F8, egui::Modifiers::NONE),
                (egui::Key::Num0, egui::Modifiers::ALT),
                (egui::Key::Num1, egui::Modifiers::ALT),
                (egui::Key::Num2, egui::Modifiers::ALT),
                (egui::Key::Num3, egui::Modifiers::ALT),
                (egui::Key::Num4, egui::Modifiers::ALT),
                (egui::Key::Num5, egui::Modifiers::ALT),
                (egui::Key::Num6, egui::Modifiers::ALT),
                (egui::Key::Num7, egui::Modifiers::ALT),
                (egui::Key::Num8, egui::Modifiers::ALT),
                (egui::Key::L, egui::Modifiers::CTRL),
                (egui::Key::G, egui::Modifiers::CTRL),
                (egui::Key::G, egui::Modifiers::CTRL | egui::Modifiers::SHIFT),
                (egui::Key::M, egui::Modifiers::CTRL | egui::Modifiers::SHIFT),
                (egui::Key::Space, egui::Modifiers::SHIFT),
                (egui::Key::F9, egui::Modifiers::SHIFT),
                (egui::Key::R, egui::Modifiers::CTRL),
                (
                    egui::Key::ArrowUp,
                    egui::Modifiers::CTRL | egui::Modifiers::ALT,
                ),
                (
                    egui::Key::ArrowDown,
                    egui::Modifiers::CTRL | egui::Modifiers::ALT,
                ),
                (egui::Key::G, egui::Modifiers::CTRL | egui::Modifiers::ALT),
                (egui::Key::H, egui::Modifiers::CTRL | egui::Modifiers::ALT),
            ];
            for (key, mods) in keys {
                if i.consume_key(mods, key) {
                    return shortcuts::action_for(key, mods);
                }
            }
            // Type-in (§42.6): with the Control Bar focused, a digit starts
            // a tempo value entry seeded with that digit.
            if focus_control {
                for (key, ch) in [
                    (egui::Key::Num0, '0'),
                    (egui::Key::Num1, '1'),
                    (egui::Key::Num2, '2'),
                    (egui::Key::Num3, '3'),
                    (egui::Key::Num4, '4'),
                    (egui::Key::Num5, '5'),
                    (egui::Key::Num6, '6'),
                    (egui::Key::Num7, '7'),
                    (egui::Key::Num8, '8'),
                    (egui::Key::Num9, '9'),
                    (egui::Key::Period, '.'),
                ] {
                    if i.consume_key(egui::Modifiers::NONE, key) {
                        return Some(Action::BeginTempoEntry(ch));
                    }
                }
            }
            None
        });
        if let Some(action) = pressed {
            self.apply(action);
        }
    }

    /// Run a model command and refresh the status line and tempo from the Set.
    fn run_model(&mut self, command: &str, arg: Option<&str>) -> bool {
        match ableton_commands::apply(&mut self.set, command, arg) {
            Ok(note) => {
                self.info_text = note;
                self.dirty = true;
                self.tempo = self.set.state().tempo;
                self.status = format!(
                    "Able-ton 0.1.0 · {} · {} tracks *",
                    self.set.state().name,
                    self.set.state().tracks.len()
                );
                true
            }
            Err(err) => {
                self.info_text = err;
                false
            }
        }
    }

    fn toggle_track_flag(&mut self, index: usize, flag: u8) {
        let Some(track) = self.set.state().tracks.get(index) else {
            self.info_text = "No such track.".to_string();
            return;
        };
        let (command, current) = match flag {
            1 => (ableton_commands::id::TRACK_SOLO, track.solo),
            2 => (ableton_commands::id::TRACK_ARM, track.arm),
            _ => (ableton_commands::id::TRACK_MUTE, track.mute),
        };
        let arg = format!("{} {}", track.id, if current { "off" } else { "on" });
        self.run_model(command, Some(&arg));
    }

    fn load_library_item(&mut self, index: usize) {
        use ableton_model::library::ItemKind;
        let Some(item) = self.library.get(index).cloned() else {
            self.info_text = "That library item is no longer available.".to_string();
            return;
        };
        if self.tag_editor_open {
            self.selected_library = Some(item.path.clone());
            self.info_text = format!("Tagging: {}", item.name);
            return;
        }
        if item.kind == ItemKind::Preset {
            // Contextual browsing: a preset loads onto the selected track,
            // swapping the selected device when the Device view is focused.
            let path = item.path.to_string_lossy().to_string();
            match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let track_id = track.id;
                    let swap = self.detail_page == DetailPage::Device
                        && self
                            .selected_device
                            .is_some_and(|idx| idx < track.devices.len());
                    if swap {
                        let arg = format!("{track_id} {} {path}", self.selected_device.unwrap());
                        self.run_model(ableton_commands::id::DEVICE_REPLACE, Some(&arg));
                    } else {
                        let arg = format!("{track_id} {path}");
                        self.run_model(ableton_commands::id::DEVICE_ADD_PRESET, Some(&arg));
                    }
                }
                None => self.info_text = "No track selected for this preset.".to_string(),
            }
            return;
        }
        // An audio file onto a selected MIDI track plays through its
        // Simpler (added when missing), as in Live.
        if item.kind == ItemKind::Audio {
            if let Some(track) = self
                .set
                .state()
                .tracks
                .get(self.selected_track)
                .filter(|t| t.kind == ableton_model::TrackKind::Midi)
            {
                // With a Drum Rack: the next empty pad from C1 (unknown #10).
                let rack = track.devices.iter().find(|d| d.id == "drumrack");
                if let Some(rack) = rack {
                    let pad =
                        (36u8..128).find(|n| !rack.chain.iter().any(|c| c.receive == Some(*n)));
                    let Some(pad) = pad else {
                        self.info_text = "Every Drum Rack pad is full.".to_string();
                        return;
                    };
                    let arg = format!("{} {pad} {}", track.id, item.path.to_string_lossy());
                    if self.run_model(ableton_commands::id::DRUM_PAD_SAMPLE, Some(&arg)) {
                        self.info_text = format!("Loaded {} onto pad {pad}.", item.name);
                    }
                    return;
                }
                let arg = format!("{} {}", track.id, item.path.to_string_lossy());
                if self.run_model(ableton_commands::id::DEVICE_SAMPLE, Some(&arg)) {
                    self.info_text = format!("Loaded {} into Simpler.", item.name);
                }
                return;
            }
        }
        let want_midi = item.kind == ItemKind::Midi;
        let target = self
            .set
            .state()
            .tracks
            .iter()
            .enumerate()
            .find(|(i, t)| {
                (*i == self.selected_track && t.kind.can_hold_clips())
                    || (want_midi && t.kind == ableton_model::TrackKind::Midi)
                    || (!want_midi && t.kind == ableton_model::TrackKind::Audio)
            })
            .or_else(|| {
                self.set
                    .state()
                    .tracks
                    .iter()
                    .enumerate()
                    .find(|(_, t)| t.kind.can_hold_clips())
            });
        let Some((track_index, track)) = target else {
            self.info_text = format!("No track can hold {}.", item.name);
            return;
        };
        let track_id = track.id;
        let name = item.name.clone();
        let path = item.path.to_string_lossy().to_string();
        let arg = format!("{track_id} {name}");
        if !self.run_model(ableton_commands::id::CLIP_ADD, Some(&arg)) {
            return;
        }
        let clip_id = self
            .set
            .state()
            .tracks
            .get(track_index)
            .and_then(|t| t.clips.last())
            .map(|c| c.id);
        if let Some(clip_id) = clip_id {
            if item.kind == ItemKind::Audio {
                let source_arg = format!("{clip_id} {path}");
                self.run_model(ableton_commands::id::CLIP_SOURCE, Some(&source_arg));
            }
            let scene = self
                .set
                .state()
                .tracks
                .get(track_index)
                .map(|t| t.clips.len().saturating_sub(1) as u16)
                .unwrap_or(0);
            self.selected = Some((track_index as u16, scene));
            self.selected_track = track_index;
            self.info_text = format!("Loaded {} on track {}.", name, track_index + 1);
        }
    }

    /// Apply one action. This is the only place that changes view state from a command.
    pub fn apply(&mut self, action: Action) {
        self.last_command = Some(action.id());
        let armed = self.discard_armed.take();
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
            Action::SaveSet => self.status = self.save_set(),
            Action::ExportAudio => self.status = self.export_audio(),
            Action::ExportMidi => self.status = self.export_midi(),
            Action::NewSet | Action::OpenSet | Action::Quit
                if self.dirty && armed != Some(action) =>
            {
                self.discard_armed = Some(action);
                self.status =
                    "Unsaved changes: press again to discard them, or Ctrl+S to save.".to_string();
            }
            Action::NewSet => {
                self.replace_set(LiveSet::new(), None);
                self.status = "new Live Set".to_string();
            }
            Action::OpenSet => {
                let dir = self
                    .set_path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(|p| p.display().to_string())
                    .filter(|d| !d.is_empty())
                    .map(|d| format!("{d}/"))
                    .unwrap_or_default();
                self.begin_text_entry(TextPurpose::OpenSet, dir);
            }
            Action::SaveSetAs => {
                let current = self.save_path().display().to_string();
                self.begin_text_entry(TextPurpose::SaveSetAs, current);
            }
            Action::Quit => self.quit_requested = true,
            Action::ToggleMetronome => self.metronome = !self.metronome,
            Action::OpenSettings => {
                self.settings_open = true;
                self.info_text = "Settings. Esc closes.".to_string();
            }
            Action::CloseDialog => {
                self.settings_open = false;
                self.info_text = "Dialog closed.".to_string();
            }
            Action::ToggleTheme => {
                self.theme = ableton_theme::Theme::new(self.theme.kind.toggled());
                self.info_text = format!("Theme: {}", self.theme.kind.name());
            }
            Action::ToggleDetailView => self.detail_open = !self.detail_open,
            Action::CycleLibraryPack => {
                let mut options: Vec<Option<String>> = vec![None, Some(String::new())];
                for pack in ableton_model::library::packs(&self.library_all) {
                    options.push(Some(pack));
                }
                let at = options
                    .iter()
                    .position(|o| o == &self.library_pack)
                    .unwrap_or(0);
                self.library_pack = options[(at + 1) % options.len()].clone();
                self.apply_library_filters();
                self.info_text = format!(
                    "Browser pack: {} ({} items)",
                    self.library_pack_label(),
                    self.library.len()
                );
            }
            Action::ToggleFilterView => {
                self.filter_view_open = !self.filter_view_open;
                if !self.filter_view_open {
                    self.tag_editor_open = false;
                }
                self.info_text = format!(
                    "Filter View: {}",
                    if self.filter_view_open { "On" } else { "Off" }
                );
            }
            Action::ToggleTagEditor => {
                self.tag_editor_open = !self.tag_editor_open;
                if self.tag_editor_open {
                    self.filter_view_open = true;
                }
                self.info_text = format!(
                    "Tag Editor: {}",
                    if self.tag_editor_open { "On" } else { "Off" }
                );
            }
            Action::SelectLibraryPack(index) => {
                let packs = ableton_model::library::packs(&self.library_all);
                if let Some(pack) = packs.get(index as usize) {
                    self.library_pack = Some(pack.clone());
                    self.apply_library_filters();
                    self.info_text = format!("Browser pack: {pack} ({} items)", self.library.len());
                }
            }
            Action::SelectLibraryTag(index) => {
                let tags = ableton_model::library::tags(&self.library_all);
                if let Some(tag) = tags.get(index as usize) {
                    self.library_tag = tag.clone();
                    self.apply_library_filters();
                    self.info_text = format!("Browser tag: {tag} ({} items)", self.library.len());
                }
            }
            Action::BeginTagEdit => {
                if self.selected_library.is_some() {
                    self.begin_text_entry(TextPurpose::LibraryTag, String::new());
                } else {
                    self.info_text =
                        "Select a library item first (click it with the Tag Editor open)."
                            .to_string();
                }
            }
            Action::RemoveTagOverride(index) => {
                if let Some(path) = self.selected_library.clone() {
                    if let Some(tags) = self.library_tag_overrides.get_mut(&path) {
                        if (index as usize) < tags.len() {
                            let removed = tags.remove(index as usize);
                            self.apply_library_filters();
                            self.info_text = format!("Removed tag '{removed}'.");
                        }
                    }
                }
            }
            Action::CycleLibraryTag => {
                let mut options: Vec<String> = vec![String::new()];
                options.extend(ableton_model::library::tags(&self.library_all));
                let at = options
                    .iter()
                    .position(|o| o == &self.library_tag)
                    .unwrap_or(0);
                self.library_tag = options[(at + 1) % options.len()].clone();
                self.apply_library_filters();
                self.info_text = format!(
                    "Browser tag: {} ({} items)",
                    if self.library_tag.is_empty() {
                        "All"
                    } else {
                        &self.library_tag
                    },
                    self.library.len()
                );
            }
            Action::CyclePadChoke(note) => {
                let Some(track) = self.set.state().tracks.get(self.selected_track) else {
                    return;
                };
                let pad = track
                    .devices
                    .iter()
                    .find(|d| d.id == "drumrack")
                    .and_then(|r| r.chain.iter().find(|c| c.receive == Some(note)));
                if let Some(pad) = pad {
                    let next = pad.choke.map_or(1, |g| (g + 1) % 17);
                    let arg = format!("{} {note} {next}", track.id);
                    self.run_model(ableton_commands::id::DRUM_PAD_CHOKE, Some(&arg));
                }
            }
            Action::EditChainZone(chain) => {
                let zone = self
                    .set
                    .state()
                    .tracks
                    .get(self.selected_track)
                    .and_then(|t| t.devices.iter().find(|d| d.id == "instrrack"))
                    .and_then(|r| r.chain.get(chain as usize))
                    .map(|c| c.zone);
                if let Some(zone) = zone {
                    let initial = zone.map_or("0 127 1 127".to_string(), |z| {
                        format!(
                            "{} {} {} {}",
                            z.keys[0], z.keys[1], z.velocities[0], z.velocities[1]
                        )
                    });
                    self.begin_text_entry(TextPurpose::ChainZone(chain), initial);
                }
            }
            Action::EditSamplerZone(zone) => {
                let velocities = self
                    .set
                    .state()
                    .tracks
                    .get(self.selected_track)
                    .and_then(|t| t.devices.iter().find(|d| d.id == "sampler"))
                    .and_then(|d| d.chain.get(zone as usize))
                    .map(|z| z.zone.map_or([1, 127], |z| z.velocities));
                if let Some([low, high]) = velocities {
                    self.begin_text_entry(TextPurpose::SamplerZone(zone), format!("{low} {high}"));
                }
            }
            Action::SelectDevice(index) => {
                let count = self
                    .set
                    .state()
                    .tracks
                    .get(self.selected_track)
                    .map(|t| t.devices.len())
                    .unwrap_or(0);
                if (index as usize) < count {
                    self.selected_device = Some(index as usize);
                    self.info_text = format!("Device {} selected.", index + 1);
                }
            }
            Action::OpenDeviceForTrack(track) => {
                if (track as usize) < self.set.state().tracks.len() {
                    self.selected_track = track as usize;
                    self.detail_page = DetailPage::Device;
                    self.detail_open = true;
                    self.selected_device = None;
                    self.info_text = format!("Device View: track {}.", track + 1);
                }
            }
            Action::ToggleCapture => {
                self.capture_automation = !self.capture_automation;
                self.info_text = format!(
                    "Capture Automation: {}",
                    if self.capture_automation { "On" } else { "Off" }
                );
            }
            Action::ToggleSends => {
                self.show_sends = !self.show_sends;
                self.info_text = format!(
                    "Sends in Mixer: {}",
                    if self.show_sends { "On" } else { "Off" }
                );
            }
            Action::ResizeMixer(dir) => {
                // Project binding (Ctrl+Alt+arrows); the Settings row cycles upward.
                let next = self.mixer_scale + dir as f32 * 0.15;
                self.mixer_scale = if dir > 0 && next > 2.5 {
                    0.4
                } else {
                    next.clamp(0.4, 2.5)
                };
                self.info_text = format!("Mixer height {:.0}%.", self.mixer_scale * 100.0);
            }
            Action::ToggleDeviceSlots => {
                self.show_device_slots = !self.show_device_slots;
                self.info_text = format!(
                    "Device Slots in Mixer: {}",
                    if self.show_device_slots { "On" } else { "Off" }
                );
            }
            Action::MoveSelection { track, scene } => {
                if self.set.state().tracks.is_empty() {
                    self.info_text = "No tracks to select.".to_string();
                    return;
                }
                let (t, s) = self.selected.unwrap_or((self.selected_track as u16, 0));
                let max_track = self.set.state().tracks.len() as i16 - 1;
                let nt = (t as i16 + track).clamp(0, max_track) as u16;
                let ns = (s as i16 + scene).clamp(0, 63) as u16;
                self.selected = Some((nt, ns));
                self.selected_track = nt as usize;
                self.info_text = format!(
                    "Track {} clip slot {} selected. Enter launches.",
                    nt + 1,
                    ns + 1
                );
            }
            Action::PageScenes(pages) => {
                let (_, s) = self.selected.unwrap_or((self.selected_track as u16, 0));
                let ns = (s as i16 + pages * 8).clamp(0, 63) as u16;
                let track = self.selected_track as u16;
                self.selected = Some((track, ns));
                self.info_text = format!("Scene {} selected.", ns + 1);
            }
            Action::DeleteSelected => {
                let clip_id = self.selected.and_then(|(t, s)| {
                    self.set
                        .state()
                        .tracks
                        .get(t as usize)
                        .and_then(|track| track.clips.get(s as usize))
                        .map(|clip| clip.id)
                });
                match clip_id {
                    Some(id) => {
                        let arg = id.to_string();
                        if self.run_model(ableton_commands::id::CLIP_REMOVE, Some(&arg)) {
                            if let Some(sel) = self.selected {
                                if self.launched == Some(sel) {
                                    self.launched = None;
                                }
                            }
                        }
                    }
                    None => self.info_text = "No clip in the selected slot to delete.".to_string(),
                }
            }
            Action::ToggleLoop => {
                let brace = self.set.state().loop_brace;
                let arg = format!(
                    "{} {} {}",
                    if brace.enabled { "off" } else { "on" },
                    brace.start_beats,
                    brace.length_beats
                );
                self.run_model(ableton_commands::id::SET_LOOP, Some(&arg));
            }
            Action::SoloSelected => {
                let index = self.selected_track;
                self.toggle_track_flag(index, 1);
            }
            Action::ArmSelected => {
                let index = self.selected_track;
                self.toggle_track_flag(index, 2);
            }
            Action::ActivateTrack(track) => self.toggle_track_flag(track as usize, 0),
            Action::SetTrackFlag { track, flag } => self.toggle_track_flag(track as usize, flag),
            Action::UnsoloAll => {
                self.run_model(ableton_commands::id::TRACK_UNSOLO, None);
            }
            Action::TransportHome => {
                self.transport.position = 0;
                self.time = [1, 1, 1, 0];
                self.info_text = "Insert marker at the beginning.".to_string();
            }
            Action::BeginRename => match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let name = track.name.clone();
                    self.begin_text_entry(TextPurpose::RenameTrack, name);
                }
                None => self.info_text = "No track selected to rename.".to_string(),
            },
            Action::BeginTempoEntry(first) => {
                self.begin_text_entry(TextPurpose::Tempo, first.to_string());
            }
            Action::SubmitTextEntry => self.submit_text_entry(),
            Action::FocusRegion(region) => {
                self.focus = match region {
                    0 => Some(FocusArea::ControlBar),
                    1 => Some(FocusArea::Session),
                    2 => Some(FocusArea::Arrangement),
                    3 => Some(FocusArea::Clip),
                    4 => Some(FocusArea::Device),
                    5 => Some(FocusArea::Browser),
                    _ => None,
                };
                match region {
                    0 => self.info_text = "Focus: Control Bar.".to_string(),
                    1 => {
                        self.screen = Screen::Session;
                        self.info_text = "Focus: Session View.".to_string();
                    }
                    2 => {
                        self.screen = Screen::Arrangement;
                        self.info_text = "Focus: Arrangement View.".to_string();
                    }
                    3 => {
                        self.detail_page = DetailPage::Clip;
                        self.detail_open = true;
                        self.info_text = "Focus: Clip View.".to_string();
                    }
                    4 => {
                        self.detail_page = DetailPage::Device;
                        self.detail_open = true;
                        self.info_text = "Focus: Device View.".to_string();
                    }
                    5 => {
                        self.browser_open = true;
                        self.info_text = "Focus: Browser.".to_string();
                    }
                    6 => self.info_text = "Groove Pool is not available in this build.".to_string(),
                    7 => self.info_text = "Learn View is not available in this build.".to_string(),
                    _ => {
                        self.detail_page = DetailPage::Clip;
                        self.detail_open = true;
                        self.info_text = "Focus: Selected Clip panel.".to_string();
                    }
                }
            }
            Action::GroupSelected => match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let arg = track.id.to_string();
                    self.run_model(ableton_commands::id::TRACK_GROUP, Some(&arg));
                }
                None => self.info_text = "No track selected to group.".to_string(),
            },
            Action::UngroupSelected => match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let arg = track.id.to_string();
                    self.run_model(ableton_commands::id::TRACK_UNGROUP, Some(&arg));
                }
                None => self.info_text = "No track selected to ungroup.".to_string(),
            },
            Action::InsertMidiClip => match self.set.state().tracks.get(self.selected_track) {
                Some(track) => {
                    let arg = format!("{} MIDI Clip", track.id);
                    if self.run_model(ableton_commands::id::CLIP_ADD, Some(&arg)) {
                        let scene = self
                            .set
                            .state()
                            .tracks
                            .get(self.selected_track)
                            .map(|t| t.clips.len().saturating_sub(1) as u16)
                            .unwrap_or(0);
                        self.selected = Some((self.selected_track as u16, scene));
                    }
                }
                None => self.info_text = "No track selected for a MIDI clip.".to_string(),
            },
            Action::LoadLibraryItem(index) => self.load_library_item(index),
            Action::DragClipTo { clip, start } => {
                let arg = format!("{clip} {:.3}", start.max(0.0));
                self.run_model(ableton_commands::id::CLIP_START, Some(&arg));
            }
            Action::SetDeviceParamDrag {
                track,
                device,
                param,
                fraction,
            } => {
                let found = self
                    .set
                    .state()
                    .tracks
                    .get(track as usize)
                    .and_then(|t| t.devices.get(device as usize).map(|d| (t.id, d.id.clone())));
                match found {
                    Some((track_id, device_id)) => {
                        let value = ableton_devices::spec(&device_id)
                            .and_then(|spec| spec.params.get(param as usize))
                            .map(|p| p.min + (p.max - p.min) * fraction.clamp(0.0, 1.0))
                            .unwrap_or(0.0);
                        let arg = format!("{track_id} {device} {param} {value:.3}");
                        if self.run_model(ableton_commands::id::DEVICE_PARAM, Some(&arg))
                            && self.capture_automation
                        {
                            let t = self.transport.seconds();
                            let target = format!("device:{device}:{param}");
                            let point = format!("{track_id} {target} {t:.3} {value:.3}");
                            self.run_model(ableton_commands::id::AUTOMATION_ADD, Some(&point));
                        }
                    }
                    None => self.info_text = "No such device parameter.".to_string(),
                }
            }
            Action::MoveWarpMarkerAt { index, fraction } => {
                let clip = self.selected.and_then(|(t, s)| {
                    self.set
                        .state()
                        .tracks
                        .get(t as usize)
                        .and_then(|track| track.clips.get(s as usize))
                        .filter(|c| c.kind == ClipKind::Audio)
                        .map(|c| (c.id, c.length, c.original_bpm))
                });
                match clip {
                    Some((clip_id, length, original_bpm)) => {
                        let (beat, sample) =
                            beat_sample_at_fraction(fraction, length, self.tempo, original_bpm);
                        let arg = format!("{clip_id} {index} {beat} {sample}");
                        self.run_model(ableton_commands::id::CLIP_WARP_MARKER_MOVE, Some(&arg));
                    }
                    None => {
                        self.info_text = "Drag a warp marker on a selected audio clip.".to_string()
                    }
                }
            }
            Action::SetSendFromDrag {
                track,
                send,
                fraction,
            } => match self.set.state().tracks.get(track as usize) {
                Some(found) => {
                    let track_id = found.id;
                    let value = fraction.clamp(0.0, 1.0);
                    let arg = format!("{track_id} {send} {value:.3}");
                    // Capture Automation (Live 13 row 4): with capture
                    // on, a send tweak during a pass also writes a
                    // `send:{i}` automation point at the transport
                    // position, mirroring device-parameter capture.
                    if self.run_model(ableton_commands::id::SEND_SET, Some(&arg))
                        && self.capture_automation
                    {
                        let t = self.transport.seconds();
                        let point = format!("{track_id} send:{send} {t:.3} {value:.3}");
                        self.run_model(ableton_commands::id::AUTOMATION_ADD, Some(&point));
                    }
                }
                None => self.info_text = "No such track for that send.".to_string(),
            },
            Action::WaveClick(fraction) => {
                let clip = self.selected.and_then(|(t, s)| {
                    self.set
                        .state()
                        .tracks
                        .get(t as usize)
                        .and_then(|track| track.clips.get(s as usize))
                        .map(|c| (c.id, c.kind, c.length, c.original_bpm))
                });
                match clip {
                    Some((clip_id, ClipKind::Audio, length, original_bpm)) => {
                        let (beat, sample) =
                            beat_sample_at_fraction(fraction, length, self.tempo, original_bpm);
                        let arg = format!("{clip_id} {beat} {sample}");
                        self.run_model(ableton_commands::id::CLIP_WARP_MARKER, Some(&arg));
                    }
                    Some((clip_id, ClipKind::Step, _, _)) => {
                        let (count, current) = self
                            .set
                            .state()
                            .tracks
                            .iter()
                            .flat_map(|t| t.clips.iter())
                            .find(|c| c.id == clip_id)
                            .map(|c| {
                                let idx = ((fraction.clamp(0.0, 1.0) * c.steps.len() as f32)
                                    as usize)
                                    .min(c.steps.len().saturating_sub(1));
                                (c.steps.len(), c.steps.get(idx).and_then(|s| s.pitch))
                            })
                            .unwrap_or((0, None));
                        if count == 0 {
                            self.info_text = "This step clip has no steps.".to_string();
                        } else {
                            let idx =
                                ((fraction.clamp(0.0, 1.0) * count as f32) as usize).min(count - 1);
                            let arg = if current.is_some() {
                                format!("{clip_id} {idx} - 0 0.8")
                            } else {
                                format!("{clip_id} {idx} 60 100 0.8")
                            };
                            self.run_model(ableton_commands::id::STEP_SET, Some(&arg));
                        }
                    }
                    Some((_, ClipKind::Midi, _, _)) => {
                        self.info_text =
                            "Warp markers apply to audio clips. Select an audio clip.".to_string()
                    }
                    None => self.info_text = "No clip selected for a warp marker.".to_string(),
                }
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
                if (track as usize) < self.set.state().tracks.len() {
                    self.selected_track = track as usize;
                }
                self.info_text = format!("Track {} selected.", track + 1);
            }
            Action::CycleRouting { output } => {
                let state = self.set.state();
                match state.tracks.get(self.selected_track) {
                    Some(track) => {
                        let track_id = track.id;
                        let kind = track.kind;
                        let (input, out) = (track.input.clone(), track.output.clone());
                        let inputs: Vec<String> = match kind {
                            ableton_model::TrackKind::Audio => {
                                ["None", "Ext-In", "Ext-In-1", "Ext-In-2"]
                                    .iter()
                                    .map(|s| s.to_string())
                                    .collect()
                            }
                            ableton_model::TrackKind::Midi => ["None", "All-Ins", "MIDI-In-1"]
                                .iter()
                                .map(|s| s.to_string())
                                .collect(),
                            _ => vec!["None".to_string()],
                        };
                        let mut outputs = vec!["Master".to_string(), "None".to_string()];
                        for (i, t) in state
                            .tracks
                            .iter()
                            .filter(|t| t.kind == ableton_model::TrackKind::Return)
                            .enumerate()
                        {
                            let _ = t;
                            outputs.push(format!("Return-{}", i + 1));
                        }
                        let next = |options: &[String], current: &str| -> String {
                            let at = options
                                .iter()
                                .position(|o| o == current)
                                .unwrap_or(usize::MAX);
                            if at == usize::MAX {
                                options[0].clone()
                            } else {
                                options[(at + 1) % options.len()].clone()
                            }
                        };
                        let arg = if output {
                            format!("{track_id} {input} {}", next(&outputs, &out))
                        } else {
                            format!("{track_id} {} {out}", next(&inputs, &input))
                        };
                        self.run_model(ableton_commands::id::TRACK_ROUTE, Some(&arg));
                    }
                    None => self.info_text = "No track selected for routing.".to_string(),
                }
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
                self.run_model(command, None);
            }
            Action::Undo | Action::Redo => {
                let command = action.id();
                self.run_model(command, None);
            }
        }
    }

    /// Draggable surfaces for this frame: warp-marker handles on the Clip
    /// waveform and send bars in the Session mixer. Rects mirror the painter.
    fn drag_hits(&self, r: &Regions) -> Vec<DragHit> {
        let mut out = Vec::new();
        if self.detail_open && self.detail_page == DetailPage::Clip {
            if let Some(clip) = self.selected.and_then(|(t, s)| {
                self.set
                    .state()
                    .tracks
                    .get(t as usize)
                    .and_then(|track| track.clips.get(s as usize))
            }) {
                if clip.kind == ClipKind::Audio {
                    let wave = clip_wave_rect(r.detail);
                    for (index, marker) in clip.warp_markers.iter().enumerate() {
                        let seconds = marker.beat * 60.0 / self.tempo.max(1.0);
                        let frac = (seconds / clip.length.max(0.25)).clamp(0.0, 1.0) as f32;
                        let x = wave.left() + frac * wave.width();
                        out.push(DragHit {
                            rect: Rect::from_min_size(
                                Pos2::new(x - 6.0, wave.top()),
                                Vec2::new(12.0, 18.0),
                            ),
                            span: wave,
                            kind: DragKind::WarpMarker(index as u16),
                        });
                    }
                }
            }
        }
        if self.screen == Screen::Session && self.mixer_open && self.show_sends {
            let grid = session_grid(r, &self.theme.metrics, self.mixer_open);
            let track_w = self.theme.metrics.track_width.max(44.0);
            for (col, track) in self
                .set
                .state()
                .tracks
                .iter()
                .take(grid.columns)
                .enumerate()
            {
                let x0 = r.view.left() + col as f32 * track_w;
                let strip = Rect::from_min_max(
                    Pos2::new(x0, grid.scenes_bottom),
                    Pos2::new(x0 + track_w, r.view.bottom()),
                );
                let inner = strip.shrink2(Vec2::new(5.0, 6.0));
                let mut y = inner.bottom() - 20.0 + 17.0;
                for (send, _) in track.sends.iter().take(2).enumerate() {
                    let bar = Rect::from_min_size(
                        Pos2::new(inner.left() + 9.0, y),
                        Vec2::new((inner.width() - 12.0).max(6.0), 5.0),
                    );
                    out.push(DragHit {
                        rect: Rect::from_min_size(
                            Pos2::new(bar.left(), bar.top() - 3.0),
                            Vec2::new(bar.width(), 12.0),
                        ),
                        span: bar,
                        kind: DragKind::Send {
                            track: col as u16,
                            send: send as u8,
                        },
                    });
                    y += 8.0;
                }
            }
        }
        if self.screen == Screen::Arrangement {
            let area = r.view;
            let lanes_top = area.top() + 16.0 + 24.0 + 26.0;
            let mut y = lanes_top;
            for track in &self.set.state().tracks {
                if y + 56.0 > area.bottom() - 34.0 {
                    break;
                }
                let lane = Rect::from_min_max(
                    Pos2::new(area.left() + 190.0, y),
                    Pos2::new(area.right(), y + 56.0),
                );
                for clip in &track.clips {
                    let rect = clip_rect(lane, clip.start, clip.length);
                    if rect.left() > lane.right() {
                        continue;
                    }
                    out.push(DragHit {
                        rect,
                        span: lane,
                        kind: DragKind::ArrangementClip { clip: clip.id },
                    });
                }
                y += 56.0;
            }
        }
        if self.detail_open && self.detail_page == DetailPage::Device {
            if let Some(track) = self.set.state().tracks.get(self.selected_track) {
                let body = Rect::from_min_max(
                    Pos2::new(r.detail.left(), r.detail.top() + 30.0),
                    r.detail.max,
                );
                let strip_h = if track.macros.is_empty() { 0.0 } else { 54.0 };
                let cells = device_cells(&track.devices, body, strip_h);
                for ((device_index, device), cell) in track.devices.iter().enumerate().zip(cells) {
                    if let Some(spec) = ableton_devices::spec(&device.id) {
                        if device.id == "phaser" {
                            // Custom panel (row 29): knob hits for
                            // Rate/Depth, slider-bar hits below.
                            for param_index in 0..spec.params.len() {
                                let (rect, span) = if param_index < 2 {
                                    let center = phaser_knob_center(cell, param_index);
                                    let knob = Rect::from_min_size(
                                        Pos2::new(center.x - 22.0, center.y - 22.0),
                                        Vec2::new(44.0, 44.0),
                                    );
                                    if knob.bottom() > cell.bottom() {
                                        continue;
                                    }
                                    (knob, knob)
                                } else {
                                    let bar = phaser_bar_rect(cell, param_index);
                                    if bar.bottom() > cell.bottom() {
                                        continue;
                                    }
                                    (
                                        Rect::from_min_size(
                                            Pos2::new(bar.left(), bar.top() - 5.0),
                                            Vec2::new(bar.width(), 14.0),
                                        ),
                                        bar,
                                    )
                                };
                                out.push(DragHit {
                                    rect,
                                    span,
                                    kind: DragKind::DeviceParam {
                                        track: self.selected_track as u16,
                                        device: device_index as u8,
                                        param: param_index as u8,
                                    },
                                });
                            }
                        } else {
                            for (param_index, _) in spec.params.iter().enumerate() {
                                let bar = param_bar(cell, param_index);
                                out.push(DragHit {
                                    rect: Rect::from_min_size(
                                        Pos2::new(bar.left(), bar.top() - 5.0),
                                        Vec2::new(bar.width(), 14.0),
                                    ),
                                    span: bar,
                                    kind: DragKind::DeviceParam {
                                        track: self.selected_track as u16,
                                        device: device_index as u8,
                                        param: param_index as u8,
                                    },
                                });
                            }
                        }
                    }
                }
            }
        }
        out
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
            let header_h = self.theme.metrics.track_header;
            let track_w = self.theme.metrics.track_width.max(44.0);
            for col in 0..track_count.min(grid.columns) {
                out.push(Hit {
                    rect: Rect::from_min_size(
                        Pos2::new(r.view.left() + col as f32 * track_w, r.view.top()),
                        Vec2::new(track_w, header_h),
                    ),
                    action: Action::SelectTrack(col as u16),
                });
            }
            for (track, scene, rect) in grid.slots.iter().filter(|(t, _, _)| *t < track_count) {
                out.push(Hit {
                    rect: *rect,
                    action: Action::SelectSlot {
                        track: *track as u16,
                        scene: *scene as u16,
                    },
                });
            }
            if self.mixer_open {
                let track_w = self.theme.metrics.track_width.max(44.0);
                for col in 0..track_count.min(grid.columns) {
                    let x0 = r.view.left() + col as f32 * track_w;
                    let strip = Rect::from_min_max(
                        Pos2::new(x0, grid.scenes_bottom),
                        Pos2::new(x0 + track_w, r.view.bottom()),
                    );
                    let inner = strip.shrink2(Vec2::new(5.0, 6.0));
                    let buttons_y = inner.bottom() - 20.0;
                    for flag in 0..3u8 {
                        out.push(Hit {
                            rect: Rect::from_min_size(
                                Pos2::new(inner.left() + flag as f32 * 18.0, buttons_y),
                                Vec2::new(15.0, 14.0),
                            ),
                            action: Action::SetTrackFlag {
                                track: col as u16,
                                flag,
                            },
                        });
                    }
                    let _ = inner;
                }
                let main_rect = grid.main.shrink2(Vec2::new(4.0, 0.0));
                let main_inner = main_rect.shrink2(Vec2::new(5.0, 6.0));
                out.push(Hit {
                    rect: Rect::from_min_size(
                        Pos2::new(main_inner.left(), main_inner.bottom() - 20.0 + 17.0),
                        Vec2::new(52.0, 13.0),
                    ),
                    action: Action::UnsoloAll,
                });
            }
        }

        if self.browser_open {
            if self.filter_view_open {
                out.push(Hit {
                    rect: Rect::from_min_size(
                        Pos2::new(r.browser.left() + 12.0, r.browser.top() + 64.0),
                        Vec2::new(r.browser.width() - 24.0, 16.0),
                    ),
                    action: Action::CycleLibraryPack,
                });
                out.push(Hit {
                    rect: Rect::from_min_size(
                        Pos2::new(r.browser.left() + 12.0, r.browser.top() + 82.0),
                        Vec2::new(r.browser.width() - 24.0, 16.0),
                    ),
                    action: Action::CycleLibraryTag,
                });
                let tag_h = self.tag_editor_height();
                let rows_top = r.browser.top() + 64.0 + 36.0 + tag_h;
                for (idx, _) in ableton_model::library::packs(&self.library_all)
                    .iter()
                    .enumerate()
                {
                    out.push(Hit {
                        rect: Rect::from_min_size(
                            Pos2::new(
                                r.browser.left() + 12.0,
                                rows_top + 16.0 * 19.0 + idx as f32 * 18.0,
                            ),
                            Vec2::new(r.browser.width() - 24.0, 16.0),
                        ),
                        action: Action::SelectLibraryPack(idx as u16),
                    });
                }
                if self.tag_editor_open {
                    let tags = ableton_model::library::tags(&self.library_all);
                    let mut y = r.browser.top() + 64.0 + 36.0;
                    for (idx, _) in tags.iter().take(12).enumerate() {
                        out.push(Hit {
                            rect: Rect::from_min_size(
                                Pos2::new(r.browser.left() + 24.0, y),
                                Vec2::new(r.browser.width() - 36.0, 16.0),
                            ),
                            action: Action::SelectLibraryTag(idx as u16),
                        });
                        y += 18.0;
                    }
                    if let Some(item) = self.selected_library_item() {
                        let item_name = item.name.clone();
                        let _ = item_name;
                        let effective = self.effective_tags(item);
                        let overrides: Vec<String> = self
                            .library_tag_overrides
                            .get(&item.path)
                            .cloned()
                            .unwrap_or_default();
                        y += 18.0; // item header line
                        for tag in &effective {
                            let action = if let Some(at) = overrides.iter().position(|t| t == tag) {
                                Action::RemoveTagOverride(at as u16)
                            } else {
                                let at = tags.iter().position(|t| t == tag).unwrap_or(0);
                                Action::SelectLibraryTag(at as u16)
                            };
                            out.push(Hit {
                                rect: Rect::from_min_size(
                                    Pos2::new(r.browser.left() + 36.0, y),
                                    Vec2::new(r.browser.width() - 48.0, 16.0),
                                ),
                                action,
                            });
                            y += 18.0;
                        }
                        out.push(Hit {
                            rect: Rect::from_min_size(
                                Pos2::new(r.browser.left() + 36.0, y),
                                Vec2::new(r.browser.width() - 48.0, 16.0),
                            ),
                            action: Action::BeginTagEdit,
                        });
                    }
                }
            }
            for (index, rect) in
                library_row_rects(r.browser, self.library.len(), self.browser_extra_px())
                    .into_iter()
                    .enumerate()
            {
                out.push(Hit {
                    rect,
                    action: Action::LoadLibraryItem(index),
                });
            }
        }

        if self.screen == Screen::Arrangement {
            let lanes_top = r.view.top() + 16.0 + 24.0 + 26.0;
            for (index, _) in self.set.state().tracks.iter().enumerate() {
                let y = lanes_top + index as f32 * 56.0;
                if y + 56.0 > r.view.bottom() - 34.0 {
                    break;
                }
                out.push(Hit {
                    rect: Rect::from_min_size(Pos2::new(r.view.left(), y), Vec2::new(190.0, 56.0)),
                    action: Action::SelectTrack(index as u16),
                });
            }
        }

        if self.detail_open && self.set.state().tracks.get(self.selected_track).is_some() {
            out.push(Hit {
                rect: Rect::from_min_size(
                    Pos2::new(r.detail.right() - 252.0, r.detail.top() + 5.0),
                    Vec2::new(120.0, 20.0),
                ),
                action: Action::CycleRouting { output: false },
            });
            out.push(Hit {
                rect: Rect::from_min_size(
                    Pos2::new(r.detail.right() - 132.0, r.detail.top() + 5.0),
                    Vec2::new(120.0, 20.0),
                ),
                action: Action::CycleRouting { output: true },
            });
        }

        if self.detail_open && self.detail_page == DetailPage::Device {
            if let Some(track) = self.set.state().tracks.get(self.selected_track) {
                let body = Rect::from_min_max(
                    Pos2::new(r.detail.left(), r.detail.top() + 30.0),
                    r.detail.max,
                );
                let strip_h = if track.macros.is_empty() { 0.0 } else { 54.0 };
                let cells = device_cells(&track.devices, body, strip_h);
                for (index, rect) in cells.iter().copied().enumerate() {
                    out.push(Hit {
                        rect,
                        action: Action::SelectDevice(index as u16),
                    });
                }
                // Chain rows sit on top of their device's select hit.
                for (device, cell) in track.devices.iter().zip(&cells) {
                    let params = ableton_devices::spec(&device.id).map_or(0, |s| s.params.len());
                    for (k, (_, action)) in chain_rows(device).into_iter().enumerate() {
                        let bar = param_bar(*cell, params + k);
                        out.push(Hit {
                            rect: Rect::from_min_size(
                                Pos2::new(bar.left(), bar.top() - 14.0),
                                Vec2::new(bar.width(), 20.0),
                            ),
                            action,
                        });
                    }
                }
            }
        }

        if self.screen == Screen::Session && self.mixer_open && self.show_device_slots {
            let grid = session_grid(r, &self.theme.metrics, self.mixer_open);
            let track_w = self.theme.metrics.track_width.max(44.0);
            for (col, track) in self
                .set
                .state()
                .tracks
                .iter()
                .take(grid.columns)
                .enumerate()
            {
                if track.devices.is_empty() {
                    continue;
                }
                let x0 = r.view.left() + col as f32 * track_w;
                let strip = Rect::from_min_max(
                    Pos2::new(x0, grid.scenes_bottom),
                    Pos2::new(x0 + track_w, r.view.bottom()),
                );
                let inner = strip.shrink2(Vec2::new(5.0, 6.0));
                let sends = if self.show_sends {
                    track.sends.iter().take(2).count()
                } else {
                    0
                };
                let y = inner.bottom() - 20.0 + 17.0 + sends as f32 * 8.0;
                out.push(Hit {
                    rect: Rect::from_min_size(
                        Pos2::new(inner.left(), y),
                        Vec2::new(inner.width(), 12.0),
                    ),
                    action: Action::OpenDeviceForTrack(col as u16),
                });
            }
        }

        if self.detail_open && self.detail_page == DetailPage::Clip {
            let is_audio = self.selected.and_then(|(t, s)| {
                self.set
                    .state()
                    .tracks
                    .get(t as usize)
                    .and_then(|track| track.clips.get(s as usize))
                    .map(|clip| clip.kind == ClipKind::Audio || clip.kind == ClipKind::Step)
            });
            if is_audio == Some(true) {
                out.push(Hit {
                    rect: clip_wave_rect(r.detail),
                    action: Action::WaveClick(0.0),
                });
            }
        }

        if self.settings_open {
            let rows = self.settings_rows();
            let (_, rects, close) = settings_rects(r.window, rows.len());
            for (rect, (_, _, action)) in rects.into_iter().zip(rows.iter()) {
                out.push(Hit {
                    rect,
                    action: *action,
                });
            }
            out.push(Hit {
                rect: close,
                action: Action::CloseDialog,
            });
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
        if self.filter_view_open {
            p.text(
                Pos2::new(x, y + 5.0),
                Align2::LEFT_CENTER,
                format!("Pack: {}", self.library_pack_label()),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            p.text(
                Pos2::new(x, y + 23.0),
                Align2::LEFT_CENTER,
                format!(
                    "Tag: {}",
                    if self.library_tag.is_empty() {
                        "All"
                    } else {
                        &self.library_tag
                    }
                ),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            y += 36.0;
            if self.tag_editor_open {
                for tag in ableton_model::library::tags(&self.library_all)
                    .iter()
                    .take(12)
                {
                    let count = self
                        .library_all
                        .iter()
                        .filter(|i| self.effective_tags(i).contains(tag))
                        .count();
                    p.text(
                        Pos2::new(x + 12.0, y + 5.0),
                        Align2::LEFT_CENTER,
                        format!("#{tag} ({count})"),
                        FontId::proportional(m.font_small),
                        c.text_dim,
                    );
                    y += 18.0;
                }
                if let Some(item) = self.selected_library_item() {
                    let item_name = item.name.clone();
                    let tags_now = self.effective_tags(item);
                    let overrides: Vec<String> = self
                        .library_tag_overrides
                        .get(&item.path)
                        .cloned()
                        .unwrap_or_default();
                    p.text(
                        Pos2::new(x + 12.0, y + 5.0),
                        Align2::LEFT_CENTER,
                        format!("Item: {item_name}"),
                        FontId::proportional(m.font_small),
                        c.text,
                    );
                    y += 18.0;
                    for tag in &tags_now {
                        let removable = overrides.contains(tag);
                        p.text(
                            Pos2::new(x + 24.0, y + 5.0),
                            Align2::LEFT_CENTER,
                            if removable {
                                format!("[x] {tag}")
                            } else {
                                tag.clone()
                            },
                            FontId::proportional(m.font_small),
                            c.text_dim,
                        );
                        y += 18.0;
                    }
                    p.text(
                        Pos2::new(x + 24.0, y + 5.0),
                        Align2::LEFT_CENTER,
                        "+ Add tag",
                        FontId::proportional(m.font_small),
                        c.text,
                    );
                    y += 18.0;
                }
            }
        }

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

        if self.filter_view_open {
            for pack in ableton_model::library::packs(&self.library_all) {
                if y + 16.0 >= area.bottom() {
                    break;
                }
                let count = ableton_model::library::filter_pack(&self.library_all, &pack).len();
                let marker = if self.library_pack.as_deref() == Some(pack.as_str()) {
                    "▾"
                } else {
                    "▸"
                };
                p.text(
                    Pos2::new(x + 12.0, y + 5.0),
                    Align2::LEFT_CENTER,
                    format!("{marker} {pack} ({count})"),
                    FontId::proportional(m.font_small),
                    c.text_dim,
                );
                y += 18.0;
            }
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
            for (item, rect) in
                self.library.iter().take(12).zip(
                    library_row_rects(area, self.library.len(), self.browser_extra_px()).iter(),
                )
            {
                p.text(
                    rect.left_center() + Vec2::new(4.0, 0.0),
                    Align2::LEFT_CENTER,
                    format!("{}  {}", item.kind.label(), item.name),
                    FontId::proportional(m.font_small),
                    c.text,
                );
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
                        sends: sends_with_preview(&track.sends, col, self.send_drag_preview),
                        devices: track.devices.iter().map(|d| d.name.clone()).collect(),
                        show_sends: self.show_sends,
                        show_device_slots: self.show_device_slots,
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
                    volume: self.set.state().main.volume,
                    pan: self.set.state().main.pan,
                    mute: false,
                    solo: false,
                    arm: false,
                    main: true,
                    sends: Vec::new(),
                    devices: Vec::new(),
                    show_sends: self.show_sends,
                    show_device_slots: self.show_device_slots,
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

        let mut extra_y = buttons_y + 17.0;
        if view.show_sends {
            for (index, send) in view.sends.iter().take(2).enumerate() {
                let label = if index == 0 { "A" } else { "B" };
                p.text(
                    Pos2::new(inner.left(), extra_y + 3.0),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(8.0),
                    c.text_dim,
                );
                let bar = Rect::from_min_size(
                    Pos2::new(inner.left() + 9.0, extra_y),
                    Vec2::new((inner.width() - 12.0).max(6.0), 5.0),
                );
                p.rect_filled(bar, 1.0, c.recessed);
                p.rect_filled(
                    Rect::from_min_size(
                        bar.min,
                        Vec2::new(bar.width() * send.clamp(0.0, 1.0), bar.height()),
                    ),
                    1.0,
                    c.accent,
                );
                let thumb = send_thumb_rect(bar, *send);
                p.rect_filled(thumb, 1.0, c.window);
                p.rect_stroke(
                    thumb,
                    1.0,
                    Stroke::new(1.0_f32, c.accent),
                    egui::StrokeKind::Inside,
                );
                extra_y += 8.0;
            }
        }
        if view.show_device_slots && !view.devices.is_empty() {
            let joined = view.devices.join(", ");
            let max_chars = ((inner.width() / 5.5) as usize).max(4);
            let shown: String = joined.chars().take(max_chars).collect();
            p.text(
                Pos2::new(inner.left(), extra_y + 3.0),
                Align2::LEFT_CENTER,
                shown,
                FontId::proportional(8.0),
                c.text_dim,
            );
        }
        if view.main {
            let button = Rect::from_min_size(
                Pos2::new(inner.left(), buttons_y + 17.0),
                Vec2::new(52.0, 13.0),
            );
            p.rect_filled(button, 2.0, c.panel_alt);
            p.text(
                button.center(),
                Align2::CENTER_CENTER,
                "Unsolo",
                FontId::proportional(8.0),
                c.text_dim,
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

        if let Some(track) = self.set.state().tracks.get(self.selected_track) {
            let cy = area.top() + 15.0;
            p.text(
                Pos2::new(area.right() - 132.0, cy),
                Align2::RIGHT_CENTER,
                format!("In: {}", track.input),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            p.text(
                Pos2::new(area.right() - 12.0, cy),
                Align2::RIGHT_CENTER,
                format!("Out: {}", track.output),
                FontId::proportional(m.font_small),
                c.text_dim,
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
                    (
                        "Warp Markers",
                        selected_clip
                            .map(|c| c.warp_markers.len().to_string())
                            .unwrap_or_else(|| "0".to_string()),
                    ),
                    ("Loop", "On".to_string()),
                    ("Signature", "4/4".to_string()),
                    (
                        "Groove",
                        selected_clip
                            .map(|c| {
                                if c.groove_amount > 0.0 {
                                    format!("{:.0}%", c.groove_amount * 100.0)
                                } else {
                                    "None".to_string()
                                }
                            })
                            .unwrap_or_else(|| "None".to_string()),
                    ),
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
                let wave = clip_wave_rect(area);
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
                    } else if clip.kind == ClipKind::Step {
                        let count = clip.steps.len().max(1);
                        let cell_w = wave.width() / count as f32;
                        for beat in (0..count).step_by(4) {
                            let x = wave.left() + beat as f32 * cell_w;
                            p.line_segment(
                                [Pos2::new(x, wave.top()), Pos2::new(x, wave.bottom())],
                                Stroke::new(1.0_f32, c.line),
                            );
                        }
                        for (index, step) in clip.steps.iter().enumerate() {
                            let x = wave.left() + index as f32 * cell_w;
                            let column = Rect::from_min_size(
                                Pos2::new(x, wave.top()),
                                Vec2::new(cell_w.max(2.0), wave.height()),
                            );
                            match step.pitch {
                                Some(pitch) => {
                                    let clamped = pitch.clamp(36, 96);
                                    let row = (96 - clamped) as f32 / 60.0;
                                    let cell = Rect::from_min_size(
                                        Pos2::new(x + 0.5, wave.top() + row * wave.height()),
                                        Vec2::new((cell_w - 1.0).max(2.0), 8.0),
                                    );
                                    p.rect_filled(cell.shrink(0.5), 1.0, c.accent);
                                }
                                None => {
                                    p.rect_filled(
                                        column.shrink2(Vec2::new(0.5, 4.0)),
                                        1.0,
                                        c.recessed,
                                    );
                                }
                            }
                        }
                        if clip.step_reverse || clip.swing > 0.0 {
                            p.text(
                                wave.left_top() + Vec2::new(6.0, 10.0),
                                Align2::LEFT_TOP,
                                format!(
                                    "swing {:.0}%{}",
                                    clip.swing * 100.0,
                                    if clip.step_reverse { " · reverse" } else { "" }
                                ),
                                FontId::proportional(m.font_small),
                                c.text_dim,
                            );
                        }
                    } else {
                        p.text(
                            wave.center(),
                            Align2::CENTER_CENTER,
                            &clip.name,
                            FontId::proportional(m.font_body),
                            c.text,
                        );
                        if clip.kind == ClipKind::Audio {
                            for marker in &clip.warp_markers {
                                let seconds = marker.beat * 60.0 / tempo;
                                let frac = (seconds / clip.length.max(0.25)).clamp(0.0, 1.0) as f32;
                                let x = wave.left() + frac * wave.width();
                                p.line_segment(
                                    [Pos2::new(x, wave.top()), Pos2::new(x, wave.top() + 12.0)],
                                    Stroke::new(2.0_f32, c.accent),
                                );
                                p.add(egui::Shape::convex_polygon(
                                    vec![
                                        Pos2::new(x - 4.0, wave.top()),
                                        Pos2::new(x + 4.0, wave.top()),
                                        Pos2::new(x, wave.top() + 6.0),
                                    ],
                                    c.accent,
                                    Stroke::NONE,
                                ));
                            }
                        }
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
                    let cells = device_cells(devices, body, strip_h);
                    for ((device_index, device), cell) in devices.iter().enumerate().zip(cells) {
                        p.rect_filled(cell, 3.0, c.panel);
                        if self.selected_device == Some(device_index) {
                            p.rect_stroke(
                                cell,
                                3.0,
                                Stroke::new(1.5_f32, c.selection),
                                egui::StrokeKind::Inside,
                            );
                        }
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
                            if device.id == "phaser" {
                                // Custom Phaser-Flanger panel (Live 13
                                // delta row 29 v1): Rate/Depth needle
                                // knobs on top, Feedback/Dry-Wet slider
                                // bars with thumbs below. Geometry is
                                // shared with the drag hits.
                                for (index, param) in spec.params.iter().take(2).enumerate() {
                                    let value =
                                        device.values.get(index).copied().unwrap_or(param.default);
                                    let span = param.max - param.min;
                                    let norm = if span > 0.0 {
                                        ((value - param.min) / span).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    let center = phaser_knob_center(cell, index);
                                    if center.y + 30.0 > cell.bottom() {
                                        continue;
                                    }
                                    p.text(
                                        Pos2::new(center.x, cell.top() + 36.0),
                                        Align2::CENTER_CENTER,
                                        param.name,
                                        FontId::proportional(m.font_small),
                                        c.text_dim,
                                    );
                                    p.circle_filled(center, 20.0, c.recessed);
                                    p.circle_stroke(center, 20.0, Stroke::new(1.0_f32, c.line));
                                    let tip = phaser_knob_needle(center, 15.0, norm);
                                    p.line_segment([center, tip], Stroke::new(2.0_f32, c.accent));
                                    let label = if index == 0 {
                                        format!("{value:.2} Hz")
                                    } else {
                                        format!("{value:.0}%")
                                    };
                                    p.text(
                                        Pos2::new(center.x, center.y + 27.0),
                                        Align2::CENTER_CENTER,
                                        label,
                                        FontId::proportional(m.font_small),
                                        c.text,
                                    );
                                }
                                for (index, param) in spec.params.iter().enumerate().skip(2) {
                                    let bar = phaser_bar_rect(cell, index);
                                    if bar.bottom() + 8.0 > cell.bottom() {
                                        continue;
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
                                        Pos2::new(cell.left() + 8.0, bar.top() - 6.0),
                                        Align2::LEFT_CENTER,
                                        param.name,
                                        FontId::proportional(m.font_small),
                                        c.text_dim,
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
                                    let thumb = send_thumb_rect(bar, norm);
                                    p.rect_filled(thumb, 1.0, c.window);
                                    p.rect_stroke(
                                        thumb,
                                        1.0,
                                        Stroke::new(1.0_f32, c.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            } else {
                                for (index, param) in spec.params.iter().enumerate() {
                                    let bar = param_bar(cell, index);
                                    let py = bar.top() - 12.0;
                                    let value =
                                        device.values.get(index).copied().unwrap_or(param.default);
                                    let span = param.max - param.min;
                                    let norm = if span > 0.0 {
                                        ((value - param.min) / span).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    p.text(
                                        Pos2::new(bar.left(), py + 5.0),
                                        Align2::LEFT_CENTER,
                                        param.name,
                                        FontId::proportional(m.font_small),
                                        c.text_dim,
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
                                }
                                let params = spec.params.len();
                                for (k, (label, _)) in chain_rows(device).iter().enumerate() {
                                    let bar = param_bar(cell, params + k);
                                    let row = Rect::from_min_size(
                                        Pos2::new(bar.left(), bar.top() - 14.0),
                                        Vec2::new(bar.width(), 18.0),
                                    );
                                    p.rect_filled(row, 2.0, c.panel_alt);
                                    p.text(
                                        row.left_center() + Vec2::new(4.0, 0.0),
                                        Align2::LEFT_CENTER,
                                        label,
                                        FontId::proportional(m.font_small),
                                        c.text,
                                    );
                                }
                            }
                        }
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
                    for (index, mac) in macros.iter().enumerate() {
                        if mx + 64.0 > strip.right() {
                            break;
                        }
                        let cell = Rect::from_min_size(
                            Pos2::new(mx, strip.top() + 4.0),
                            Vec2::new(64.0, strip_h - 8.0),
                        );
                        let button_on = mac.is_button && mac.value > 0.5;
                        p.rect_filled(cell, 2.0, if button_on { c.accent } else { c.panel });
                        p.text(
                            cell.left_top() + Vec2::new(4.0, 9.0),
                            Align2::LEFT_CENTER,
                            format!("{} {}", index + 1, mac.name),
                            FontId::proportional(m.font_small),
                            if button_on { c.window } else { c.text_dim },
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

/// What a dragged surface controls.
#[derive(Clone, Copy, Debug)]
enum DragKind {
    WarpMarker(u16),
    Send { track: u16, send: u8 },
    ArrangementClip { clip: u64 },
    DeviceParam { track: u16, device: u8, param: u8 },
}

/// A draggable rectangle; fractions are computed across `span`.
#[derive(Clone, Copy, Debug)]
struct DragHit {
    rect: Rect,
    span: Rect,
    kind: DragKind,
}

/// What one mixer strip shows.
#[derive(Clone, Debug)]
struct ChannelView {
    volume: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    arm: bool,
    main: bool,
    sends: Vec<f32>,
    devices: Vec<String>,
    show_sends: bool,
    show_device_slots: bool,
}

/// Session grid geometry, shared by the painter and the hit map.
struct SessionGrid {
    columns: usize,
    rows: usize,
    slots: Vec<(usize, usize, Rect)>,
    main: Rect,
    scenes_bottom: f32,
}

/// Send values for painting one mixer strip: the live drag preview
/// replaces the modelled value for the dragged send only.
fn sends_with_preview(sends: &[f32], col: usize, preview: Option<(u16, u8, f32)>) -> Vec<f32> {
    let mut out = sends.to_vec();
    if let Some((track, send, fraction)) = preview {
        if track as usize == col {
            if let Some(slot) = out.get_mut(send as usize) {
                *slot = fraction.clamp(0.0, 1.0);
            }
        }
    }
    out
}

/// Slider thumb rect for a send bar at `value` (0..1), clamped to
/// stay inside the bar.
fn send_thumb_rect(bar: Rect, value: f32) -> Rect {
    let cx = bar.left() + bar.width() * value.clamp(0.0, 1.0);
    let x = (cx - 1.5).clamp(bar.left(), (bar.right() - 3.0).max(bar.left()));
    Rect::from_min_size(
        Pos2::new(x, bar.top() - 2.0),
        Vec2::new(3.0, bar.height() + 4.0),
    )
}

/// Rows of parameter sliders that fit one column of a device cell.
fn param_rows(cell_height: f32) -> usize {
    (((cell_height - 48.0) / 22.0).floor().max(0.0) as usize) + 1
}

/// Device cells left to right in the Device view: 170 px per column of
/// parameters, so a device with more parameters than fit grows wider
/// instead of hiding them. Shared by the painter and the hits.
fn device_cells(devices: &[ableton_model::DeviceState], body: Rect, strip_h: f32) -> Vec<Rect> {
    let height = body.height() - 16.0 - strip_h;
    let rows = param_rows(height);
    let mut x = body.left() + 10.0;
    devices
        .iter()
        .map(|device| {
            let params = match ableton_devices::spec(&device.id) {
                Some(spec) if device.id != "phaser" => spec.params.len() + chain_rows(device).len(),
                _ => 0,
            };
            let columns = params.div_ceil(rows).max(1) as f32;
            let cell = Rect::from_min_size(
                Pos2::new(x, body.top() + 8.0),
                Vec2::new(170.0 * columns + 8.0 * (columns - 1.0), height),
            );
            x = cell.right() + 8.0;
            cell
        })
        .collect()
}

/// Rows listed after a rack's sliders: Drum Rack pads (click cycles the
/// choke group) and Instrument Rack chains (click edits the zone).
fn chain_rows(device: &ableton_model::DeviceState) -> Vec<(String, Action)> {
    let file = |c: &ableton_model::DeviceState| {
        c.source
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_stem()?.to_str())
            .unwrap_or("empty")
            .to_string()
    };
    match device.id.as_str() {
        "drumrack" => device
            .chain
            .iter()
            .filter_map(|c| {
                let note = c.receive?;
                let names = [
                    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
                ];
                let name = format!("{}{}", names[note as usize % 12], note as i32 / 12 - 2);
                let choke = c.choke.map_or("-".to_string(), |g| g.to_string());
                let label = format!("{name} {} · choke {choke}", file(c));
                Some((label, Action::CyclePadChoke(note)))
            })
            .collect(),
        "instrrack" => device
            .chain
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let zone = c.zone.map_or("all notes".to_string(), |z| {
                    format!(
                        "keys {}-{} · vel {}-{}",
                        z.keys[0], z.keys[1], z.velocities[0], z.velocities[1]
                    )
                });
                (
                    format!("{} · {zone}", c.name),
                    Action::EditChainZone(i as u16),
                )
            })
            .collect(),
        "sampler" => device
            .chain
            .iter()
            .enumerate()
            .map(|(i, z)| {
                let [k0, k1] = z.zone.map_or([0, 127], |z| z.keys);
                let [v0, v1] = z.zone.map_or([1, 127], |z| z.velocities);
                let root = z.receive.unwrap_or(60);
                let label = format!("{} · keys {k0}-{k1} root {root} · vel {v0}-{v1}", file(z));
                (label, Action::EditSamplerZone(i as u16))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The slider bar of parameter `index` in a device cell (column-major).
fn param_bar(cell: Rect, index: usize) -> Rect {
    let rows = param_rows(cell.height());
    let (column, row) = (index / rows, index % rows);
    Rect::from_min_size(
        Pos2::new(
            cell.left() + 8.0 + column as f32 * 178.0,
            cell.top() + 40.0 + row as f32 * 22.0,
        ),
        Vec2::new(154.0, 3.0),
    )
}

/// Phaser-Flanger custom panel geometry (Live 13 delta row 29 v1):
/// Rate/Depth are needle knobs, Feedback/Dry-Wet are slider bars.
/// Shared by the painter and the drag hits so they agree.
fn phaser_knob_center(cell: Rect, index: usize) -> Pos2 {
    Pos2::new(cell.left() + 48.0 + index as f32 * 74.0, cell.top() + 58.0)
}

/// Needle tip for a knob at normalized `norm`: sweeps -135deg (down-left)
/// through up (0.5) to +135deg (down-right).
fn phaser_knob_needle(center: Pos2, radius: f32, norm: f32) -> Pos2 {
    let a = -2.356 + 4.712 * norm.clamp(0.0, 1.0);
    center + Vec2::new(a.sin() * radius, -a.cos() * radius)
}

/// Slider bar rect for Phaser-Flanger params 2 (Feedback) and 3 (Dry/Wet).
fn phaser_bar_rect(cell: Rect, param_index: usize) -> Rect {
    let row = (param_index.saturating_sub(2)) as f32;
    Rect::from_min_size(
        Pos2::new(cell.left() + 8.0, cell.top() + 104.0 + row * 22.0),
        Vec2::new((cell.width() - 16.0).max(6.0), 3.0),
    )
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

/// Settings panel rect, its row rects and its Close rect. Shared by paint and hits.
pub fn settings_rects(window: Rect, row_count: usize) -> (Rect, Vec<Rect>, Rect) {
    let w = (window.width() - 20.0).clamp(280.0, 460.0);
    let h = (70.0 + row_count as f32 * 30.0 + 8.0 + 30.0).min((window.height() - 20.0).max(200.0));
    let panel = Rect::from_center_size(window.center(), Vec2::new(w, h));
    let mut rows = Vec::new();
    let mut y = panel.top() + 34.0;
    for _ in 0..row_count {
        rows.push(Rect::from_min_size(
            Pos2::new(panel.left() + 10.0, y),
            Vec2::new(panel.width() - 20.0, 24.0),
        ));
        y += 30.0;
    }
    let close = Rect::from_min_size(
        Pos2::new(panel.left() + 10.0, panel.bottom() - 32.0),
        Vec2::new(panel.width() - 20.0, 24.0),
    );
    (panel, rows, close)
}

/// The sample/piano-roll editor rect inside the Clip detail page. Shared by paint and hits.
fn clip_wave_rect(detail: Rect) -> Rect {
    let body_top = detail.top() + 30.0;
    Rect::from_min_max(
        Pos2::new(detail.left() + 230.0 + 10.0, body_top + 32.0),
        Pos2::new(detail.right() - 10.0, detail.bottom() - 10.0),
    )
}

/// Rects of the User Library rows in the Browser, shared by paint and hits.
fn library_row_rects(area: Rect, count: usize, extra_px: f32) -> Vec<Rect> {
    let mut y = area.top() + 12.0 + 22.0 + 30.0 + extra_px + 16.0 * 19.0;
    let mut out = Vec::new();
    if count == 0 {
        return out;
    }
    y += 6.0 + 18.0;
    for _ in 0..count.min(12) {
        let rect = Rect::from_min_size(
            Pos2::new(area.left() + 12.0, y),
            Vec2::new(area.width() - 24.0, 15.0),
        );
        if rect.bottom() > area.bottom() {
            break;
        }
        out.push(rect);
        y += 17.0;
    }
    out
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

/// Beat and source sample at a fraction along a clip, for warp-marker
/// click-add and drag-move (same mapping both ways).
fn beat_sample_at_fraction(
    fraction: f32,
    length: f64,
    tempo: f64,
    original_bpm: f64,
) -> (f64, f64) {
    let seconds = fraction.clamp(0.0, 1.0) as f64 * length.max(0.0);
    let beat = seconds * tempo / 60.0;
    let bpm = if original_bpm > 0.0 {
        original_bpm
    } else {
        120.0
    };
    let sample = beat * 60.0 / bpm * ableton_audio::SAMPLE_RATE as f64;
    (beat, sample)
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
    fn new_and_quit_ask_once_when_dirty() {
        let mut s = Shell::new(ThemeKind::Light);
        s.apply(Action::AddAudioTrack);
        s.dirty = true;
        let tracks = s.set.state().tracks.len();
        s.apply(Action::NewSet);
        assert!(s.status.starts_with("Unsaved changes"));
        assert_eq!(s.set.state().tracks.len(), tracks);
        // Another action disarms; the next New asks again.
        s.apply(Action::ToggleMixer);
        s.apply(Action::NewSet);
        assert_eq!(s.set.state().tracks.len(), tracks);
        s.apply(Action::NewSet);
        assert_eq!(s.status, "new Live Set");
        assert_eq!(s.theme.kind, ThemeKind::Light);
        assert_eq!(s.set.state(), LiveSet::new().state());
        // Clean Set quits at once; dirty needs a second press.
        s.apply(Action::Quit);
        assert!(s.quit_requested);
        let mut d = Shell::new(ThemeKind::Dark);
        d.dirty = true;
        d.apply(Action::Quit);
        assert!(!d.quit_requested);
        d.apply(Action::Quit);
        assert!(d.quit_requested);
    }

    #[test]
    fn save_as_then_open_round_trips_and_keeps_the_library() {
        let dir = std::env::temp_dir().join("able-ton-open-save-as-test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::AddMidiTrack);
        s.apply(Action::SaveSetAs);
        assert_eq!(
            s.text_entry.as_ref().unwrap().purpose,
            TextPurpose::SaveSetAs
        );
        s.text_entry.as_mut().unwrap().buffer = dir.join("Mine").display().to_string();
        s.submit_text_entry();
        let file = dir.join("Mine.ablt");
        assert_eq!(s.status, format!("saved {}", file.display()));
        let saved = s.set.state().clone();
        s.library_all = vec![ableton_model::library::Item {
            name: "Kick".to_string(),
            path: dir.join("Kick.wav"),
            kind: ableton_model::library::ItemKind::Audio,
            bytes: 0,
            pack: None,
            tags: Vec::new(),
        }];
        s.apply(Action::NewSet);
        assert_ne!(s.set.state(), &saved);
        assert_eq!(s.library_all.len(), 1);
        s.apply(Action::OpenSet);
        assert_eq!(s.text_entry.as_ref().unwrap().buffer, "");
        s.text_entry.as_mut().unwrap().buffer = file.display().to_string();
        s.submit_text_entry();
        assert_eq!(s.status, format!("opened {}", file.display()));
        assert_eq!(s.set.state(), &saved);
        assert_eq!(s.set_path.as_deref(), Some(file.as_path()));
        assert_eq!(s.library_all.len(), 1);
        // A bad path reports and keeps the Set.
        s.apply(Action::OpenSet);
        s.text_entry.as_mut().unwrap().buffer = dir.join("none.ablt").display().to_string();
        s.submit_text_entry();
        assert!(s.status.starts_with("cannot open"), "{}", s.status);
        assert_eq!(s.set.state(), &saved);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn audio_onto_a_midi_track_loads_simpler() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.add_track(ableton_model::TrackKind::Midi);
        let index = s
            .set
            .state()
            .tracks
            .iter()
            .position(|t| t.id == track)
            .unwrap();
        s.selected_track = index;
        s.library = vec![ableton_model::library::Item {
            name: "Kick".to_string(),
            path: std::path::PathBuf::from("/samples/Kick.wav"),
            kind: ableton_model::library::ItemKind::Audio,
            bytes: 0,
            pack: None,
            tags: Vec::new(),
        }];
        s.apply(Action::LoadLibraryItem(0));
        let t = &s.set.state().tracks[index];
        assert_eq!(t.devices[0].id, "simpler");
        assert_eq!(t.devices[0].source.as_deref(), Some("/samples/Kick.wav"));
        assert!(t.clips.is_empty());
        assert_eq!(s.info_text, "Loaded Kick into Simpler.");
        // With a Drum Rack the sample fills the next empty pad from C1.
        let mut d = Shell::new(ThemeKind::Dark);
        let track = d.set.add_track(ableton_model::TrackKind::Midi);
        let index = d
            .set
            .state()
            .tracks
            .iter()
            .position(|t| t.id == track)
            .unwrap();
        d.selected_track = index;
        d.set
            .add_device(track, ableton_devices::default_state("drumrack").unwrap())
            .unwrap();
        d.library = s.library.clone();
        d.apply(Action::LoadLibraryItem(0));
        d.apply(Action::LoadLibraryItem(0));
        let rack = &d.set.state().tracks[index].devices[0];
        let notes: Vec<Option<u8>> = rack.chain.iter().map(|c| c.receive).collect();
        assert_eq!(notes, vec![Some(36), Some(37)]);
        assert_eq!(d.info_text, "Loaded Kick onto pad 37.");
    }

    #[test]
    fn export_midi_writes_the_selected_midi_clip() {
        let dir = std::env::temp_dir().join("able-ton-export-midi-test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Shell::new(ThemeKind::Dark);
        s.set_path = Some(dir.join("Song.ablt"));
        s.apply(Action::ExportMidi);
        assert_eq!(s.status, "Export MIDI File needs a selected MIDI clip.");
        let track = s.set.add_track(ableton_model::TrackKind::Midi);
        let clip = s.set.add_clip(track, "Riff", 4.0).unwrap();
        let note = ableton_model::Note {
            pitch: 60,
            start: 0.0,
            duration: 1.0,
            velocity: 100,
        };
        s.set.add_note(clip, note).unwrap();
        let t = s
            .set
            .state()
            .tracks
            .iter()
            .position(|t| t.id == track)
            .unwrap();
        s.selected = Some((t as u16, 0));
        s.apply(Action::ExportMidi);
        let mid = dir.join("Song-Riff.mid");
        assert_eq!(s.status, format!("exported 1 notes to {}", mid.display()));
        let notes = ableton_midi::read(&std::fs::read(&mid).unwrap()).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].pitch, 60);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_and_export_write_beside_the_set() {
        let dir = std::env::temp_dir().join("able-ton-save-export-test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Shell::new(ThemeKind::Dark);
        // An imported .als saves as an .ablt beside it.
        s.set_path = Some(dir.join("Song.als"));
        s.dirty = true;
        s.apply(Action::SaveSet);
        let saved = dir.join("Song.ablt");
        assert_eq!(s.status, format!("saved {}", saved.display()));
        assert!(!s.dirty);
        assert_eq!(s.set_path.as_deref(), Some(saved.as_path()));
        let back = LiveSet::from_json(&std::fs::read_to_string(&saved).unwrap()).unwrap();
        assert_eq!(back.state(), s.set.state());
        s.apply(Action::ExportAudio);
        let wav = dir.join("Song.wav");
        assert!(s.status.starts_with("exported 1.00 s"), "{}", s.status);
        assert_eq!(ableton_audio::read_wav(&wav).unwrap().frames(), 44_100);
        assert_eq!(s.last_command, Some(ableton_commands::id::SET_EXPORT));
        let _ = std::fs::remove_dir_all(dir);
    }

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
    fn settings_open_theme_and_close() {
        let mut s = Shell::new(ThemeKind::Dark);
        assert!(!s.settings_open);
        s.apply(Action::OpenSettings);
        assert!(s.settings_open);
        assert!(s
            .settings_rows()
            .iter()
            .any(|(label, _, _)| label == "Theme"));
        s.apply(Action::ToggleTheme);
        assert_eq!(s.theme.kind, ThemeKind::Light);
        s.apply(Action::ToggleSends);
        assert!(!s.show_sends);
        s.apply(Action::CloseDialog);
        assert!(!s.settings_open);
    }

    #[test]
    fn arrow_selection_moves_and_clamps() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::AddMidiTrack);
        s.apply(Action::MoveSelection { track: 1, scene: 2 });
        assert_eq!(s.selected, Some((1, 2)));
        s.apply(Action::MoveSelection {
            track: 9,
            scene: 99,
        });
        assert_eq!(s.selected, Some((1, 63)));
        s.apply(Action::MoveSelection {
            track: -9,
            scene: -99,
        });
        assert_eq!(s.selected, Some((0, 0)));
        s.apply(Action::PageScenes(1));
        assert_eq!(s.selected, Some((0, 8)));
    }

    #[test]
    fn delete_selected_removes_the_clip_and_undoes() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.apply(Action::SelectSlot { track: 0, scene: 0 });
        s.apply(Action::DeleteSelected);
        assert!(s.set.state().tracks[0].clips.is_empty());
        s.apply(Action::Undo);
        assert_eq!(s.set.state().tracks[0].clips.len(), 1);
    }

    #[test]
    fn loop_toggle_wraps_the_transport() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::ToggleLoop);
        assert!(s.set.state().loop_brace.enabled);
        s.apply(Action::TogglePlay);
        s.transport.position = 0;
        // 16 beats at 120 BPM is 8 seconds; advancing 10 s wraps to 2 s.
        s.advance(10.0);
        let seconds = s.transport.seconds();
        assert!(seconds < 8.0 && seconds > 1.0, "wrapped to {seconds}");
        s.apply(Action::ToggleLoop);
        assert!(!s.set.state().loop_brace.enabled);
    }

    #[test]
    fn solo_arm_and_activate_keys_toggle_flags() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::SoloSelected);
        assert!(s.set.state().tracks[0].solo);
        s.apply(Action::ArmSelected);
        assert!(s.set.state().tracks[0].arm);
        s.apply(Action::ActivateTrack(0));
        assert!(s.set.state().tracks[0].mute);
        s.apply(Action::UnsoloAll);
        assert!(!s.set.state().tracks[0].solo);
    }

    #[test]
    fn loading_a_library_audio_item_creates_a_clip_with_its_source() {
        let dir = std::env::temp_dir().join("ableton-ui-load");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("kick.wav");
        std::fs::write(&path, b"x").unwrap();
        let items = ableton_model::library::index(&dir);
        let mut s = Shell::new(ThemeKind::Dark).with_library(items);
        s.apply(Action::LoadLibraryItem(0));
        let track = &s.set.state().tracks[0];
        assert_eq!(track.clips.len(), 1);
        assert_eq!(
            track.clips[0].source.as_deref(),
            Some(path.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn wave_click_adds_a_warp_marker_to_audio_only() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        let clip = s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.set.set_clip_warp(clip, 120.0).unwrap();
        s.apply(Action::SelectSlot { track: 0, scene: 0 });
        s.apply(Action::WaveClick(0.5));
        let markers = &s.set.state().tracks[0].clips[0].warp_markers;
        assert_eq!(markers.len(), 1);
        // Half of a 4 s clip at 120 BPM is beat 4; at 120 BPM original that is 2 s of audio.
        assert_eq!(markers[0].beat, 4.0);
        assert_eq!(markers[0].sample, 88_200.0);

        s.apply(Action::AddMidiTrack);
        let mtrack = s.set.state().tracks[1].id;
        s.set.add_clip(mtrack, "Notes", 4.0).unwrap();
        s.apply(Action::SelectSlot { track: 1, scene: 0 });
        s.apply(Action::WaveClick(0.5));
        assert!(s.set.state().tracks[1].clips[0].warp_markers.is_empty());
        assert!(s.info_text.contains("audio clips"));
    }

    #[test]
    fn wave_click_toggles_a_step() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::AddMidiTrack);
        let track = s.set.state().tracks[1].id;
        s.set.add_step_clip(track, "Seq", 16).unwrap();
        s.apply(Action::SelectSlot { track: 1, scene: 0 });
        s.apply(Action::WaveClick(0.03));
        assert_eq!(s.set.state().tracks[1].clips[0].steps[0].pitch, Some(60));
        s.apply(Action::WaveClick(0.03));
        assert_eq!(s.set.state().tracks[1].clips[0].steps[0].pitch, None);
    }

    #[test]
    fn text_entry_renames_tracks_and_types_tempo() {
        let mut s = Shell::new(ThemeKind::Dark);
        // Rename via entry + submit; undo restores.
        s.apply(Action::BeginRename);
        assert_eq!(s.text_entry.as_ref().unwrap().buffer, "1 Audio");
        s.text_entry.as_mut().unwrap().buffer = "Drums".to_string();
        s.apply(Action::SubmitTextEntry);
        assert!(s.text_entry.is_none());
        assert_eq!(s.set.state().tracks[0].name, "Drums");
        s.apply(Action::Undo);
        assert_eq!(s.set.state().tracks[0].name, "1 Audio");
        // Cancel keeps the old value.
        s.apply(Action::BeginRename);
        s.text_entry.as_mut().unwrap().buffer = "Nope".to_string();
        s.cancel_text_entry();
        assert_eq!(s.set.state().tracks[0].name, "1 Audio");
        // Tempo type-in: first digit from the action, rest typed into buffer.
        s.apply(Action::FocusRegion(0));
        assert_eq!(s.focus, Some(FocusArea::ControlBar));
        s.apply(Action::BeginTempoEntry('1'));
        s.text_entry.as_mut().unwrap().buffer.push_str("28");
        s.submit_text_entry();
        assert_eq!(s.set.state().tempo, 128.0);
        assert_eq!(s.tempo, 128.0);
        // Out-of-range tempo is rejected by the model command.
        s.apply(Action::BeginTempoEntry('9'));
        s.submit_text_entry();
        assert_eq!(s.set.state().tempo, 128.0);
    }

    #[test]
    fn mixer_resize_steps_and_wraps() {
        let mut s = Shell::new(ThemeKind::Dark);
        assert_eq!(s.mixer_scale, 1.0);
        s.apply(Action::ResizeMixer(1));
        assert!((s.mixer_scale - 1.15).abs() < 1e-6);
        s.apply(Action::ResizeMixer(-1));
        assert!((s.mixer_scale - 1.0).abs() < 1e-6);
        s.mixer_scale = 2.5;
        s.apply(Action::ResizeMixer(1));
        assert_eq!(s.mixer_scale, 0.4);
        s.apply(Action::ResizeMixer(-1));
        assert_eq!(s.mixer_scale, 0.4);
    }

    #[test]
    fn phaser_panel_geometry_and_hits_behave() {
        let cell = Rect::from_min_size(Pos2::new(100.0, 200.0), Vec2::new(170.0, 300.0));
        // Knob centers sit side by side inside the cell.
        let c0 = phaser_knob_center(cell, 0);
        let c1 = phaser_knob_center(cell, 1);
        assert!(cell.contains(c0) && cell.contains(c1));
        assert!(c1.x > c0.x);
        // Needle sweep: down-left at 0, up at 0.5, down-right at 1.
        let start = phaser_knob_needle(c0, 15.0, 0.0);
        assert!(start.x < c0.x && start.y > c0.y, "start {start:?}");
        let mid = phaser_knob_needle(c0, 15.0, 0.5);
        assert!(
            (mid.x - c0.x).abs() < 0.1 && mid.y < c0.y - 14.0,
            "mid {mid:?}"
        );
        let end = phaser_knob_needle(c0, 15.0, 1.0);
        assert!(end.x > c0.x && end.y > c0.y, "end {end:?}");
        // Bar rows are below the knobs and inside the cell.
        let b2 = phaser_bar_rect(cell, 2);
        let b3 = phaser_bar_rect(cell, 3);
        assert!(b2.top() > c0.y + 20.0 && b3.top() > b2.top());
        assert!(cell.contains(b2.min) && cell.contains(b3.max));
        // Drag hits: phaser in Device view yields knob hits for params
        // 0/1 (tall rects containing the knob centers) and bar hits
        // for params 2/3 at the custom rows.
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        s.set
            .add_device(track, ableton_devices::default_state("phaser").unwrap())
            .unwrap();
        s.detail_page = DetailPage::Device;
        s.detail_open = true;
        s.selected_track = 0;
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let hits = s.drag_hits(&r);
        let knob0 = hits
            .iter()
            .find(|h| matches!(h.kind, DragKind::DeviceParam { param: 0, .. }))
            .expect("rate knob hit");
        assert!(
            knob0.rect.height() >= 40.0,
            "knob hit rect {:?}",
            knob0.rect
        );
        let knob1 = hits
            .iter()
            .find(|h| matches!(h.kind, DragKind::DeviceParam { param: 1, .. }))
            .expect("depth knob hit");
        assert!(knob1.rect.left() > knob0.rect.left());
        assert!(hits
            .iter()
            .any(|h| matches!(h.kind, DragKind::DeviceParam { param: 2, .. })));
        assert!(hits
            .iter()
            .any(|h| matches!(h.kind, DragKind::DeviceParam { param: 3, .. })));
    }

    #[test]
    fn send_slider_preview_and_thumb_behave() {
        // No preview: values unchanged.
        assert_eq!(sends_with_preview(&[0.25, 0.5], 0, None), vec![0.25, 0.5]);
        // Matching track+send: only that slot previews (clamped).
        assert_eq!(
            sends_with_preview(&[0.25, 0.5], 0, Some((0, 1, 0.9))),
            vec![0.25, 0.9]
        );
        assert_eq!(sends_with_preview(&[0.25], 2, Some((2, 0, 1.7))), vec![1.0]);
        // Other track / out-of-range send: unchanged.
        assert_eq!(
            sends_with_preview(&[0.25, 0.5], 1, Some((0, 0, 0.9))),
            vec![0.25, 0.5]
        );
        assert_eq!(
            sends_with_preview(&[0.25], 0, Some((0, 3, 0.9))),
            vec![0.25]
        );
        // Thumb: centered on the value edge, clamped inside the bar.
        let bar = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 5.0));
        let mid = send_thumb_rect(bar, 0.5);
        assert!((mid.center().x - 60.0).abs() < 0.01, "mid thumb {:?}", mid);
        assert_eq!(send_thumb_rect(bar, 0.0).left(), bar.left());
        assert_eq!(send_thumb_rect(bar, 1.0).right(), bar.right());
        assert_eq!(send_thumb_rect(bar, 2.0).right(), bar.right());
        assert_eq!(send_thumb_rect(bar, -1.0).left(), bar.left());
    }

    #[test]
    fn drag_actions_move_markers_and_sends() {
        assert_eq!(
            beat_sample_at_fraction(0.5, 4.0, 120.0, 120.0),
            (4.0, 88_200.0)
        );
        assert_eq!(beat_sample_at_fraction(0.0, 4.0, 120.0, 60.0), (0.0, 0.0));
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        let clip = s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.set.set_clip_warp(clip, 120.0).unwrap();
        s.set.add_warp_marker(clip, 0.0, 0.0).unwrap();
        s.set.add_warp_marker(clip, 4.0, 88_200.0).unwrap();
        s.apply(Action::SelectSlot { track: 0, scene: 0 });
        s.apply(Action::MoveWarpMarkerAt {
            index: 1,
            fraction: 0.25,
        });
        let marker = &s.set.state().tracks[0].clips[0].warp_markers[1];
        assert_eq!(marker.beat, 2.0);
        assert_eq!(marker.sample, 44_100.0);
        s.apply(Action::Undo);
        assert_eq!(s.set.state().tracks[0].clips[0].warp_markers[1].beat, 4.0);

        let ret = s.set.add_track(ableton_model::TrackKind::Return);
        let _ = ret;
        s.apply(Action::SetSendFromDrag {
            track: 0,
            send: 0,
            fraction: 0.75,
        });
        assert_eq!(s.set.state().tracks[0].sends, [0.75]);
    }

    #[test]
    fn drag_hits_cover_markers_and_sends() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        let clip = s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.set.add_warp_marker(clip, 0.0, 0.0).unwrap();
        s.set.add_warp_marker(clip, 2.0, 44_100.0).unwrap();
        s.set.add_track(ableton_model::TrackKind::Return);
        s.set.set_send(track, 0, 0.5).unwrap();
        s.detail_page = DetailPage::Clip;
        s.detail_open = true;
        s.apply(Action::SelectSlot { track: 0, scene: 0 });
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let drags = s.drag_hits(&r);
        assert!(drags
            .iter()
            .any(|d| matches!(d.kind, DragKind::WarpMarker(1))));
        assert!(drags
            .iter()
            .any(|d| matches!(d.kind, DragKind::Send { track: 0, send: 0 })));
    }

    #[test]
    fn drag_clip_and_device_param_apply_and_capture() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        let clip = s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.set
            .add_device(track, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        // Clip drag to 2.5 s.
        s.apply(Action::DragClipTo { clip, start: 2.5 });
        assert_eq!(s.set.state().tracks[0].clips[0].start, 2.5);
        // Device param drag to fraction 0 = minimum (-35 dB gain).
        s.apply(Action::SetDeviceParamDrag {
            track: 0,
            device: 0,
            param: 0,
            fraction: 0.0,
        });
        assert_eq!(s.set.state().tracks[0].devices[0].values[0], -35.0);
        assert!(s.set.state().tracks[0].automation.is_empty());
        // With capture on, the next gesture also writes an automation point
        // at the current transport position (1 s here).
        s.transport.position = 44_100;
        s.apply(Action::ToggleCapture);
        assert!(s.capture_automation);
        s.apply(Action::SetDeviceParamDrag {
            track: 0,
            device: 0,
            param: 0,
            fraction: 1.0,
        });
        assert_eq!(s.set.state().tracks[0].devices[0].values[0], 35.0);
        let lanes = &s.set.state().tracks[0].automation;
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].target, "device:0:0");
        assert_eq!(lanes[0].points[0].time, 1.0);
        assert_eq!(lanes[0].points[0].value, 35.0);
    }

    #[test]
    fn capture_automation_writes_send_points_during_playback() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        s.set.add_track(ableton_model::TrackKind::Return);
        // Capture off: send drag applies but writes no lane.
        s.transport.position = 44_100;
        s.apply(Action::SetSendFromDrag {
            track: 0,
            send: 0,
            fraction: 0.5,
        });
        assert_eq!(s.set.state().tracks[0].sends, [0.5]);
        assert!(s.set.state().tracks[0].automation.is_empty());
        // Capture on: drags at successive transport positions write
        // successive `send:0` points (a captured pass, not retracing).
        s.apply(Action::ToggleCapture);
        assert!(s.capture_automation);
        s.apply(Action::SetSendFromDrag {
            track: 0,
            send: 0,
            fraction: 0.25,
        });
        s.transport.position = 88_200;
        s.apply(Action::SetSendFromDrag {
            track: 0,
            send: 0,
            fraction: 0.75,
        });
        assert_eq!(s.set.state().tracks[0].sends, [0.75]);
        let lanes = &s.set.state().tracks[0].automation;
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].target, "send:0");
        assert_eq!(lanes[0].points.len(), 2);
        assert_eq!(lanes[0].points[0].time, 1.0);
        assert_eq!(lanes[0].points[0].value, 0.25);
        assert_eq!(lanes[0].points[1].time, 2.0);
        assert_eq!(lanes[0].points[1].value, 0.75);
        // Capture back off: no further points.
        s.apply(Action::ToggleCapture);
        s.transport.position = 132_300;
        s.apply(Action::SetSendFromDrag {
            track: 0,
            send: 0,
            fraction: 0.1,
        });
        assert_eq!(s.set.state().tracks[0].automation[0].points.len(), 2);
        let _ = track;
    }

    #[test]
    fn drag_hits_cover_clips_and_device_params() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.state().tracks[0].id;
        let clip = s.set.add_clip(track, "Loop", 4.0).unwrap();
        s.set
            .add_device(track, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        s.screen = Screen::Arrangement;
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let drags = s.drag_hits(&r);
        assert!(drags
            .iter()
            .any(|d| matches!(d.kind, DragKind::ArrangementClip { clip: id } if id == clip)));
        s.detail_page = DetailPage::Device;
        s.detail_open = true;
        let drags = s.drag_hits(&r);
        assert!(drags.iter().any(|d| matches!(
            d.kind,
            DragKind::DeviceParam {
                device: 0,
                param: 0,
                ..
            }
        )));
        // Every Sampler parameter gets a slider: the cell grows extra
        // columns instead of cutting the list at the panel bottom, and the
        // next device's cell starts after it.
        s.set
            .add_device(track, ableton_devices::default_state("sampler").unwrap())
            .unwrap();
        s.set
            .add_device(track, ableton_devices::default_state("utility").unwrap())
            .unwrap();
        let count = ableton_devices::spec("sampler").unwrap().params.len();
        let drags = s.drag_hits(&r);
        let bars: Vec<Rect> = drags
            .iter()
            .filter(|d| matches!(d.kind, DragKind::DeviceParam { device: 1, .. }))
            .map(|d| d.span)
            .collect();
        assert_eq!(bars.len(), count);
        let body = Rect::from_min_max(
            Pos2::new(r.detail.left(), r.detail.top() + 30.0),
            r.detail.max,
        );
        let cells = device_cells(&s.set.state().tracks[0].devices, body, 0.0);
        assert!(cells[1].width() > 170.0, "sampler cell widens");
        assert!(cells[2].left() > cells[1].right());
        let cell = cells[1];
        assert!(bars.iter().all(|b| b.bottom() <= cell.bottom()
            && b.left() >= cell.left()
            && b.right() <= cell.right()));
    }

    #[test]
    fn rack_rows_edit_pad_choke_and_chain_zone() {
        let mut s = Shell::new(ThemeKind::Dark);
        let track = s.set.add_track(ableton_model::TrackKind::Midi);
        let index = s
            .set
            .state()
            .tracks
            .iter()
            .position(|t| t.id == track)
            .unwrap();
        s.selected_track = index;
        let pad = ableton_devices::default_state("simpler").unwrap();
        s.set
            .add_device(track, ableton_devices::default_state("drumrack").unwrap())
            .unwrap();
        s.set
            .set_drum_pad_sample(track, 0, 36, "/k/kick.wav".into(), pad)
            .unwrap();
        let mut rack = ableton_devices::default_state("instrrack").unwrap();
        rack.chain
            .push(ableton_devices::default_state("operator").unwrap());
        s.set.add_device(track, rack).unwrap();
        s.detail_open = true;
        s.detail_page = DetailPage::Device;
        let r = geometry::layout(
            egui::vec2(1600.0, 900.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let hits = s.hits(&r);
        let row = |a: Action| hits.iter().rposition(|h| h.action == a).unwrap();
        let select = hits
            .iter()
            .position(|h| h.action == Action::SelectDevice(0))
            .unwrap();
        // Rows are registered after (on top of) the device select hit.
        assert!(row(Action::CyclePadChoke(36)) > select);
        assert!(row(Action::EditChainZone(0)) > select);
        let labels = chain_rows(&s.set.state().tracks[index].devices[0]);
        assert_eq!(labels[0].0, "C1 kick · choke -");
        // Choke cycles none -> 1 -> 2.
        let choke = |s: &Shell| s.set.state().tracks[index].devices[0].chain[0].choke;
        s.apply(Action::CyclePadChoke(36));
        assert_eq!(choke(&s), Some(1));
        s.apply(Action::CyclePadChoke(36));
        assert_eq!(choke(&s), Some(2));
        // Zone: the prompt starts at the full range, then sets and clears.
        s.apply(Action::EditChainZone(0));
        assert_eq!(s.text_entry.as_ref().unwrap().buffer, "0 127 1 127");
        s.text_entry.as_mut().unwrap().buffer = "36 59 1 100".into();
        s.submit_text_entry();
        let zone = |s: &Shell| s.set.state().tracks[index].devices[1].chain[0].zone;
        assert_eq!(zone(&s).unwrap().keys, [36, 59]);
        s.apply(Action::EditChainZone(0));
        s.text_entry.as_mut().unwrap().buffer = String::new();
        s.submit_text_entry();
        assert_eq!(zone(&s), None);
        // Sampler zones list too; a click edits the zone's velocity range.
        let sampler = ableton_devices::default_state("sampler").unwrap();
        s.set.add_device(track, sampler).unwrap();
        let full = ableton_model::Zone {
            keys: [0, 59],
            velocities: [1, 127],
        };
        s.set
            .add_sampler_zone(track, 2, "/s/low.wav".into(), 48, full)
            .unwrap();
        let rows = chain_rows(&s.set.state().tracks[index].devices[2]);
        assert_eq!(rows[0].0, "low · keys 0-59 root 48 · vel 1-127");
        s.apply(Action::EditSamplerZone(0));
        assert_eq!(s.text_entry.as_ref().unwrap().buffer, "1 127");
        s.text_entry.as_mut().unwrap().buffer = "64 127".into();
        s.submit_text_entry();
        let entry = &s.set.state().tracks[index].devices[2].chain[0];
        assert_eq!(entry.zone.unwrap().velocities, [64, 127]);
    }

    #[test]
    fn routing_cycles_and_header_selection() {
        let mut s = Shell::new(ThemeKind::Dark);
        s.apply(Action::AddMidiTrack);
        s.apply(Action::SelectTrack(0));
        assert_eq!(s.selected_track, 0);
        // Audio input cycles Ext-In -> Ext-In-1 -> Ext-In-2 -> None -> Ext-In.
        assert_eq!(s.set.state().tracks[0].input, "Ext-In");
        s.apply(Action::CycleRouting { output: false });
        assert_eq!(s.set.state().tracks[0].input, "Ext-In-1");
        s.apply(Action::CycleRouting { output: false });
        s.apply(Action::CycleRouting { output: false });
        assert_eq!(s.set.state().tracks[0].input, "None");
        // Output cycles Master -> None -> Return-1 once a return exists.
        s.apply(Action::AddReturnTrack);
        s.apply(Action::CycleRouting { output: true });
        assert_eq!(s.set.state().tracks[0].output, "None");
        s.apply(Action::CycleRouting { output: true });
        assert_eq!(s.set.state().tracks[0].output, "Return-1");
        // Header hits exist for the Session view.
        s.screen = Screen::Session;
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let hits = s.hits(&r);
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::SelectTrack(0))));
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::CycleRouting { output: true })));
    }

    #[test]
    fn browser_pack_tag_cycles_and_preset_loads() {
        let dir = std::env::temp_dir().join("ableton-ui-browser");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("DeepPack")).unwrap();
        std::fs::write(dir.join("loose-loop.wav"), b"x").unwrap();
        std::fs::write(dir.join("DeepPack").join("kick-deep.wav"), b"x").unwrap();
        let mut preset = ableton_devices::default_state("utility").unwrap();
        preset.values[0] = -9.0;
        let preset_path = dir.join("DeepPack").join("utility-preset.ablt");
        std::fs::write(&preset_path, serde_json::to_string_pretty(&preset).unwrap()).unwrap();
        let items = ableton_model::library::index(&dir);
        let mut s = Shell::new(ThemeKind::Dark).with_library(items);
        assert_eq!(s.library.len(), 3);
        // Tag cycle: All -> deep (1 item) -> kick (1) -> loose (1) -> loop (1) -> utility (1) -> preset? (token) ...
        s.apply(Action::CycleLibraryTag);
        assert!(!s.library_tag.is_empty());
        assert!(s.library.iter().all(|i| i.tags.contains(&s.library_tag)));
        // Reset tag by cycling back through all options.
        for _ in 0..12 {
            if s.library_tag.is_empty() {
                break;
            }
            s.apply(Action::CycleLibraryTag);
        }
        assert!(s.library_tag.is_empty());
        assert_eq!(s.library.len(), 3);
        // Pack cycle: All -> Loose (1) -> DeepPack (2).
        s.apply(Action::CycleLibraryPack);
        assert_eq!(s.library_pack_label(), "Loose");
        assert_eq!(s.library.len(), 1);
        s.apply(Action::CycleLibraryPack);
        assert_eq!(s.library_pack_label(), "DeepPack");
        assert_eq!(s.library.len(), 2);
        // Clear pack filter back to All.
        s.apply(Action::CycleLibraryPack);
        assert_eq!(s.library_pack_label(), "All");
        // Preset load adds the device with its preset values.
        let preset_index = s
            .library
            .iter()
            .position(|i| i.name == "utility-preset.ablt")
            .unwrap();
        s.apply(Action::LoadLibraryItem(preset_index));
        assert_eq!(s.set.state().tracks[0].devices.len(), 1);
        assert_eq!(s.set.state().tracks[0].devices[0].values[0], -9.0);
        // With the device selected in Device view, loading again swaps it.
        preset.values[0] = -2.0;
        std::fs::write(&preset_path, serde_json::to_string_pretty(&preset).unwrap()).unwrap();
        s.detail_page = DetailPage::Device;
        s.apply(Action::SelectDevice(0));
        assert_eq!(s.selected_device, Some(0));
        s.apply(Action::LoadLibraryItem(preset_index));
        assert_eq!(s.set.state().tracks[0].devices.len(), 1);
        assert_eq!(s.set.state().tracks[0].devices[0].values[0], -2.0);
        // Mixer device-slot hit opens the Device view for that track.
        s.detail_page = DetailPage::Clip;
        s.apply(Action::OpenDeviceForTrack(0));
        assert_eq!(s.detail_page, DetailPage::Device);
        assert!(s.detail_open);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pack_tree_and_tag_editor_flow() {
        let dir = std::env::temp_dir().join("ableton-ui-tageditor");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("DeepPack")).unwrap();
        std::fs::write(dir.join("loose-loop.wav"), b"x").unwrap();
        std::fs::write(dir.join("DeepPack").join("kick-deep.wav"), b"x").unwrap();
        let items = ableton_model::library::index(&dir);
        let mut s = Shell::new(ThemeKind::Dark).with_library(items);
        // Pack tree selection by index.
        s.apply(Action::SelectLibraryPack(0));
        assert_eq!(s.library_pack_label(), "DeepPack");
        assert_eq!(s.library.len(), 1);
        assert_eq!(s.library[0].name, "kick-deep.wav");
        // Tag index 0 in sorted tags is "deep".
        s.apply(Action::SelectLibraryPack(0));
        s.apply(Action::SelectLibraryTag(0));
        assert_eq!(s.library_tag, "deep");
        assert_eq!(s.library.len(), 1);
        // Back to all packs (cycle wraps All -> Loose -> DeepPack -> All).
        s.apply(Action::CycleLibraryPack);
        assert_eq!(s.library_pack_label(), "All");
        // 36 (Pack/Tag lines) + 18 (one pack-tree row).
        assert_eq!(s.browser_extra_px(), 54.0);
        // Filter view off: extra height collapses to zero.
        s.apply(Action::ToggleFilterView);
        assert!(!s.filter_view_open);
        assert_eq!(s.browser_extra_px(), 0.0);
        s.apply(Action::ToggleFilterView);
        // Tag editor: clicking an item selects it instead of loading.
        s.apply(Action::ToggleTagEditor);
        assert!(s.tag_editor_open);
        assert!(s.browser_extra_px() > 36.0);
        let kick_at = s
            .library
            .iter()
            .position(|i| i.name == "kick-deep.wav")
            .unwrap();
        s.apply(Action::LoadLibraryItem(kick_at));
        assert!(s.selected_library.is_some());
        assert!(
            s.set.state().tracks[0].clips.is_empty(),
            "tag mode must not load"
        );
        // Add a tag override through the text entry, then filter by it.
        s.apply(Action::BeginTagEdit);
        assert_eq!(
            s.text_entry.as_ref().unwrap().purpose,
            TextPurpose::LibraryTag
        );
        s.text_entry.as_mut().unwrap().buffer = "BoomBap extra".to_string();
        s.submit_text_entry();
        s.library_tag = "boombap".to_string();
        s.apply_library_filters();
        assert_eq!(s.library.len(), 1);
        assert_eq!(s.library[0].name, "kick-deep.wav");
        // Removing the override (it is effective-tags index: deep, kick, boombap
        // in filename order is [kick, deep] + override last) clears the filter hit.
        let path = s.selected_library.clone().unwrap();
        let at = s
            .library_tag_overrides
            .get(&path)
            .unwrap()
            .iter()
            .position(|t| t == "boombap")
            .unwrap();
        s.apply(Action::RemoveTagOverride(at as u16));
        assert!(s
            .library_tag_overrides
            .get(&path)
            .map(|v| v.is_empty())
            .unwrap_or(true));
        // Hits include pack tree and tag rows while the editor is open.
        let r = geometry::layout(
            egui::vec2(1280.0, 800.0),
            &s.theme.metrics,
            true,
            true,
            true,
        );
        let hits = s.hits(&r);
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::SelectLibraryPack(0))));
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::SelectLibraryTag(_))));
        assert!(hits
            .iter()
            .any(|h| matches!(h.action, Action::BeginTagEdit)));
        // Tag editor toggle also reopens the filter view when it was closed.
        s.apply(Action::ToggleFilterView);
        assert!(!s.filter_view_open);
        assert!(!s.tag_editor_open);
        s.apply(Action::ToggleTagEditor);
        assert!(s.filter_view_open);
        assert!(s.tag_editor_open);
        let _ = std::fs::remove_dir_all(&dir);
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
