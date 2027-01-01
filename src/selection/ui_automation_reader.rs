//! Non-intrusive text selection extraction via Windows UI Automation.
//!
//! Reads active `IUIAutomationTextPattern` selections directly without touching
//! the user's clipboard or synthesizing keyboard shortcuts.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationValuePattern, TextPatternRangeEndpoint_End,
    TextPatternRangeEndpoint_Start, TreeScope_Children, UIA_IsReadOnlyAttributeId,
    UIA_IsTextPatternAvailablePropertyId, UIA_TextPatternId, UIA_ValuePatternId,
};

use crate::constants::layout_metrics::{
    FOCUSED_ELEMENT_MAX_ATTEMPTS, MAXIMUM_SELECTION_UTF16_LENGTH, TEXT_FIELD_SEARCH_DEPTH,
};
use crate::domain::geometry::{PhysicalPoint, PhysicalRect};
use crate::domain::selection_context::SelectionEditability;
use crate::selection::selection_reader::{CapturedSelection, SelectionGesture, SelectionReader};

pub struct UiAutomationSelectionReader;

impl UiAutomationSelectionReader {
    pub fn new() -> Self {
        Self
    }

    /// Asks whether the control with keyboard focus accepts typing.
    fn query_focused_editability() -> SelectionEditability {
        unsafe {
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .and_then(|automation| automation.GetFocusedElement())
                .map_or(SelectionEditability::Unknown, |element| {
                    Self::query_value_editability(&element)
                })
        }
    }

    /// Asks whether the text selected with `gesture` can be replaced by typing. Firefox
    /// does not know the focused field until the focus moves, so the one under the mouse
    /// is asked as well.
    pub fn query_selection_editability(gesture: SelectionGesture) -> SelectionEditability {
        match gesture {
            SelectionGesture::Mouse { start_point, .. } if Self::is_text_field_at(start_point) => {
                SelectionEditability::Editable
            }
            _ => Self::query_focused_editability(),
        }
    }

    /// Asks whether typing is possible where the mouse is.
    pub fn is_text_field_at(point: PhysicalPoint) -> bool {
        let automation = unsafe {
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        };
        automation.is_ok_and(|automation| {
            (0..FOCUSED_ELEMENT_MAX_ATTEMPTS).any(|_| {
                Self::query_editability_at(&automation, point) == SelectionEditability::Editable
            })
        })
    }

    /// Asks whether the mouse points to the text that typing would replace.
    pub fn is_selection_at(point: PhysicalPoint) -> bool {
        let automation = unsafe {
            CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
        };
        automation.is_ok_and(|automation| {
            let contains_point = |selection: CapturedSelection| {
                selection.visible_areas.iter().flatten().any(|area| area.contains(point))
            };
            Self::read_focused_selection(&automation).is_some_and(contains_point)
                || Self::elements_around(&automation, Self::element_at(&automation, point))
                    .filter_map(|element| Self::extract_from_element(&automation, &element))
                    .any(contains_point)
        })
    }

    fn element_at(
        automation: &IUIAutomation,
        point: PhysicalPoint,
    ) -> Option<IUIAutomationElement> {
        unsafe { automation.ElementFromPoint(POINT { x: point.x, y: point.y }) }.ok()
    }

    /// Starts with the element itself. The one at a point can be a part of the text
    /// field, such as a paragraph.
    fn elements_around(
        automation: &IUIAutomation,
        element: Option<IUIAutomationElement>,
    ) -> impl Iterator<Item = IUIAutomationElement> {
        let walker = unsafe { automation.ControlViewWalker() }.ok();
        std::iter::successors(element, move |element| unsafe {
            walker.as_ref()?.GetParentElement(element).ok()
        })
        .take(TEXT_FIELD_SEARCH_DEPTH)
    }

