//! Strongly-typed logical (DIP) and physical (pixel) geometry primitives.
//!
//! Keeping physical pixels and device-independent pixels in distinct types
//! prevents DPI scaling bugs on multi-monitor setups at compile time.

use crate::constants::layout_metrics::STANDARD_WINDOWS_DPI;
use crate::domain::bubble_shape::ArrowEdge;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DpiScale(f32);

impl DpiScale {
    pub fn from_dpi(dpi_value: u32) -> Self {
        let factor = if dpi_value == 0 {
            1.0
        } else {
            (dpi_value as f32) / STANDARD_WINDOWS_DPI
        };
        Self(factor.max(0.5))
    }

    pub const fn identity() -> Self {
        Self(1.0)
    }

    pub const fn factor(self) -> f32 {
        self.0
    }

    pub fn logical_to_physical_length(self, logical_dip: f32) -> i32 {
        (logical_dip * self.0).round() as i32
    }

    pub fn physical_to_logical_length(self, physical_px: i32) -> f32 {
        (physical_px as f32) / self.0
    }
}

impl Default for DpiScale {
    fn default() -> Self {
        Self::identity()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogicalPoint {
    pub x: f32,
    pub y: f32,
}

impl LogicalPoint {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LogicalRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LogicalRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn contains(self, point: LogicalPoint) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysicalPoint {
    pub x: i32,
    pub y: i32,
}

impl PhysicalPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn max_axis_distance_to(self, other: PhysicalPoint) -> i32 {
        (self.x - other.x).abs().max((self.y - other.y).abs())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysicalRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PhysicalRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    /// The corners may be given in any order.
    pub fn from_corners(first: PhysicalPoint, second: PhysicalPoint) -> Self {
        Self::new(
            first.x.min(second.x),
            first.y.min(second.y),
            first.x.max(second.x),
            first.y.max(second.y),
        )
    }

    pub const fn expanded(self, distance: i32) -> Self {
        Self::new(
            self.left - distance,
            self.top - distance,
            self.right + distance,
            self.bottom + distance,
        )
    }

    /// The smallest rectangle around both.
    pub fn union(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// Has no width or height when the rectangles do not overlap.
    pub fn intersection(self, other: Self) -> Self {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        Self::new(
            left,
            top,
            self.right.min(other.right).max(left),
            self.bottom.min(other.bottom).max(top),
        )
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn contains(self, point: PhysicalPoint) -> bool {
        point.x >= self.left
            && point.x < self.right
            && point.y >= self.top
            && point.y < self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PopupPlacementRequest {
    pub anchor_point: PhysicalPoint,
    pub popup_width_px: i32,
    pub popup_height_px: i32,
    pub anchor_gap_px: i32,
    pub edge_margin_px: i32,
    /// Space a tooltip needs on the side facing away from the anchor.
    pub tooltip_reserve_px: i32,
    pub monitor_work_area: PhysicalRect,
}

/// Places a menu below its control, or above it when only that side has room. The
/// menu never leaves the work area.
pub fn place_menu(
    anchor: PhysicalRect,
    (width, height): (i32, i32),
    gap: i32,
    work_area: PhysicalRect,
) -> PhysicalPoint {
    let below = anchor.bottom + gap;
    let above = anchor.top - gap - height;
    let top = if below + height > work_area.bottom && above >= work_area.top { above } else { below };
    PhysicalPoint::new(
        anchor.left.min(work_area.right - width).max(work_area.left),
        top.min(work_area.bottom - height).max(work_area.top),
    )
}

/// Centers a popup over the anchor, above it when the popup and its tooltip
/// both fit there and below it otherwise. The returned edge is the one facing
/// the anchor, where the arrow belongs.
pub fn place_popup(request: &PopupPlacementRequest) -> (PhysicalRect, ArrowEdge) {
    let work_area = request.monitor_work_area;
    let left = clamp_horizontally(
        request.anchor_point.x - request.popup_width_px / 2,
        request.popup_width_px,
        request.edge_margin_px,
        work_area,
    );

    let min_top = work_area.top + request.edge_margin_px;
    let max_top =
        (work_area.bottom - request.edge_margin_px - request.popup_height_px).max(min_top);
    let top_above = request.anchor_point.y - request.anchor_gap_px - request.popup_height_px;

    let (top, arrow_edge) = if top_above - request.tooltip_reserve_px >= min_top {
        (top_above.min(max_top), ArrowEdge::Bottom)
    } else {
        let top_below = request.anchor_point.y + request.anchor_gap_px;
        (top_below.clamp(min_top, max_top), ArrowEdge::Top)
    };

    let bounds = PhysicalRect::new(
        left,
        top,
        left + request.popup_width_px,
        top + request.popup_height_px,
    );
    (bounds, arrow_edge)
}

/// Centers a tooltip on `center_x_px`, on the side of the popup without the arrow.
pub fn place_tooltip(
    popup_bounds: PhysicalRect,
    arrow_edge: ArrowEdge,
    center_x_px: i32,
    tooltip_size_px: (i32, i32),
    gap_px: i32,
    monitor_work_area: PhysicalRect,
) -> PhysicalRect {
    let (width, height) = tooltip_size_px;
    let left = clamp_horizontally(center_x_px - width / 2, width, 0, monitor_work_area);
    let top = match arrow_edge {
        ArrowEdge::Bottom => popup_bounds.top - gap_px - height,
        ArrowEdge::Top => popup_bounds.bottom + gap_px,
    };
    PhysicalRect::new(left, top, left + width, top + height)
}

fn clamp_horizontally(left: i32, width: i32, margin: i32, work_area: PhysicalRect) -> i32 {
    let min_left = work_area.left + margin;
    let max_left = (work_area.right - margin - width).max(min_left);
    left.clamp(min_left, max_left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_opens_where_it_has_room() {
        let work_area = PhysicalRect::new(0, 0, 1000, 800);
        let place = |left, top| {
            let anchor = PhysicalRect::new(left, top, left + 100, top + 30);
            place_menu(anchor, (200, 300), 4, work_area)
        };
        assert_eq!(place(50, 100), PhysicalPoint::new(50, 134));
        assert_eq!(place(50, 700), PhysicalPoint::new(50, 396));
        assert_eq!(place(950, 100), PhysicalPoint::new(800, 134));
        // The icon next to the clock is outside the work area.
        assert_eq!(place(50, 820), PhysicalPoint::new(50, 500));
    }

    #[test]
    fn dpi_scale_converts_between_logical_and_physical_units() {
        let scale = DpiScale::from_dpi(144); // 150% scaling
        assert_eq!(scale.factor(), 1.5);
        assert_eq!(scale.logical_to_physical_length(100.0), 150);
        assert_eq!(scale.physical_to_logical_length(150), 100.0);
    }

    #[test]
    fn regions_combine_in_any_drag_direction() {
        let region = PhysicalRect::from_corners(PhysicalPoint::new(50, 10), PhysicalPoint::new(20, 40));
        assert_eq!(region, PhysicalRect::new(20, 10, 50, 40));
        let screen = PhysicalRect::new(0, 0, 45, 100);
        assert_eq!(region.expanded(15).intersection(screen), PhysicalRect::new(5, 0, 45, 55));
        assert_eq!(region.union(screen), PhysicalRect::new(0, 0, 50, 100));
        let outside = region.intersection(PhysicalRect::new(60, 60, 70, 70));
        assert_eq!((outside.width(), outside.height()), (0, 0));
    }

    const WORK_AREA: PhysicalRect = PhysicalRect::new(0, 0, 1920, 1040);

    fn request_at(x: i32, y: i32) -> PopupPlacementRequest {
        PopupPlacementRequest {
            anchor_point: PhysicalPoint::new(x, y),
            popup_width_px: 200,
            popup_height_px: 45,
            anchor_gap_px: 12,
            edge_margin_px: 10,
            tooltip_reserve_px: 34,
            monitor_work_area: WORK_AREA,
        }
    }

    #[test]
    fn popup_sits_above_the_anchor_with_its_arrow_at_the_bottom() {
        let (bounds, arrow_edge) = place_popup(&request_at(960, 500));
        assert_eq!(bounds, PhysicalRect::new(860, 443, 1060, 488));
        assert_eq!(arrow_edge, ArrowEdge::Bottom);
    }

    #[test]
    fn popup_moves_below_when_its_tooltip_would_not_fit_above() {
        let (bounds, arrow_edge) = place_popup(&request_at(20, 90));
        assert_eq!((bounds.left, bounds.top), (10, 102));
        assert_eq!(arrow_edge, ArrowEdge::Top);
        assert_eq!(place_popup(&request_at(20, 101)).1, ArrowEdge::Bottom);
    }

    #[test]
    fn tooltip_appears_opposite_the_arrow_and_stays_on_screen() {
        let popup = PhysicalRect::new(860, 443, 1060, 488);
        let above = place_tooltip(popup, ArrowEdge::Bottom, 900, (80, 28), 6, WORK_AREA);
        assert_eq!(above, PhysicalRect::new(860, 409, 940, 437));
        let below = place_tooltip(popup, ArrowEdge::Top, 5, (80, 28), 6, WORK_AREA);
        assert_eq!((below.left, below.top), (0, 494));
    }
}