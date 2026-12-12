//! Interaction limits and dock geometry (port of `engine/constraints.ts`).

use crate::dockkit::tree::{LayoutResult, dock_pane_ids};
use crate::dockkit::types::{DockZone, LayoutState, SplitAxis, SplitDirection};

/// V1 caps the docked grid at four panes; floating panes do not count.
pub const MAX_DOCK_PANES: usize = 4;

/// Smallest fraction a divider drag may leave a pane, as a share of its split.
pub const MIN_PANE_FRACTION: f64 = 0.12;

/// Size a tab takes when it first floats, in CSS pixels.
pub const FLOAT_DEFAULT_SIZE: (f64, f64) = (380.0, 300.0);

/// Smallest size a floating panel may be resized to, in CSS pixels.
pub const FLOAT_MIN_SIZE: (f64, f64) = (220.0, 140.0);

/// Fraction of a pane's width or height that counts as its dock edge.
pub const DOCK_EDGE_FRACTION: f64 = 0.25;

/// Number of docked panes.
pub fn dock_pane_count(state: &LayoutState) -> LayoutResult<usize> {
    Ok(dock_pane_ids(state)?.len())
}

/// Whether another docked pane is allowed.
pub fn can_split(state: &LayoutState) -> bool {
    match dock_pane_ids(state) {
        Ok(ids) => ids.len() < MAX_DOCK_PANES,
        Err(_) => false,
    }
}

/// The five dock regions a tab can be dropped on.
pub const DOCK_ZONES: [DockZone; 5] = [
    DockZone::Center,
    DockZone::Top,
    DockZone::Right,
    DockZone::Bottom,
    DockZone::Left,
];

/// Which dock region a pointer sits in, `x`/`y` as fractions of pane size.
pub fn zone_at(x: f64, y: f64) -> DockZone {
    zone_at_edge(x, y, DOCK_EDGE_FRACTION)
}

pub fn zone_at_edge(x: f64, y: f64, edge: f64) -> DockZone {
    let mut zone = DockZone::Left;
    let mut distance = x;
    if 1.0 - x < distance {
        zone = DockZone::Right;
        distance = 1.0 - x;
    }
    if y < distance {
        zone = DockZone::Top;
        distance = y;
    }
    if 1.0 - y < distance {
        zone = DockZone::Bottom;
        distance = 1.0 - y;
    }
    if distance < edge {
        zone
    } else {
        DockZone::Center
    }
}

/// How a dock region splits the pane it targets; `None` for `'center'`.
pub fn zone_split(zone: DockZone) -> Option<(SplitAxis, SplitDirection)> {
    match zone {
        DockZone::Center => None,
        DockZone::Left => Some((SplitAxis::Row, SplitDirection::Before)),
        DockZone::Right => Some((SplitAxis::Row, SplitDirection::After)),
        DockZone::Top => Some((SplitAxis::Column, SplitDirection::Before)),
        DockZone::Bottom => Some((SplitAxis::Column, SplitDirection::After)),
    }
}

/// Clamp divider sizes so no pane falls under `MIN_PANE_FRACTION`.
pub fn clamp_sizes(sizes: &[f64], minimum: f64) -> Vec<f64> {
    if sizes.is_empty() {
        return Vec::new();
    }
    let floor = minimum.min(1.0 / sizes.len() as f64);
    let positive: Vec<f64> = sizes
        .iter()
        .map(|size| if *size > 0.0 { *size } else { 0.0 })
        .collect();
    let total: f64 = positive.iter().sum();
    let mut shares: Vec<f64> = if total > 0.0 {
        positive.iter().map(|size| size / total).collect()
    } else {
        vec![1.0 / sizes.len() as f64; sizes.len()]
    };
    let mut pinned = vec![false; sizes.len()];
    loop {
        let under: Vec<usize> = shares
            .iter()
            .enumerate()
            .filter(|(index, share)| !pinned[*index] && **share < floor)
            .map(|(index, _)| index)
            .collect();
        if under.is_empty() {
            return shares;
        }
        for index in under {
            pinned[index] = true;
        }
        let pinned_count = pinned.iter().filter(|entry| **entry).count() as f64;
        let remainder = 1.0 - pinned_count * floor;
        let free_total: f64 = shares
            .iter()
            .enumerate()
            .filter(|(index, _)| !pinned[*index])
            .map(|(_, share)| *share)
            .sum();
        shares = shares
            .iter()
            .enumerate()
            .map(|(index, share)| {
                if pinned[index] {
                    floor
                } else {
                    (share / free_total) * remainder
                }
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockkit::types::DockZone;

    #[test]
    fn zone_at_picks_closest_edge_inside_band() {
        assert_eq!(zone_at(0.05, 0.5), DockZone::Left);
        assert_eq!(zone_at(0.95, 0.5), DockZone::Right);
        assert_eq!(zone_at(0.5, 0.05), DockZone::Top);
        assert_eq!(zone_at(0.5, 0.95), DockZone::Bottom);
        assert_eq!(zone_at(0.5, 0.5), DockZone::Center);
        assert_eq!(zone_at(0.0, 0.0), DockZone::Left);
    }

    #[test]
    fn zone_split_maps_edges() {
        assert_eq!(zone_split(DockZone::Center), None);
        assert_eq!(
            zone_split(DockZone::Left),
            Some((
                crate::dockkit::types::SplitAxis::Row,
                crate::dockkit::types::SplitDirection::Before
            ))
        );
        assert_eq!(
            zone_split(DockZone::Right),
            Some((
                crate::dockkit::types::SplitAxis::Row,
                crate::dockkit::types::SplitDirection::After
            ))
        );
        assert_eq!(
            zone_split(DockZone::Top),
            Some((
                crate::dockkit::types::SplitAxis::Column,
                crate::dockkit::types::SplitDirection::Before
            ))
        );
        assert_eq!(
            zone_split(DockZone::Bottom),
            Some((
                crate::dockkit::types::SplitAxis::Column,
                crate::dockkit::types::SplitDirection::After
            ))
        );
    }

    #[test]
    fn clamp_sizes_holds_floor_and_sum() {
        assert!(clamp_sizes(&[], MIN_PANE_FRACTION).is_empty());
        let equal = clamp_sizes(&[1.0, 1.0], MIN_PANE_FRACTION);
        assert_eq!(equal, vec![0.5, 0.5]);
        let clamped = clamp_sizes(&[0.01, 0.99], MIN_PANE_FRACTION);
        assert!((clamped[0] - MIN_PANE_FRACTION).abs() < 1e-9, "{clamped:?}");
        assert!((clamped.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        let zeros = clamp_sizes(&[0.0, 0.0], MIN_PANE_FRACTION);
        assert_eq!(zeros, vec![0.5, 0.5]);
        let three = clamp_sizes(&[0.9, 0.05, 0.05], MIN_PANE_FRACTION);
        assert!(
            three.iter().all(|s| *s >= MIN_PANE_FRACTION - 1e-9),
            "{three:?}"
        );
        assert!((three.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }
}
