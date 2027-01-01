//! Immutable context representing a captured text selection.

use crate::constants::layout_metrics::MAXIMUM_SELECTION_UTF16_LENGTH;
use crate::domain::geometry::PhysicalPoint;

/// Whether the selected text can be changed where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionEditability {
    Editable,
    ReadOnly,
    /// The source application does not say. The bar only offers changes then if the
    /// application shows a text cursor.
    #[default]
    Unknown,
}

impl SelectionEditability {
    /// Without a text cursor, nobody could type there.
    pub fn without_text_cursor(self) -> Self {
        match self {
            Self::Unknown => Self::ReadOnly,
            Self::Editable | Self::ReadOnly => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionContext {
    raw_text: String,
    trimmed_text: String,
    anchor_screen_point: PhysicalPoint,
    editability: SelectionEditability,
    is_copied: bool,
}

impl SelectionContext {
    /// Creates a validated selection context if the captured text contains at
    /// least one non-whitespace character and fits within safety bounds.
    pub fn try_new(captured_text: String, anchor_screen_point: PhysicalPoint) -> Option<Self> {
        let trimmed_slice = captured_text.trim();
        if trimmed_slice.is_empty() {
            return None;
        }

        // Measured before trimming: a reader that hit its limit returns more than
        // the maximum, and trimming must not make cut-off text look complete.
        if captured_text.encode_utf16().count() > MAXIMUM_SELECTION_UTF16_LENGTH {
            return None;
        }

        let trimmed_text = trimmed_slice.to_string();
        Some(Self {
            raw_text: captured_text,
            trimmed_text,
            anchor_screen_point,
            editability: SelectionEditability::Unknown,
            is_copied: false,
        })
    }

    pub fn with_editability(mut self, editability: SelectionEditability) -> Self {
        self.editability = editability;
        self
    }

    pub fn editability(&self) -> SelectionEditability {
        self.editability
    }

    pub fn with_copied_state(mut self, is_copied: bool) -> Self {
        self.is_copied = is_copied;
        self
    }

    /// Whether the text was copied as soon as it was selected.
    pub fn is_copied(&self) -> bool {
        self.is_copied
    }

    pub fn can_be_edited(&self) -> bool {
        self.editability != SelectionEditability::ReadOnly
    }

    /// Puts back the spaces around the selection, which word processors include
    /// when a word is double-clicked.
    pub fn with_surrounding_whitespace(&self, replacement: &str) -> String {
        let leading_length = self.raw_text.len() - self.raw_text.trim_start().len();
        let trailing_start = self.raw_text.trim_end().len();
        let leading = &self.raw_text[..leading_length];
        let trailing = &self.raw_text[trailing_start..];
        format!("{leading}{replacement}{trailing}")
    }

    pub fn raw_text(&self) -> &str {
        &self.raw_text
    }

    pub fn trimmed_text(&self) -> &str {
        &self.trimmed_text
    }

    pub fn anchor_screen_point(&self) -> PhysicalPoint {
        self.anchor_screen_point
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_not_editable_without_any_sign_of_it() {
        let without_cursor = SelectionEditability::without_text_cursor;
        assert_eq!(without_cursor(SelectionEditability::Unknown), SelectionEditability::ReadOnly);
        // Many applications draw a text cursor of their own.
        assert_eq!(without_cursor(SelectionEditability::Editable), SelectionEditability::Editable);
    }

    #[test]
    fn empty_or_whitespace_only_selections_are_rejected() {
        let point = PhysicalPoint::new(100, 100);
        assert!(SelectionContext::try_new(String::new(), point).is_none());
        assert!(SelectionContext::try_new("   \r\n\t  ".to_string(), point).is_none());
    }

    #[test]
    fn selections_over_the_limit_are_rejected_instead_of_truncated() {
        let point = PhysicalPoint::new(0, 0);
        let at_limit = "a".repeat(MAXIMUM_SELECTION_UTF16_LENGTH);
        assert!(SelectionContext::try_new(at_limit.clone(), point).is_some());
        assert!(SelectionContext::try_new(format!("{at_limit} "), point).is_none());
    }

    #[test]
    fn valid_selection_preserves_raw_and_trimmed_views() {
        let point = PhysicalPoint::new(250, 400);
        let context = SelectionContext::try_new("  hello world  ".to_string(), point)
            .expect("valid selection should succeed");
        assert_eq!(context.raw_text(), "  hello world  ");
        assert_eq!(context.trimmed_text(), "hello world");
        assert_eq!(context.anchor_screen_point(), point);
    }
}
