//! Colour and metric tokens for Able-ton.
//!
//! The values here are our own. They are chosen to match the *structure* of a Live-style
//! interface (dark surfaces, low-chroma chrome, one warm accent), not sampled from Ableton
//! artwork. Measured geometry lives in `ableton-ui::geometry`.

use egui::{Color32, Context, FontId, TextStyle};

/// Which palette is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    Dark,
    Light,
}

impl ThemeKind {
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// All colours of one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub window: Color32,
    pub chrome: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub recessed: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_disabled: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub play: Color32,
    pub record: Color32,
    pub meter_bg: Color32,
    pub track: [Color32; 8],
}

pub fn dark() -> Palette {
    Palette {
        window: Color32::from_rgb(0x1a, 0x1a, 0x1a),
        chrome: Color32::from_rgb(0x23, 0x23, 0x23),
        panel: Color32::from_rgb(0x2a, 0x2a, 0x2a),
        panel_alt: Color32::from_rgb(0x33, 0x33, 0x33),
        recessed: Color32::from_rgb(0x1e, 0x1e, 0x1e),
        line: Color32::from_rgb(0x3a, 0x3a, 0x3a),
        line_strong: Color32::from_rgb(0x50, 0x50, 0x50),
        text: Color32::from_rgb(0xd2, 0xd2, 0xd2),
        text_dim: Color32::from_rgb(0x8c, 0x8c, 0x8c),
        text_disabled: Color32::from_rgb(0x5a, 0x5a, 0x5a),
        accent: Color32::from_rgb(0xe8, 0xb2, 0x4a),
        selection: Color32::from_rgb(0x7a, 0x93, 0xa8),
        play: Color32::from_rgb(0x8f, 0xd0, 0x6a),
        record: Color32::from_rgb(0xe0, 0x6b, 0x5e),
        meter_bg: Color32::from_rgb(0x14, 0x14, 0x14),
        track: [
            Color32::from_rgb(0xc4, 0x8b, 0x4a),
            Color32::from_rgb(0x6f, 0xa8, 0x8a),
            Color32::from_rgb(0x8a, 0x8f, 0xc4),
            Color32::from_rgb(0xc4, 0x7f, 0x7f),
            Color32::from_rgb(0xa8, 0x8a, 0xc4),
            Color32::from_rgb(0xc4, 0xb4, 0x6f),
            Color32::from_rgb(0x6f, 0x9a, 0xc4),
            Color32::from_rgb(0x9a, 0x9a, 0x9a),
        ],
    }
}

pub fn light() -> Palette {
    Palette {
        window: Color32::from_rgb(0xe2, 0xe2, 0xe2),
        chrome: Color32::from_rgb(0xd4, 0xd4, 0xd4),
        panel: Color32::from_rgb(0xec, 0xec, 0xec),
        panel_alt: Color32::from_rgb(0xf4, 0xf4, 0xf4),
        recessed: Color32::from_rgb(0xf7, 0xf7, 0xf7),
        line: Color32::from_rgb(0xbf, 0xbf, 0xbf),
        line_strong: Color32::from_rgb(0x9a, 0x9a, 0x9a),
        text: Color32::from_rgb(0x1e, 0x1e, 0x1e),
        text_dim: Color32::from_rgb(0x5e, 0x5e, 0x5e),
        text_disabled: Color32::from_rgb(0x8f, 0x8f, 0x8f),
        accent: Color32::from_rgb(0xc9, 0x8a, 0x1e),
        selection: Color32::from_rgb(0x4d, 0x6f, 0x8f),
        play: Color32::from_rgb(0x3f, 0x8a, 0x2e),
        record: Color32::from_rgb(0xc0, 0x3f, 0x35),
        meter_bg: Color32::from_rgb(0xcf, 0xcf, 0xcf),
        track: [
            Color32::from_rgb(0xb0, 0x7a, 0x3a),
            Color32::from_rgb(0x5c, 0x8f, 0x74),
            Color32::from_rgb(0x74, 0x79, 0xb0),
            Color32::from_rgb(0xb0, 0x6b, 0x6b),
            Color32::from_rgb(0x8f, 0x74, 0xb0),
            Color32::from_rgb(0xb0, 0x9f, 0x5c),
            Color32::from_rgb(0x5c, 0x84, 0xb0),
            Color32::from_rgb(0x7f, 0x7f, 0x7f),
        ],
    }
}

/// Pixel sizes at 100% zoom. Marked `inferred` until M1 catalogs replace them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub control_bar: f32,
    pub browser: f32,
    pub detail: f32,
    pub info_view: f32,
    pub status_bar: f32,
    pub mixer: f32,
    pub track_header: f32,
    pub clip_slot: f32,
    pub track_width: f32,
    pub master_width: f32,
    pub font_small: f32,
    pub font_body: f32,
    pub font_label: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            control_bar: 45.0,
            browser: 260.0,
            detail: 320.0,
            info_view: 60.0,
            status_bar: 20.0,
            mixer: 150.0,
            track_header: 44.0,
            clip_slot: 44.0,
            track_width: 76.0,
            master_width: 96.0,
            font_small: 10.0,
            font_body: 11.0,
            font_label: 12.0,
        }
    }
}

/// A palette plus its metrics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub kind: ThemeKind,
    pub palette: Palette,
    pub metrics: Metrics,
}

impl Theme {
    pub fn new(kind: ThemeKind) -> Self {
        let palette = match kind {
            ThemeKind::Dark => dark(),
            ThemeKind::Light => light(),
        };
        Self {
            kind,
            palette,
            metrics: Metrics::default(),
        }
    }
}

/// Apply the theme to an egui context. Tokens are the only source of colour and size.
pub fn apply(ctx: &Context, theme: &Theme) {
    let p = &theme.palette;
    let mut visuals = match theme.kind {
        ThemeKind::Dark => egui::Visuals::dark(),
        ThemeKind::Light => egui::Visuals::light(),
    };
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.window;
    visuals.faint_bg_color = p.panel_alt;
    visuals.extreme_bg_color = p.recessed;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke.color = p.text;
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(4.0, 4.0);
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::proportional(theme.metrics.font_small),
        ),
        (
            TextStyle::Body,
            FontId::proportional(theme.metrics.font_body),
        ),
        (
            TextStyle::Button,
            FontId::proportional(theme.metrics.font_label),
        ),
        (
            TextStyle::Heading,
            FontId::proportional(theme.metrics.font_label + 2.0),
        ),
        (
            TextStyle::Monospace,
            FontId::monospace(theme.metrics.font_body),
        ),
    ]
    .into();
    ctx.set_style(style);
}
