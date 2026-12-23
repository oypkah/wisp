//! The scroll bar of the settings window and of long menus.

use crate::constants::theme_palette::ThemeColors;
use crate::domain::geometry::LogicalRect;
use crate::rendering::direct2d_canvas::Direct2dCanvas;

/// At the right edge of a window, where the scroll bar can be grabbed.
pub const SCROLL_STRIP_WIDTH_DIP: f32 = 16.0;
const THUMB_WIDTH_DIP: f32 = 4.0;
const MARGIN_DIP: f32 = 4.0;
const MINIMUM_THUMB_HEIGHT_DIP: f32 = 32.0;

/// Exists only while the content is taller than the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBar {
    visible_height_dip: f32,
    content_height_dip: f32,
}

impl ScrollBar {
    pub fn try_new(visible_height_dip: f32, content_height_dip: f32) -> Option<Self> {
        (content_height_dip > visible_height_dip).then_some(Self {
            visible_height_dip,
            content_height_dip,
        })
    }

    pub fn maximum_offset(self) -> f32 {
        self.content_height_dip - self.visible_height_dip
    }

    fn thumb_height(self) -> f32 {
        let track_height = self.visible_height_dip - 2.0 * MARGIN_DIP;
        (track_height * self.visible_height_dip / self.content_height_dip)
            .max(MINIMUM_THUMB_HEIGHT_DIP)
    }

    /// How far the thumb can move.
    fn thumb_range(self) -> f32 {
        self.visible_height_dip - 2.0 * MARGIN_DIP - self.thumb_height()
    }

    fn thumb_top(self, offset_dip: f32) -> f32 {
        MARGIN_DIP + self.thumb_range() * offset_dip / self.maximum_offset()
    }

    /// Where a pointer holds the thumb. Next to it, a press brings its middle there.
    pub fn distance_from_thumb_top(self, offset_dip: f32, pointer_y_dip: f32) -> f32 {
        let distance = pointer_y_dip - self.thumb_top(offset_dip);
        let is_on_thumb = (0.0..self.thumb_height()).contains(&distance);
        if is_on_thumb { distance } else { self.thumb_height() * 0.5 }
    }

    pub fn draw(
        self,
        canvas: &Direct2dCanvas<'_>,
        offset_dip: f32,
        window_width_dip: f32,
        colors: &ThemeColors,
    ) {
        let thumb = LogicalRect::new(
            window_width_dip - (SCROLL_STRIP_WIDTH_DIP + THUMB_WIDTH_DIP) * 0.5,
            self.thumb_top(offset_dip),
            THUMB_WIDTH_DIP,
            self.thumb_height(),
        );
        canvas.fill_rounded_rectangle(thumb, THUMB_WIDTH_DIP * 0.5, colors.toggle_off);
    }

    /// The opposite of `thumb_top`. The result can lie beyond both ends.
    pub fn offset_for_thumb_top(self, thumb_top_dip: f32) -> f32 {
        (thumb_top_dip - MARGIN_DIP) / self.thumb_range() * self.maximum_offset()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_that_fits_needs_no_scroll_bar() {
        assert_eq!(ScrollBar::try_new(600.0, 600.0), None);
    }

    #[test]
    fn the_thumb_moves_from_one_end_to_the_other() {
        for content_height in [601.0, 1200.0, 60_000.0] {
            let bar = ScrollBar::try_new(600.0, content_height).expect("a scroll bar");
            assert_eq!(bar.thumb_top(0.0), MARGIN_DIP);
            let bottom = bar.thumb_top(bar.maximum_offset()) + bar.thumb_height();
            assert!((bottom - (600.0 - MARGIN_DIP)).abs() < 0.01);

            let middle = bar.maximum_offset() * 0.5;
            assert!((bar.offset_for_thumb_top(bar.thumb_top(middle)) - middle).abs() < 0.1);
        }
    }
}
