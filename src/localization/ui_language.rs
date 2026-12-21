//! The supported interface languages and the choice between them.

use crate::localization::chinese_simplified::CHINESE_SIMPLIFIED;
use crate::localization::dutch::DUTCH;
use crate::localization::english::ENGLISH;
use crate::localization::french::FRENCH;
use crate::localization::german::GERMAN;
use crate::localization::italian::ITALIAN;
use crate::localization::japanese::JAPANESE;
use crate::localization::korean::KOREAN;
use crate::localization::polish::POLISH;
use crate::localization::portuguese::PORTUGUESE;
use crate::localization::russian::RUSSIAN;
use crate::localization::spanish::SPANISH;
use crate::localization::turkish::TURKISH;
use crate::localization::ui_text::UiText;
use crate::localization::ukrainian::UKRAINIAN;

/// English is also used when Windows runs in a language Wisp does not have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiLanguage {
    German,
    #[default]
    English,
    Spanish,
    French,
    Italian,
    Dutch,
    Polish,
    Portuguese,
    Turkish,
    Russian,
    Ukrainian,
    Japanese,
    ChineseSimplified,
    Korean,
}

impl UiLanguage {
    /// Ordered by native name, the way the settings list them.
    pub const ALL: &[Self] = &[
        Self::German,
        Self::English,
        Self::Spanish,
        Self::French,
        Self::Italian,
        Self::Dutch,
        Self::Polish,
        Self::Portuguese,
        Self::Turkish,
        Self::Russian,
        Self::Ukrainian,
        Self::Japanese,
        Self::ChineseSimplified,
        Self::Korean,
    ];

    /// Two-letter ISO 639-1 code, the first part of tags such as `tr-TR`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::Italian => "it",
            Self::Dutch => "nl",
            Self::Polish => "pl",
            Self::Portuguese => "pt",
            Self::Turkish => "tr",
            Self::Russian => "ru",
            Self::Ukrainian => "uk",
            Self::Japanese => "ja",
            Self::ChineseSimplified => "zh",
            Self::Korean => "ko",
        }
    }

    pub const fn text(self) -> &'static UiText {
        match self {
            Self::German => &GERMAN,
            Self::English => &ENGLISH,
            Self::Spanish => &SPANISH,
            Self::French => &FRENCH,
            Self::Italian => &ITALIAN,
            Self::Dutch => &DUTCH,
            Self::Polish => &POLISH,
            Self::Portuguese => &PORTUGUESE,
            Self::Turkish => &TURKISH,
            Self::Russian => &RUSSIAN,
            Self::Ukrainian => &UKRAINIAN,
            Self::Japanese => &JAPANESE,
            Self::ChineseSimplified => &CHINESE_SIMPLIFIED,
            Self::Korean => &KOREAN,
        }
    }

    pub fn from_language_tag(tag: &str) -> Option<Self> {
        let code = tag.split('-').next()?;
        Self::ALL
            .iter()
            .copied()
            .find(|language| language.code().eq_ignore_ascii_case(code))
    }

    /// Picks the first supported language from a list ordered by preference.
    pub fn from_preferred_tags(tags: &[String]) -> Self {
        tags.iter()
            .find_map(|tag| Self::from_language_tag(tag))
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguagePreference {
    /// Follow the Windows display language.
    #[default]
    System,
    Fixed(UiLanguage),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preferred(tags: &[&str]) -> UiLanguage {
        let tags: Vec<String> = tags.iter().map(ToString::to_string).collect();
        UiLanguage::from_preferred_tags(&tags)
    }

    #[test]
    fn windows_language_selects_the_matching_interface() {
        assert_eq!(preferred(&["tr-TR", "en-US"]), UiLanguage::Turkish);
        assert_eq!(preferred(&["en-GB", "tr-TR"]), UiLanguage::English);
        assert_eq!(preferred(&["TR"]), UiLanguage::Turkish);
        assert_eq!(preferred(&["zh-Hans-CN"]), UiLanguage::ChineseSimplified);
    }

    #[test]
    fn every_language_can_be_told_apart_in_the_settings() {
        let mut names: Vec<&str> = UiLanguage::ALL
            .iter()
            .map(|language| language.text().language_name)
            .collect();
        assert!(names.iter().all(|name| !name.is_empty()));
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), UiLanguage::ALL.len());
    }

    #[test]
    fn unsupported_languages_fall_back_to_the_next_choice_then_english() {
        assert_eq!(preferred(&["la-VA", "tr-TR"]), UiLanguage::Turkish);
        assert_eq!(preferred(&["la-VA"]), UiLanguage::English);
        assert_eq!(preferred(&[]), UiLanguage::English);
    }
}
