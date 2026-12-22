//! Sizing, placing, and theming shared by the windows with a title bar.

use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowThreadProcessId, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::BOOL;

use crate::constants::theme_palette::RgbaColor;
use crate::domain::geometry::{DpiScale, PhysicalPoint};
use crate::platform::display_environment::query_monitor_at_point;

pub fn window_dpi_scale(window: HWND) -> DpiScale {
    DpiScale::from_dpi(unsafe { GetDpiForWindow(window) })
}

pub fn process_id_of_window(window: HWND) -> u32 {
    let mut process_id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process_id)) };
    process_id
}

pub fn client_size_px(window: HWND) -> (i32, i32) {
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(window, &mut client);
    }
    (client.right, client.bottom)
}

pub fn request_redraw(window: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(window), None, false);
    }
}

/// Size including the title bar and borders.
pub fn outer_size_px(
    window: HWND,
    style: WINDOW_STYLE,
    client_width_dip: f32,
    client_height_dip: f32,
) -> (i32, i32) {
    let scale = window_dpi_scale(window);
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: scale.logical_to_physical_length(client_width_dip),
        bottom: scale.logical_to_physical_length(client_height_dip),
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(
            &mut frame,
            style,
            false,
            WINDOW_EX_STYLE::default(),
            GetDpiForWindow(window),
        );
    }
    (frame.right - frame.left, frame.bottom - frame.top)
}

/// Centers the window on the monitor under `point`.
pub fn center_on_monitor(
    window: HWND,
    point: PhysicalPoint,
    outer_size_px: impl FnOnce() -> (i32, i32),
) {
    let work_area = query_monitor_at_point(point).work_area;
    let place = |left, top, width, height| unsafe {
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = SetWindowPos(window, None, left, top, width, height, flags);
    };
    // Moving first makes Windows report the DPI of the right monitor.
    place(work_area.left, work_area.top, 0, 0);
    let (width, height) = outer_size_px();
    place(
        work_area.left + (work_area.width() - width) / 2,
        work_area.top + (work_area.height() - height) / 2,
        width,
        height,
    );
}

/// Applies the size Windows suggests after the window moved to another DPI.
pub fn apply_suggested_bounds(window: HWND, suggested: &RECT) {
    unsafe {
        let _ = SetWindowPos(
            window,
            None,
            suggested.left,
            suggested.top,
            suggested.right - suggested.left,
            suggested.bottom - suggested.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn apply_title_bar_theme(window: HWND, is_dark: bool) {
    let is_dark = BOOL::from(is_dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const is_dark).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

/// `COLORREF` stores the channels as `0x00BBGGRR`.
pub fn to_color_reference(color: RgbaColor) -> COLORREF {
    COLORREF(u32::from_le_bytes([color.red, color.green, color.blue, 0]))
}

pub fn from_color_reference(reference: COLORREF) -> RgbaColor {
    let [red, green, blue, _] = reference.0.to_le_bytes();
    RgbaColor::new(red, green, blue, 0xFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_references_survive_a_round_trip() {
        let color = RgbaColor::new(0x12, 0x34, 0x56, 0xFF);
        assert_eq!(to_color_reference(color), COLORREF(0x0056_3412));
        assert_eq!(from_color_reference(to_color_reference(color)), color);
    }
}
