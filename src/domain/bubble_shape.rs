//! Outline of the floating bubbles: a rounded body with an optional arrow that
//! points at the selected text. The body always starts at `y = 0`; an arrow on
//! the top edge reaches into negative coordinates.

use crate::constants::layout_metrics::{PILL_ARROW_HALF_WIDTH_DIP, PILL_ARROW_HEIGHT_DIP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowEdge {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleArrow {
    pub edge: ArrowEdge,
    pub tip_x_dip: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleShape {
    pub width_dip: f32,
    pub body_height_dip: f32,
    pub corner_radius_dip: f32,
    pub arrow: Option<BubbleArrow>,
}

impl BubbleShape {
    /// Keeps the arrow on the straight part of the edge, clear of the corners.
    pub fn with_arrow(mut self, edge: ArrowEdge, desired_tip_x_dip: f32) -> Self {
        let clearance = self.corner_radius_dip + PILL_ARROW_HALF_WIDTH_DIP;
        let rightmost = (self.width_dip - clearance).max(clearance);
        self.arrow = Some(BubbleArrow {
            edge,
            tip_x_dip: desired_tip_x_dip.clamp(clearance, rightmost),
        });
        self
    }

    pub fn total_height_dip(&self) -> f32 {
        match self.arrow {
            Some(_) => self.body_height_dip + PILL_ARROW_HEIGHT_DIP,
            None => self.body_height_dip,
        }
    }

    /// Distance from the window's top edge to the body.
    pub fn body_top_dip(&self) -> f32 {
        match self.arrow {
            Some(BubbleArrow { edge: ArrowEdge::Top, .. }) => PILL_ARROW_HEIGHT_DIP,
            _ => 0.0,
        }
    }

    /// The point the bubble grows out of when it appears, relative to the window.
    pub fn animation_origin_dip(&self) -> (f32, f32) {
        match self.arrow {
            Some(BubbleArrow { edge: ArrowEdge::Top, tip_x_dip }) => (tip_x_dip, 0.0),
            Some(BubbleArrow { edge: ArrowEdge::Bottom, tip_x_dip }) => {
                (tip_x_dip, self.total_height_dip())
            }
            None => (self.width_dip * 0.5, self.body_height_dip * 0.5),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUBBLE: BubbleShape = BubbleShape {
        width_dip: 200.0,
        body_height_dip: 38.0,
        corner_radius_dip: 12.0,
        arrow: None,
    };

    #[test]
    fn arrow_stays_clear_of_the_rounded_corners() {
        let tip_x = |desired| {
            BUBBLE
                .with_arrow(ArrowEdge::Bottom, desired)
                .arrow
                .map(|arrow| arrow.tip_x_dip)
        };
        assert_eq!(tip_x(-50.0), Some(20.0));
        assert_eq!(tip_x(90.0), Some(90.0));
        assert_eq!(tip_x(500.0), Some(180.0));
    }

    #[test]
    fn only_a_top_arrow_pushes_the_body_down() {
        assert_eq!(BUBBLE.with_arrow(ArrowEdge::Top, 90.0).body_top_dip(), 7.0);
        assert_eq!(BUBBLE.with_arrow(ArrowEdge::Bottom, 90.0).body_top_dip(), 0.0);
        assert_eq!(BUBBLE.with_arrow(ArrowEdge::Bottom, 90.0).total_height_dip(), 45.0);
        assert_eq!(BUBBLE.total_height_dip(), 38.0);
    }
}