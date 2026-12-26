//! Lends text to the clipboard for a single paste.
//!
//! Windows fetches the text from Wisp only when an application reads it. That
//! tells when the paste has happened, and the user's own clipboard contents can
//! be put back without a slow application pasting those instead.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    GetClipboardOwner, GetOpenClipboardWindow, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetWindowLongPtrW, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassExW, SMTO_NORMAL, SendMessageTimeoutW,
    SetWindowLongPtrW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD, WM_NULL,
    WM_RENDERALLFORMATS, WM_RENDERFORMAT, WNDCLASSEXW,
};
use windows::core::Result;

use crate::constants::layout_metrics::{
    MAXIMUM_PASTE_WAIT_MS, PASTE_SETTLE_DELAY_MS, PASTE_START_DELAY_AFTER_UNKNOWN_READER_MS,
};
use crate::constants::window_identifiers::{
    CLIPBOARD_FORMAT_HIDDEN_FROM_HISTORY, DEFERRED_CLIPBOARD_WINDOW_CLASS_NAME,
};
use crate::platform::native_window::process_id_of_window;
use crate::platform::system_clipboard::{
    ScopedClipboardGuard, encode_clipboard_text, place_bytes_on_open_clipboard,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClipboardReader {
    PasteTarget,
    /// For example a clipboard manager, which reads every new text at once.
    /// Windows does not tell about later readers, such as the paste target.
    Unknown,
}

struct LentText {
    bytes: Vec<u8>,
    target_process_id: u32,
    first_reader: Cell<Option<ClipboardReader>>,
    is_replaced: Cell<bool>,
}

/// Belongs to the thread that created it. If it is dropped while the text is
/// still on the clipboard, the text stays there.
pub struct DeferredClipboardText {
    window: HWND,
    target_window: HWND,
    lent_text: Box<LentText>,
}

impl DeferredClipboardText {
    /// Replaces the contents of the clipboard with `text`.
    pub fn lend(text: &str, target_window: HWND) -> Option<Self> {
        let lent_text = Box::new(LentText {
            bytes: encode_clipboard_text(text),
            target_process_id: process_id_of_window(target_window),
            first_reader: Cell::new(None),
            is_replaced: Cell::new(false),
        });
        let window = create_message_window().ok()?;
        let deferred_text = Self {
            window,
            target_window,
            lent_text,
        };

        let clipboard_guard = ScopedClipboardGuard::try_open_for(window)?;
        clipboard_guard.empty().ok()?;
        unsafe {
            SetWindowLongPtrW(
                window,
                GWLP_USERDATA,
                &raw const *deferred_text.lent_text as isize,
            );
            let hidden_from_history =
                RegisterClipboardFormatW(CLIPBOARD_FORMAT_HIDDEN_FROM_HISTORY);
            place_bytes_on_open_clipboard(hidden_from_history, &[0]);
            // Without data, Windows asks for the text later. The result is null then.
            let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), None);
        }
        Some(deferred_text)
    }

    /// Blocks until the target window has pasted the text, for a limited time.
    /// Returns `false` if something else was copied in the meantime.
    pub fn wait_until_pasted(&self) -> bool {
        let started_at = Instant::now();
        self.handle_messages_until(started_at + Duration::from_millis(MAXIMUM_PASTE_WAIT_MS), || {
            self.lent_text.first_reader.get().is_some()
        });

        if self.lent_text.first_reader.get() == Some(ClipboardReader::Unknown) {
            self.pause(PASTE_START_DELAY_AFTER_UNKNOWN_READER_MS);
            self.wait_until_target_responds();
        }
        self.pause(PASTE_SETTLE_DELAY_MS);
        !self.lent_text.is_replaced.get()
    }

    /// An application that is still busy pasting answers only afterwards.
    fn wait_until_target_responds(&self) {
        unsafe {
            SendMessageTimeoutW(
                self.target_window,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                MAXIMUM_PASTE_WAIT_MS as u32,
                None,
            );
        }
    }

    fn pause(&self, duration_ms: u64) {
        self.handle_messages_until(Instant::now() + Duration::from_millis(duration_ms), || false);
    }

    /// Windows wakes the thread for each message, so waiting uses no CPU.
    fn handle_messages_until(&self, deadline: Instant, is_finished: impl Fn() -> bool) {
        let mut message = MSG::default();
        loop {
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() || self.lent_text.is_replaced.get() || is_finished() {
                return;
            }
            // Rounded up, because a wait of zero would not block.
            let remaining_ms = remaining.as_millis() as u32 + 1;
            unsafe {
                MsgWaitForMultipleObjectsEx(None, remaining_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}

impl Drop for DeferredClipboardText {
    fn drop(&mut self) {
        // Windows asks for text that nobody has read yet before it closes the window.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// An invisible window, which only the thread that creates it can use.
pub fn create_message_window() -> Result<HWND> {
    unsafe {
        let module_instance = GetModuleHandleW(None)?;
        let window_class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(deferred_clipboard_procedure),
            hInstance: module_instance.into(),
            lpszClassName: DEFERRED_CLIPBOARD_WINDOW_CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly from the second time on.
        RegisterClassExW(&window_class);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            DEFERRED_CLIPBOARD_WINDOW_CLASS_NAME,
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(module_instance.into()),
            None,
        )
    }
}

fn identify_clipboard_reader(target_process_id: u32) -> ClipboardReader {
    let reading_window = unsafe { GetOpenClipboardWindow() };
    if reading_window.is_ok_and(|window| process_id_of_window(window) == target_process_id) {
        ClipboardReader::PasteTarget
    } else {
        ClipboardReader::Unknown
    }
}

unsafe extern "system" fn deferred_clipboard_procedure(
    window: HWND,
    message_id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let lent_text = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) as *const LentText };
    let Some(lent_text) = (unsafe { lent_text.as_ref() }) else {
        return unsafe { DefWindowProcW(window, message_id, wparam, lparam) };
    };
    match message_id {
        // The reading application has already opened the clipboard.
        WM_RENDERFORMAT => {
            place_bytes_on_open_clipboard(wparam.0 as u32, &lent_text.bytes);
            if lent_text.first_reader.get().is_none() {
                let reader = identify_clipboard_reader(lent_text.target_process_id);
                lent_text.first_reader.set(Some(reader));
            }
            LRESULT(0)
        }
        WM_RENDERALLFORMATS => {
            if let Some(_clipboard_guard) = ScopedClipboardGuard::try_open_for(window)
                && unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == window)
            {
                place_bytes_on_open_clipboard(u32::from(CF_UNICODETEXT.0), &lent_text.bytes);
            }
            LRESULT(0)
        }
        WM_DESTROYCLIPBOARD => {
            lent_text.is_replaced.set(true);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message_id, wparam, lparam) },
    }
}
