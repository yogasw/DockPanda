//! Where the shell's own chrome (the app rail, the header, the narrow bottom
//! bar) sits, and how that turns into rectangles for embedded panels.
//!
//! The shell page draws the chrome and measures it, then reports the sizes it
//! really uses (and the pixel ratio it really renders at) to the host. The host
//! never guesses them from constants, so a theme, an auto-hidden bar, a zoomed
//! shell or a display scale that differs from the window's cannot push a panel
//! over the chrome. Everything here is pure so it can be tested without a GUI.

use crate::NativeRect;

/// Sizes the shell uses until it has reported its own, in CSS pixels.
/// They equal `--rail-w`, `--toolbar-h` and `--bar-h` in `shells/default/style.css`.
pub const DEFAULT_RAIL: f64 = 64.0;
pub const DEFAULT_TOOLBAR: f64 = 58.0;
pub const DEFAULT_BAR: f64 = 56.0;
/// At this width or narrower the rail becomes a bar along the bottom edge.
pub const NARROW_MAX: f64 = 640.0;
/// A reported size is clamped to this, so a broken report cannot hide the page.
const MAX_SIZE: f64 = 4096.0;

/// The chrome sizes the shell reported, in CSS pixels, and its pixel ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChromeLayout {
    /// Width of the rail on a wide window (the thin strip while it is auto-hidden).
    pub rail: f64,
    /// Height of the header (the thin strip while it is auto-hidden).
    pub toolbar: f64,
    /// Height of the bottom bar on a narrow window (the thin strip while auto-hidden).
    pub bar: f64,
    /// Device pixels per CSS pixel the shell page renders at, when it told us.
    pub scale: Option<f64>,
}

impl ChromeLayout {
    /// What the host assumes before the shell reports.
    pub const DEFAULT: ChromeLayout = ChromeLayout {
        rail: DEFAULT_RAIL,
        toolbar: DEFAULT_TOOLBAR,
        bar: DEFAULT_BAR,
        scale: None,
    };

    /// Builds a layout from a report. Sizes that are not finite or are
    /// negative count as zero, huge ones are clamped, and a scale that is not a
    /// positive finite number is dropped (the window's own scale is used).
    pub fn from_report(rail: f64, toolbar: f64, bar: f64, scale: Option<f64>) -> Self {
        let size = |value: f64| {
            if value.is_finite() {
                value.clamp(0.0, MAX_SIZE)
            } else {
                0.0
            }
        };
        ChromeLayout {
            rail: size(rail),
            toolbar: size(toolbar),
            bar: size(bar),
            scale: scale.filter(|s| s.is_finite() && *s > 0.0),
        }
    }

    /// `(left, top, bottom)` the chrome reserves in a window `width` CSS pixels wide.
    pub fn insets(&self, width: f64) -> (f64, f64, f64) {
        if width <= NARROW_MAX {
            (0.0, self.toolbar, self.bar)
        } else {
            (self.rail, self.toolbar, 0.0)
        }
    }

    /// The pixel ratio to place panels with: the shell's own when it reported
    /// one, otherwise the window's.
    pub fn scale_or(&self, window_scale: f64) -> f64 {
        self.scale
            .unwrap_or(if window_scale.is_finite() && window_scale > 0.0 {
                window_scale
            } else {
                1.0
            })
    }

    /// The page area of a window whose client area is `inner_width` x
    /// `inner_height` physical pixels.
    pub fn page_area(&self, inner_width: u32, inner_height: u32, window_scale: f64) -> PageArea {
        let scale = self.scale_or(window_scale);
        let full_width = f64::from(inner_width) / scale;
        let full_height = f64::from(inner_height) / scale;
        let (left, top, bottom) = self.insets(full_width);
        PageArea {
            scale,
            left,
            top,
            width: (full_width - left).max(1.0),
            height: (full_height - top - bottom).max(1.0),
        }
    }
}

