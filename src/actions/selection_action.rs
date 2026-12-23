//! Core trait and visual descriptor contracts for contextual text actions.

use std::borrow::Cow;

use crate::constants::theme_palette::RgbaColor;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::selection_context::{SelectionContext, SelectionEditability};
use crate::localization::ui_text::UiText;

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
            action_identifier,
            tooltip: tooltip.into(),
            icon_glyph: None,
            display_label: Some(display_label),
            color_swatch: Some(swatch_color),
            use_accent_color: false,
            show_trailing_separator: false,
        }
    }
}

/// What actions depend on besides the selection.
#[derive(Clone, Copy)]
pub struct ActionEnvironment {
    pub text: &'static UiText,
    pub assistant: AiAssistant,
}

impl ActionEnvironment {
    pub const fn new(text: &'static UiText, assistant: AiAssistant) -> Self {
        Self { text, assistant }
    }

    #[cfg(test)]
    pub fn with_text(text: &'static UiText) -> Self {
        Self::new(text, AiAssistant::default())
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

/// Contract implemented by every contextual text action (Open/Closed Principle).
pub trait SelectionAction: Send + Sync {
    fn identifier(&self) -> ActionIdentifier;

    /// Name and icon shown in the settings window.
    fn settings_label(&self, text: &UiText) -> &str;
    fn settings_glyph(&self) -> char;

    /// Returns `true` if this action represents a context-specific smart match
    /// (e.g., Math result, Color preview, Open URL) rather than a universal tool.
    fn is_contextual_highlight(&self) -> bool {
        false
    }

    /// Permanent actions end every bar and cannot be turned off, so the settings
    /// window does not list them.
    fn is_permanent(&self) -> bool {
        false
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