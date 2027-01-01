//! Core trait and visual descriptor contracts for contextual text actions.

use std::borrow::Cow;

use crate::constants::theme_palette::{GLYPH_COLOR, RgbaColor};
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::calendar_date::CalendarDate;
use crate::domain::currency::Currency;
use crate::domain::regional_format::RegionalFormat;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::exchange_rates::exchange_rate_provider::RateAvailability;
use crate::localization::ui_text::UiText;

const NO_HINT: &str = "";

/// Visual representation of an action item rendered inside the frosted-glass pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDescriptor {
    pub action_identifier: ActionIdentifier,
    pub tooltip: Cow<'static, str>,
    pub icon_glyph: Option<char>,
    pub display_label: Option<String>,
    pub color_swatch: Option<RgbaColor>,
    pub use_accent_color: bool,
    pub show_trailing_separator: bool,
    /// Keeps the label at least as wide as this text, so that the buttons after it
    /// stay in place when the label changes.
    pub width_sample: Option<String>,
    /// The label is a placeholder until the exchange rates are downloaded.
    pub needs_exchange_rates: bool,
}

impl ActionDescriptor {
    pub fn icon_only(
        action_identifier: ActionIdentifier,
        tooltip: impl Into<Cow<'static, str>>,
        icon_glyph: char,
    ) -> Self {
        Self {
            action_identifier,
            tooltip: tooltip.into(),
            icon_glyph: Some(icon_glyph),
            display_label: None,
            color_swatch: None,
            use_accent_color: false,
            show_trailing_separator: false,
            width_sample: None,
            needs_exchange_rates: false,
        }
    }

    pub fn accented_label(
        action_identifier: ActionIdentifier,
        tooltip: impl Into<Cow<'static, str>>,
        icon_glyph: char,
        display_label: String,
    ) -> Self {
        Self {
            display_label: Some(display_label),
            use_accent_color: true,
            ..Self::icon_only(action_identifier, tooltip, icon_glyph)
        }
    }

    pub fn swatch_with_label(
        action_identifier: ActionIdentifier,
        tooltip: impl Into<Cow<'static, str>>,
        swatch_color: RgbaColor,
        display_label: String,
    ) -> Self {
        Self {
            icon_glyph: None,
            display_label: Some(display_label),
            color_swatch: Some(swatch_color),
            ..Self::icon_only(action_identifier, tooltip, GLYPH_COLOR)
        }
    }
}

/// What actions depend on besides the selection.
pub struct ActionEnvironment {
    pub text: &'static UiText,
    pub assistant: AiAssistant,
    pub region: RegionalFormat,
    pub calculation_placement: ResultPlacement,
    pub today: CalendarDate,
    /// Amounts of money are converted into this one.
    pub target_currency: Currency,
    pub exchange_rates: RateAvailability,
}

impl ActionEnvironment {
    #[cfg(test)]
    pub fn with_text(text: &'static UiText) -> Self {
        Self {
            text,
            assistant: AiAssistant::default(),
            region: RegionalFormat::default(),
            calculation_placement: ResultPlacement::default(),
            today: CalendarDate::from_days(0),
            target_currency: Currency::EURO,
            exchange_rates: RateAvailability::default(),
        }
    }

    /// Tells what `ActionEffect::replace_or_copy` will do.
    pub fn result_tooltip(&self, context: &SelectionContext) -> &'static str {
        if context.can_be_edited() {
            self.text.tooltip_result_replace
        } else {
            self.text.tooltip_result_copy
        }
    }
}

/// What a clicked action wants to happen. Actions only decide; the application
/// carries the effect out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionEffect {
    None,
    CopyText(String),
    CutSelection,
    PasteClipboard,
    ReplaceSelection(String),
    OpenUrl(String),
    /// Opens `web_url` if no installed application opens `application_url`.
    OpenApplicationOrUrl {
        application_url: String,
        web_url: String,
    },
    /// For web pages that take no text in their address.
    CopyTextAndOpenUrl {
        text: String,
        url: String,
    },
    OpenFileExplorer { arguments: String },
    OpenSettings,
}

impl ActionEffect {
    /// Writes `text` over the selection, or copies it where typing is impossible.
    pub fn replace_or_copy(context: &SelectionContext, text: &str) -> Self {
        match context.editability() {
            SelectionEditability::ReadOnly => Self::CopyText(text.to_string()),
            SelectionEditability::Editable | SelectionEditability::Unknown => {
                Self::ReplaceSelection(context.with_surrounding_whitespace(text))
            }
        }
    }
}

/// Where a button stands on the bar, from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActionPlacement {
    /// Something Wisp has found out about the selection. It always comes first, and
    /// only one is shown.
    Result,
    /// A tool for any text, in the order chosen by the user.
    Button,
    /// Ends every bar and cannot be turned off, so the settings do not list it.
    End,
}

/// Contract implemented by every contextual text action (Open/Closed Principle).
pub trait SelectionAction: Send + Sync {
    fn identifier(&self) -> ActionIdentifier;

    /// Name and icon shown in the settings window.
    fn settings_label(&self, text: &UiText) -> &str;
    fn settings_glyph(&self) -> char;

    /// Explains a result in the settings, where buttons have no explanation.
    fn settings_hint(&self, _text: &UiText) -> &'static str {
        NO_HINT
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Button
    }

    /// Inspects `context` and returns a visual descriptor if this action applies.
    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor>;

    /// Decides what a click on this action does.
    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect;
}