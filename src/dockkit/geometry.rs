//! Pure geometry for the drag interaction (port of `engine/geometry.ts`).
//! Free of DOM types so the drop rules can be asserted without a browser.

use crate::dockkit::constraints::DOCK_EDGE_FRACTION;
use crate::dockkit::types::{DockZone, FloatRect, PaneId};

/// A measured rectangle in viewport coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a drag would land if released now.
#[derive(Clone, Debug, PartialEq)]
pub enum DropTarget {
    Strip { pane_id: PaneId, index: usize },
    Zone { pane_id: PaneId, zone: DockZone },
}

/// Whether a point is inside a rectangle, edges included.
pub fn contains_point(rect: &Rect, x: f64, y: f64) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

/// Dock region a point falls in, relative to one pane's rectangle.
pub fn zone_in_rect(rect: &Rect, x: f64, y: f64) -> DockZone {
    zone_in_rect_edge(rect, x, y, DOCK_EDGE_FRACTION)
}

pub fn zone_in_rect_edge(rect: &Rect, x: f64, y: f64, edge: f64) -> DockZone {
    if rect.width.is_nan() || rect.width <= 0.0 || rect.height.is_nan() || rect.height <= 0.0 {
        return DockZone::Center;
    }
    let fx = (x - rect.x) / rect.width;
    let fy = (y - rect.y) / rect.height;
    crate::dockkit::constraints::zone_at_edge(fx, fy, edge)
}

/// Slot a tab would take in a strip, by comparing the pointer with midpoints.
pub fn insertion_index(tab_rects: &[Rect], x: f64) -> usize {
    let mut index = 0;
    for rect in tab_rects {
        if x < rect.x + rect.width / 2.0 {
            break;
        }
        index += 1;
    }
    index
}

/// What one pane's strip measured, for the room rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneMeasure {
    pub pane: Rect,
    pub strip: Rect,
    pub chips_width: f64,
    pub fill_width: f64,
    pub split_control_width: Option<f64>,
}

/// Pixel minimums the room rule holds each half to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitMinimums {
    pub divider: f64,
    pub chip: f64,
    pub body: f64,
}

/// The minimums where no computed style can be read.
pub const SPLIT_MINIMUMS: SplitMinimums = SplitMinimums {
    divider: 0.0,
    chip: 100.0,
    body: 48.0,
};

/// Whether a pane's two halves after an equal split would each still work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HalvesFit {
    pub row: bool,
    pub column: bool,
}

/// The room rule: an unmeasured pane fits; the rule only blocks on a positive reading.
pub fn halves_fit(measure: &PaneMeasure, minimums: &SplitMinimums) -> HalvesFit {
    let pane = measure.pane;
    let strip = measure.strip;
    if pane.width.is_nan()
        || pane.width <= 0.0
        || pane.height.is_nan()
        || pane.height <= 0.0
        || strip.width.is_nan()
        || strip.width <= 0.0
    {
        return HalvesFit {
            row: true,
            column: true,
        };
    }
    let borders = (pane.width - strip.width).max(0.0);
    let split_control = measure.split_control_width.unwrap_or(0.0);
    let fixed = (strip.width - measure.chips_width - measure.fill_width - split_control).max(0.0);
    let half_width = (pane.width - minimums.divider) / 2.0 - borders;
    let half_height = (pane.height - minimums.divider) / 2.0 - borders;
    HalvesFit {
        row: half_width >= fixed + minimums.chip,
        column: half_height >= strip.height + minimums.body,
    }
}

/// How far a pointer must travel before a press becomes a drag, in pixels.
pub const DRAG_THRESHOLD: f64 = 4.0;

/// Whether a press has travelled far enough to be a drag.
pub fn passed_threshold(start_x: f64, start_y: f64, x: f64, y: f64) -> bool {
    (x - start_x).abs() >= DRAG_THRESHOLD || (y - start_y).abs() >= DRAG_THRESHOLD
}

/// Split fractions after a divider drag; neighbours absorb the whole change.
pub fn divider_sizes(sizes: &[f64], index: usize, delta: f64) -> Vec<f64> {
    let before = sizes.get(index).copied();
    let after = sizes.get(index + 1).copied();
    let (Some(before), Some(after)) = (before, after) else {
        return sizes.to_vec();
    };
    let mut next = sizes.to_vec();
    next[index] = before + delta;
    next[index + 1] = after - delta;
    next
}