impl Default for ChromeLayout {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The area under the header and beside the rail, in CSS (logical) pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageArea {
    /// Device pixels per CSS pixel used for every conversion below.
    pub scale: f64,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl PageArea {
    /// A rectangle given inside the page area (logical pixels, origin at its
    /// top-left corner) as client pixels of the launcher window. The edges are
    /// rounded, not the size, so a panel ends exactly where the window does
    /// and starts exactly where the chrome ends, at any fractional scale.
    pub fn client_rect(&self, x: f64, y: f64, width: f64, height: f64) -> NativeRect {
        let edge = |logical: f64| (logical * self.scale).round() as i32;
        let (left, top) = (edge(x + self.left), edge(y + self.top));
        NativeRect {
            x: left,
            y: top,
            width: (edge(x + self.left + width) - left).max(1),
            height: (edge(y + self.top + height) - top).max(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_shell_stylesheet() {
        let layout = ChromeLayout::default();
        assert_eq!(layout.insets(1200.0), (64.0, 58.0, 0.0));
        assert_eq!(layout.insets(640.0), (0.0, 58.0, 56.0));
    }

    #[test]
    fn the_panel_starts_where_the_rail_really_ends_at_a_fractional_scale() {
        // The shell draws a 64px rail at 1.28 device pixels per CSS pixel: it ends at
        // physical 82. A panel placed with an assumed scale of 1.0 started at 64, inside
        // the rail. The reported scale puts it at the rail's edge.
        let layout = ChromeLayout::from_report(64.0, 58.0, 56.0, Some(1.28));
        let area = layout.page_area(1920, 1080, 1.0);
        assert_eq!(area.client_rect(0.0, 0.0, area.width, area.height).x, 82);
        assert_eq!(area.client_rect(0.0, 0.0, area.width, area.height).y, 74);
        let assumed = ChromeLayout::DEFAULT.page_area(1920, 1080, 1.0);
        assert_eq!(assumed.client_rect(0.0, 0.0, 1.0, 1.0).x, 64);
    }

    #[test]
    fn the_panel_fills_the_window_to_its_right_and_bottom_edge() {
        let layout = ChromeLayout::from_report(64.0, 58.0, 56.0, Some(1.25));
        let area = layout.page_area(1600, 900, 1.25);
        let rect = area.client_rect(0.0, 0.0, area.width, area.height);
        assert_eq!(rect.x + rect.width, 1600);
        assert_eq!(rect.y + rect.height, 900);
    }

    #[test]
    fn an_auto_hidden_bar_leaves_its_real_strip_and_a_revealed_one_its_real_size() {
        let hidden = ChromeLayout::from_report(6.0, 6.0, 6.0, Some(1.0));
        let area = hidden.page_area(1000, 700, 1.0);
        assert_eq!((area.left, area.top), (6.0, 6.0));
        assert_eq!((area.width, area.height), (994.0, 694.0));
        // Revealed at a size other than the stylesheet's: the panel follows the report.
        let revealed = ChromeLayout::from_report(72.0, 60.0, 56.0, Some(1.0));
        let area = revealed.page_area(1000, 700, 1.0);
        assert_eq!((area.left, area.top), (72.0, 60.0));
        assert_eq!((area.width, area.height), (928.0, 640.0));
    }

    #[test]
    fn a_narrow_window_reserves_the_bottom_bar_instead_of_the_rail() {
        let layout = ChromeLayout::from_report(64.0, 58.0, 56.0, Some(1.0));
        let area = layout.page_area(600, 800, 1.0);
        assert_eq!(area.left, 0.0);
        assert_eq!((area.width, area.height), (600.0, 686.0));
        // The narrow check uses CSS pixels: 800 physical at 1.5 is 533 CSS pixels wide.
        let zoomed = ChromeLayout::from_report(64.0, 58.0, 56.0, Some(1.5));
        assert_eq!(zoomed.page_area(800, 900, 1.0).left, 0.0);
        assert_eq!(zoomed.page_area(1100, 900, 1.0).left, 64.0);
    }

    #[test]
    fn a_placed_rectangle_is_offset_by_the_real_insets_and_scaled() {
        let layout = ChromeLayout::from_report(64.0, 58.0, 56.0, Some(2.0));
        let area = layout.page_area(2400, 1600, 1.0);
        let rect = area.client_rect(10.0, 20.0, 300.0, 200.0);
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (148, 156, 600, 400)
        );
    }

    #[test]
    fn bad_reports_are_cleaned_and_the_window_scale_is_the_fallback() {
        let layout = ChromeLayout::from_report(f64::NAN, -5.0, 1e9, Some(f64::INFINITY));
        assert_eq!(
            (layout.rail, layout.toolbar, layout.bar),
            (0.0, 0.0, 4096.0)
        );
        assert_eq!(layout.scale, None);
        assert_eq!(layout.scale_or(1.5), 1.5);
        assert_eq!(layout.scale_or(0.0), 1.0);
        assert_eq!(
            ChromeLayout::from_report(1.0, 1.0, 1.0, Some(0.0)).scale,
            None
        );
        // A tiny window never gives a zero-sized area.
        let area = ChromeLayout::DEFAULT.page_area(10, 10, 1.0);
        assert!(area.width >= 1.0 && area.height >= 1.0);
    }
}
