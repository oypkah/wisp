//! Opens the web page of a button the user has added, or the application of the
//! site.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::domain::web_button::WebButton;
use crate::localization::ui_text::UiText;

impl SelectionAction for WebButton {
    fn identifier(&self) -> ActionIdentifier {
        self.identifier()
    }

    fn settings_label(&self, text: &UiText) -> &str {
        self.name(text)
    }

    fn settings_glyph(&self) -> char {
        self.icon()
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        self.condition().is_met_by(context.trimmed_text()).then(|| {
            ActionDescriptor::icon_only(
                self.identifier(),
                self.name(environment.text).to_string(),
                self.icon(),
            )
        })
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        let selected_text = context.trimmed_text();
        let web_url = self.page_url(selected_text, environment.text);
        match self.application_url(selected_text) {
            Some(application_url) => ActionEffect::OpenApplicationOrUrl { application_url, web_url },
            None => ActionEffect::OpenUrl(web_url),
        }
    }
}
