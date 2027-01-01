//! Abstraction for extracting selected text from an external window.

use windows::Win32::Foundation::HWND;

use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::selection_context::SelectionEditability;
use crate::platform::wake_signal::WakeSignal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedSelection {
    pub text: String,
    pub editability: SelectionEditability,
    /// Where the text is on the screen; empty when it is scrolled out of view.
    /// `None` when the application does not tell.
    pub visible_areas: Option<Vec<PhysicalRect>>,
}

/// How the user has selected the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionGesture {
    Mouse {
        /// Where the mouse button was pressed.
        start_point: PhysicalPoint,
        cursor_point: PhysicalPoint,
        /// Whether the mouse cursor pointed to text at the start or at the end.
        is_on_text: bool,
    },
    /// The shortcut asks for text that is already selected.
    Shortcut,
    /// Keys such as `Shift` with an arrow, noticed by the keyboard hook.
    SelectionKeys,
}

pub trait SelectionReader: Send {
    fn read_selection(
        &self,
        source_window: HWND,
        gesture: SelectionGesture,
    ) -> Option<CapturedSelection>;

    /// Cleans up when an application answers only after its selection has been
    /// given up. Returns `true` if `interruption` was set before that was finished.
    fn wait_for_late_answer(&self, _interruption: WakeSignal) -> bool {
        false
    }

    /// Something else is about to use the clipboard.
    fn stop_waiting_for_late_answer(&self) {}

    /// Wisp has just copied `text` for the user, which a late answer must not replace.
    fn protect_copied_text(&self, _text: &str) {}
}

/// Evaluates an ordered chain of [`SelectionReader`] strategies, returning the
/// first non-empty text selection discovered.
pub struct FallbackChainSelectionReader {
    readers: Vec<Box<dyn SelectionReader>>,
}

impl FallbackChainSelectionReader {
    pub fn new(readers: Vec<Box<dyn SelectionReader>>) -> Self {
        Self { readers }
    }
}

impl SelectionReader for FallbackChainSelectionReader {
    fn read_selection(
        &self,
        source_window: HWND,
        gesture: SelectionGesture,
    ) -> Option<CapturedSelection> {
        self.readers
            .iter()
            .filter_map(|reader| reader.read_selection(source_window, gesture))
            .find(|captured| !captured.text.trim().is_empty())
    }

    fn wait_for_late_answer(&self, interruption: WakeSignal) -> bool {
        self.readers.iter().any(|reader| reader.wait_for_late_answer(interruption))
    }

    fn stop_waiting_for_late_answer(&self) {
        for reader in &self.readers {
            reader.stop_waiting_for_late_answer();
        }
    }

    fn protect_copied_text(&self, text: &str) {
        for reader in &self.readers {
            reader.protect_copied_text(text);
        }
    }
}