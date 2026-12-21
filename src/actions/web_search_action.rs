//! Searches the selected text in the user's default web browser.

use crate::actions::selection_action::{ActionDescriptor, ActionEffect, SelectionAction};
use crate::constants::action_constants::{ACTION_ID_WEB_SEARCH, DEFAULT_WEB_SEARCH_URL_PREFIX};
use crate::constants::layout_metrics::MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT;
use crate::constants::theme_palette::GLYPH_WEB_SEARCH;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct WebSearchAction;

impl WebSearchAction {
    pub fn build_search_url(raw_query: &str) -> String {
        let truncated_query: String = raw_query
            .trim()
            .chars()
            .take(MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT)
            .collect();
        let encoded_query = percent_encode_query_component(&truncated_query);
        format!("{DEFAULT_WEB_SEARCH_URL_PREFIX}{encoded_query}")
    }
}

impl SelectionAction for WebSearchAction {
    fn identifier(&self) -> &'static str {
        ACTION_ID_WEB_SEARCH
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_web_search
    }

    fn settings_glyph(&self) -> char {
        GLYPH_WEB_SEARCH
    }

    fn evaluate(&self, _context: &SelectionContext, text: &UiText) -> Option<ActionDescriptor> {
        Some(ActionDescriptor::icon_only(
            ACTION_ID_WEB_SEARCH,
            text.tooltip_web_search,
            GLYPH_WEB_SEARCH,
        ))
    }

    fn execute(&self, context: &SelectionContext) -> ActionEffect {
        ActionEffect::OpenUrl(Self::build_search_url(context.trimmed_text()))
    }
}

fn percent_encode_query_component(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for byte in input.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*byte as char);
            }
            b' ' => encoded.push('+'),
            other => {
                encoded.push('%');
                encoded.push(nibble_to_uppercase_hex(other >> 4));
                encoded.push(nibble_to_uppercase_hex(other & 0x0F));
            }
        }
    }
    encoded
}

const fn nibble_to_uppercase_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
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
