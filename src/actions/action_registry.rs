//! Ordered registry that evaluates and dispatches contextual selection actions.

use crate::actions::change_case_action::ChangeCaseAction;
use crate::actions::clean_whitespace_action::CleanWhitespaceAction;
use crate::actions::color_preview_action::ColorPreviewAction;
use crate::actions::copy_text_action::CopyTextAction;
use crate::actions::cut_text_action::CutTextAction;
use crate::actions::math_evaluation_action::MathEvaluationAction;
use crate::actions::open_settings_action::OpenSettingsAction;
use crate::actions::open_target_action::OpenTargetAction;
use crate::actions::paste_text_action::PasteTextAction;
use crate::actions::selection_action::{ActionDescriptor, ActionEffect, SelectionAction};
use crate::actions::web_search_action::WebSearchAction;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;

#[derive(Clone, Debug)]
pub struct EvaluatedActionItem {
    pub registry_index: usize,
    pub descriptor: ActionDescriptor,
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
        // Contextual smart actions appear first on the left side of the pill.
        registry.register(Box::new(MathEvaluationAction));
        registry.register(Box::new(ColorPreviewAction));
        registry.register(Box::new(OpenTargetAction));
        // Universal actions follow after a subtle visual separator.
        registry.register(Box::new(CutTextAction));
        registry.register(Box::new(CopyTextAction));
        registry.register(Box::new(PasteTextAction));
        registry.register(Box::new(ChangeCaseAction));
        registry.register(Box::new(CleanWhitespaceAction));
        registry.register(Box::new(WebSearchAction));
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

    pub fn action_summaries(&self, text: &UiText) -> Vec<ActionSummary> {
        self.registered_actions
            .iter()
            .filter(|action| !action.is_permanent())
            .map(|action| ActionSummary {
                identifier: action.identifier(),
                label: action.settings_label(text),
                glyph: action.settings_glyph(),
            })
            .collect()
    }

    pub fn evaluate_for_selection(
        &self,
        context: &SelectionContext,
        text: &UiText,
        is_action_enabled: impl Fn(&str) -> bool,
    ) -> Vec<EvaluatedActionItem> {
        let mut contextual_items = Vec::new();
        let mut universal_items = Vec::new();
        let mut permanent_items = Vec::new();

        for (index, action) in self.registered_actions.iter().enumerate() {
            if !action.is_permanent() && !is_action_enabled(action.identifier()) {
                continue;
            }
            if let Some(descriptor) = action.evaluate(context, text) {
                let evaluated_item = EvaluatedActionItem {
                    registry_index: index,
                    descriptor,
                };
                if action.is_permanent() {
                    permanent_items.push(evaluated_item);
                } else if action.is_contextual_highlight() {
                    contextual_items.push(evaluated_item);
                } else {
                    universal_items.push(evaluated_item);
                }
            }
        }

        if let Some(last_contextual) = contextual_items.last_mut()
            && !universal_items.is_empty()
        {
            last_contextual.descriptor.show_trailing_separator = true;
        }

        let mut items = contextual_items;
        items.extend(universal_items);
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
    ) -> ActionEffect {
        self.registered_actions
            .get(registry_index)
            .map_or(ActionEffect::None, |action| action.execute(context))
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

    #[test]
    fn contextual_actions_precede_universal_actions_with_separator() {
        let registry = ActionRegistry::with_default_actions();
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");

        let items = registry.evaluate_for_selection(&context, &ENGLISH, |_| true);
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
        assert_eq!(registry.evaluate_for_selection(&context, &ENGLISH, |_| true).len(), 1);
    }

    fn identifiers_for(
        editability: SelectionEditability,
        is_enabled: impl Fn(&str) -> bool,
    ) -> Vec<&'static str> {
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection")
            .with_editability(editability);
        ActionRegistry::with_default_actions()
            .evaluate_for_selection(&context, &ENGLISH, is_enabled)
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
                .action_summaries(&ENGLISH)
                .iter()
                .all(|summary| summary.identifier != ACTION_ID_OPEN_SETTINGS)
        );
    }

    #[test]
    fn settings_button_alone_does_not_open_the_bar() {
        assert!(identifiers_for(SelectionEditability::Editable, |_| false).is_empty());
    }

    #[test]
    fn buttons_use_the_chosen_language() {
        let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let registry = ActionRegistry::with_default_actions();
        for text in [&ENGLISH, &TURKISH] {
            let items = registry.evaluate_for_selection(&context, text, |_| true);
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
        assert_eq!(
            registry.execute_by_registry_index(0, &context(SelectionEditability::Editable)),
            ActionEffect::ReplaceSelection(" 125 ".to_string())
        );
        assert_eq!(
            registry.execute_by_registry_index(0, &context(SelectionEditability::ReadOnly)),
            ActionEffect::CopyText("125".to_string())
        );
    }
}
