//! Paints the client area of an ordinary window with Direct2D.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, ID2D1HwndRenderTarget,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::core::Result;

use crate::constants::layout_metrics::STANDARD_WINDOWS_DPI;
use crate::constants::theme_palette::RgbaColor;
use crate::platform::native_window::{client_size_px, request_redraw, window_dpi_scale};
use crate::rendering::direct2d_canvas::Direct2dCanvas;
use crate::rendering::graphics_device::DrawingFactories;

pub struct WindowPainter {
    window: HWND,
    render_target: Option<ID2D1HwndRenderTarget>,
}

impl WindowPainter {
    pub fn new(window: HWND) -> Self {
        Self {
            window,
            render_target: None,
        }
    }

    /// Answers `WM_PAINT`.
    pub fn paint<'a>(
        &mut self,
        factories: &'a DrawingFactories,
        background: RgbaColor,
        draw_callback: impl FnOnce(&Direct2dCanvas<'a>),
    ) {
        if self
            .draw(factories, background, draw_callback)
            .is_err()
        {
            // The graphics device was lost; the next paint starts fresh.
            self.render_target = None;
            request_redraw(self.window);
        } else {
            unsafe {
                let _ = ValidateRect(Some(self.window), None);
            }
        }
    }

    fn draw<'a>(
        &mut self,
        factories: &'a DrawingFactories,
        background: RgbaColor,
        draw_callback: impl FnOnce(&Direct2dCanvas<'a>),
    ) -> Result<()> {
        let (width, height) = client_size_px(self.window);
        let size = D2D_SIZE_U {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let render_target = match &self.render_target {
            Some(render_target) => render_target.clone(),
            None => {
                let render_target = self.create_render_target(factories, size)?;
                self.render_target.insert(render_target).clone()
            }
        };
        unsafe { render_target.Resize(&size)? };
        Direct2dCanvas::draw_onto_window(
            &render_target,
            factories,
            window_dpi_scale(self.window),
            background,
            draw_callback,
        )
    }

    fn create_render_target(
        &self,
        factories: &DrawingFactories,
        size: D2D_SIZE_U,
    ) -> Result<ID2D1HwndRenderTarget> {
        let target_properties = D2D1_RENDER_TARGET_PROPERTIES {
            // Keeps the driver of the graphics card out of the process, see `GraphicsDevice`.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            // Scaling is applied by the canvas, so one unit is one pixel here.
            dpiX: STANDARD_WINDOWS_DPI,
            dpiY: STANDARD_WINDOWS_DPI,
            ..Default::default()
        };
        let window_properties = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: self.window,
            pixelSize: size,
            ..Default::default()
        };
        unsafe {
            factories
                .direct2d
                .CreateHwndRenderTarget(&target_properties, &window_properties)
        }
    }
}
