//! Controls that the settings and the welcome window have in common.

use crate::constants::theme_palette::{RgbaColor, ThemeColors};
use crate::domain::geometry::LogicalRect;
use crate::rendering::direct2d_canvas::{Direct2dCanvas, TextAlignment};

/// Wide enough for three segments.
pub const CONTROL_WIDTH_DIP: f32 = 230.0;
pub const CONTROL_HEIGHT_DIP: f32 = 30.0;
pub const CONTROL_CORNER_RADIUS_DIP: f32 = 6.0;
/// Space between the box and the choices inside it.
const CHOICE_INSET_DIP: f32 = 3.0;
const SEGMENT_CORNER_RADIUS_DIP: f32 = 4.0;
const BORDER_WIDTH_DIP: f32 = 1.0;

/// The place of a control whose row ends at `right_dip`.
pub fn control_bounds(row: LogicalRect, right_dip: f32) -> LogicalRect {
    LogicalRect::new(
        right_dip - CONTROL_WIDTH_DIP,
        row.y + (row.height - CONTROL_HEIGHT_DIP) * 0.5,
        CONTROL_WIDTH_DIP,
        CONTROL_HEIGHT_DIP,
    )
}

/// The area of a box that its choices share.
pub fn choice_area(control: LogicalRect) -> LogicalRect {
    LogicalRect::new(
        control.x + CHOICE_INSET_DIP,
        control.y + CHOICE_INSET_DIP,
        control.width - 2.0 * CHOICE_INSET_DIP,
        control.height - 2.0 * CHOICE_INSET_DIP,
    )
}

/// Divides `area` into `COUNT` equally wide places.
pub fn split_evenly<const COUNT: usize>(area: LogicalRect) -> [LogicalRect; COUNT] {
    let width = area.width / COUNT as f32;
    std::array::from_fn(|index| {
        LogicalRect::new(area.x + width * index as f32, area.y, width, area.height)
    })
}

pub fn draw_control_box(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    let fill = |color: RgbaColor| {
        canvas.fill_rounded_rectangle(bounds, CONTROL_CORNER_RADIUS_DIP, color);
    };
    fill(colors.card_background);
    if is_hovered {
        fill(colors.hover_background);
    }
    canvas.stroke_rounded_rectangle(
        bounds,
        CONTROL_CORNER_RADIUS_DIP,
        BORDER_WIDTH_DIP,
        colors.border,
    );
}

/// One of several choices next to each other.
pub fn draw_segment(
    canvas: &Direct2dCanvas<'_>,
    bounds: LogicalRect,
    text: &str,
    font_size_dip: f32,
    is_selected: bool,
    is_hovered: bool,
    colors: &ThemeColors,
) {
    let (background, text_color) = if is_selected {
        (Some(colors.accent), colors.text_on_accent)
    } else {
        (is_hovered.then_some(colors.hover_background), colors.primary_text)
    };
    if let Some(background) = background {
        canvas.fill_rounded_rectangle(bounds, SEGMENT_CORNER_RADIUS_DIP, background);
    }
    canvas.draw_text(text, bounds, font_size_dip, false, text_color, TextAlignment::Center);
}
