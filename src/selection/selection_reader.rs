//! Abstraction for extracting selected text from an external window.

use windows::Win32::Foundation::HWND;

use crate::constants::layout_metrics::SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX;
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

impl CapturedSelection {
    pub fn is_touched_by(&self, gesture_points: [PhysicalPoint; 2]) -> bool {
        self.visible_areas.iter().flatten().any(|area| {
            let touch_area = area.expanded(SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX);
            gesture_points.iter().any(|point| touch_area.contains(*point))
        })
    }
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

impl SelectionGesture {
    /// Roughly where the text is, for applications that do not tell. Of a word selected
    /// with a double-click, this is only the part around the mouse.
    pub fn touched_area(self) -> Option<PhysicalRect> {
        match self {
            Self::Mouse { start_point, cursor_point, .. } => Some(
                PhysicalRect::from_corners(start_point, cursor_point)
                    .expanded(SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX),
            ),
            Self::Shortcut | Self::SelectionKeys => None,
        }
    }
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

    /// Whether an application may still change the clipboard.
    fn is_waiting_for_late_answer(&self) -> bool {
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

    fn is_waiting_for_late_answer(&self) -> bool {
        self.readers.iter().any(|reader| reader.is_waiting_for_late_answer())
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