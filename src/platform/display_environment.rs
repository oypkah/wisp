//! Monitor geometry, per-monitor DPI queries, fullscreen detection, cursor
//! state, and drive types.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, GA_ROOT, GWL_STYLE, GetAncestor, GetClassNameW, GetCursorInfo,
    GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IDC_IBEAM, IsZoomed,
    LoadCursorW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    WS_CAPTION, WS_THICKFRAME,
};

use windows::core::HSTRING;

use crate::constants::layout_metrics::STANDARD_WINDOWS_DPI;
use crate::constants::window_identifiers::CLIPBOARD_FALLBACK_BLOCKED_WINDOW_CLASSES;
use crate::domain::geometry::{DpiScale, PhysicalPoint, PhysicalRect};

const MAXIMUM_WINDOW_CLASS_LENGTH: usize = 256;
/// Defined locally to avoid pulling in the `Win32_System_WindowsProgramming` feature.
const DRIVE_REMOTE: u32 = 4;
const SHELL_DESKTOP_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
];

#[derive(Clone, Copy, Debug)]
pub struct MonitorDescriptor {
    pub work_area: PhysicalRect,
    pub dpi_scale: DpiScale,
}

fn convert_win32_rect(rect: RECT) -> PhysicalRect {
    PhysicalRect::new(rect.left, rect.top, rect.right, rect.bottom)
}

pub fn query_monitor_at_point(screen_point: PhysicalPoint) -> MonitorDescriptor {
    unsafe {
        let win32_point = POINT { x: screen_point.x, y: screen_point.y };
        let monitor_handle = MonitorFromPoint(win32_point, MONITOR_DEFAULTTONEAREST);

        let mut monitor_info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let has_info = GetMonitorInfoW(monitor_handle, &mut monitor_info).as_bool();

        let work_area = if has_info {
            convert_win32_rect(monitor_info.rcWork)
        } else {
            PhysicalRect::new(0, 0, 1920, 1080)
        };

        let mut dpi_x: u32 = STANDARD_WINDOWS_DPI as u32;
        let mut dpi_y: u32 = STANDARD_WINDOWS_DPI as u32;
        let _ = GetDpiForMonitor(monitor_handle, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);

        MonitorDescriptor {
            work_area,
            dpi_scale: DpiScale::from_dpi(dpi_x),
        }
    }
}

/// The rectangle around all monitors. Its corner is negative when a monitor is
/// to the left of the main one or above it.
pub fn query_virtual_screen_bounds() -> PhysicalRect {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        PhysicalRect::new(
            left,
            top,
            left + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            top + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// Reads the mapping kept by Windows without contacting the file server.
pub fn is_network_drive(drive_letter: char) -> bool {
    let root_path = HSTRING::from(format!("{drive_letter}:\\"));
    unsafe { GetDriveTypeW(&root_path) == DRIVE_REMOTE }
}

pub fn query_window_class_name(window_handle: HWND) -> String {
    if window_handle.is_invalid() || window_handle.0.is_null() {
        return String::new();
    }
    let mut buffer = [0u16; MAXIMUM_WINDOW_CLASS_LENGTH];
    let copied_length = unsafe { GetClassNameW(window_handle, &mut buffer) };
    if copied_length <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..copied_length as usize])
}

/// Resolves the class name of the application window that would receive a
/// synthesized editing shortcut, or `None` when sending one is unsafe.
///
/// The gesture usually lands on a nested child window (Windows Terminal hosts
/// its text area in one), so the block list is matched against the top-level
/// window. Keystrokes always go to the foreground window, so a gesture made
/// over any other window is rejected too.
pub fn resolve_copy_shortcut_target_class(gesture_window: HWND) -> Option<String> {
    let (root_window, foreground_window) =
        unsafe { (GetAncestor(gesture_window, GA_ROOT), GetForegroundWindow()) };
    if root_window.0.is_null() || root_window != foreground_window {
        return None;
    }

    let class_name = query_window_class_name(root_window);
    (!is_copy_shortcut_blocked_for_class(&class_name)).then_some(class_name)
}

fn is_copy_shortcut_blocked_for_class(class_name: &str) -> bool {
    class_name.is_empty()
        || CLIPBOARD_FALLBACK_BLOCKED_WINDOW_CLASSES
            .iter()
            .any(|blocked_class| class_name.eq_ignore_ascii_case(blocked_class))
}

