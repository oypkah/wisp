//! Searches the selected text in the user's default web browser.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_WEB_SEARCH, DEFAULT_WEB_SEARCH_URL_PREFIX};
use crate::constants::layout_metrics::MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT;
use crate::constants::theme_palette::GLYPH_WEB_SEARCH;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::domain::url_encoding::percent_encode_query;
use crate::localization::ui_text::UiText;

pub struct WebSearchAction;

impl WebSearchAction {
    pub fn build_search_url(raw_query: &str) -> String {
        let truncated_query: String = raw_query
            .trim()
            .chars()
            .take(MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT)
            .collect();
        let encoded_query = percent_encode_query(&truncated_query);
        format!("{DEFAULT_WEB_SEARCH_URL_PREFIX}{encoded_query}")
    }
}

impl SelectionAction for WebSearchAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_WEB_SEARCH
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_web_search
    }

    fn settings_glyph(&self) -> char {
        GLYPH_WEB_SEARCH
    }

    fn evaluate(
        &self,
        _context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        Some(ActionDescriptor::icon_only(
            ACTION_ID_WEB_SEARCH,
            environment.text.tooltip_web_search,
            GLYPH_WEB_SEARCH,
        ))
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::OpenUrl(Self::build_search_url(context.trimmed_text()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_spaces_and_special_characters_in_search_query() {
        assert_eq!(
            WebSearchAction::build_search_url("rust C# & win32"),
            "https://www.google.com/search?q=rust+C%23+%26+win32"
        );
    }
}
