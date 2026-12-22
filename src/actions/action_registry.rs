//! Ordered registry that evaluates and dispatches contextual selection actions.

use crate::actions::ask_assistant_action::AskAssistantAction;
use crate::actions::change_case_action::ChangeCaseAction;
use crate::actions::clean_whitespace_action::CleanWhitespaceAction;
use crate::actions::color_preview_action::ColorPreviewAction;
use crate::actions::copy_text_action::CopyTextAction;
use crate::actions::cut_text_action::CutTextAction;
use crate::actions::math_evaluation_action::MathEvaluationAction;
use crate::actions::open_settings_action::OpenSettingsAction;
use crate::actions::open_target_action::OpenTargetAction;
use crate::actions::paste_text_action::PasteTextAction;
use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::actions::translate_action::TranslateAction;
use crate::actions::web_search_action::WebSearchAction;
use crate::constants::action_constants::ACTION_ID_MESSAGE;
use crate::constants::theme_palette::GLYPH_INFORMATION;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

/// Matches no action.
const MESSAGE_REGISTRY_INDEX: usize = usize::MAX;
const NO_TOOLTIP: &str = "";

#[derive(Clone, Debug)]
pub struct EvaluatedActionItem {
    pub registry_index: usize,
    pub descriptor: ActionDescriptor,
}

impl EvaluatedActionItem {
    /// Tells the user something instead of offering an action.
    pub fn message(text: &'static str) -> Self {
        Self {
            registry_index: MESSAGE_REGISTRY_INDEX,
            descriptor: ActionDescriptor {
                display_label: Some(text.to_string()),
                ..ActionDescriptor::icon_only(ACTION_ID_MESSAGE, NO_TOOLTIP, GLYPH_INFORMATION)
            },
        }
    }
}

/// What the settings window needs to list an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionSummary {
    pub identifier: &'static str,
    pub label: &'static str,
    pub glyph: char,
}

pub struct ActionRegistry {
    registered_actions: Vec<Box<dyn SelectionAction>>,
}

impl ActionRegistry {
    pub fn empty() -> Self {
        Self {
            registered_actions: Vec::new(),
        }
    }

    pub fn with_default_actions() -> Self {
        let mut registry = Self::empty();
        // The default order on the bar. Contextual actions come first.
        registry.register(Box::new(MathEvaluationAction));
        registry.register(Box::new(ColorPreviewAction));
        registry.register(Box::new(OpenTargetAction));
        registry.register(Box::new(CutTextAction));
        registry.register(Box::new(CopyTextAction));
        registry.register(Box::new(PasteTextAction));
        registry.register(Box::new(ChangeCaseAction));
        registry.register(Box::new(CleanWhitespaceAction));
        registry.register(Box::new(TranslateAction));
        registry.register(Box::new(WebSearchAction));
        registry.register(Box::new(AskAssistantAction));
        registry.register(Box::new(OpenSettingsAction));
        registry
    }

    pub fn register(&mut self, action: Box<dyn SelectionAction>) {
        let candidate_id = action.identifier();
        let already_registered = self
            .registered_actions
            .iter()
            .any(|existing| existing.identifier() == candidate_id);
        if !already_registered {
            self.registered_actions.push(action);
        }
    }

    /// Actions missing from `action_order` keep their default order at the end.
    fn ordered_actions(&self, action_order: &[String]) -> Vec<(usize, &dyn SelectionAction)> {
        let mut actions: Vec<(usize, &dyn SelectionAction)> =
            self.registered_actions.iter().map(Box::as_ref).enumerate().collect();
        actions.sort_by_key(|(_, action)| {
            action_order
                .iter()
                .position(|identifier| identifier == action.identifier())
                .unwrap_or(action_order.len())
        });
        actions
    }

    pub fn action_summaries(&self, text: &UiText, action_order: &[String]) -> Vec<ActionSummary> {
        self.ordered_actions(action_order)
            .into_iter()
            .filter(|(_, action)| !action.is_permanent())
            .map(|(_, action)| ActionSummary {
                identifier: action.identifier(),
                label: action.settings_label(text),
                glyph: action.settings_glyph(),
            })
            .collect()
    }

