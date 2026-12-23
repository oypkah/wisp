//! High-DPI Direct2D + DirectWrite drawing canvas operating in logical DIPs.

use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::UI::Composition::CompositionDrawingSurface;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ROUNDED_RECT,
    ID2D1DeviceContext, ID2D1HwndRenderTarget, ID2D1RenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, IDWriteTextFormat,
};
use windows::Win32::System::WinRT::Composition::ICompositionDrawingSurfaceInterop;
use windows::core::{Interface, PCWSTR, Result};

use crate::constants::layout_metrics::STANDARD_WINDOWS_DPI;
use crate::constants::theme_palette::{
    FONT_WEIGHT_REGULAR, FONT_WEIGHT_SEMIBOLD, ICON_FONT_CHARACTERS, ICON_FONT_FAMILY,
    PILL_BORDER_STROKE_WIDTH_DIP,
    RgbaColor, UI_TEXT_FONT_FAMILY,
};
use crate::domain::bubble_shape::BubbleShape;
use crate::domain::geometry::{DpiScale, LogicalRect};
use crate::rendering::bubble_geometry::build_bubble_geometry;
use crate::rendering::graphics_device::DrawingFactories;

const INITIAL_BRUSH_COLOR: RgbaColor = RgbaColor::new(0, 0, 0, 0xFF);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlignment {
    Leading,
    Center,
    Trailing,
}

pub struct Direct2dCanvas<'a> {
    render_target: ID2D1RenderTarget,
    factories: &'a DrawingFactories,
    solid_brush: ID2D1SolidColorBrush,
}

impl<'a> Direct2dCanvas<'a> {
    fn new(render_target: ID2D1RenderTarget, factories: &'a DrawingFactories) -> Result<Self> {
        let solid_brush = unsafe {
            render_target.CreateSolidColorBrush(&convert_to_d2d_color(INITIAL_BRUSH_COLOR), None)?
        };
        Ok(Self {
            render_target,
            factories,
            solid_brush,
        })
    }

