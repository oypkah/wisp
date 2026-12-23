//! Recognizes gestures that select nothing while older text is still selected,
//! such as moving the window or dragging its scroll bar.

use crate::constants::layout_metrics::SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX;
use crate::domain::geometry::PhysicalPoint;
use crate::selection::selection_reader::CapturedSelection;

#[derive(Default)]
pub struct StaleSelectionFilter {
    last_selection: Option<KnownSelection>,
}

struct KnownSelection {
    window_handle: isize,
    text: String,
}

impl StaleSelectionFilter {
    /// A selection is only stale if it was already there after the last gesture
    /// and the mouse has not touched it since. Anything in doubt counts as new.
    pub fn is_stale(
        &mut self,
        window_handle: isize,
        captured: &CapturedSelection,
        gesture_points: [PhysicalPoint; 2],
    ) -> bool {
        let Some(visible_areas) = &captured.visible_areas else {
            return false;
        };
        let is_touched = visible_areas.iter().any(|area| {
            let touch_area = area.expanded(SELECTION_TOUCH_TOLERANCE_PHYSICAL_PX);
            gesture_points.iter().any(|point| touch_area.contains(*point))
        });
        let is_known = self.last_selection.as_ref().is_some_and(|known| {
            known.window_handle == window_handle && known.text == captured.text
        });
        if is_known && !is_touched {
            return true;
        }

        self.remember(window_handle, captured);
        false
    }

    /// Without an area, a later gesture could not be told apart from this one.
    pub fn remember(&mut self, window_handle: isize, captured: &CapturedSelection) {
        let has_area = captured.visible_areas.as_ref().is_some_and(|areas| !areas.is_empty());
        self.last_selection = has_area.then(|| KnownSelection {
            window_handle,
            text: captured.text.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalRect;
    use crate::domain::selection_context::SelectionEditability;

    const WINDOW: isize = 1;
    const ON_THE_TEXT: [PhysicalPoint; 2] = [PhysicalPoint::new(10, 110), PhysicalPoint::new(90, 110)];
    const ON_THE_TITLE_BAR: [PhysicalPoint; 2] = [PhysicalPoint::new(50, 10), PhysicalPoint::new(80, 40)];

    fn captured(text: &str, visible_areas: Option<Vec<PhysicalRect>>) -> CapturedSelection {
        CapturedSelection {
            text: text.to_string(),
            editability: SelectionEditability::Unknown,
            visible_areas,
        }
    }

    fn visible(text: &str) -> CapturedSelection {
        captured(text, Some(vec![PhysicalRect::new(10, 100, 90, 120)]))
    }

    #[test]
    fn moving_the_window_does_not_select_the_text_again() {
        let mut filter = StaleSelectionFilter::default();
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
        assert!(filter.is_stale(WINDOW, &visible("word"), ON_THE_TITLE_BAR));
        assert!(filter.is_stale(WINDOW, &visible("word"), ON_THE_TITLE_BAR));
    }

    #[test]
    fn moving_the_window_does_not_repeat_a_selection_made_with_the_keyboard() {
        let mut filter = StaleSelectionFilter::default();
        filter.remember(WINDOW, &visible("word"));
        assert!(filter.is_stale(WINDOW, &visible("word"), ON_THE_TITLE_BAR));
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
    }

    #[test]
    fn text_scrolled_out_of_view_is_stale() {
        let mut filter = StaleSelectionFilter::default();
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
        assert!(filter.is_stale(WINDOW, &captured("word", Some(Vec::new())), ON_THE_TITLE_BAR));
    }

    #[test]
    fn selecting_the_same_text_again_counts() {
        let mut filter = StaleSelectionFilter::default();
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
    }

    #[test]
    fn other_text_and_other_windows_always_count() {
        let mut filter = StaleSelectionFilter::default();
        assert!(!filter.is_stale(WINDOW, &visible("word"), ON_THE_TEXT));
        assert!(!filter.is_stale(WINDOW, &visible("other"), ON_THE_TITLE_BAR));
        assert!(!filter.is_stale(WINDOW + 1, &visible("other"), ON_THE_TITLE_BAR));
    }

    #[test]
    fn applications_that_report_no_areas_are_never_filtered() {
        for areas in [None, Some(Vec::new())] {
            let mut filter = StaleSelectionFilter::default();
            let selection = captured("word", areas);
            assert!(!filter.is_stale(WINDOW, &selection, ON_THE_TEXT));
            assert!(!filter.is_stale(WINDOW, &selection, ON_THE_TEXT));
        }
    }
}
