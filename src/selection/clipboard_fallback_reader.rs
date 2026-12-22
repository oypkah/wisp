//! Safe clipboard-backed selection fallback for custom windows lacking UIAutomation.
//!
//! Protected by two strict guards:
//! 1. Never runs against terminal/shell windows where `Ctrl+C` sends `SIGINT`.
//! 2. Never runs unless the OS cursor is currently the text-selection `IDC_IBEAM`.
//!
//! The previous clipboard contents (text, images, files) are restored afterwards.
//! If they cannot be backed up, the copy shortcut is never sent.

use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HWND;

use crate::constants::layout_metrics::{
    CLIPBOARD_COPY_MAX_ATTEMPTS, CLIPBOARD_COPY_POLL_INTERVAL_MS,
};
use crate::domain::geometry::PhysicalPoint;
use crate::platform::display_environment::{
    is_text_ibeam_cursor_active, resolve_copy_shortcut_target_class,
};
use crate::platform::system_clipboard::{
    ClipboardSnapshot, EditingShortcut, current_clipboard_sequence_number,
    read_clipboard_unicode_text, send_editing_shortcut,
};
use crate::selection::selection_reader::{CapturedSelection, SelectionReader};
use crate::selection::ui_automation_reader::UiAutomationSelectionReader;

pub struct ClipboardFallbackReader;

impl ClipboardFallbackReader {
    pub fn new() -> Self {
        Self
    }
}

impl SelectionReader for ClipboardFallbackReader {
    fn read_selection(
        &self,
        source_window: HWND,
        _cursor_point: PhysicalPoint,
    ) -> Option<CapturedSelection> {
        if !is_text_ibeam_cursor_active() {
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

        let captured_text = read_clipboard_unicode_text();

        previous_contents.restore();

        captured_text.map(|text| CapturedSelection {
            text,
            editability: UiAutomationSelectionReader::query_focused_editability(),
            visible_areas: None,
        })
    }
}
