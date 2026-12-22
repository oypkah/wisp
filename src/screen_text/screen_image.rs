//! Pixels copied from the screen, kept in a bitmap that GDI can draw.

use std::ffi::c_void;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HALFTONE, HBITMAP,
    HDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::core::Result;

use crate::domain::geometry::PhysicalRect;

const BITS_PER_PIXEL: u16 = 32;

pub struct ScreenImage {
    device_context: HDC,
    bitmap: HBITMAP,
    /// Has to be selected again before the bitmap can be deleted.
    original_bitmap: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl ScreenImage {
    fn create(width: i32, height: i32) -> Result<Self> {
        let bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative heights put the first row at the top.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: BITS_PER_PIXEL,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels: *mut c_void = std::ptr::null_mut();
        unsafe {
            let bitmap = CreateDIBSection(
                None,
                &bitmap_info,
                DIB_RGB_COLORS,
                &mut pixels,
                None::<HANDLE>,
                0,
            )?;
            let device_context = CreateCompatibleDC(None);
            let original_bitmap = SelectObject(device_context, bitmap.into());
            Ok(Self {
                device_context,
                bitmap,
                original_bitmap,
                pixels: pixels.cast(),
                width,
                height,
            })
        }
    }

    /// Copies the part of the screen inside `bounds`.
    pub fn capture(bounds: PhysicalRect) -> Result<Self> {
        let image = Self::create(bounds.width(), bounds.height())?;
        unsafe {
            let screen = GetDC(None);
            let copy_result = BitBlt(
                image.device_context,
                0,
                0,
                image.width,
                image.height,
                Some(screen),
                bounds.left,
                bounds.top,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(None, screen);
            copy_result?;
        }
        Ok(image)
    }

    pub fn dimmed(&self) -> Result<Self> {
        let image = Self::create(self.width, self.height)?;
        // The new pixels are not shared with anything yet.
        let target = unsafe { std::slice::from_raw_parts_mut(image.pixels, image.pixel_count()) };
        for (target, &source) in target.iter_mut().zip(self.pixels()) {
            // Five eighths of every channel, without unpacking them.
            *target = ((source >> 1) & 0x007F_7F7F) + ((source >> 3) & 0x001F_1F1F);
        }
        Ok(image)
    }

    /// `region` is relative to this image.
    pub fn enlarged_region(&self, region: PhysicalRect, factor: i32) -> Result<Self> {
        let image = Self::create(region.width() * factor, region.height() * factor)?;
        unsafe {
            SetStretchBltMode(image.device_context, HALFTONE);
            StretchBlt(
                image.device_context,
                0,
                0,
                image.width,
                image.height,
                Some(self.device_context),
                region.left,
                region.top,
                region.width(),
                region.height(),
                SRCCOPY,
            )
            .ok()?;
        }
        Ok(image)
    }

    pub fn device_context(&self) -> HDC {
        self.device_context
    }

    pub const fn bounds(&self) -> PhysicalRect {
        PhysicalRect::new(0, 0, self.width, self.height)
    }

    /// Row by row from the top, each as `0x00RRGGBB`.
    pub fn pixels(&self) -> &[u32] {
        unsafe {
            // GDI may still be drawing.
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.pixels, self.pixel_count())
        }
    }

    fn pixel_count(&self) -> usize {
        self.width as usize * self.height as usize
    }
}

impl Drop for ScreenImage {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.device_context, self.original_bitmap);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.device_context);
        }
    }
}
