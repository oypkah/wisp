//! Switches the selection between UPPERCASE and Title Case.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_CHANGE_CASE;
use crate::constants::theme_palette::GLYPH_TEXT_CASE;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;
use crate::platform::user_locale::user_language_has_dotless_i;

/// How the letter `i` changes case: Turkish pairs `i/İ` and `ı/I`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CasingRules {
    Standard,
    Turkish,
}

impl CasingRules {
    /// Turkish-only letters decide first. `q`, `w`, and `x` do not exist in the
    /// Turkish alphabet, so text containing them keeps standard casing.
    fn for_text(text: &str, is_turkish_user: bool) -> Self {
        let contains_any = |letters: &str| text.chars().any(|ch| letters.contains(ch));
        if contains_any("ğĞşŞıİ") || (is_turkish_user && !contains_any("qQwWxX")) {
            Self::Turkish
        } else {
            Self::Standard
        }
    }

    fn uppercase(self, character: char) -> String {
        match (self, character) {
            (Self::Turkish, 'i') => "İ".to_string(),
            _ => character.to_uppercase().collect(),
        }
    }

    fn lowercase(self, character: char) -> String {
        match (self, character) {
            (Self::Turkish, 'I') => "ı".to_string(),
            (Self::Turkish, 'İ') => "i".to_string(),
            _ => character.to_lowercase().collect(),
        }
    }
}

pub struct ChangeCaseAction;

impl ChangeCaseAction {
    /// Leaves spaces and line breaks exactly as they are.
    fn change_case(text: &str, is_turkish_user: bool) -> String {
        let casing_rules = CasingRules::for_text(text, is_turkish_user);
        let has_lowercase = text.chars().any(char::is_lowercase);
        let has_uppercase = text.chars().any(char::is_uppercase);

        if has_uppercase && !has_lowercase {
            Self::to_title_case(text, casing_rules)
        } else {
            text.chars().map(|ch| casing_rules.uppercase(ch)).collect()
        }
    }

    fn to_title_case(input: &str, casing_rules: CasingRules) -> String {
        let mut output = String::with_capacity(input.len());
        let mut capitalize_next = true;

        for character in input.chars() {
            if character.is_whitespace() || matches!(character, '-' | '_') {
                output.push(character);
                capitalize_next = true;
            } else if capitalize_next {
                output.push_str(&casing_rules.uppercase(character));
                capitalize_next = false;
            } else {
                output.push_str(&casing_rules.lowercase(character));
            }
        }
        output
    }
}

impl SelectionAction for ChangeCaseAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_CHANGE_CASE
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_change_case
    }

    fn settings_glyph(&self) -> char {
        GLYPH_TEXT_CASE
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        context.trimmed_text().chars().any(char::is_alphabetic).then(|| {
            ActionDescriptor::icon_only(
                ACTION_ID_CHANGE_CASE,
                environment.text.tooltip_change_case,
                GLYPH_TEXT_CASE,
            )
        })
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        let changed = Self::change_case(context.trimmed_text(), user_language_has_dotless_i());
        ActionEffect::replace_or_copy(context, &changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_between_uppercase_and_title_case() {
        let english = |text| ChangeCaseAction::change_case(text, false);
        assert_eq!(english("clean code"), "CLEAN CODE");
        assert_eq!(english("CLEAN CODE"), "Clean Code");
    }

    #[test]
    fn keeps_paragraphs_and_spacing() {
        assert_eq!(ChangeCaseAction::change_case("one\r\n\r\ntwo  x", false), "ONE\r\n\r\nTWO  X");
    }

    #[test]
    fn follows_turkish_dotted_and_dotless_i() {
        let turkish = |text| ChangeCaseAction::change_case(text, true);
        assert_eq!(turkish("istanbul ilçesi"), "İSTANBUL İLÇESİ");
        assert_eq!(turkish("IŞIK SİGORTA"), "Işık Sigorta");
        assert_eq!(turkish("windows title"), "WINDOWS TITLE");
    }

    #[test]
    fn non_turkish_users_keep_standard_casing_unless_text_is_turkish() {
        let english = |text| ChangeCaseAction::change_case(text, false);
        assert_eq!(english("title"), "TITLE");
        assert_eq!(english("ışık bilgi"), "IŞIK BİLGİ");
    }
}