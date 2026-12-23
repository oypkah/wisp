//! Safe clipboard-backed selection fallback for custom windows lacking UIAutomation.
//!
//! Protected by two strict guards:
//! 1. Never runs against terminal/shell windows where `Ctrl+C` sends `SIGINT`.
//! 2. Never runs unless the OS cursor is currently the text-selection `IDC_IBEAM`
//!    or the user has asked for the bar with the shortcut. Keys such as `Shift`
//!    with an arrow also select cells and files, which nobody wants copied.
//!
//! The previous clipboard contents (text, images, files) are restored afterwards.
//! If they cannot be backed up, the copy shortcut is never sent.

use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HWND;

use crate::constants::keyboard_selection_constants::{
    SHORTCUT_RELEASE_MAX_ATTEMPTS, SHORTCUT_RELEASE_POLL_INTERVAL_MS,
};
use crate::constants::layout_metrics::{
    CLIPBOARD_COPY_MAX_ATTEMPTS, CLIPBOARD_COPY_POLL_INTERVAL_MS,
};
use crate::platform::display_environment::{
    is_text_ibeam_cursor_active, resolve_copy_shortcut_target_class,
};
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, are_interfering_modifiers_pressed,
    current_clipboard_sequence_number, is_line_copied_without_selection,
    read_clipboard_unicode_text, send_editing_shortcut,
};
use crate::selection::selection_reader::{CapturedSelection, SelectionGesture, SelectionReader};
use crate::selection::ui_automation_reader::UiAutomationSelectionReader;

pub struct ClipboardFallbackReader;

impl ClipboardFallbackReader {
    pub fn new() -> Self {
        Self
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
            SelectionGesture::Mouse { .. } => is_text_ibeam_cursor_active(),
            SelectionGesture::Shortcut => wait_for_released_shortcut(),
            SelectionGesture::SelectionKeys => false,
        };
        if !is_allowed {
            return None;
        }
        let target_class = resolve_copy_shortcut_target_class(source_window)?;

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
            return None;
        }

        // Checked after reading, because the text can only be read once the
        // application has placed all formats.
        let captured_text =
            read_clipboard_unicode_text().filter(|_| !is_line_copied_without_selection());

        previous_contents.restore();

        captured_text.map(|text| CapturedSelection {
            text,
            editability: UiAutomationSelectionReader::query_focused_editability(),
            visible_areas: None,
        })
    }
}
