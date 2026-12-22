//! The AI chat that selected text can be handed to.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AiAssistant {
    #[default]
    ChatGpt,
    Gemini,
    Claude,
}

impl AiAssistant {
    /// In the order the user sees them.
    pub const ALL: [Self; 3] = [Self::ChatGpt, Self::Gemini, Self::Claude];

    /// A brand name, so it is the same in every language.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Gemini => "Gemini",
            Self::Claude => "Claude",
        }
    }

    pub const fn storage_name(self) -> &'static str {
        match self {
            Self::ChatGpt => "chatgpt",
            Self::Gemini => "gemini",
            Self::Claude => "claude",
        }
    }

    pub fn from_storage_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|assistant| assistant.storage_name() == name)
            .unwrap_or_default()
    }
}
