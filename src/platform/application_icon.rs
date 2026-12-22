//! Wisp's own icon from the executable, or the generic Windows icon if it is missing.

use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW,
    SM_CXICON, SM_CXSMICON,
};
use windows::core::{PCWSTR, Result};

use crate::constants::window_identifiers::APPLICATION_ICON_RESOURCE_ID;

/// The caller keeps the icon for the lifetime of the process.
pub fn load_application_icon(is_large: bool) -> Result<HICON> {
    unsafe {
        let size_px = GetSystemMetrics(if is_large { SM_CXICON } else { SM_CXSMICON });
        load_application_icon_at(size_px).map_or_else(|| LoadIconW(None, IDI_APPLICATION), Ok)
    }
}

/// The caller destroys the icon.
pub fn load_application_icon_at(size_px: i32) -> Option<HICON> {
    unsafe {
        LoadImageW(
            Some(GetModuleHandleW(None).ok()?.into()),
            PCWSTR(usize::from(APPLICATION_ICON_RESOURCE_ID) as *const u16),
            IMAGE_ICON,
            size_px,
            size_px,
            LR_DEFAULTCOLOR,
        )
        .map(|handle| HICON(handle.0))
        .ok()
    }
}
