//! Ordered registry that evaluates and dispatches contextual selection actions.

use crate::actions::ask_assistant_action::AskAssistantAction;
use crate::actions::bank_account_action::BankAccountAction;
use crate::actions::change_case_action::ChangeCaseAction;
use crate::actions::clean_whitespace_action::CleanWhitespaceAction;
use crate::actions::color_preview_action::ColorPreviewAction;
use crate::actions::copy_text_action::CopyTextAction;
use crate::actions::currency_conversion_action::CurrencyConversionAction;
use crate::actions::cut_text_action::CutTextAction;
use crate::actions::date_and_time_action::DateAndTimeAction;
use crate::actions::math_evaluation_action::MathEvaluationAction;
use crate::actions::open_settings_action::OpenSettingsAction;
use crate::actions::open_target_action::OpenTargetAction;
use crate::actions::paste_text_action::PasteTextAction;
use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::actions::translate_action::TranslateAction;
use crate::actions::unit_conversion_action::UnitConversionAction;
use crate::actions::web_search_action::WebSearchAction;
use crate::constants::action_constants::ACTION_ID_MESSAGE;
use crate::constants::theme_palette::GLYPH_INFORMATION;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::domain::web_button::WebButton;
use crate::localization::ui_text::UiText;

const NO_TOOLTIP: &str = "";

#[derive(Clone, Debug)]
pub struct EvaluatedActionItem {
    pub descriptor: ActionDescriptor,
}

impl EvaluatedActionItem {
    /// Tells the user something instead of offering an action.
    pub fn message(text: &'static str) -> Self {
        Self {
            descriptor: ActionDescriptor {
                display_label: Some(text.to_string()),
                ..ActionDescriptor::icon_only(ACTION_ID_MESSAGE, NO_TOOLTIP, GLYPH_INFORMATION)
            },
        }
    }
}

