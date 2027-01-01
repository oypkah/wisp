//! Puts the user's clipboard contents back when a slow application carries out
//! the simulated copy only after Wisp has given up on reading the selection.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, QS_ALLINPUT,
};

use crate::constants::layout_metrics::{MAXIMUM_LATE_COPY_WAIT_MS, OWN_COPY_AFTER_CLICK_MS};
use crate::platform::deferred_clipboard_text::create_message_window;
use crate::platform::keyboard_state::is_key_held;
use crate::platform::mouse_selection_detector::MouseSelectionDetector;
use crate::platform::system_clipboard::{
    ClipboardSnapshot, current_clipboard_sequence_number, wait_for_copy_completion,
};
use crate::platform::wake_signal::WakeSignal;

pub struct LateClipboardCopy {
    previous_contents: ClipboardSnapshot,
    /// Changes with the contents of the clipboard.
    sequence_number: u32,
    /// More than one if the user has selected text again in the meantime.
    expected_copies: usize,
    started_at_ms: u64,
    deadline: Instant,
}

impl LateClipboardCopy {
    /// `sequence_number` belongs to `previous_contents`.
    pub fn expect(
        previous_contents: ClipboardSnapshot,
        sequence_number: u32,
        expected_copies: usize,
    ) -> Self {
        Self {
            previous_contents,
            sequence_number,
            expected_copies,
            started_at_ms: unsafe { GetTickCount64() },
            deadline: Instant::now() + Duration::from_millis(MAXIMUM_LATE_COPY_WAIT_MS),
        }
    }

    pub const fn expected_copies(&self) -> usize {
        self.expected_copies
    }

    /// Wisp has copied `text` for the user, so a late copy must not replace it, and the
    /// contents from before must not come back.
    pub fn protect_text(self, text: &str) -> Self {
        Self {
            previous_contents: ClipboardSnapshot::of_text(text),
            sequence_number: current_clipboard_sequence_number(),
            ..self
        }
    }

    /// Blocks until every copy has arrived, for a limited time. Returns itself if
    /// `interruption` was set first. Windows wakes the thread, so waiting uses no CPU.
    pub fn wait(self, interruption: WakeSignal) -> Option<Self> {
        let Ok(listener_window) = create_message_window() else {
            return None;
        };
        // If this fails, the clipboard is still checked at the deadline.
        let _ = unsafe { AddClipboardFormatListener(listener_window) };
        let unfinished = self.handle_changes(interruption);
        unsafe {
            let _ = DestroyWindow(listener_window);
        }
        unfinished
    }

    fn handle_changes(mut self, interruption: WakeSignal) -> Option<Self> {
        let mut message = MSG::default();
        loop {
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            self = self.put_back_if_replaced()?;
            // Rounded up, because a wait of zero would not block.
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            let remaining_ms = remaining.as_millis() as u32 + 1;
            let wait_result = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&[interruption.handle()]),
                    remaining_ms,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };
            if wait_result == WAIT_OBJECT_0 {
                return Some(self);
            }
            if wait_result == WAIT_FAILED {
                return None;
            }
        }
    }

    /// Returns `None` when there is nothing left to wait for.
    pub fn put_back_if_replaced(mut self) -> Option<Self> {
        if current_clipboard_sequence_number() != self.sequence_number {
            if self.is_users_own_copy() {
                return None;
            }
            wait_for_copy_completion();
            self.previous_contents.restore();
            self.sequence_number = current_clipboard_sequence_number();
            self.expected_copies -= 1;
        }
        (self.expected_copies > 0 && Instant::now() < self.deadline).then_some(self)
    }

    /// People copy with `Ctrl` or by clicking a menu or a button, also one of Wisp.
    fn is_users_own_copy(&self) -> bool {
        let last_click_ms = MouseSelectionDetector::latest_click_timestamp_ms();
        is_key_held(u32::from(VK_CONTROL.0))
            || is_copied_with_click(last_click_ms, self.started_at_ms, unsafe { GetTickCount64() })
    }
}

/// Earlier clicks belong to the selection that Wisp has tried to read.
const fn is_copied_with_click(last_click_ms: u64, started_at_ms: u64, now_ms: u64) -> bool {
    last_click_ms > started_at_ms && now_ms.saturating_sub(last_click_ms) <= OWN_COPY_AFTER_CLICK_MS
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::platform::system_clipboard::{
        read_clipboard_unicode_text, write_clipboard_unicode_text,
    };

    #[test]
    fn only_a_recent_click_can_have_copied_something() {
        assert!(is_copied_with_click(1_200, 1_000, 1_250));
        assert!(!is_copied_with_click(1_200, 1_000, 3_000));
        assert!(!is_copied_with_click(900, 1_000, 1_050));
        assert!(!is_copied_with_click(0, 1_000, 1_050));
    }

    /// Overwrites the real clipboard, so it only runs on request:
    /// `cargo test -- --ignored`
    #[test]
    #[ignore = "uses the real system clipboard"]
    fn late_copies_are_replaced_with_the_previous_contents() {
        let user_contents = ClipboardSnapshot::capture().expect("clipboard can be backed up");
        assert!(write_clipboard_unicode_text("previous"));
        let previous_contents = ClipboardSnapshot::capture().expect("text can be backed up");
        let expected =
            LateClipboardCopy::expect(previous_contents, current_clipboard_sequence_number(), 2);

        let interruption = WakeSignal::new();
        interruption.set();
        let expected = expected.wait(interruption);
        let was_interrupted = expected.is_some();

        let slow_application = thread::spawn(|| {
            for text in ["first", "second"] {
                thread::sleep(Duration::from_millis(300));
                write_clipboard_unicode_text(text);
            }
        });
        let is_finished = expected.and_then(|expected| expected.wait(interruption)).is_none();
        let has_ended = slow_application.join().is_ok();
        let text = read_clipboard_unicode_text();
        user_contents.restore();

        assert!(was_interrupted && is_finished && has_ended);
        assert_eq!(text.as_deref(), Some("previous"));
    }

    /// Overwrites the real clipboard, so it only runs on request:
    /// `cargo test -- --ignored`
    #[test]
    #[ignore = "uses the real system clipboard"]
    fn text_that_wisp_has_copied_in_the_meantime_stays() {
        let user_contents = ClipboardSnapshot::capture().expect("clipboard can be backed up");
        assert!(write_clipboard_unicode_text("previous"));
        let previous_contents = ClipboardSnapshot::capture().expect("text can be backed up");
        let expected =
            LateClipboardCopy::expect(previous_contents, current_clipboard_sequence_number(), 1);

        assert!(write_clipboard_unicode_text("selected"));
        let expected = expected.protect_text("selected").put_back_if_replaced();
        let text_without_late_copy = read_clipboard_unicode_text();
        assert!(write_clipboard_unicode_text("late"));
        let is_finished = expected.and_then(LateClipboardCopy::put_back_if_replaced).is_none();
        let text_after_late_copy = read_clipboard_unicode_text();
        user_contents.restore();

        assert!(is_finished);
        assert_eq!(text_without_late_copy.as_deref(), Some("selected"));
        assert_eq!(text_after_late_copy.as_deref(), Some("selected"));
    }
}
