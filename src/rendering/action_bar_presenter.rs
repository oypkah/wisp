//! Layout calculation, hit-testing, and Direct2D rendering for the action bar.

use crate::actions::action_registry::EvaluatedActionItem;
use crate::constants::layout_metrics::{
    ACTION_ICON_LABEL_GAP_DIP, ACTION_ICON_ONLY_WIDTH_DIP, ACTION_ITEM_CORNER_RADIUS_DIP,
    ACTION_ITEM_GAP_DIP, ACTION_LABELED_HORIZONTAL_PADDING_DIP, COLOR_SWATCH_CORNER_RADIUS_DIP,
    COLOR_SWATCH_SIZE_DIP, OVERLAY_CANVAS_MAX_WIDTH_DIP, PILL_HEIGHT_DIP,
    PILL_HORIZONTAL_PADDING_DIP, PILL_VERTICAL_PADDING_DIP, SEPARATOR_VERTICAL_MARGIN_DIP,
    SEPARATOR_WIDTH_DIP,
};
use crate::constants::theme_palette::{
    ACTION_ICON_FONT_SIZE_DIP, ACTION_LABEL_FONT_SIZE_DIP, ThemeColors,
};
use crate::domain::bubble_shape::BubbleShape;
use crate::domain::geometry::{LogicalPoint, LogicalRect};
use crate::rendering::direct2d_canvas::{
    Direct2dCanvas, TextAlignment, measure_single_line_text_width_dip,
};
use crate::rendering::graphics_device::DrawingFactories;

#[derive(Clone, Debug)]
pub struct ActionButtonSlot {
    pub slot_index: usize,
    pub bounds_dip: LogicalRect,
    pub measured_label_width_dip: f32,
    pub separator_x_dip: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct ActionBarLayout {
    pub pill_width_dip: f32,
    pub pill_height_dip: f32,
    pub slots: Vec<ActionButtonSlot>,
}

impl ActionBarLayout {
    pub fn find_slot_at_point(&self, point_dip: LogicalPoint) -> Option<usize> {
        self.slots
            .iter()
            .find(|slot| slot.bounds_dip.contains(point_dip))
            .map(|slot| slot.slot_index)
    }
}

pub struct ActionBarPresenter;

impl ActionBarPresenter {
    /// Leaves out buttons that do not fit, but never the last one, which opens
    /// the settings to change that.
    pub fn compute_layout(
        factories: &DrawingFactories,
        evaluated_actions: &mut Vec<EvaluatedActionItem>,
    ) -> ActionBarLayout {
        loop {
            let layout = Self::place_buttons(factories, evaluated_actions);
            let Some(next_to_last) = evaluated_actions.len().checked_sub(2) else {
                return layout;
            };
            if layout.pill_width_dip <= OVERLAY_CANVAS_MAX_WIDTH_DIP {
                return layout;
            }
            evaluated_actions.remove(next_to_last);
            if let Some(index) = next_to_last.checked_sub(1) {
                evaluated_actions[index].descriptor.show_trailing_separator = true;
            }
        }
    }

    fn place_buttons(
        factories: &DrawingFactories,
        evaluated_actions: &[EvaluatedActionItem],
    ) -> ActionBarLayout {
        let button_height_dip = PILL_HEIGHT_DIP - (2.0 * PILL_VERTICAL_PADDING_DIP);
        let mut cursor_x_dip = PILL_HORIZONTAL_PADDING_DIP;
        let mut slots = Vec::with_capacity(evaluated_actions.len());

        for (slot_index, item) in evaluated_actions.iter().enumerate() {
            let descriptor = &item.descriptor;
            let measured_label_width = [&descriptor.display_label, &descriptor.width_sample]
                .into_iter()
                .flatten()
                .map(|label| {
                    measure_single_line_text_width_dip(
                        factories,
                        label,
                        ACTION_LABEL_FONT_SIZE_DIP,
                        descriptor.use_accent_color,
                    )
                })
                .fold(0.0, f32::max);

            let button_width_dip = if descriptor.display_label.is_some() {
                let leading_visual_width = if descriptor.color_swatch.is_some() {
                    COLOR_SWATCH_SIZE_DIP + ACTION_ICON_LABEL_GAP_DIP
                } else if descriptor.icon_glyph.is_some() {
                    ACTION_ICON_FONT_SIZE_DIP + ACTION_ICON_LABEL_GAP_DIP
                } else {
                    0.0
                };
                (2.0 * ACTION_LABELED_HORIZONTAL_PADDING_DIP)
                    + leading_visual_width
                    + measured_label_width
            } else {
                ACTION_ICON_ONLY_WIDTH_DIP
            };

            let bounds_dip = LogicalRect::new(
                cursor_x_dip,
                PILL_VERTICAL_PADDING_DIP,
                button_width_dip,
                button_height_dip,
            );
            cursor_x_dip += button_width_dip;

            let is_last_item = slot_index + 1 == evaluated_actions.len();
            let separator_x_dip = if descriptor.show_trailing_separator && !is_last_item {
                let separator_center =
                    cursor_x_dip + ACTION_ITEM_GAP_DIP + (SEPARATOR_WIDTH_DIP * 0.5);
                cursor_x_dip += (2.0 * ACTION_ITEM_GAP_DIP) + SEPARATOR_WIDTH_DIP;
                Some(separator_center)
            } else if !is_last_item {
                cursor_x_dip += ACTION_ITEM_GAP_DIP;
                None
            } else {
                None
            };

            slots.push(ActionButtonSlot {
                slot_index,
                bounds_dip,
                measured_label_width_dip: measured_label_width,
                separator_x_dip,
            });
        }

        let total_width_dip = (cursor_x_dip + PILL_HORIZONTAL_PADDING_DIP).max(ACTION_ICON_ONLY_WIDTH_DIP);
        ActionBarLayout {
            pill_width_dip: total_width_dip,
            pill_height_dip: PILL_HEIGHT_DIP,
            slots,
        }
    }

