//! Replaces the selection with the current clipboard contents.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_PASTE_TEXT;
use crate::constants::theme_palette::GLYPH_PASTE;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct PasteTextAction;

impl SelectionAction for PasteTextAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_PASTE_TEXT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_paste
    }

    fn settings_glyph(&self) -> char {
        GLYPH_PASTE
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        context.can_be_edited().then(|| {
            ActionDescriptor::icon_only(
                ACTION_ID_PASTE_TEXT,
                environment.text.tooltip_paste,
                GLYPH_PASTE,
            )
        })
    }

    fn execute(
        &self,
        _context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::PasteClipboard
    }
}