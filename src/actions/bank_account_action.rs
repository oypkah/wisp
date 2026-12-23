//! Tells whether a selected bank account number (IBAN) has a typing mistake.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_BANK_ACCOUNT;
use crate::constants::theme_palette::{GLYPH_BANK, GLYPH_CHECK_MARK, GLYPH_WARNING};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::bank_account_number::BankAccountNumber;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct BankAccountAction;

impl SelectionAction for BankAccountAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_BANK_ACCOUNT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_bank_account
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_bank_account
    }

    fn settings_glyph(&self) -> char {
        GLYPH_BANK
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let number = BankAccountNumber::parse(context.trimmed_text())?;
        let text = environment.text;
        let (label, tooltip, glyph) = if number.is_valid {
            (text.label_iban_valid, text.tooltip_iban_copy, GLYPH_CHECK_MARK)
        } else {
            (text.label_iban_invalid, text.tooltip_iban_invalid, GLYPH_WARNING)
        };
        let label = label.to_string();
        Some(ActionDescriptor::accented_label(ACTION_ID_BANK_ACCOUNT, tooltip, glyph, label))
    }

    fn execute(&self, context: &SelectionContext, _environment: &ActionEnvironment) -> ActionEffect {
        BankAccountNumber::parse(context.trimmed_text())
            .filter(|number| number.is_valid)
            .map_or(ActionEffect::None, |number| ActionEffect::CopyText(number.compact))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;

    #[test]
    fn only_valid_numbers_are_copied() {
        let environment = ActionEnvironment::with_text(&ENGLISH);
        for (text, label, effect) in [
            (
                "TR33 0006 1005 1978 6457 8413 26",
                ENGLISH.label_iban_valid,
                ActionEffect::CopyText("TR330006100519786457841326".to_string()),
            ),
            (
                "TR33 0006 1005 1978 6457 8413 27",
                ENGLISH.label_iban_invalid,
                ActionEffect::None,
            ),
        ] {
            let context = SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0))
                .expect("a selection");
            let descriptor = BankAccountAction.evaluate(&context, &environment).expect("a result");
            assert_eq!(descriptor.display_label.as_deref(), Some(label));
            assert_eq!(BankAccountAction.execute(&context, &environment), effect);
        }
    }
}