    /// Asks the elements around the point until one of them knows. In Visual Studio the
    /// point belongs to the frame of the editor, so in the end those inside it are asked.
    fn query_editability_at(
        automation: &IUIAutomation,
        point: PhysicalPoint,
    ) -> SelectionEditability {
        let screen_point = POINT { x: point.x, y: point.y };
        let element = Self::element_at(automation, point);
        let enclosed_text = std::iter::once_with(|| {
            Self::find_text_inside(automation, element.as_ref()?, point)
        });
        Self::elements_around(automation, element.clone())
            .chain(enclosed_text.flatten())
            .map(|element| {
                let text_range = unsafe {
                    element
                        .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                        .and_then(|text_pattern| text_pattern.RangeFromPoint(screen_point))
                };
                match text_range {
                    Ok(text_range) => Self::query_editability(&element, &text_range),
                    Err(_) => Self::query_value_editability(&element),
                }
            })
            .find(|editability| *editability != SelectionEditability::Unknown)
            .unwrap_or(SelectionEditability::Unknown)
    }

    fn find_text_inside(
        automation: &IUIAutomation,
        element: &IUIAutomationElement,
        point: PhysicalPoint,
    ) -> Option<IUIAutomationElement> {
        let text_element = unsafe {
            let has_text = automation
                .CreatePropertyCondition(
                    UIA_IsTextPatternAvailablePropertyId,
                    &VARIANT::from(true),
                )
                .ok()?;
            element.FindFirst(TreeScope_Children, &has_text).ok()?
        };
        let area = unsafe { text_element.CurrentBoundingRectangle() }.ok()?;
        PhysicalRect::new(area.left, area.top, area.right, area.bottom)
            .contains(point)
            .then_some(text_element)
    }

    fn query_value_editability(element: &IUIAutomationElement) -> SelectionEditability {
        let is_read_only = unsafe {
            element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .and_then(|value_pattern| value_pattern.CurrentIsReadOnly())
        };
        is_read_only.map_or(SelectionEditability::Unknown, |is_read_only| {
            Self::editability_from_read_only_flag(is_read_only.as_bool())
        })
    }

    /// The text's own read-only flag is the most precise: a web page and a text
    /// box inside it report different values. Mixed selections have no flag.
    fn query_editability(
        element: &IUIAutomationElement,
        text_range: &IUIAutomationTextRange,
    ) -> SelectionEditability {
        let read_only_flag = unsafe { text_range.GetAttributeValue(UIA_IsReadOnlyAttributeId) }
            .and_then(|value| bool::try_from(&value));
        match read_only_flag {
            Ok(is_read_only) => Self::editability_from_read_only_flag(is_read_only),
            Err(_) => Self::query_value_editability(element),
        }
    }

    const fn editability_from_read_only_flag(is_read_only: bool) -> SelectionEditability {
        if is_read_only {
            SelectionEditability::ReadOnly
        } else {
            SelectionEditability::Editable
        }
    }

    /// One rectangle for each visible line.
    fn query_visible_areas(
        automation: &IUIAutomation,
        text_range: &IUIAutomationTextRange,
    ) -> Option<Vec<PhysicalRect>> {
        unsafe {
            let packed_areas = text_range.GetBoundingRectangles().ok()?;
            let mut areas: *mut RECT = std::ptr::null_mut();
            let area_count = automation.SafeArrayToRectNativeArray(packed_areas, &mut areas);
            let _ = SafeArrayDestroy(packed_areas);
            let area_count = usize::try_from(area_count.ok()?).ok()?;
            if areas.is_null() {
                return Some(Vec::new());
            }
            let visible_areas = std::slice::from_raw_parts(areas, area_count)
                .iter()
                .map(|area| PhysicalRect::new(area.left, area.top, area.right, area.bottom))
                .collect();
            CoTaskMemFree(Some(areas.cast()));
            Some(visible_areas)
        }
    }

    /// The text of a range without the line number that Visual Studio puts in front
    /// of it for screen readers, even if nothing is selected.
    fn query_text(text_range: &IUIAutomationTextRange, maximum_length: i32) -> Option<String> {
        let text = String::from_utf16_lossy(&unsafe { text_range.GetText(maximum_length) }.ok()?);
        let Some(line_number) = find_possible_line_number(&text) else {
            return Some(text);
        };
        let empty_range_text = unsafe {
            text_range.Clone().and_then(|empty_range| {
                empty_range.MoveEndpointByRange(
                    TextPatternRangeEndpoint_End,
                    text_range,
                    TextPatternRangeEndpoint_Start,
                )?;
                empty_range.GetText(maximum_length)
            })
        };
        let is_added = empty_range_text.is_ok_and(|added_text| added_text == line_number);
        Some(if is_added { text[line_number.len()..].to_string() } else { text })
    }

