//! Controls of Windows inside the windows Wisp draws itself, such as text fields.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject, FW_NORMAL,
    HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE,
    WS_CHILD, WS_VISIBLE,
};
use windows::core::{PCWSTR, Result, w};

use crate::constants::theme_palette::UI_TEXT_FONT_FAMILY;
use crate::domain::geometry::{DpiScale, LogicalRect};

pub const TEXT_FIELD_CLASS_NAME: PCWSTR = w!("EDIT");

/// The control has no size until it is placed.
pub fn create_child_control(
    parent: HWND,
    class_name: PCWSTR,
    text: PCWSTR,
    style: WINDOW_STYLE,
) -> Result<HWND> {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            text,
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            1,
            1,
            Some(parent),
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )
    }
}

pub fn place_child_control(control: HWND, bounds: LogicalRect, scale: DpiScale) {
    unsafe {
        let _ = SetWindowPos(
            control,
            None,
            scale.logical_to_physical_length(bounds.x),
            scale.logical_to_physical_length(bounds.y),
            scale.logical_to_physical_length(bounds.width),
            scale.logical_to_physical_length(bounds.height),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// The caller deletes the font.
pub fn create_control_font(height_px: i32) -> HFONT {
    unsafe {
        CreateFontW(
            // Negative heights exclude the internal leading, as DirectWrite sizes do.
            -height_px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            UI_TEXT_FONT_FAMILY,
        )
    }
}

pub fn delete_graphics_object(object: Option<impl Into<HGDIOBJ>>) {
    if let Some(object) = object {
        unsafe {
            let _ = DeleteObject(object.into());
        }
    }
}