    /// Everything is drawn `origin_y_dip` lower than its own coordinates.
    pub fn draw_onto_surface(
        surface: &CompositionDrawingSurface,
        factories: &'a DrawingFactories,
        dpi_scale: DpiScale,
        origin_y_dip: f32,
        draw_callback: impl FnOnce(&Direct2dCanvas<'a>),
    ) -> Result<()> {
        unsafe {
            let surface_interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
            let mut surface_offset = POINT::default();
            let device_context: ID2D1DeviceContext =
                surface_interop.BeginDraw(None, &mut surface_offset)?;

            let scale_factor = dpi_scale.factor();
            device_context.SetDpi(STANDARD_WINDOWS_DPI, STANDARD_WINDOWS_DPI);
            device_context.SetTransform(&scale_and_translate(
                scale_factor,
                surface_offset.x as f32,
                surface_offset.y as f32 + origin_y_dip * scale_factor,
            ));
            device_context.Clear(Some(&D2D1_COLOR_F::default()));

            let canvas = device_context
                .cast()
                .and_then(|render_target| Self::new(render_target, factories));
            if let Ok(canvas) = &canvas {
                draw_callback(canvas);
            }
            // The surface must be closed even when the canvas could not be created.
            surface_interop.EndDraw()?;
            canvas.map(|_| ())
        }
    }

    /// An error means the target was lost and has to be created again.
    pub fn draw_onto_window(
        window_target: &ID2D1HwndRenderTarget,
        factories: &'a DrawingFactories,
        dpi_scale: DpiScale,
        background: RgbaColor,
        draw_callback: impl FnOnce(&Direct2dCanvas<'a>),
    ) -> Result<()> {
        unsafe {
            let canvas = Self::new(window_target.cast()?, factories)?;
            let scale_factor = dpi_scale.factor();
            canvas.render_target.BeginDraw();
            let transform = scale_and_translate(scale_factor, 0.0, 0.0);
            canvas.render_target.SetTransform(&transform);
            canvas.render_target.Clear(Some(&convert_to_d2d_color(background)));
            draw_callback(&canvas);
            canvas.render_target.EndDraw(None, None)
        }
    }

    /// Outlines the bubble just inside its edge, including the arrow.
    pub fn stroke_bubble(&self, shape: &BubbleShape, color: RgbaColor) {
        let half_stroke = PILL_BORDER_STROKE_WIDTH_DIP * 0.5;
        if let Ok(geometry) =
            build_bubble_geometry(&self.factories.direct2d, shape, half_stroke, 0.0, 1.0)
        {
            unsafe {
                self.solid_brush.SetColor(&convert_to_d2d_color(color));
                self.render_target.DrawGeometry(
                    &geometry,
                    &self.solid_brush,
                    PILL_BORDER_STROKE_WIDTH_DIP,
                    None,
                );
            }
        }
    }

    pub fn fill_rounded_rectangle(
        &self,
        bounds: LogicalRect,
        corner_radius_dip: f32,
        color: RgbaColor,
    ) {
        unsafe {
            self.solid_brush.SetColor(&convert_to_d2d_color(color));
            let rounded_rect = D2D1_ROUNDED_RECT {
                rect: convert_to_d2d_rect(bounds),
                radiusX: corner_radius_dip,
                radiusY: corner_radius_dip,
            };
            self.render_target
                .FillRoundedRectangle(&rounded_rect, &self.solid_brush);
        }
    }

    pub fn stroke_rounded_rectangle(
        &self,
        bounds: LogicalRect,
        corner_radius_dip: f32,
        stroke_width_dip: f32,
        color: RgbaColor,
    ) {
        unsafe {
            self.solid_brush.SetColor(&convert_to_d2d_color(color));
            let rounded_rect = D2D1_ROUNDED_RECT {
                rect: convert_to_d2d_rect(bounds),
                radiusX: corner_radius_dip,
                radiusY: corner_radius_dip,
            };
            self.render_target.DrawRoundedRectangle(
                &rounded_rect,
                &self.solid_brush,
                stroke_width_dip,
                None,
            );
        }
    }

    pub fn draw_vertical_line(
        &self,
        x_dip: f32,
        top_dip: f32,
        bottom_dip: f32,
        stroke_width_dip: f32,
        color: RgbaColor,
    ) {
        unsafe {
            self.solid_brush.SetColor(&convert_to_d2d_color(color));
            self.render_target.DrawLine(
                Vector2 {
                    x: x_dip,
                    y: top_dip,
                },
                Vector2 {
                    x: x_dip,
                    y: bottom_dip,
                },
                &self.solid_brush,
                stroke_width_dip,
                None,
            );
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        bounds: LogicalRect,
        font_size_dip: f32,
        use_semibold: bool,
        color: RgbaColor,
        alignment: TextAlignment,
    ) {
        let weight = if use_semibold {
            FONT_WEIGHT_SEMIBOLD
        } else {
            FONT_WEIGHT_REGULAR
        };
        if let Ok(format) = create_text_format(
            self.factories,
            UI_TEXT_FONT_FAMILY,
            font_size_dip,
            weight,
            alignment,
        ) {
            self.draw_utf16_with_format(text, bounds, &format, color);
        }
    }

    /// Breaks the text into lines and centers them vertically.
    pub fn draw_wrapped_text(
        &self,
        text: &str,
        bounds: LogicalRect,
        font_size_dip: f32,
        color: RgbaColor,
    ) {
        if let Ok(format) = create_wrapped_text_format(self.factories, font_size_dip) {
            self.draw_utf16_with_format(text, bounds, &format, color);
        }
    }

    /// Icons are characters of the icon font. Any other character is drawn as a
    /// letter, which buttons without an icon of their own use.
    pub fn draw_centered_icon(
        &self,
        glyph: char,
        bounds: LogicalRect,
        font_size_dip: f32,
        color: RgbaColor,
    ) {
        let mut buffer = [0u8; 4];
        let glyph_text = glyph.encode_utf8(&mut buffer);
        let (font_family, font_weight) = if ICON_FONT_CHARACTERS.contains(&glyph) {
            (ICON_FONT_FAMILY, FONT_WEIGHT_REGULAR)
        } else {
            (UI_TEXT_FONT_FAMILY, FONT_WEIGHT_SEMIBOLD)
        };
        if let Ok(format) = create_text_format(
            self.factories,
            font_family,
            font_size_dip,
            font_weight,
            TextAlignment::Center,
        ) {
            self.draw_utf16_with_format(glyph_text, bounds, &format, color);
        }
    }

    fn draw_utf16_with_format(
        &self,
        text: &str,
        bounds: LogicalRect,
        text_format: &IDWriteTextFormat,
        color: RgbaColor,
    ) {
        let utf16_units: Vec<u16> = text.encode_utf16().collect();
        if utf16_units.is_empty() {
            return;
        }
        unsafe {
            self.solid_brush.SetColor(&convert_to_d2d_color(color));
            self.render_target.DrawText(
                &utf16_units,
                text_format,
                &convert_to_d2d_rect(bounds),
                &self.solid_brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

pub fn measure_single_line_text_width_dip(
    factories: &DrawingFactories,
    text: &str,
    font_size_dip: f32,
    use_semibold: bool,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let weight = if use_semibold {
        FONT_WEIGHT_SEMIBOLD
    } else {
        FONT_WEIGHT_REGULAR
    };
    let Ok(format) = create_text_format(
        factories,
        UI_TEXT_FONT_FAMILY,
        font_size_dip,
        weight,
        TextAlignment::Leading,
    ) else {
        return (text.chars().count() as f32) * font_size_dip * 0.55;
    };

    let utf16_units: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let Ok(layout) =
            factories
                .directwrite
                .CreateTextLayout(&utf16_units, &format, 4096.0, font_size_dip * 2.0)
        else {
            return (text.chars().count() as f32) * font_size_dip * 0.55;
        };
        let mut metrics = Default::default();
        if layout.GetMetrics(&mut metrics).is_ok() {
            metrics.widthIncludingTrailingWhitespace.ceil()
        } else {
            0.0
        }
    }
}

#[cfg(test)]
pub fn measure_wrapped_text_height_dip(
    factories: &DrawingFactories,
    text: &str,
    font_size_dip: f32,
    width_dip: f32,
) -> f32 {
    let format = create_wrapped_text_format(factories, font_size_dip).expect("text format");
    let utf16_units: Vec<u16> = text.encode_utf16().collect();
    let mut metrics = Default::default();
    unsafe {
        factories
            .directwrite
            .CreateTextLayout(&utf16_units, &format, width_dip, f32::MAX)
            .and_then(|layout| layout.GetMetrics(&mut metrics))
            .expect("text metrics");
    }
    metrics.height
}

fn create_wrapped_text_format(
    factories: &DrawingFactories,
    font_size_dip: f32,
) -> Result<IDWriteTextFormat> {
    let format = create_text_format(
        factories,
        UI_TEXT_FONT_FAMILY,
        font_size_dip,
        FONT_WEIGHT_REGULAR,
        TextAlignment::Leading,
    )?;
    unsafe { format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)? };
    Ok(format)
}

fn create_text_format(
    factories: &DrawingFactories,
    font_family: PCWSTR,
    font_size_dip: f32,
    font_weight: u32,
    alignment: TextAlignment,
) -> Result<IDWriteTextFormat> {
    unsafe {
        let format = factories.directwrite.CreateTextFormat(
            font_family,
            None,
            DWRITE_FONT_WEIGHT(font_weight as i32),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font_size_dip,
            factories.text_locale(),
        )?;
        format.SetTextAlignment(match alignment {
            TextAlignment::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlignment::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
        })?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(format)
    }
}

const fn scale_and_translate(scale: f32, offset_x: f32, offset_y: f32) -> Matrix3x2 {
    Matrix3x2 {
        m11: scale,
        m12: 0.0,
        m21: 0.0,
        m22: scale,
        m31: offset_x,
        m32: offset_y,
    }
}

fn convert_to_d2d_color(color: RgbaColor) -> D2D1_COLOR_F {
    let (r, g, b, a) = color.normalized_channels();
    D2D1_COLOR_F { r, g, b, a }
}

fn convert_to_d2d_rect(rect: LogicalRect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: rect.x,
        top: rect.y,
        right: rect.right(),
        bottom: rect.bottom(),
    }
}
