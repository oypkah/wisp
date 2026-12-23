//! Abstraction for extracting selected text from an external window.

use windows::Win32::Foundation::HWND;

use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::selection_context::SelectionEditability;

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
}