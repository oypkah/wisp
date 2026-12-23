//! Opens the settings window from the right end of the bar.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::ACTION_ID_OPEN_SETTINGS;
use crate::constants::theme_palette::GLYPH_SETTINGS;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

pub struct OpenSettingsAction;

impl SelectionAction for OpenSettingsAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_OPEN_SETTINGS
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.label_settings
    }

    fn settings_glyph(&self) -> char {
        GLYPH_SETTINGS
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::End
    }

    fn evaluate(
        &self,
        _context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        Some(ActionDescriptor::icon_only(
            ACTION_ID_OPEN_SETTINGS,
            environment.text.label_settings,
            GLYPH_SETTINGS,
        ))
    }

    fn execute(
        &self,
        _context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        ActionEffect::OpenSettings
    }
}