    pub fn evaluate_for_selection(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
        action_order: &[String],
        is_action_enabled: impl Fn(&str) -> bool,
    ) -> Vec<EvaluatedActionItem> {
        let mut items: Vec<EvaluatedActionItem> = Vec::new();
        let mut permanent_items = Vec::new();
        let mut is_previous_contextual = None;

        for (index, action) in self.ordered_actions(action_order) {
            if !action.is_permanent() && !is_action_enabled(action.identifier()) {
                continue;
            }
            if let Some(descriptor) = action.evaluate(context, environment) {
                let evaluated_item = EvaluatedActionItem {
                    registry_index: index,
                    descriptor,
                };
                if action.is_permanent() {
                    permanent_items.push(evaluated_item);
                    continue;
                }
                // A subtle line sets contextual actions apart from universal ones.
                let is_contextual = action.is_contextual_highlight();
                if let Some(previous_item) = items.last_mut() {
                    previous_item.descriptor.show_trailing_separator =
                        is_previous_contextual != Some(is_contextual);
                }
                is_previous_contextual = Some(is_contextual);
                items.push(evaluated_item);
            }
        }

        // Permanent actions alone are no reason to open the bar.
        if let Some(last_item) = items.last_mut() {
            last_item.descriptor.show_trailing_separator = !permanent_items.is_empty();
            items.extend(permanent_items);
        }
        items
    }

