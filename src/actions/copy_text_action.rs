//! Copies the selected text directly to the Windows clipboard.

use crate::actions::selection_action::{ActionDescriptor, ActionEffect, SelectionAction};
use crate::constants::action_constants::ACTION_ID_COPY_TEXT;
use crate::constants::theme_palette::GLYPH_COPY;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct CopyTextAction;

impl SelectionAction for CopyTextAction {
    fn identifier(&self) -> &'static str {
        ACTION_ID_COPY_TEXT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_copy
    }

    fn settings_glyph(&self) -> char {
        GLYPH_COPY
    }

    fn evaluate(&self, _context: &SelectionContext, text: &UiText) -> Option<ActionDescriptor> {
        Some(ActionDescriptor::icon_only(ACTION_ID_COPY_TEXT, text.tooltip_copy, GLYPH_COPY))
    }

    fn execute(&self, context: &SelectionContext, _text: &UiText) -> ActionEffect {
        ActionEffect::CopyText(context.raw_text().to_string())
    }
}