    pub fn render(
        canvas: &Direct2dCanvas<'_>,
        shape: &BubbleShape,
        layout: &ActionBarLayout,
        evaluated_actions: &[EvaluatedActionItem],
        hovered_slot_index: Option<usize>,
        colors: &ThemeColors,
    ) {
        canvas.stroke_bubble(shape, colors.border);

        for slot in &layout.slots {
            let Some(action_item) = evaluated_actions.get(slot.slot_index) else {
                continue;
            };
            let descriptor = &action_item.descriptor;

            if hovered_slot_index == Some(slot.slot_index) {
                canvas.fill_rounded_rectangle(
                    slot.bounds_dip,
                    ACTION_ITEM_CORNER_RADIUS_DIP,
                    colors.hover_background,
                );
            }

            let foreground_color = if descriptor.use_accent_color {
                colors.accent
            } else {
                colors.primary_text
            };

            match (&descriptor.display_label, descriptor.color_swatch, descriptor.icon_glyph) {
                (None, _, Some(glyph)) => {
                    canvas.draw_centered_icon(
                        glyph,
                        slot.bounds_dip,
                        ACTION_ICON_FONT_SIZE_DIP,
                        foreground_color,
                    );
                }
                (Some(label), Some(swatch_color), _) => {
                    let swatch_rect = LogicalRect::new(
                        slot.bounds_dip.x + ACTION_LABELED_HORIZONTAL_PADDING_DIP,
                        slot.bounds_dip.y
                            + (slot.bounds_dip.height - COLOR_SWATCH_SIZE_DIP) * 0.5,
                        COLOR_SWATCH_SIZE_DIP,
                        COLOR_SWATCH_SIZE_DIP,
                    );
                    canvas.fill_rounded_rectangle(
                        swatch_rect,
                        COLOR_SWATCH_CORNER_RADIUS_DIP,
                        swatch_color,
                    );
                    canvas.stroke_rounded_rectangle(
                        swatch_rect,
                        COLOR_SWATCH_CORNER_RADIUS_DIP,
                        1.0,
                        colors.swatch_border,
                    );

                    let label_x = swatch_rect.right() + ACTION_ICON_LABEL_GAP_DIP;
                    let label_rect = LogicalRect::new(
                        label_x,
                        slot.bounds_dip.y,
                        slot.measured_label_width_dip + 2.0,
                        slot.bounds_dip.height,
                    );
                    canvas.draw_text(
                        label,
                        label_rect,
                        ACTION_LABEL_FONT_SIZE_DIP,
                        false,
                        colors.primary_text,
                        TextAlignment::Center,
                    );
                }
                (Some(label), None, Some(glyph)) => {
                    let icon_rect = LogicalRect::new(
                        slot.bounds_dip.x + ACTION_LABELED_HORIZONTAL_PADDING_DIP,
                        slot.bounds_dip.y,
                        ACTION_ICON_FONT_SIZE_DIP,
                        slot.bounds_dip.height,
                    );
                    canvas.draw_centered_icon(
                        glyph,
                        icon_rect,
                        ACTION_ICON_FONT_SIZE_DIP,
                        foreground_color,
                    );

                    let label_x = icon_rect.right() + ACTION_ICON_LABEL_GAP_DIP;
                    let label_rect = LogicalRect::new(
                        label_x,
                        slot.bounds_dip.y,
                        slot.measured_label_width_dip + 2.0,
                        slot.bounds_dip.height,
                    );
                    canvas.draw_text(
                        label,
                        label_rect,
                        ACTION_LABEL_FONT_SIZE_DIP,
                        descriptor.use_accent_color,
                        foreground_color,
                        TextAlignment::Center,
                    );
                }
                (Some(label), None, None) => {
                    canvas.draw_text(
                        label,
                        slot.bounds_dip,
                        ACTION_LABEL_FONT_SIZE_DIP,
                        descriptor.use_accent_color,
                        foreground_color,
                        TextAlignment::Center,
                    );
                }
                (None, _, None) => {}
            }

            if let Some(separator_x) = slot.separator_x_dip {
                canvas.draw_vertical_line(
                    separator_x,
                    SEPARATOR_VERTICAL_MARGIN_DIP,
                    layout.pill_height_dip - SEPARATOR_VERTICAL_MARGIN_DIP,
                    SEPARATOR_WIDTH_DIP,
                    colors.separator,
                );
            }
        }
    }
}
