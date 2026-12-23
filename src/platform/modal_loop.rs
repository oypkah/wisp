//! The message loop of windows that block their caller until they are closed.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostMessageW, PostQuitMessage, TranslateMessage, WM_NULL,
};

/// `takes_message` sees every message first and returns `true` to keep it from
/// the window it is meant for.
pub fn run_modal_loop(
    is_finished: impl Fn() -> bool,
    mut takes_message: impl FnMut(&MSG) -> bool,
) {
    let mut message = MSG::default();
    unsafe {
        while !is_finished() {
            if GetMessageW(&mut message, None, 0, 0).0 <= 0 {
                // Meant for the main message loop.
                PostQuitMessage(message.wParam.0 as i32);
                return;
            }
            if !takes_message(&message) {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

/// Lets the loop notice that it is finished, which sent messages do not.
pub fn wake_modal_loop(window: HWND) {
    unsafe {
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
    }
}
