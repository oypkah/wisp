//! Converts a selected measurement into the system the user is used to.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_UNIT_CONVERSION, RESULT_LABEL_PREFIX};
use crate::constants::layout_metrics::MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT;
use crate::constants::theme_palette::GLYPH_RULER;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::measurement::convert_measurement;
use crate::domain::selection_context::SelectionContext;
use crate::localization::english::ENGLISH;
use crate::localization::ui_text::UiText;

pub struct UnitConversionAction;

impl UnitConversionAction {
    fn convert(context: &SelectionContext, environment: &ActionEnvironment) -> Option<String> {
        let region = environment.region;
        convert_measurement(
            context.trimmed_text(),
            region.separators,
            region.measurement_system,
            &[environment.text.unit_names, ENGLISH.unit_names],
        )
        .filter(|result| result.chars().count() <= MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT)
    }
}

impl SelectionAction for UnitConversionAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_UNIT_CONVERSION
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_units
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_units
    }

    fn settings_glyph(&self) -> char {
        GLYPH_RULER
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let result = Self::convert(context, environment)?;
        Some(ActionDescriptor::accented_label(
            ACTION_ID_UNIT_CONVERSION,
            environment.result_tooltip(context),
            GLYPH_RULER,
            format!("{RESULT_LABEL_PREFIX}{result}"),
        ))
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        Self::convert(context, environment).map_or(ActionEffect::None, |result| {
            ActionEffect::replace_or_copy(context, &result)
        })
    }
}
