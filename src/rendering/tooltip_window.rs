//! Small click-through bubble naming the hovered button.

use windows::core::Result;

use crate::constants::layout_metrics::{
    TOOLTIP_CORNER_RADIUS_DIP, TOOLTIP_GAP_DIP, TOOLTIP_HEIGHT_DIP, TOOLTIP_HORIZONTAL_PADDING_DIP,
};
use crate::constants::theme_palette::{ThemeColors, TOOLTIP_FONT_SIZE_DIP};
use crate::constants::window_identifiers::TOOLTIP_WINDOW_CLASS_NAME;
use crate::domain::bubble_shape::{ArrowEdge, BubbleShape};
use crate::domain::geometry::{LogicalRect, PhysicalRect, place_tooltip};
use crate::platform::display_environment::MonitorDescriptor;
use crate::platform::overlay_window::OverlayWindow;
use crate::rendering::composition_glass_surface::CompositionGlassSurface;
use crate::rendering::direct2d_canvas::{
    Direct2dCanvas, TextAlignment, measure_single_line_text_width_dip,
};
use crate::rendering::graphics_device::GraphicsDevice;

/// The button a tooltip belongs to.
pub struct TooltipAnchor {
    pub popup_bounds: PhysicalRect,
    pub popup_arrow_edge: ArrowEdge,
    pub center_x_px: i32,
    pub monitor: MonitorDescriptor,
}

pub struct TooltipWindow {
    window: OverlayWindow,
    glass_surface: CompositionGlassSurface,
}

impl TooltipWindow {
    pub fn create(graphics: &GraphicsDevice) -> Result<Self> {
        let window = OverlayWindow::create(TOOLTIP_WINDOW_CLASS_NAME)?;
        let glass_surface = CompositionGlassSurface::attach_to_window(graphics, window.handle())?;
        Ok(Self {
            window,
            glass_surface,
        })
    }

    pub fn show(
        &self,
        graphics: &GraphicsDevice,
        text: &str,
        anchor: &TooltipAnchor,
        colors: &ThemeColors,
    ) -> Result<()> {
        let text_width =
            measure_single_line_text_width_dip(&graphics.factories, text, TOOLTIP_FONT_SIZE_DIP, false);
        let shape = BubbleShape {
            width_dip: text_width + 2.0 * TOOLTIP_HORIZONTAL_PADDING_DIP,
            body_height_dip: TOOLTIP_HEIGHT_DIP,
            corner_radius_dip: TOOLTIP_CORNER_RADIUS_DIP,
            arrow: None,
        };
        let scale = anchor.monitor.dpi_scale;
        let bounds = place_tooltip(
            anchor.popup_bounds,
            anchor.popup_arrow_edge,
            anchor.center_x_px,
            (
                scale.logical_to_physical_length(shape.width_dip),
                scale.logical_to_physical_length(shape.body_height_dip),
            ),
            scale.logical_to_physical_length(TOOLTIP_GAP_DIP),
            anchor.monitor.work_area,
        );

        self.glass_surface.apply_shape(&graphics.factories, &shape, scale)?;
        self.glass_surface.set_tint(colors.glass_tint)?;
        Direct2dCanvas::draw_onto_surface(
            self.glass_surface.drawing_surface(),
            &graphics.factories,
            scale,
            0.0,
            |canvas| {
                canvas.stroke_bubble(&shape, colors.border);
                canvas.draw_text(
                    text,
                    LogicalRect::new(0.0, 0.0, shape.width_dip, shape.body_height_dip),
                    TOOLTIP_FONT_SIZE_DIP,
                    false,
                    colors.primary_text,
                    TextAlignment::Center,
                );
            },
        )?;
        self.window.show_click_through(bounds, &shape, scale);
        Ok(())
    }

    pub fn hide(&self) {
        OverlayWindow::hide(self.window.handle());
    }
}