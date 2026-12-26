//! Wakes a thread that waits for window messages.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};

/// Stays set until a thread has waited for it. Lives as long as Wisp, so it is
/// never closed.
#[derive(Clone, Copy)]
pub struct WakeSignal {
    event_handle: isize,
}

impl WakeSignal {
    /// Without an event, `set` does nothing and waiting for it fails at once.
    pub fn new() -> Self {
        let event = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();
        Self { event_handle: event.0 as isize }
    }

    pub fn set(self) {
        unsafe {
            let _ = SetEvent(self.handle());
        }
    }

    pub const fn handle(self) -> HANDLE {
        HANDLE(self.event_handle as *mut _)
    }
}
