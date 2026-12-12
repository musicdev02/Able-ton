//! Named screen regions and their sizes.
//!
//! The region tree follows `docs/live12/screens.md`: Control Bar at the top, Status Bar at the
//! bottom, Info View above it, Browser on the left, and the view area with the detail view under
//! it. The Session mixer is a band inside the view, below the scenes.

use egui::{pos2, Rect, Vec2};

use ableton_theme::Metrics;

/// Which main view is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Session,
    Arrangement,
}

/// Which detail page is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailPage {
    Clip,
    Device,
}

/// Every named region of the main window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regions {
    pub window: Rect,
    pub control_bar: Rect,
    pub browser: Rect,
    pub work: Rect,
    pub view: Rect,
    pub detail: Rect,
    pub info_view: Rect,
    pub status_bar: Rect,
    pub session_mixer: Rect,
}

/// Split a window into regions for the given metrics and toggles.
pub fn layout(
    size: Vec2,
    m: &Metrics,
    browser_open: bool,
    detail_open: bool,
    info_open: bool,
) -> Regions {
    layout_with_mixer(size, m, browser_open, detail_open, info_open, 1.0)
}

/// Like [`layout`], with the Session mixer band scaled by `mixer_scale`.
pub fn layout_with_mixer(
    size: Vec2,
    m: &Metrics,
    browser_open: bool,
    detail_open: bool,
    info_open: bool,
    mixer_scale: f32,
) -> Regions {
    let window = Rect::from_min_size(pos2(0.0, 0.0), size.max(Vec2::new(320.0, 260.0)));
    let w = window.width();
    let h = window.height();

    let bar_h = m.control_bar.min(h * 0.2);
    let status_h = m.status_bar.min(h * 0.1).max(14.0);
    let info_h = if info_open {
        m.info_view.min(h * 0.2).max(24.0)
    } else {
        0.0
    };

    let control_bar = Rect::from_min_size(window.min, Vec2::new(w, bar_h));
    let status_bar = Rect::from_min_size(
        pos2(window.left(), window.bottom() - status_h),
        Vec2::new(w, status_h),
    );
    let info_view = Rect::from_min_size(
        pos2(window.left(), status_bar.top() - info_h),
        Vec2::new(w, info_h),
    );

    let body_top = control_bar.bottom();
    let body_bottom = info_view.top();
    let browser_w = if browser_open {
        m.browser.min(w * 0.4)
    } else {
        0.0
    };
    let browser = Rect::from_min_max(
        pos2(window.left(), body_top),
        pos2(window.left() + browser_w, body_bottom),
    );
    let work = Rect::from_min_max(
        pos2(browser.right(), body_top),
        pos2(window.right(), body_bottom),
    );

    let detail_h = if detail_open {
        m.detail.min(work.height() * 0.6)
    } else {
        0.0
    };
    let view = Rect::from_min_max(work.min, pos2(work.right(), work.bottom() - detail_h));
    let detail = Rect::from_min_max(
        pos2(work.left(), view.bottom()),
        pos2(work.right(), work.bottom()),
    );

    let mixer_h = (m.mixer * mixer_scale.clamp(0.4, 2.5)).min(view.height() * 0.85);
    let session_mixer = Rect::from_min_max(
        pos2(view.left(), view.bottom() - mixer_h),
        pos2(view.right(), view.bottom()),
    );

    Regions {
        window,
        control_bar,
        browser,
        work,
        view,
        detail,
        info_view,
        status_bar,
        session_mixer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Metrics {
        Metrics::default()
    }

    #[test]
    fn reference_1920x1080() {
        let r = layout(Vec2::new(1920.0, 1080.0), &m(), true, true, true);
        assert_eq!(r.control_bar.height(), m().control_bar);
        assert_eq!(r.browser.width(), m().browser);
        assert_eq!(r.detail.height(), m().detail);
        assert_eq!(r.info_view.height(), m().info_view);
        assert_eq!(r.status_bar.height(), m().status_bar);
        assert_eq!(r.view.left(), r.browser.right());
        assert_eq!(r.view.bottom(), r.detail.top());
        assert_eq!(r.detail.bottom(), r.info_view.top());
        assert_eq!(r.info_view.bottom(), r.status_bar.top());
        assert_eq!(r.status_bar.bottom(), r.window.bottom());
    }

    #[test]
    fn mixer_sits_at_the_bottom_of_the_view() {
        let r = layout(Vec2::new(1440.0, 900.0), &m(), true, true, false);
        assert_eq!(r.session_mixer.bottom(), r.view.bottom());
        assert_eq!(r.session_mixer.left(), r.view.left());
        assert!(r.session_mixer.height() <= r.view.height() * 0.6);
    }

    #[test]
    fn mixer_scale_stretches_the_mixer_band() {
        let base = layout(Vec2::new(1920.0, 1080.0), &m(), true, true, true);
        let big = layout_with_mixer(Vec2::new(1920.0, 1080.0), &m(), true, true, true, 2.0);
        assert!(big.session_mixer.height() > base.session_mixer.height() * 1.5);
        assert_eq!(big.session_mixer.bottom(), big.view.bottom());
        let small = layout_with_mixer(Vec2::new(1920.0, 1080.0), &m(), true, true, true, 0.4);
        assert!(small.session_mixer.height() < base.session_mixer.height());
    }

    #[test]
    fn closed_browser_takes_no_space() {
        let r = layout(Vec2::new(1440.0, 900.0), &m(), false, true, true);
        assert_eq!(r.browser.width(), 0.0);
        assert_eq!(r.work.left(), r.window.left());
    }

    #[test]
    fn closed_panels_take_no_space() {
        let r = layout(Vec2::new(1280.0, 720.0), &m(), true, false, false);
        assert_eq!(r.detail.height(), 0.0);
        assert_eq!(r.info_view.height(), 0.0);
        assert_eq!(r.view.bottom(), r.work.bottom());
    }

    #[test]
    fn regions_never_overlap_at_small_sizes() {
        let r = layout(Vec2::new(320.0, 260.0), &m(), true, true, true);
        assert!(r.browser.right() <= r.view.left() + 0.01);
        assert!(r.view.bottom() <= r.detail.top() + 0.01);
        assert!(r.detail.bottom() <= r.info_view.top() + 0.01);
        assert!(r.info_view.bottom() <= r.status_bar.top() + 0.01);
        assert!(r.control_bar.bottom() <= r.view.top() + 0.01);
    }
}
