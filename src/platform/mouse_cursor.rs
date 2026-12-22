//! Mouse pointers. Windows has no grabbing hands, so Wisp brings its own.

use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{IDC_ARROW, LoadCursorW, SetCursor};
use windows::core::PCWSTR;

use crate::constants::window_identifiers::{
    CLOSED_HAND_CURSOR_RESOURCE_ID, OPEN_HAND_CURSOR_RESOURCE_ID,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseCursor {
    Arrow,
    /// Over something that can be dragged.
    OpenHand,
    /// While it is held.
    ClosedHand,
}

pub fn show_mouse_cursor(cursor: MouseCursor) {
    let own_cursor = |resource_id: u16| {
        let module = unsafe { GetModuleHandleW(None) }.ok().map(HINSTANCE::from);
        (module, PCWSTR(usize::from(resource_id) as *const u16))
    };
    let (module, name) = match cursor {
        MouseCursor::Arrow => (None, IDC_ARROW),
        MouseCursor::OpenHand => own_cursor(OPEN_HAND_CURSOR_RESOURCE_ID),
        MouseCursor::ClosedHand => own_cursor(CLOSED_HAND_CURSOR_RESOURCE_ID),
    };
    unsafe {
        // Windows keeps loaded cursors, so repeated calls are cheap.
        if let Ok(handle) = LoadCursorW(module, name) {
            SetCursor(Some(handle));
        }
    }
}
