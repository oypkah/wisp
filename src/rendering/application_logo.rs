//! The icon of Wisp, drawn at any size: a selected letter with the text cursor
//! behind it.

use crate::constants::theme_palette::{ACCENT_YELLOW, LOGO_BACKGROUND, LOGO_CURSOR};
use crate::domain::geometry::LogicalRect;
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};

const LETTER: &str = "W";
/// All of these are shares of the size of the icon.
const CORNER_RADIUS: f32 = 0.23;
const SELECTION: LogicalRect = LogicalRect::new(0.11, 0.22, 0.62, 0.56);
const SELECTION_CORNER_RADIUS: f32 = 0.09;
const LETTER_FONT_SIZE: f32 = 0.5;
const CURSOR: LogicalRect = LogicalRect::new(0.8, 0.17, 0.07, 0.66);

/// `bounds` has to be a square.
pub fn draw_application_logo(canvas: &Direct2dCanvas<'_>, bounds: LogicalRect) {
    let size = bounds.width;
    let place = |part: LogicalRect| {
        LogicalRect::new(
            bounds.x + size * part.x,
            bounds.y + size * part.y,
            size * part.width,
            size * part.height,
        )
    };
    canvas.fill_rounded_rectangle(bounds, size * CORNER_RADIUS, LOGO_BACKGROUND);
    let selection = place(SELECTION);
    canvas.fill_rounded_rectangle(selection, size * SELECTION_CORNER_RADIUS, ACCENT_YELLOW);
    canvas.draw_text(
        LETTER,
        selection,
        size * LETTER_FONT_SIZE,
        true,
        LOGO_BACKGROUND,
        TextAlignment::Center,
    );
    let cursor = place(CURSOR);
    canvas.fill_rounded_rectangle(cursor, cursor.width * 0.5, LOGO_CURSOR);
}
