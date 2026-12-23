//! Hands the selected text to the AI chat chosen in the settings.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::{
    ACTION_ID_ASK_ASSISTANT, CHATGPT_URL_PREFIX, CLAUDE_URL_PREFIX, GEMINI_URL,
    MAXIMUM_ASSISTANT_QUERY_LENGTH,
};
use crate::constants::theme_palette::GLYPH_ASK_ASSISTANT;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::selection_context::SelectionContext;
use crate::domain::url_encoding::{percent_encode_query, truncate_to_encoded_length};
use crate::localization::ui_text::UiText;

pub struct AskAssistantAction;

impl AskAssistantAction {
    fn build_chat_url(url_prefix: &str, selected_text: &str) -> String {
        let question = truncate_to_encoded_length(selected_text, MAXIMUM_ASSISTANT_QUERY_LENGTH);
        format!("{url_prefix}{}", percent_encode_query(question))
    }
}

impl SelectionAction for AskAssistantAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_ASK_ASSISTANT
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_ask_assistant
    }

    fn settings_glyph(&self) -> char {
        GLYPH_ASK_ASSISTANT
    }

    fn evaluate(
        &self,
        _context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let text = environment.text;
        let tooltip = match environment.assistant {
            AiAssistant::ChatGpt => text.tooltip_ask_chatgpt,
            AiAssistant::Gemini => text.tooltip_open_gemini,
            AiAssistant::Claude => text.tooltip_ask_claude,
        };
        Some(ActionDescriptor::icon_only(
            ACTION_ID_ASK_ASSISTANT,
            tooltip,
            GLYPH_ASK_ASSISTANT,
        ))
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        let selected_text = context.trimmed_text();
        let open_chat =
            |url_prefix| ActionEffect::OpenUrl(Self::build_chat_url(url_prefix, selected_text));
        match environment.assistant {
            AiAssistant::ChatGpt => open_chat(CHATGPT_URL_PREFIX),
            AiAssistant::Claude => open_chat(CLAUDE_URL_PREFIX),
            // Gemini ignores text in its address, so the user pastes it.
            AiAssistant::Gemini => ActionEffect::CopyTextAndOpenUrl {
                text: selected_text.to_string(),
                url: GEMINI_URL.to_string(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::localization::english::ENGLISH;

    fn environment_for(assistant: AiAssistant) -> ActionEnvironment {
        ActionEnvironment { assistant, ..ActionEnvironment::with_text(&ENGLISH) }
    }

    fn effect_for(assistant: AiAssistant, selected_text: &str) -> ActionEffect {
        let context = SelectionContext::try_new(selected_text.to_string(), PhysicalPoint::new(0, 0))
            .expect("a selection");
        AskAssistantAction.execute(&context, &environment_for(assistant))
    }

    #[test]
    fn chats_open_with_the_selected_text() {
        assert_eq!(
            effect_for(AiAssistant::ChatGpt, " C# & Rust "),
            ActionEffect::OpenUrl("https://chatgpt.com/?q=C%23+%26+Rust".to_string())
        );
        assert_eq!(
            effect_for(AiAssistant::Claude, "C# & Rust"),
            ActionEffect::OpenUrl("https://claude.ai/new?q=C%23+%26+Rust".to_string())
        );
    }

    #[test]
    fn gemini_opens_with_the_text_on_the_clipboard() {
        assert_eq!(
            effect_for(AiAssistant::Gemini, " C# & Rust "),
            ActionEffect::CopyTextAndOpenUrl {
                text: "C# & Rust".to_string(),
                url: "https://gemini.google.com/app".to_string(),
            }
        );
    }

    #[test]
    fn the_tooltip_names_the_chosen_assistant() {
        let context = SelectionContext::try_new("hello".to_string(), PhysicalPoint::new(0, 0))
            .expect("a selection");
        for assistant in AiAssistant::ALL {
            let environment = environment_for(assistant);
            let descriptor =
                AskAssistantAction.evaluate(&context, &environment).expect("a button");
            assert!(descriptor.tooltip.contains(assistant.display_name()));
        }
    }
}
