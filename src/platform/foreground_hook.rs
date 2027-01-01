//! Reports when the user switches to another window.

use windows::Win32::UI::Accessibility::{
    HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent, WINEVENTPROC,
};
use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT};

/// Exists only as long as it is needed.
pub struct ForegroundHook(HWINEVENTHOOK);

impl ForegroundHook {
    /// Must be created on a thread that pumps messages.
    pub fn install(procedure: WINEVENTPROC) -> Self {
        Self(unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                procedure,
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        })
    }
}

impl Drop for ForegroundHook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
    }
}