/// What the settings window needs to list an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionSummary {
    pub identifier: ActionIdentifier,
    pub label: String,
    pub hint: &'static str,
    pub glyph: char,
    pub placement: ActionPlacement,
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
        // The order in the settings. The first result that applies is shown.
        registry.register(Box::new(MathEvaluationAction));
        registry.register(Box::new(UnitConversionAction));
        registry.register(Box::new(CurrencyConversionAction));
        registry.register(Box::new(DateAndTimeAction));
        registry.register(Box::new(ColorPreviewAction));
        registry.register(Box::new(OpenTargetAction));
        registry.register(Box::new(BankAccountAction));
        // The default order of the buttons, which the user can change.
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

    fn all_actions<'a>(
        &'a self,
        web_buttons: &'a [WebButton],
    ) -> impl Iterator<Item = &'a dyn SelectionAction> {
        let added_actions = web_buttons.iter().map(|button| button as &dyn SelectionAction);
        self.registered_actions.iter().map(Box::as_ref).chain(added_actions)
    }

    /// Only buttons follow `action_order`. Those missing there keep their default
    /// order at the end.
    fn ordered_actions<'a>(
        &'a self,
        web_buttons: &'a [WebButton],
        action_order: &[String],
    ) -> Vec<&'a dyn SelectionAction> {
        let mut actions: Vec<&dyn SelectionAction> = self.all_actions(web_buttons).collect();
        actions.sort_by_cached_key(|action| {
            let identifier = action.identifier().to_string();
            let position = if action.placement() == ActionPlacement::Button {
                action_order.iter().position(|ordered| *ordered == identifier)
            } else {
                None
            };
            (action.placement(), position.unwrap_or(action_order.len()))
        });
        actions
    }

    pub fn action_summaries(
        &self,
        text: &UiText,
        web_buttons: &[WebButton],
        action_order: &[String],
    ) -> Vec<ActionSummary> {
        self.ordered_actions(web_buttons, action_order)
            .into_iter()
            .filter(|action| action.placement() != ActionPlacement::End)
            .map(|action| ActionSummary {
                identifier: action.identifier(),
                label: action.settings_label(text).to_string(),
                hint: action.settings_hint(text),
                glyph: action.settings_glyph(),
                placement: action.placement(),
            })
            .collect()
    }

    pub fn evaluate_for_selection(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
        web_buttons: &[WebButton],
        action_order: &[String],
        is_action_enabled: impl Fn(ActionIdentifier) -> bool,
    ) -> Vec<EvaluatedActionItem> {
        let mut items: Vec<EvaluatedActionItem> = Vec::new();
        let mut previous_placement = None;

        for action in self.ordered_actions(web_buttons, action_order) {
            let placement = action.placement();
            let is_wanted = match placement {
                ActionPlacement::Result => {
                    previous_placement.is_none() && is_action_enabled(action.identifier())
                }
                ActionPlacement::Button => is_action_enabled(action.identifier()),
                // Alone, it is no reason to open the bar.
                ActionPlacement::End => !items.is_empty(),
            };
            if is_wanted && let Some(descriptor) = action.evaluate(context, environment) {
                // A subtle line sets the three places apart.
                if let Some(previous_item) = items.last_mut() {
                    previous_item.descriptor.show_trailing_separator =
                        previous_placement != Some(placement);
                }
                previous_placement = Some(placement);
                items.push(EvaluatedActionItem { descriptor });
            }
        }
        items
    }

    pub fn execute(
        &self,
        identifier: ActionIdentifier,
        web_buttons: &[WebButton],
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> ActionEffect {
        self.all_actions(web_buttons)
            .find(|action| action.identifier() == identifier)
            .map_or(ActionEffect::None, |action| action.execute(context, environment))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::action_constants::{
        ACTION_ID_BANK_ACCOUNT, ACTION_ID_COLOR_PREVIEW, ACTION_ID_COPY_TEXT,
        ACTION_ID_CURRENCY_CONVERSION, ACTION_ID_CUT_TEXT, ACTION_ID_DATE_AND_TIME,
        ACTION_ID_MATH_EVALUATION, ACTION_ID_OPEN_SETTINGS, ACTION_ID_OPEN_TARGET,
        ACTION_ID_PASTE_TEXT, ACTION_ID_UNIT_CONVERSION, ACTION_ID_WEB_SEARCH,
    };
    use crate::domain::selection_context::SelectionEditability;
    use crate::domain::geometry::PhysicalPoint;
    use crate::domain::web_button::{WebButtonTarget, WebSite};
    use crate::localization::english::ENGLISH;
    use crate::localization::turkish::TURKISH;

    fn environment() -> ActionEnvironment {
        ActionEnvironment::with_text(&ENGLISH)
    }

    #[test]
    fn results_precede_buttons_with_separator() {
        let registry = ActionRegistry::with_default_actions();
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");

        let items = registry.evaluate_for_selection(&context, &environment(), &[], &[], |_| true);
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
        let items = registry.evaluate_for_selection(&context, &environment(), &[], &[], |_| true);
        assert_eq!(items.len(), 1);
    }

    fn identifiers_for(
        editability: SelectionEditability,
        is_enabled: impl Fn(ActionIdentifier) -> bool,
    ) -> Vec<ActionIdentifier> {
        let context = SelectionContext::try_new("100 + 25".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection")
            .with_editability(editability);
        ActionRegistry::with_default_actions()
            .evaluate_for_selection(&context, &environment(), &[], &[], is_enabled)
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
                .action_summaries(&ENGLISH, &[], &[])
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
        let order = [
            ACTION_ID_COPY_TEXT,
            ActionIdentifier::BuiltIn("removed_action"),
            ACTION_ID_MATH_EVALUATION,
            ACTION_ID_WEB_SEARCH,
        ]
        .map(|identifier| identifier.to_string());

        let items = registry.evaluate_for_selection(&context, &environment(), &[], &order, |_| true);
        // The result stays in front, wherever an older version has put it.
        assert_eq!(items[0].descriptor.action_identifier, ACTION_ID_MATH_EVALUATION);
        assert_eq!(items[1].descriptor.action_identifier, ACTION_ID_COPY_TEXT);
        assert_eq!(items[2].descriptor.action_identifier, ACTION_ID_WEB_SEARCH);
        assert!(items[0].descriptor.show_trailing_separator);
        assert!(!items[1].descriptor.show_trailing_separator);
        let last_item = items.last().expect("settings button");
        assert_eq!(last_item.descriptor.action_identifier, ACTION_ID_OPEN_SETTINGS);

        let summaries = registry.action_summaries(&ENGLISH, &[], &order);
        let buttons: Vec<ActionIdentifier> = summaries
            .iter()
            .filter(|summary| summary.placement == ActionPlacement::Button)
            .map(|summary| summary.identifier)
            .collect();
        assert_eq!(buttons[..2], [ACTION_ID_COPY_TEXT, ACTION_ID_WEB_SEARCH]);
        assert_eq!(summaries[0].identifier, ACTION_ID_MATH_EVALUATION);
        assert_eq!(summaries.len(), registry.action_summaries(&ENGLISH, &[], &[]).len());
    }

    #[test]
    fn added_buttons_follow_the_order_and_open_their_page() {
        let registry = ActionRegistry::with_default_actions();
        let web_buttons =
            [WebButton { number: 4, target: WebButtonTarget::Site(WebSite::YouTube) }];
        let identifier = web_buttons[0].identifier();
        let context = SelectionContext::try_new("a song".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let identifiers_in = |order: &[String]| -> Vec<ActionIdentifier> {
            registry
                .evaluate_for_selection(&context, &environment(), &web_buttons, order, |_| true)
                .iter()
                .map(|item| item.descriptor.action_identifier)
                .collect()
        };
        let default_order = identifiers_in(&[]);
        assert_eq!(default_order[default_order.len() - 2..], [identifier, ACTION_ID_OPEN_SETTINGS]);
        assert_eq!(identifiers_in(&["web_button_4".to_string()])[0], identifier);
        assert_eq!(
            registry.execute(identifier, &web_buttons, &context, &environment()),
            ActionEffect::OpenUrl(
                "https://www.youtube.com/results?search_query=a%20song".to_string()
            )
        );
        // The button may be removed while the bar is open.
        assert_eq!(
            registry.execute(identifier, &[], &context, &environment()),
            ActionEffect::None
        );
    }

    #[test]
    fn every_kind_of_result_appears_alone_in_front() {
        let registry = ActionRegistry::with_default_actions();
        for (text, identifier) in [
            ("5 mi", ACTION_ID_UNIT_CONVERSION),
            ("$50", ACTION_ID_CURRENCY_CONVERSION),
            ("15.03.2027", ACTION_ID_DATE_AND_TIME),
            ("#2BE4EA", ACTION_ID_COLOR_PREVIEW),
            ("name@example.com", ACTION_ID_OPEN_TARGET),
            ("DE89 3704 0044 0532 0130 00", ACTION_ID_BANK_ACCOUNT),
        ] {
            let context = SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0))
                .expect("valid selection");
            let items =
                registry.evaluate_for_selection(&context, &environment(), &[], &[], |_| true);
            assert_eq!(items[0].descriptor.action_identifier, identifier, "{text}");
            assert_eq!(items[1].descriptor.action_identifier, ACTION_ID_CUT_TEXT, "{text}");
        }
    }

    #[test]
    fn buttons_use_the_chosen_language() {
        let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
            .expect("valid selection");
        let registry = ActionRegistry::with_default_actions();
        for text in [&ENGLISH, &TURKISH] {
            let environment = ActionEnvironment::with_text(text);
            let items = registry.evaluate_for_selection(&context, &environment, &[], &[], |_| true);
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
            registry.execute(
                ACTION_ID_MATH_EVALUATION,
                &[],
                &context(editability),
                &environment(),
            )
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
