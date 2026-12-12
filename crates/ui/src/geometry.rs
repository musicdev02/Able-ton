//! Named screen regions and their sizes.
//!
//! A region is either a fixed band or the rest of the space. The shell draws into these rects
//! and tests assert them, so a layout change is visible in one place.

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
}

/// Split a window into regions for the given metrics and toggles.
pub fn layout(size: Vec2, m: &Metrics, detail_open: bool, info_open: bool) -> Regions {
    let window = Rect::from_min_size(pos2(0.0, 0.0), size.max(Vec2::new(320.0, 240.0)));
    let w = window.width();
    let h = window.height();

    let bar_h = m.control_bar.min(h * 0.25);
    let info_h = if info_open {
        m.info_view.min(h * 0.25)
    } else {
        0.0
    };
    let control_bar = Rect::from_min_size(window.min, Vec2::new(w, bar_h));
    let info_view = Rect::from_min_size(
        pos2(window.left(), window.bottom() - info_h),
        Vec2::new(w, info_h),
    );

    let body_top = control_bar.bottom();
    let body_bottom = info_view.top();
    let browser_w = m.browser.min(w * 0.4);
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

    Regions {
        window,
        control_bar,
        browser,
        work,
        view,
        detail,
        info_view,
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
        let r = layout(Vec2::new(1920.0, 1080.0), &m(), true, true);
        assert_eq!(r.control_bar.height(), m().control_bar);
        assert_eq!(r.browser.width(), m().browser);
        assert_eq!(r.detail.height(), m().detail);
        assert_eq!(r.info_view.height(), m().info_view);
        assert_eq!(r.view.left(), r.browser.right());
        assert_eq!(r.view.bottom(), r.detail.top());
        assert_eq!(r.window.bottom(), r.info_view.bottom());
        assert_eq!(r.view.width() + 0.0, r.work.width());
    }

    #[test]
    fn closed_panels_take_no_space() {
        let r = layout(Vec2::new(1280.0, 720.0), &m(), false, false);
        assert_eq!(r.detail.height(), 0.0);
        assert_eq!(r.info_view.height(), 0.0);
        assert_eq!(r.view.bottom(), r.work.bottom());
    }

    #[test]
    fn regions_never_overlap_at_small_sizes() {
        let r = layout(Vec2::new(320.0, 240.0), &m(), true, true);
        assert!(r.browser.right() <= r.view.left() + 0.01);
        assert!(r.view.bottom() <= r.detail.top() + 0.01);
        assert!(r.detail.bottom() <= r.info_view.top() + 0.01);
        assert!(r.control_bar.top() >= r.window.top());
    }
}
