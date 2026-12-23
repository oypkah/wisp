//! Cuts the selection using the source application's own cut command.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_CUT_TEXT;
use crate::constants::theme_palette::GLYPH_CUT;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct CutTextAction;

impl SelectionAction for CutTextAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_CUT_TEXT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.tooltip_cut
    }

    fn settings_glyph(&self) -> char {
        GLYPH_CUT
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        context
            .can_be_edited()
            .then(|| {
                ActionDescriptor::icon_only(
                    ACTION_ID_CUT_TEXT,
                    environment.text.tooltip_cut,
                    GLYPH_CUT,
                )
            })
    }

    fn execute(
        &self,
        _context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::CutSelection
    }
}