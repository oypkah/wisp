//! Joins broken lines and collapses repeated spaces, e.g. in text copied from a PDF.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_CLEAN_WHITESPACE;
use crate::constants::theme_palette::GLYPH_CLEAN_WHITESPACE;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct CleanWhitespaceAction;

impl CleanWhitespaceAction {
    fn has_irregular_whitespace(text: &str) -> bool {
        text.contains(['\n', '\r', '\t']) || text.contains("  ")
    }

    fn collapse_whitespace(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

impl SelectionAction for CleanWhitespaceAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_CLEAN_WHITESPACE
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_clean_whitespace
    }

    fn settings_glyph(&self) -> char {
        GLYPH_CLEAN_WHITESPACE
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        Self::has_irregular_whitespace(context.trimmed_text()).then(|| {
            ActionDescriptor::icon_only(
                ACTION_ID_CLEAN_WHITESPACE,
                environment.text.tooltip_clean_whitespace,
                GLYPH_CLEAN_WHITESPACE,
            )
        })
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::replace_or_copy(context, &Self::collapse_whitespace(context.trimmed_text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;

    fn context(text: &str) -> SelectionContext {
        SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0)).expect("valid text")
    }

    fn environment() -> ActionEnvironment {
        ActionEnvironment::with_text(&ENGLISH)
    }

    #[test]
    fn collapses_line_breaks_tabs_and_repeated_spaces() {
        assert_eq!(
            CleanWhitespaceAction.execute(&context("hello   \n\t  world"), &environment()),
            ActionEffect::ReplaceSelection("hello world".to_string())
        );
    }

    #[test]
    fn is_offered_only_when_there_is_something_to_clean() {
        assert!(CleanWhitespaceAction.evaluate(&context("two  spaces"), &environment()).is_some());
        assert!(CleanWhitespaceAction.evaluate(&context("clean text\r\n"), &environment()).is_none());
    }
}