//! Opens Google Translate with the selected text in the default web browser.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::{
    ACTION_ID_TRANSLATE, MAXIMUM_TRANSLATION_QUERY_LENGTH, TRANSLATION_URL_PREFIX,
    TRANSLATION_URL_TEXT_PARAMETER,
};
use crate::constants::theme_palette::GLYPH_TRANSLATE;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::domain::url_encoding::{percent_encode_query, truncate_to_encoded_length};
use crate::localization::ui_text::UiText;

pub struct TranslateAction;

impl TranslateAction {
    /// Google detects the language of `selected_text`.
    fn build_translation_url(selected_text: &str, target_language: &str) -> String {
        let translated_part =
            truncate_to_encoded_length(selected_text, MAXIMUM_TRANSLATION_QUERY_LENGTH);
        let query = percent_encode_query(translated_part);
        format!("{TRANSLATION_URL_PREFIX}{target_language}{TRANSLATION_URL_TEXT_PARAMETER}{query}")
    }
}

impl SelectionAction for TranslateAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_TRANSLATE
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_translate
    }

    fn settings_glyph(&self) -> char {
        GLYPH_TRANSLATE
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        // Numbers and symbols are the same in every language.
        let has_letters = context.trimmed_text().chars().any(char::is_alphabetic);
        has_letters.then(|| {
            ActionDescriptor::icon_only(
                ACTION_ID_TRANSLATE,
                environment.text.tooltip_translate,
                GLYPH_TRANSLATE,
            )
        })
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        ActionEffect::OpenUrl(Self::build_translation_url(
            context.trimmed_text(),
            environment.text.translation_language,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;
    use crate::localization::turkish::TURKISH;

    fn context(text: &str) -> SelectionContext {
        SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0)).expect("a selection")
    }

    #[test]
    fn text_is_translated_into_the_interface_language() {
        let environment = ActionEnvironment::with_text(&TURKISH);
        let ActionEffect::OpenUrl(url) =
            TranslateAction.execute(&context("Good night"), &environment)
        else {
            panic!("a web page");
        };
        assert_eq!(
            url,
            "https://translate.google.com/?op=translate&sl=auto&tl=tr&text=Good+night"
        );
    }

    #[test]
    fn only_text_with_letters_can_be_translated() {
        let environment = ActionEnvironment::with_text(&ENGLISH);
        assert!(TranslateAction.evaluate(&context("100 + 25"), &environment).is_none());
        assert!(TranslateAction.evaluate(&context("你好"), &environment).is_some());
    }
}