    pub fn execute_by_registry_index(
        &self,
        registry_index: usize,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> ActionEffect {
        self.registered_actions
            .get(registry_index)
            .map_or(ActionEffect::None, |action| action.execute(context, environment))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::action_constants::{
        ACTION_ID_COPY_TEXT, ACTION_ID_CUT_TEXT, ACTION_ID_MATH_EVALUATION,
        ACTION_ID_OPEN_SETTINGS, ACTION_ID_PASTE_TEXT, ACTION_ID_WEB_SEARCH,
    };
    use crate::domain::selection_context::SelectionEditability;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;
    use crate::localization::turkish::TURKISH;

    fn environment() -> ActionEnvironment {
        ActionEnvironment::with_text(&ENGLISH)
    }

    #[test]
    fn contextual_actions_precede_universal_actions_with_separator() {
        let registry = ActionRegistry::with_default_actions();
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");

        let items = registry.evaluate_for_selection(&context, &environment(), &[], |_| true);
        assert_eq!(items[0].descriptor.action_identifier, ACTION_ID_MATH_EVALUATION);
        assert!(items[0].descriptor.show_trailing_separator);
        assert!(
            items
                .iter()
                .any(|item| item.descriptor.action_identifier == ACTION_ID_COPY_TEXT)
        );
        assert!(
            items
                .iter()
                .any(|item| item.descriptor.action_identifier == ACTION_ID_WEB_SEARCH)
        );
    }

    #[test]
    fn duplicate_action_identifiers_are_ignored() {
        let mut registry = ActionRegistry::empty();
        registry.register(Box::new(CopyTextAction));
        registry.register(Box::new(CopyTextAction));
        let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let items = registry.evaluate_for_selection(&context, &environment(), &[], |_| true);
        assert_eq!(items.len(), 1);
    }

    fn identifiers_for(
        editability: SelectionEditability,
        is_enabled: impl Fn(&str) -> bool,
    ) -> Vec<&'static str> {
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection")
            .with_editability(editability);
        ActionRegistry::with_default_actions()
            .evaluate_for_selection(&context, &environment(), &[], is_enabled)
            .iter()
            .map(|item| item.descriptor.action_identifier)
            .collect()
    }

    #[test]
    fn cut_and_paste_are_hidden_for_read_only_text() {
        let read_only = identifiers_for(SelectionEditability::ReadOnly, |_| true);
        assert!(!read_only.contains(&ACTION_ID_CUT_TEXT));
        assert!(!read_only.contains(&ACTION_ID_PASTE_TEXT));
        assert!(read_only.contains(&ACTION_ID_COPY_TEXT));

        let editable = identifiers_for(SelectionEditability::Editable, |_| true);
        assert!(editable.contains(&ACTION_ID_CUT_TEXT));
        assert!(editable.contains(&ACTION_ID_PASTE_TEXT));
    }

    #[test]
    fn actions_turned_off_in_settings_are_not_offered() {
        let without_search =
            identifiers_for(SelectionEditability::Editable, |id| id != ACTION_ID_WEB_SEARCH);
        assert!(!without_search.contains(&ACTION_ID_WEB_SEARCH));
        assert!(without_search.contains(&ACTION_ID_COPY_TEXT));
    }

    #[test]
    fn settings_button_always_ends_the_bar_and_is_not_listed_in_the_settings() {
        for editability in [SelectionEditability::Editable, SelectionEditability::ReadOnly] {
            let only_copy = identifiers_for(editability, |id| id == ACTION_ID_COPY_TEXT);
            assert_eq!(only_copy, [ACTION_ID_COPY_TEXT, ACTION_ID_OPEN_SETTINGS]);
            let everything = identifiers_for(editability, |_| true);
            assert_eq!(everything.last(), Some(&ACTION_ID_OPEN_SETTINGS));
        }
        assert!(
            ActionRegistry::with_default_actions()
                .action_summaries(&ENGLISH, &[])
                .iter()
                .all(|summary| summary.identifier != ACTION_ID_OPEN_SETTINGS)
        );
    }

    #[test]
    fn settings_button_alone_does_not_open_the_bar() {
        assert!(identifiers_for(SelectionEditability::Editable, |_| false).is_empty());
    }

    #[test]
    fn the_chosen_order_applies_to_the_bar_and_the_settings() {
        let registry = ActionRegistry::with_default_actions();
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let order = [ACTION_ID_COPY_TEXT, "removed_action", ACTION_ID_MATH_EVALUATION]
            .map(str::to_string);

        let items = registry.evaluate_for_selection(&context, &environment(), &order, |_| true);
        assert_eq!(items[0].descriptor.action_identifier, ACTION_ID_COPY_TEXT);
        assert_eq!(items[1].descriptor.action_identifier, ACTION_ID_MATH_EVALUATION);
        assert!(items[0].descriptor.show_trailing_separator);
        assert!(items[1].descriptor.show_trailing_separator);
        assert!(!items[2].descriptor.show_trailing_separator);
        let last_item = items.last().expect("settings button");
        assert_eq!(last_item.descriptor.action_identifier, ACTION_ID_OPEN_SETTINGS);

        let summaries = registry.action_summaries(&ENGLISH, &order);
        assert_eq!(summaries[0].identifier, ACTION_ID_COPY_TEXT);
        assert_eq!(summaries[1].identifier, ACTION_ID_MATH_EVALUATION);
        assert_eq!(summaries.len(), registry.action_summaries(&ENGLISH, &[]).len());
    }

    #[test]
    fn buttons_use_the_chosen_language() {
        let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let registry = ActionRegistry::with_default_actions();
        for text in [&ENGLISH, &TURKISH] {
            let environment = ActionEnvironment::with_text(text);
            let items = registry.evaluate_for_selection(&context, &environment, &[], |_| true);
            assert_eq!(items[0].descriptor.tooltip, text.tooltip_cut);
        }
    }

    #[test]
    fn calculations_replace_editable_text_and_are_copied_otherwise() {
        let context = |editability| {
            SelectionContext::try_new(" 100 + 25 ".to_string(), PhysicalPoint::new(0, 0))
                .expect("valid selection")
                .with_editability(editability)
        };
        let registry = ActionRegistry::with_default_actions();
        let effect_for = |editability| {
            registry.execute_by_registry_index(0, &context(editability), &environment())
        };
        assert_eq!(
            effect_for(SelectionEditability::Editable),
            ActionEffect::ReplaceSelection(" 125 ".to_string())
        );
        assert_eq!(
            effect_for(SelectionEditability::ReadOnly),
            ActionEffect::CopyText("125".to_string())
        );
    }
}
