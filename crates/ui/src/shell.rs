//! The main window shell: control bar, browser, view, detail view and info view.

use egui::{Align2, Context, FontId, Painter, Rect, Stroke, Vec2};

use ableton_theme::{Theme, ThemeKind};

use crate::geometry::{self, DetailPage, Regions, Screen};

/// UI state of the shell. The model arrives in M3; until then this holds view state only.
pub struct Shell {
    pub theme: Theme,
    pub screen: Screen,
    pub detail_page: DetailPage,
    pub detail_open: bool,
    pub info_open: bool,
    pub playing: bool,
    pub recording: bool,
    pub tempo: f64,
    pub time: [u32; 4],
}

impl Shell {
    pub fn new(kind: ThemeKind) -> Self {
        Self {
            theme: Theme::new(kind),
            screen: Screen::Session,
            detail_page: DetailPage::Clip,
            detail_open: true,
            info_open: true,
            playing: false,
            recording: false,
            tempo: 120.0,
            time: [1, 1, 1, 0],
        }
    }

    pub fn ui(&mut self, ctx: &Context) {
        ableton_theme::apply(ctx, &self.theme);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(self.theme.palette.window))
            .show(ctx, |ui| {
                let regions = geometry::layout(
                    ui.max_rect().size(),
                    &self.theme.metrics,
                    self.detail_open,
                    self.info_open,
                );
                let painter = ui.painter().with_clip_rect(ui.max_rect());
                self.draw(&painter, &regions);
            });
    }

    fn draw(&self, p: &Painter, r: &Regions) {
        let m = &self.theme.metrics;
        let c = &self.theme.palette;

        self.draw_control_bar(p, r, &m.control_bar);

        p.rect_filled(r.browser, 0.0, c.panel);
        p.line_segment(
            [r.browser.right_top(), r.browser.right_bottom()],
            Stroke::new(1.0_f32, c.line),
        );
        self.draw_browser(p, r.browser);

        p.rect_filled(r.view, 0.0, c.window);
        match self.screen {
            Screen::Session => self.draw_session(p, r.view),
            Screen::Arrangement => self.draw_arrangement(p, r.view),
        }

        if self.detail_open {
            p.rect_filled(r.detail, 0.0, c.panel);
            p.line_segment(
                [r.detail.left_top(), r.detail.right_top()],
                Stroke::new(1.0_f32, c.line),
            );
            self.draw_detail(p, r.detail);
        }

        if self.info_open {
            p.rect_filled(r.info_view, 0.0, c.recessed);
            p.line_segment(
                [r.info_view.left_top(), r.info_view.right_top()],
                Stroke::new(1.0_f32, c.line),
            );
            let pos = r.info_view.left_center() + Vec2::new(10.0, 0.0);
            p.text(
                pos,
                Align2::LEFT_CENTER,
                "Info View  ·  Hover a control to see its name and a short description.",
                FontId::proportional(m.font_body),
                c.text_dim,
            );
        }
    }

    fn draw_control_bar(&self, p: &Painter, r: &Regions, bar_h: &f32) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let bar = r.control_bar;
        p.rect_filled(bar, 0.0, c.chrome);
        p.line_segment(
            [bar.left_bottom(), bar.right_bottom()],
            Stroke::new(1.0_f32, c.line_strong),
        );

        let cy = bar.center().y;
        let mut x = bar.left() + 14.0;

        // Transport: stop, play, record.
        let square = Rect::from_center_size(egui::pos2(x + 7.0, cy), Vec2::new(11.0, 11.0));
        p.rect_filled(square, 0.0, c.text);
        x += 26.0;

        let play_center = egui::pos2(x + 8.0, cy);
        let play_color = if self.playing { c.play } else { c.text };
        p.add(egui::Shape::convex_polygon(
            vec![
                play_center + Vec2::new(-5.0, -6.0),
                play_center + Vec2::new(-5.0, 6.0),
                play_center + Vec2::new(6.0, 0.0),
            ],
            play_color,
            Stroke::NONE,
        ));
        x += 30.0;

        let rec_center = egui::pos2(x + 7.0, cy);
        p.circle_filled(
            rec_center,
            5.5,
            if self.recording { c.record } else { c.text_dim },
        );
        x += 34.0;

        // Position: bars.beats.sixteenths and time.
        let pos = format!(
            "{} . {} . {} . {}",
            self.time[0], self.time[1], self.time[2], self.time[3]
        );
        p.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            pos,
            FontId::monospace(m.font_label),
            c.text,
        );
        x += 118.0;
        p.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            "00:00:00",
            FontId::monospace(m.font_body),
            c.text_dim,
        );
        x += 96.0;

        // Tempo and signature.
        p.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            format!("{:.2} BPM", self.tempo),
            FontId::proportional(m.font_label),
            c.accent,
        );
        x += 112.0;
        p.text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            "4/4",
            FontId::proportional(m.font_label),
            c.text,
        );

        // Right side: view switcher and CPU.
        let right = bar.right() - 12.0;
        p.text(
            egui::pos2(right, cy),
            Align2::RIGHT_CENTER,
            "CPU 5%",
            FontId::proportional(m.font_body),
            c.text_dim,
        );
        p.text(
            egui::pos2(right - 74.0, cy),
            Align2::RIGHT_CENTER,
            match self.screen {
                Screen::Session => "Session",
                Screen::Arrangement => "Arrangement",
            },
            FontId::proportional(m.font_label),
            c.accent,
        );
        let _ = bar_h;
    }

    fn draw_browser(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let mut y = area.top() + 10.0;
        let x = area.left() + 12.0;

        p.text(
            egui::pos2(x, y + 6.0),
            Align2::LEFT_CENTER,
            "Sounds",
            FontId::proportional(m.font_label + 1.0),
            c.text,
        );
        y += 24.0;

        // Filter chips.
        let mut cx = x;
        for label in ["All", "Drums", "Bass"] {
            let w = 34.0;
            let chip = Rect::from_min_size(egui::pos2(cx, y), Vec2::new(w, 17.0));
            p.rect_filled(chip, 3.0, c.panel_alt);
            p.text(
                chip.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            cx += w + 6.0;
        }
        y += 28.0;

        let rows = [
            ("Collections", 0),
            ("Sounds", 0),
            ("  Instruments", 1),
            ("  Drums", 1),
            ("  Audio Effects", 1),
            ("  MIDI Effects", 1),
            ("  Max for Live", 1),
            ("  Plug-ins", 1),
            ("Samples", 0),
            ("Clips", 0),
            ("Packs", 0),
            ("User Library", 0),
            ("Current Project", 0),
        ];
        for (label, depth) in rows {
            let indent = x + depth as f32 * 12.0;
            p.text(
                egui::pos2(indent, y + 7.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(m.font_body),
                if depth == 0 { c.text } else { c.text_dim },
            );
            y += 19.0;
        }
    }

    fn draw_session(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        let header_h = m.track_header;
        let track_w = m.track_width;
        let master_w = m.master_width;
        let grid_w = (area.width() - master_w).max(0.0);
        let columns = ((grid_w / track_w).floor() as usize).clamp(1, 12);

        p.rect_filled(area, 0.0, c.window);

        for col in 0..columns {
            let x0 = area.left() + col as f32 * track_w;
            let header =
                Rect::from_min_size(egui::pos2(x0, area.top()), Vec2::new(track_w, header_h));
            p.rect_filled(header, 0.0, c.panel_alt);
            p.rect_filled(
                Rect::from_min_size(header.min, Vec2::new(track_w, 3.0)),
                0.0,
                c.track[col % c.track.len()],
            );
            p.line_segment(
                [header.right_top(), header.right_bottom()],
                Stroke::new(1.0_f32, c.line),
            );
            p.text(
                header.center() + Vec2::new(0.0, 2.0),
                Align2::CENTER_CENTER,
                format!("{} Audio", col + 1),
                FontId::proportional(m.font_small),
                c.text,
            );
            if col == 0 {
                p.line_segment(
                    [header.left_bottom(), header.right_bottom()],
                    Stroke::new(2.0_f32, c.selection),
                );
            }

            let mut y = area.top() + header_h + 2.0;
            for row in 0..8 {
                let slot = Rect::from_min_size(
                    egui::pos2(x0 + 2.0, y),
                    Vec2::new(track_w - 4.0, m.clip_slot),
                );
                p.rect_filled(slot, 2.0, c.recessed);
                if (row + col) % 5 == 0 {
                    let clip = slot.shrink2(Vec2::new(2.0, 4.0));
                    p.rect_filled(clip, 2.0, c.track[(col + row) % c.track.len()]);
                }
                y += m.clip_slot + 2.0;
            }
        }

        // Master column.
        let master = Rect::from_min_max(
            egui::pos2(area.left() + grid_w, area.top()),
            egui::pos2(area.right(), area.bottom()),
        );
        p.rect_filled(master, 0.0, c.panel);
        p.line_segment(
            [master.left_top(), master.left_bottom()],
            Stroke::new(1.0_f32, c.line_strong),
        );
        p.text(
            master.center_top() + Vec2::new(0.0, header_h / 2.0),
            Align2::CENTER_CENTER,
            "Master",
            FontId::proportional(m.font_small),
            c.text,
        );
        let fader = Rect::from_center_size(
            egui::pos2(master.center().x, master.center().y + 40.0),
            Vec2::new(6.0, 160.0),
        );
        p.rect_filled(fader, 2.0, c.meter_bg);
        p.rect_filled(
            Rect::from_min_size(
                egui::pos2(fader.left() - 4.0, fader.center().y),
                Vec2::new(14.0, 24.0),
            ),
            2.0,
            c.text_dim,
        );

        let ruler =
            Rect::from_min_size(egui::pos2(area.left(), area.top()), Vec2::new(grid_w, 16.0));
        let _ = ruler;
    }

    fn draw_arrangement(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;
        p.rect_filled(area, 0.0, c.window);

        let ruler_h = 24.0;
        let track_h = 56.0;
        let header_w = 190.0;
        let ruler = Rect::from_min_size(area.min, Vec2::new(area.width(), ruler_h));
        p.rect_filled(ruler, 0.0, c.panel_alt);
        p.line_segment(
            [ruler.left_bottom(), ruler.right_bottom()],
            Stroke::new(1.0_f32, c.line),
        );
        let mut bx = area.left() + header_w;
        let mut bar = 1;
        while bx < area.right() {
            p.line_segment(
                [egui::pos2(bx, ruler.top()), egui::pos2(bx, area.bottom())],
                Stroke::new(1.0_f32, c.line),
            );
            p.text(
                egui::pos2(bx + 4.0, ruler.center().y),
                Align2::LEFT_CENTER,
                format!("{bar}"),
                FontId::proportional(m.font_small),
                c.text_dim,
            );
            bx += 96.0;
            bar += 1;
        }
        for t in 0..5 {
            let y = area.top() + ruler_h + t as f32 * track_h;
            let header =
                Rect::from_min_size(egui::pos2(area.left(), y), Vec2::new(header_w, track_h));
            p.rect_filled(header, 0.0, c.panel);
            p.line_segment(
                [header.left_bottom(), header.right_bottom()],
                Stroke::new(1.0_f32, c.line),
            );
            p.text(
                header.left_center() + Vec2::new(10.0, 0.0),
                Align2::LEFT_CENTER,
                if t == 0 { "1 Drums" } else { "Audio" },
                FontId::proportional(m.font_body),
                c.text,
            );
            p.line_segment(
                [
                    egui::pos2(area.left(), y + track_h),
                    egui::pos2(area.right(), y + track_h),
                ],
                Stroke::new(1.0_f32, c.line),
            );
        }
    }

    fn draw_detail(&self, p: &Painter, area: Rect) {
        let c = &self.theme.palette;
        let m = &self.theme.metrics;

        let mut x = area.left() + 10.0;
        for (page, label) in [(DetailPage::Clip, "Clip"), (DetailPage::Device, "Device")] {
            let w = 58.0;
            let tab = Rect::from_min_size(egui::pos2(x, area.top() + 4.0), Vec2::new(w, 20.0));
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
            x += w + 4.0;
        }

        let body = Rect::from_min_max(
            egui::pos2(area.left(), area.top() + 28.0),
            egui::pos2(area.right(), area.bottom()),
        );
        p.rect_filled(body, 0.0, c.recessed);

        match self.detail_page {
            DetailPage::Clip => {
                p.text(
                    body.left_top() + Vec2::new(12.0, 14.0),
                    Align2::LEFT_TOP,
                    "No clip selected",
                    FontId::proportional(m.font_label),
                    c.text_dim,
                );
                let wave = Rect::from_min_max(
                    body.left_top() + Vec2::new(12.0, 48.0),
                    body.right_bottom() - Vec2::new(12.0, 12.0),
                );
                p.rect_filled(wave, 2.0, c.panel);
                p.line_segment(
                    [wave.left_center(), wave.right_center()],
                    Stroke::new(1.0_f32, c.line),
                );
            }
            DetailPage::Device => {
                let chain = Rect::from_min_size(
                    body.left_top() + Vec2::new(12.0, 12.0),
                    Vec2::new(140.0, 34.0),
                );
                p.rect_filled(chain, 3.0, c.panel_alt);
                p.text(
                    chain.center(),
                    Align2::CENTER_CENTER,
                    "Drop an effect here",
                    FontId::proportional(m.font_small),
                    c.text_dim,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_starts_with_dark_theme_and_session_view() {
        let s = Shell::new(ThemeKind::Dark);
        assert_eq!(s.screen, Screen::Session);
        assert!(s.detail_open);
        assert_eq!(s.tempo, 120.0);
    }
}
