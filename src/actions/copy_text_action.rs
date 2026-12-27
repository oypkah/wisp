//! Copies the selected text directly to the Windows clipboard.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_COPY_TEXT;
use crate::constants::theme_palette::{GLYPH_CHECK_MARK, GLYPH_COPY};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct CopyTextAction;

impl SelectionAction for CopyTextAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_COPY_TEXT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_copy
    }

    fn settings_glyph(&self) -> char {
        GLYPH_COPY
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let (tooltip, glyph) = if context.is_copied() {
            (environment.text.tooltip_copied, GLYPH_CHECK_MARK)
        } else {
            (environment.text.tooltip_copy, GLYPH_COPY)
        };
        Some(ActionDescriptor {
            use_accent_color: context.is_copied(),
            ..ActionDescriptor::icon_only(ACTION_ID_COPY_TEXT, tooltip, glyph)
        })
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::CopyText(context.raw_text().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;

    #[test]
    fn shows_whether_the_text_has_already_been_copied() {
        let environment = ActionEnvironment::with_text(&ENGLISH);
        for (is_copied, tooltip) in [(false, "Copy"), (true, "Copied")] {
            let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
                .expect("a selection")
                .with_copied_state(is_copied);
            let descriptor = CopyTextAction.evaluate(&context, &environment).expect("a button");
            assert_eq!(descriptor.tooltip, tooltip);
        }
    }
}