    fn read_focused_selection(automation: &IUIAutomation) -> Option<CapturedSelection> {
        (0..FOCUSED_ELEMENT_MAX_ATTEMPTS).find_map(|_| {
            let focused_element = unsafe { automation.GetFocusedElement() }.ok()?;
            Self::extract_from_element(automation, &focused_element)
        })
    }

    fn extract_from_element(
        automation: &IUIAutomation,
        element: &IUIAutomationElement,
    ) -> Option<CapturedSelection> {
        unsafe {
            let text_pattern: IUIAutomationTextPattern =
                element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let ranges = text_pattern.GetSelection().ok()?;
            let range_count = ranges.Length().ok()?;
            if range_count <= 0 {
                return None;
            }

            // One unit past the limit, so an oversized selection is recognized and
            // rejected by `SelectionContext` instead of being silently cut short.
            let requested_length = MAXIMUM_SELECTION_UTF16_LENGTH as i32 + 1;
            let mut combined_selection = String::new();
            let mut editability = SelectionEditability::Unknown;
            let mut visible_areas = Some(Vec::new());
            for range_index in 0..range_count {
                if let Ok(text_range) = ranges.GetElement(range_index)
                    && let Some(segment) = Self::query_text(&text_range, requested_length)
                    && !segment.is_empty()
                {
                    if combined_selection.is_empty() {
                        editability = Self::query_editability(element, &text_range);
                    } else {
                        combined_selection.push('\n');
                    }
                    combined_selection.push_str(&segment);
                    visible_areas = visible_areas
                        .zip(Self::query_visible_areas(automation, &text_range))
                        .map(|(known_areas, further_areas)| [known_areas, further_areas].concat());
                }
            }

            (!combined_selection.trim().is_empty()).then_some(CapturedSelection {
                text: combined_selection,
                editability,
                visible_areas,
            })
        }
    }
}

/// Digits and a space at the start of a single line, which may include its line
/// break. Only the application knows whether they are part of the text.
fn find_possible_line_number(text: &str) -> Option<&str> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let digit_count = line.bytes().take_while(u8::is_ascii_digit).count();
    let is_possible =
        digit_count > 0 && line[digit_count..].starts_with(' ') && !line.contains(['\r', '\n']);
    is_possible.then(|| &line[..=digit_count])
}

impl SelectionReader for UiAutomationSelectionReader {
    fn read_selection(
        &self,
        _source_window: HWND,
        gesture: SelectionGesture,
    ) -> Option<CapturedSelection> {
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;

            let focused_selection = Self::read_focused_selection(&automation);
            if focused_selection.is_some() {
                return focused_selection;
            }

            // Keys only select text where the keyboard focus is.
            let SelectionGesture::Mouse { start_point, cursor_point, .. } = gesture else {
                return None;
            };
            Self::element_at(&automation, cursor_point)
                .and_then(|hovered_element| Self::extract_from_element(&automation, &hovered_element))
                .or_else(|| {
                    // Farther away, another selection could be found.
                    Self::elements_around(&automation, Self::element_at(&automation, start_point))
                        .filter_map(|element| Self::extract_from_element(&automation, &element))
                        .find(|selection| selection.is_touched_by([start_point, cursor_point]))
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_number_can_only_be_in_front_of_a_single_line() {
        assert_eq!(find_possible_line_number("1 1.250 + %20"), Some("1 "));
        assert_eq!(find_possible_line_number("1 1.250 + %20\r\n"), Some("1 "));
        assert_eq!(find_possible_line_number("12 "), Some("12 "));
        assert_eq!(find_possible_line_number("1.250 + %20"), None);
        assert_eq!(find_possible_line_number("12"), None);
        assert_eq!(find_possible_line_number("word"), None);
        assert_eq!(find_possible_line_number("1 apple\r\n2 pears"), None);
        assert_eq!(find_possible_line_number("1 apple\r\n\r\n"), None);
    }
}