/// Checks whether the foreground application occupies the entire monitor
/// (e.g., fullscreen games or fullscreen video playback).
pub fn is_fullscreen_application_active(overlay_window_handle: HWND) -> bool {
    unsafe {
        let foreground_window = GetForegroundWindow();
        if foreground_window.is_invalid()
            || foreground_window.0.is_null()
            || foreground_window == overlay_window_handle
        {
            return false;
        }

        let class_name = query_window_class_name(foreground_window);
        if SHELL_DESKTOP_CLASSES
            .iter()
            .any(|shell_class| class_name.eq_ignore_ascii_case(shell_class))
        {
            return false;
        }

        let mut window_rect = RECT::default();
        if GetWindowRect(foreground_window, &mut window_rect).is_err() {
            return false;
        }

        let monitor_handle = MonitorFromWindow(foreground_window, MONITOR_DEFAULTTONEAREST);
        let mut monitor_info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor_handle, &mut monitor_info).as_bool() {
            return false;
        }

        let window_style = GetWindowLongPtrW(foreground_window, GWL_STYLE) as u32;
        is_exclusive_fullscreen(
            convert_win32_rect(window_rect),
            convert_win32_rect(monitor_info.rcMonitor),
            IsZoomed(foreground_window).as_bool(),
            window_style,
        )
    }
}

/// An ordinary maximized window also covers the whole monitor when the taskbar
/// is hidden or lives on another screen. It keeps its frame styles, whereas
/// fullscreen games, videos, and F11 browser windows drop them.
fn is_exclusive_fullscreen(
    window_rect: PhysicalRect,
    monitor_rect: PhysicalRect,
    is_maximized: bool,
    window_style: u32,
) -> bool {
    let covers_monitor = window_rect.left <= monitor_rect.left
        && window_rect.top <= monitor_rect.top
        && window_rect.right >= monitor_rect.right
        && window_rect.bottom >= monitor_rect.bottom;
    let has_caption = window_style & WS_CAPTION.0 == WS_CAPTION.0;
    let has_resize_frame = window_style & WS_THICKFRAME.0 != 0;

    covers_monitor && !(is_maximized && (has_caption || has_resize_frame))
}

/// Returns `true` only when the OS mouse cursor is currently the text-selection
/// I-Beam (`IDC_IBEAM`). Used to prevent `Ctrl+C` fallback from firing when
/// dragging window title bars, scrollbars, sliders, or desktop icons.
pub fn is_text_ibeam_cursor_active() -> bool {
    unsafe {
        let Ok(ibeam_cursor) = LoadCursorW(None, IDC_IBEAM) else {
            return false;
        };
        let mut cursor_info = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut cursor_info).is_err() {
            return false;
        }
        (cursor_info.flags.0 & CURSOR_SHOWING.0) != 0 && cursor_info.hCursor == ibeam_cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: PhysicalRect = PhysicalRect::new(0, 0, 3440, 1440);
    const MAXIMIZED: PhysicalRect = PhysicalRect::new(-8, -8, 3448, 1448);

    #[test]
    fn maximized_window_covering_the_monitor_is_not_fullscreen() {
        let framed_style = WS_CAPTION.0 | WS_THICKFRAME.0;
        assert!(!is_exclusive_fullscreen(MAXIMIZED, MONITOR, true, framed_style));
        assert!(!is_exclusive_fullscreen(MAXIMIZED, MONITOR, true, WS_THICKFRAME.0));
    }

    #[test]
    fn frameless_window_covering_the_monitor_is_fullscreen() {
        assert!(is_exclusive_fullscreen(MONITOR, MONITOR, false, 0));
        assert!(is_exclusive_fullscreen(MONITOR, MONITOR, true, 0));
    }

    #[test]
    fn window_smaller_than_the_monitor_is_not_fullscreen() {
        let half_screen = PhysicalRect::new(0, 0, 1720, 1440);
        assert!(!is_exclusive_fullscreen(half_screen, MONITOR, false, 0));
    }

    #[test]
    fn terminals_and_unknown_windows_never_receive_a_copy_shortcut() {
        assert!(is_copy_shortcut_blocked_for_class("CASCADIA_HOSTING_WINDOW_CLASS"));
        assert!(is_copy_shortcut_blocked_for_class("consolewindowclass"));
        assert!(is_copy_shortcut_blocked_for_class(""));
        assert!(!is_copy_shortcut_blocked_for_class("Notepad"));
    }
}