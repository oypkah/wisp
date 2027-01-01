//! Safe clipboard-backed selection fallback for custom windows lacking UIAutomation.
//!
//! Protected by two strict guards:
//! 1. Never runs against terminal/shell windows where `Ctrl+C` sends `SIGINT`.
//! 2. Never runs unless the OS cursor was the text-selection `IDC_IBEAM` at the
//!    start or the end of the gesture, or the user has asked for the bar with the shortcut. Keys such as `Shift`
//!    with an arrow also select cells and files, which nobody wants copied.
//!
//! The previous clipboard contents (text, images, files) are restored afterwards.
//! If they cannot be backed up, the copy shortcut is never sent. If a slow
//! application copies only after the selection has been given up, they are
//! restored then.

use std::cell::RefCell;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HWND;

use crate::constants::keyboard_selection_constants::{
    SHORTCUT_RELEASE_MAX_ATTEMPTS, SHORTCUT_RELEASE_POLL_INTERVAL_MS,
};
use crate::constants::layout_metrics::{
    CLIPBOARD_COPY_MAX_ATTEMPTS, CLIPBOARD_COPY_POLL_INTERVAL_MS,
};
use crate::platform::display_environment::resolve_copy_shortcut_target_class;
use crate::platform::late_clipboard_copy::LateClipboardCopy;
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, are_interfering_modifiers_pressed,
    current_clipboard_sequence_number, is_line_copied_without_selection,
    read_clipboard_unicode_text, send_editing_shortcut, wait_for_copy_completion,
};
use crate::platform::wake_signal::WakeSignal;
use crate::selection::selection_reader::{CapturedSelection, SelectionGesture, SelectionReader};
use crate::selection::ui_automation_reader::UiAutomationSelectionReader;

#[derive(Default)]
pub struct ClipboardFallbackReader {
    late_copy: RefCell<Option<LateClipboardCopy>>,
}

impl ClipboardFallbackReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns how many simulated copies an application has not carried out yet.
    fn finish_late_copy(&self) -> usize {
        let late_copy = self.late_copy.take().and_then(LateClipboardCopy::put_back_if_replaced);
        late_copy.map_or(0, |late_copy| late_copy.expected_copies())
    }
}

/// The modifiers of the shortcut would turn the simulated copy into another one.
fn wait_for_released_shortcut() -> bool {
    (0..SHORTCUT_RELEASE_MAX_ATTEMPTS).any(|_| {
        let is_released = !are_interfering_modifiers_pressed();
        if !is_released {
            thread::sleep(Duration::from_millis(SHORTCUT_RELEASE_POLL_INTERVAL_MS));
        }
        is_released
    })
}

impl SelectionReader for ClipboardFallbackReader {
    fn read_selection(
        &self,
        source_window: HWND,
        gesture: SelectionGesture,
    ) -> Option<CapturedSelection> {
        let is_allowed = match gesture {
            SelectionGesture::Mouse { is_on_text, .. } => {
                // `Shift` is still held after it has extended the selection.
                is_on_text && wait_for_released_shortcut()
            }
            SelectionGesture::Shortcut => wait_for_released_shortcut(),
            SelectionGesture::SelectionKeys => false,
        };
        if !is_allowed {
            return None;
        }
        let target_class = resolve_copy_shortcut_target_class(source_window)?;

        let earlier_copies = self.finish_late_copy();
        let previous_contents = ClipboardSnapshot::capture()?;
        let initial_sequence_number = current_clipboard_sequence_number();

        if !send_editing_shortcut(EditingShortcut::copy_for_window_class(&target_class)) {
            return None;
        }

        let mut sequence_changed = false;
        for _ in 0..CLIPBOARD_COPY_MAX_ATTEMPTS {
            thread::sleep(Duration::from_millis(CLIPBOARD_COPY_POLL_INTERVAL_MS));
            if current_clipboard_sequence_number() != initial_sequence_number {
                sequence_changed = true;
                break;
            }
        }

        if !sequence_changed {
            self.late_copy.replace(Some(LateClipboardCopy::expect(
                previous_contents,
                initial_sequence_number,
                earlier_copies + 1,
            )));
            return None;
        }

        wait_for_copy_completion();
        // Checked after reading, because the text can only be read once the
        // application has placed all formats.
        let captured_text =
            read_clipboard_unicode_text().filter(|_| !is_line_copied_without_selection());

        previous_contents.restore();
        // This may have been the earlier copy, so there is still one to come.
        if earlier_copies > 0 {
            self.late_copy.replace(Some(LateClipboardCopy::expect(
                previous_contents,
                current_clipboard_sequence_number(),
                earlier_copies,
            )));
        }

        captured_text.map(|text| CapturedSelection {
            text,
            editability: UiAutomationSelectionReader::query_selection_editability(gesture),
            visible_areas: None,
        })
    }

    fn wait_for_late_answer(&self, interruption: WakeSignal) -> bool {
        let late_copy = self.late_copy.take().and_then(|late_copy| late_copy.wait(interruption));
        let is_interrupted = late_copy.is_some();
        self.late_copy.replace(late_copy);
        is_interrupted
    }

    fn is_waiting_for_late_answer(&self) -> bool {
        self.late_copy.borrow().is_some()
    }

    fn stop_waiting_for_late_answer(&self) {
        self.finish_late_copy();
    }

    fn protect_copied_text(&self, text: &str) {
        let late_copy = self.late_copy.take().map(|late_copy| late_copy.protect_text(text));
        self.late_copy.replace(late_copy);
    }
}
