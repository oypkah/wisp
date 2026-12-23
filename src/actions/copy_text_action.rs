//! Copies the selected text directly to the Windows clipboard.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_COPY_TEXT;
use crate::constants::theme_palette::GLYPH_COPY;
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
        _context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        Some(ActionDescriptor::icon_only(
            ACTION_ID_COPY_TEXT,
            environment.text.tooltip_copy,
            GLYPH_COPY,
        ))
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::CopyText(context.raw_text().to_string())
    }
}