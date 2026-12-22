//! Dismisses the visible pill when the user types or switches windows.
//!
//! Both hooks exist only while the pill is on screen. The keyboard hook never
//! records which key was pressed; it only tells modifier keys apart so that
//! holding `Shift` or `Ctrl` does not close the pill.

use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, EVENT_SYSTEM_FOREGROUND, HHOOK, KBDLLHOOKSTRUCT, PostMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use crate::constants::window_identifiers::WM_APP_DISMISS_OVERLAY;

static WATCHED_OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);

const MODIFIER_KEYS: [VIRTUAL_KEY; 11] = [
    VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU,
    VK_RMENU, VK_LWIN, VK_RWIN,
];

pub struct OverlayDismissalWatcher {
    keyboard_hook: Option<HHOOK>,
    foreground_hook: HWINEVENTHOOK,
}

impl OverlayDismissalWatcher {
    /// Must be created on a thread that pumps messages. A hook that cannot be
    /// installed is skipped: clicking elsewhere still dismisses the pill.
    pub fn start(overlay_window_handle: HWND) -> Self {
        WATCHED_OVERLAY_HWND.store(overlay_window_handle.0 as isize, Ordering::Release);
        unsafe {
            Self {
                keyboard_hook: SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(dismiss_on_key_press),
                    None,
                    0,
                )
                .ok(),
                foreground_hook: SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(dismiss_on_foreground_change),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                ),
            }
        }
    }
}

impl Drop for OverlayDismissalWatcher {
    fn drop(&mut self) {
        unsafe {
            if let Some(keyboard_hook) = self.keyboard_hook {
                let _ = UnhookWindowsHookEx(keyboard_hook);
            }
            let _ = UnhookWinEvent(self.foreground_hook);
        }
    }
}

fn request_dismissal() {
    let overlay_window = HWND(WATCHED_OVERLAY_HWND.load(Ordering::Acquire) as *mut _);
    unsafe {
        let _ = PostMessageW(Some(overlay_window), WM_APP_DISMISS_OVERLAY, WPARAM(0), LPARAM(0));
    }
}

pub fn is_modifier_key(virtual_key_code: u32) -> bool {
    MODIFIER_KEYS
        .iter()
        .any(|modifier| u32::from(modifier.0) == virtual_key_code)
}

unsafe extern "system" fn dismiss_on_key_press(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) && lparam.0 != 0 {
        let key_event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if !is_modifier_key(key_event.vkCode) {
            request_dismissal();
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn dismiss_on_foreground_change(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object_id: i32,
    _child_id: i32,
    _event_thread_id: u32,
    _event_time_ms: u32,
) {
    request_dismissal();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_a_modifier_does_not_count_as_typing() {
        assert!(is_modifier_key(u32::from(VK_LSHIFT.0)));
        assert!(is_modifier_key(u32::from(VK_RMENU.0)));
        assert!(!is_modifier_key(0x1B)); // Esc
        assert!(!is_modifier_key(0x41)); // A
    }
}