/// A width/height pair used as a floating-panel bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// A floating panel's rectangle after a drag.
pub fn moved_rect(rect: &FloatRect, dx: f64, dy: f64) -> FloatRect {
    FloatRect {
        x: rect.x + dx,
        y: rect.y + dy,
        ..*rect
    }
}

/// A floating panel's rectangle after a bottom-right resize.
pub fn resized_rect(rect: &FloatRect, dx: f64, dy: f64, min: &Size) -> FloatRect {
    FloatRect {
        width: (rect.width + dx).max(min.width),
        height: (rect.height + dy).max(min.height),
        ..*rect
    }
}

/// The viewport region floating panels stay inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatBounds {
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// How far past an edge the resistance lets a dragged panel travel, at most.
pub const FLOAT_RESISTANCE: f64 = 120.0;

fn clamp_axis(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

/// The nearest rectangle inside the bounds, per axis.
pub fn legal_float_rect(rect: &FloatRect, bounds: &FloatBounds) -> FloatRect {
    let width = rect.width.min(bounds.width);
    let height = rect.height.min(bounds.height - bounds.top);
    FloatRect {
        x: clamp_axis(rect.x, 0.0, bounds.width - width),
        y: clamp_axis(rect.y, bounds.top, bounds.height - height),
        width,
        height,
    }
}

fn resist(overflow: f64) -> f64 {
    overflow.signum() * FLOAT_RESISTANCE * overflow.abs() / (FLOAT_RESISTANCE + overflow.abs())
}

/// Where a dragged panel draws past an edge: legal rect plus resisted overflow.
pub fn resisted_rect(desired: &FloatRect, bounds: &FloatBounds) -> FloatRect {
    let legal = legal_float_rect(desired, bounds);
    FloatRect {
        x: legal.x + resist(desired.x - legal.x),
        y: legal.y + resist(desired.y - legal.y),
        ..legal
    }
}

const MAX_INVERTIBLE: f64 = FLOAT_RESISTANCE * 0.99;

fn unresist(displacement: f64) -> f64 {
    let shown = displacement.abs().min(MAX_INVERTIBLE);
    displacement.signum() * FLOAT_RESISTANCE * shown / (FLOAT_RESISTANCE - shown)
}

/// The start rectangle so zero travel draws `drawn` (inverse of `resisted_rect`).
pub fn unresisted_rect(drawn: &FloatRect, bounds: &FloatBounds) -> FloatRect {
    let legal = legal_float_rect(drawn, bounds);
    FloatRect {
        x: legal.x + unresist(drawn.x - legal.x),
        y: legal.y + unresist(drawn.y - legal.y),
        ..legal
    }
}

/// A resized rectangle whose bottom-right corner stays inside the bounds.
pub fn bounded_resize(rect: &FloatRect, bounds: &FloatBounds, min: &Size) -> FloatRect {
    FloatRect {
        width: min.width.max(rect.width.min(bounds.width - rect.x)),
        height: min.height.max(rect.height.min(bounds.height - rect.y)),
        ..*rect
    }
}

/// Where a panel should appear when dropped outside the docked area.
pub fn float_rect_at(x: f64, y: f64, size: &Size) -> FloatRect {
    FloatRect {
        x: (x - GRAB_OFFSET.0).max(0.0),
        y: (y - GRAB_OFFSET.1).max(0.0),
        width: size.width,
        height: size.height,
    }
}

/// How far the new panel's origin sits above and left of the drop point.
const GRAB_OFFSET: (f64, f64) = (60.0, 14.0);

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn contains_point_includes_edges() {
        let r = rect(10.0, 10.0, 100.0, 50.0);
        assert!(contains_point(&r, 10.0, 10.0));
        assert!(contains_point(&r, 110.0, 60.0));
        assert!(!contains_point(&r, 111.0, 30.0));
        assert!(!contains_point(&r, 30.0, 61.0));
    }

    #[test]
    fn zone_in_rect_and_insertion_index() {
        let r = rect(0.0, 0.0, 200.0, 100.0);
        assert_eq!(
            zone_in_rect(&r, 10.0, 50.0),
            crate::dockkit::types::DockZone::Left
        );
        assert_eq!(
            zone_in_rect(&r, 100.0, 50.0),
            crate::dockkit::types::DockZone::Center
        );
        assert_eq!(
            zone_in_rect(&rect(0.0, 0.0, 0.0, 0.0), 0.0, 0.0),
            crate::dockkit::types::DockZone::Center
        );
        let tabs = [rect(0.0, 0.0, 80.0, 24.0), rect(84.0, 0.0, 80.0, 24.0)];
        assert_eq!(insertion_index(&tabs, 10.0), 0);
        assert_eq!(insertion_index(&tabs, 50.0), 1);
        assert_eq!(insertion_index(&tabs, 200.0), 2);
    }

    #[test]
    fn halves_fit_unmeasured_fits_and_tight_blocks() {
        let unmeasured = PaneMeasure {
            pane: rect(0.0, 0.0, 0.0, 0.0),
            strip: rect(0.0, 0.0, 0.0, 0.0),
            chips_width: 0.0,
            fill_width: 0.0,
            split_control_width: None,
        };
        assert_eq!(
            halves_fit(&unmeasured, &SPLIT_MINIMUMS),
            HalvesFit {
                row: true,
                column: true
            }
        );
        let wide = PaneMeasure {
            pane: rect(0.0, 0.0, 600.0, 300.0),
            strip: rect(1.0, 1.0, 598.0, 28.0),
            chips_width: 200.0,
            fill_width: 350.0,
            split_control_width: None,
        };
        let fit = halves_fit(&wide, &SPLIT_MINIMUMS);
        assert!(fit.row && fit.column, "{fit:?}");
        let narrow = PaneMeasure {
            pane: rect(0.0, 0.0, 160.0, 300.0),
            strip: rect(1.0, 1.0, 158.0, 28.0),
            chips_width: 20.0,
            fill_width: 0.0,
            split_control_width: None,
        };
        assert!(!halves_fit(&narrow, &SPLIT_MINIMUMS).row);
    }

    #[test]
    fn divider_and_threshold() {
        assert_eq!(divider_sizes(&[0.5, 0.5], 0, 0.1), vec![0.6, 0.4]);
        assert_eq!(divider_sizes(&[0.5, 0.5], 5, 0.1), vec![0.5, 0.5]);
        assert!(passed_threshold(0.0, 0.0, 4.0, 0.0));
        assert!(!passed_threshold(0.0, 0.0, 3.0, 3.0));
    }

    #[test]
    fn float_rect_math() {
        let bounds = FloatBounds {
            top: 32.0,
            width: 800.0,
            height: 600.0,
        };
        let inside = FloatRect {
            x: 100.0,
            y: 100.0,
            width: 300.0,
            height: 200.0,
        };
        assert_eq!(legal_float_rect(&inside, &bounds), inside);
        let outside = FloatRect {
            x: -50.0,
            y: 10.0,
            width: 300.0,
            height: 200.0,
        };
        let legal = legal_float_rect(&outside, &bounds);
        assert_eq!(legal.x, 0.0);
        assert_eq!(legal.y, 32.0);
        let resisted = resisted_rect(&outside, &bounds);
        assert!(
            resisted.x < 0.0 && resisted.x > -FLOAT_RESISTANCE,
            "{resisted:?}"
        );
        // unresisted inverts resisted for drawn rects within reach
        let drawn = resisted_rect(
            &FloatRect {
                x: 900.0,
                y: 100.0,
                width: 300.0,
                height: 200.0,
            },
            &bounds,
        );
        let back = unresisted_rect(&drawn, &bounds);
        let redrawn = resisted_rect(&back, &bounds);
        assert!(
            (redrawn.x - drawn.x).abs() < 1e-6,
            "{redrawn:?} vs {drawn:?}"
        );
        let moved = moved_rect(&inside, 5.0, -5.0);
        assert_eq!(
            moved,
            FloatRect {
                x: 105.0,
                y: 95.0,
                width: 300.0,
                height: 200.0
            }
        );
        let resized = resized_rect(
            &inside,
            50.0,
            -500.0,
            &Size {
                width: 220.0,
                height: 140.0,
            },
        );
        assert_eq!(resized.width, 350.0);
        assert_eq!(resized.height, 140.0);
        let bounded = bounded_resize(
            &FloatRect {
                x: 700.0,
                y: 500.0,
                width: 400.0,
                height: 400.0,
            },
            &bounds,
            &Size {
                width: 220.0,
                height: 140.0,
            },
        );
        assert_eq!(bounded.width, 220.0f64.max(100.0f64.min(400.0f64)));
        assert_eq!(bounded.height, 140.0);
        let at = float_rect_at(
            100.0,
            100.0,
            &Size {
                width: 300.0,
                height: 200.0,
            },
        );
        assert_eq!(
            at,
            FloatRect {
                x: 40.0,
                y: 86.0,
                width: 300.0,
                height: 200.0
            }
        );
    }
}
