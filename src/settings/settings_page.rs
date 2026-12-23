//! The pages of the settings window, listed on its left side.

use crate::constants::theme_palette::{
    ACCENT_BLUE, ACCENT_GREEN, ACCENT_ORANGE, ACCENT_PURPLE, GLYPH_APPLICATION, GLYPH_BUTTON_LIST,
    GLYPH_COLOR, GLYPH_SETTINGS, RgbaColor,
};
use crate::localization::ui_text::UiText;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    Appearance,
    Buttons,
    Applications,
}

impl SettingsPage {
    pub const ALL: [Self; 4] =
        [Self::General, Self::Appearance, Self::Buttons, Self::Applications];

    pub const fn title(self, text: &UiText) -> &'static str {
        match self {
            Self::General => text.settings_page_general,
            Self::Appearance => text.settings_page_appearance,
            Self::Buttons => text.settings_page_buttons,
            Self::Applications => text.settings_page_applications,
        }
    }

    /// One line below the title.
    pub const fn hint(self, text: &UiText) -> &'static str {
        match self {
            Self::General => text.settings_hint_general,
            Self::Appearance => text.settings_hint_appearance,
            Self::Buttons => text.settings_hint_buttons,
            Self::Applications => text.settings_hint_applications,
        }
    }

    pub const fn glyph(self) -> char {
        match self {
            Self::General => GLYPH_SETTINGS,
            Self::Appearance => GLYPH_COLOR,
            Self::Buttons => GLYPH_BUTTON_LIST,
            Self::Applications => GLYPH_APPLICATION,
        }
    }

    /// Makes the pages easy to tell apart.
    pub const fn color(self) -> RgbaColor {
        match self {
            Self::General => ACCENT_BLUE,
            Self::Appearance => ACCENT_PURPLE,
            Self::Buttons => ACCENT_ORANGE,
            Self::Applications => ACCENT_GREEN,
        }
    }
}
