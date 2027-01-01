//! The preferences themselves and their plain-text form.
//!
//! One `key=value` per line. Unknown lines are ignored, so files written by a
//! newer version still load.

use std::collections::BTreeSet;

use crate::constants::theme_palette::RgbaColor;
use crate::constants::update_constants::LATEST_NEWS_VERSION;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::ai_assistant::AiAssistant;
use crate::domain::currency::Currency;
use crate::domain::keyboard_selection::KeyboardSelectionMode;
use crate::domain::paste_button::PasteButton;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::keyboard_shortcut::{KeyboardShortcut, ShortcutAssignments, ShortcutPurpose};
use crate::domain::update_mode::UpdateMode;
use crate::domain::web_button::{WebButton, WebButtonTarget, WebSite};
use crate::localization::ui_language::{LanguagePreference, UiLanguage};
use crate::update::release::ReleaseVersion;

const KEY_LANGUAGE: &str = "language";
const FOLLOWS_SYSTEM: &str = "system";
const KEY_THEME: &str = "theme";
const KEY_ACCENT: &str = "accent";
const KEY_SCREEN_TEXT_SHORTCUT: &str = "screen_text_shortcut";
const KEY_KEYBOARD_SELECTION: &str = "keyboard_selection";
const KEY_SELECTION_SHORTCUT: &str = "selection_shortcut";
const KEY_ASSISTANT: &str = "ai_assistant";
const KEY_TARGET_CURRENCY: &str = "currency";
const KEY_STARTUP_DEFAULT_APPLIED: &str = "startup_default_applied";
const KEY_WELCOME_COMPLETED: &str = "welcome_completed";
const VALUE_TRUE: &str = "true";
const KEY_SEEN_NEWS: &str = "seen_news";
const KEY_UPDATES: &str = "updates";
const KEY_ATTEMPTED_UPDATE: &str = "attempted_update";
/// Written by versions that could not install updates by themselves, but only to
/// turn off the search for them.
const KEY_CHECKS_FOR_UPDATES: &str = "check_for_updates";
const KEY_COPIES_SELECTION: &str = "copy_on_selection";
const KEY_PASTE_BUTTON: &str = "paste_button";
/// Written by versions that could only paste with the middle button.
const KEY_PASTES_WITH_MIDDLE_BUTTON: &str = "middle_button_paste";
const KEY_CALCULATION_PLACEMENT: &str = "calculation_result";
const VALUE_FALSE: &str = "false";
const KEY_ACTION_ORDER: &str = "action_order";
const ACTION_ORDER_SEPARATOR: &str = ",";
const KEY_DISABLED_ACTION: &str = "disabled_action";
const KEY_WEB_BUTTON: &str = "web_button";
const KEY_EXCLUDED_APPLICATION: &str = "excluded_application";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    const fn storage_name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn from_storage_name(name: &str) -> Self {
        [Self::Light, Self::Dark]
            .into_iter()
            .find(|preference| preference.storage_name() == name)
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccentPreference {
    /// Follow the Windows accent color.
    #[default]
    System,
    Fixed(RgbaColor),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserSettings {
    pub language: LanguagePreference,
    pub theme: ThemePreference,
    pub accent: AccentPreference,
    pub shortcuts: ShortcutAssignments,
    pub keyboard_selection: KeyboardSelectionMode,
    pub assistant: AiAssistant,
    /// `None` for the currency of the Windows region.
    pub target_currency: Option<Currency>,
    /// Set once Wisp has turned on "start with Windows" by itself, so that it
    /// never overrides a user who turns it off.
    pub is_startup_default_applied: bool,
    /// Set once the user has closed the welcome window.
    pub is_welcome_completed: bool,
    /// The version whose news the user has seen last.
    pub seen_news: Option<ReleaseVersion>,
    pub updates: UpdateMode,
    /// The version that Wisp has installed by itself last. It never tries the same one
    /// again, so a faulty release cannot make it restart forever.
    pub attempted_update: Option<ReleaseVersion>,
    /// Whether text selected with the mouse is copied without a click.
    pub copies_selection: bool,
    /// `None` when no mouse button pastes.
    pub paste_button: Option<PasteButton>,
    pub calculation_placement: ResultPlacement,
    /// Identifiers in the order chosen by the user; empty for the default order.
    pub action_order: Vec<String>,
    disabled_actions: BTreeSet<String>,
    /// The buttons the user has added, each with its own number.
    web_buttons: Vec<WebButton>,
    excluded_applications: Vec<String>,
}

impl UserSettings {
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                KEY_LANGUAGE => {
                    settings.language = UiLanguage::from_language_tag(value)
                        .map_or(LanguagePreference::System, LanguagePreference::Fixed);
                }
                KEY_THEME => settings.theme = ThemePreference::from_storage_name(value),
                KEY_ACCENT => {
                    settings.accent = RgbaColor::from_hex_code(value)
                        .map_or(AccentPreference::System, AccentPreference::Fixed);
                }
                KEY_SCREEN_TEXT_SHORTCUT => {
                    settings.assign_shortcut(ShortcutPurpose::ReadScreenText, value);
                }
                KEY_SELECTION_SHORTCUT => {
                    settings.assign_shortcut(ShortcutPurpose::OpenForSelection, value);
                }
                KEY_KEYBOARD_SELECTION => {
                    settings.keyboard_selection = KeyboardSelectionMode::from_storage_name(value);
                }
                KEY_ASSISTANT => settings.assistant = AiAssistant::from_storage_name(value),
                KEY_TARGET_CURRENCY => settings.target_currency = Currency::from_code(value),
                KEY_STARTUP_DEFAULT_APPLIED => {
                    settings.is_startup_default_applied = value == VALUE_TRUE;
                }
                KEY_WELCOME_COMPLETED => settings.is_welcome_completed = value == VALUE_TRUE,
                KEY_SEEN_NEWS => settings.seen_news = ReleaseVersion::parse(value),
                KEY_UPDATES => settings.updates = UpdateMode::from_storage_name(value),
                KEY_ATTEMPTED_UPDATE => {
                    settings.attempted_update = ReleaseVersion::parse(value);
                }
                KEY_CHECKS_FOR_UPDATES if value == VALUE_FALSE => {
                    settings.updates = UpdateMode::Off;
                }
                KEY_COPIES_SELECTION => settings.copies_selection = value == VALUE_TRUE,
                KEY_PASTE_BUTTON => settings.paste_button = PasteButton::from_storage_name(value),
                KEY_PASTES_WITH_MIDDLE_BUTTON if value == VALUE_TRUE => {
                    settings.paste_button = Some(PasteButton::Middle);
                }
                KEY_CALCULATION_PLACEMENT => {
                    settings.calculation_placement = ResultPlacement::from_storage_name(value);
                }
                KEY_ACTION_ORDER => {
                    settings.action_order =
                        value.split(ACTION_ORDER_SEPARATOR).map(str::to_string).collect();
                }
                KEY_DISABLED_ACTION => {
                    settings.disabled_actions.insert(value.to_string());
                }
                KEY_WEB_BUTTON => {
                    if let Some(button) = WebButton::parse(value)
                        && settings.web_button(button.number).is_none()
                    {
                        settings.web_buttons.push(button);
                    }
                }
                KEY_EXCLUDED_APPLICATION => settings.exclude_application(value),
                _ => {}
            }
        }
        settings
    }

    pub fn serialize(&self) -> String {
        let language = match self.language {
            LanguagePreference::System => FOLLOWS_SYSTEM,
            LanguagePreference::Fixed(language) => language.code(),
        };
        let accent = match self.accent {
            AccentPreference::System => FOLLOWS_SYSTEM.to_string(),
            AccentPreference::Fixed(color) => color.to_hex_code(),
        };
        let mut lines = vec![
            format!("{KEY_LANGUAGE}={language}"),
            format!("{KEY_THEME}={}", self.theme.storage_name()),
            format!("{KEY_ACCENT}={accent}"),
            format!(
                "{KEY_SCREEN_TEXT_SHORTCUT}={}",
                self.shortcuts.get(ShortcutPurpose::ReadScreenText)
            ),
            format!("{KEY_KEYBOARD_SELECTION}={}", self.keyboard_selection.storage_name()),
            format!(
                "{KEY_SELECTION_SHORTCUT}={}",
                self.shortcuts.get(ShortcutPurpose::OpenForSelection)
            ),
            format!("{KEY_ASSISTANT}={}", self.assistant.storage_name()),
            format!("{KEY_UPDATES}={}", self.updates.storage_name()),
            format!("{KEY_COPIES_SELECTION}={}", self.copies_selection),
            format!("{KEY_PASTE_BUTTON}={}", PasteButton::storage_name(self.paste_button)),
            format!("{KEY_CALCULATION_PLACEMENT}={}", self.calculation_placement.storage_name()),
        ];
        if let Some(currency) = self.target_currency {
            lines.push(format!("{KEY_TARGET_CURRENCY}={currency}"));
        }
        if self.is_startup_default_applied {
            lines.push(format!("{KEY_STARTUP_DEFAULT_APPLIED}={VALUE_TRUE}"));
        }
        if self.is_welcome_completed {
            lines.push(format!("{KEY_WELCOME_COMPLETED}={VALUE_TRUE}"));
        }
        if let Some(version) = self.seen_news {
            lines.push(format!("{KEY_SEEN_NEWS}={version}"));
        }
        if let Some(version) = self.attempted_update {
            lines.push(format!("{KEY_ATTEMPTED_UPDATE}={version}"));
        }
        if !self.action_order.is_empty() {
            let order = self.action_order.join(ACTION_ORDER_SEPARATOR);
            lines.push(format!("{KEY_ACTION_ORDER}={order}"));
        }
        lines.extend(
            self.disabled_actions
                .iter()
                .map(|identifier| format!("{KEY_DISABLED_ACTION}={identifier}")),
        );
        lines.extend(
            self.web_buttons
                .iter()
                .map(|button| format!("{KEY_WEB_BUTTON}={}", button.serialize())),
        );
        lines.extend(
            self.excluded_applications
                .iter()
                .map(|name| format!("{KEY_EXCLUDED_APPLICATION}={name}")),
        );
        lines.join("\n") + "\n"
    }

    /// Keeps the default when the shortcut cannot be read.
    fn assign_shortcut(&mut self, purpose: ShortcutPurpose, value: &str) {
        if let Some(shortcut) = KeyboardShortcut::parse(value) {
            self.shortcuts.set(purpose, shortcut);
        }
    }

    /// The shortcuts that are in use. An older settings file can hold the keys that
    /// have since become the default of another shortcut; these stay as they were.
    pub fn active_shortcuts(&self) -> Vec<(ShortcutPurpose, KeyboardShortcut)> {
        let screen_text = self.shortcuts.get(ShortcutPurpose::ReadScreenText);
        let selection = self.shortcuts.get(ShortcutPurpose::OpenForSelection);
        let mut active = vec![(ShortcutPurpose::ReadScreenText, screen_text)];
        if self.keyboard_selection != KeyboardSelectionMode::Off && selection != screen_text {
            active.push((ShortcutPurpose::OpenForSelection, selection));
        }
        active
    }

    /// The tour through the welcome window shows everything, so its news as well.
    pub fn complete_welcome(&mut self) {
        self.is_welcome_completed = true;
        self.seen_news = Some(LATEST_NEWS_VERSION);
    }

    /// Whether Wisp has been updated since the user has last seen its news.
    pub fn has_unseen_news(&self) -> bool {
        self.is_welcome_completed && self.seen_news < Some(LATEST_NEWS_VERSION)
    }

    pub fn is_action_enabled(&self, identifier: ActionIdentifier) -> bool {
        !self.disabled_actions.contains(&identifier.to_string())
    }

    pub fn toggle_action(&mut self, identifier: ActionIdentifier) {
        let name = identifier.to_string();
        if !self.disabled_actions.remove(&name) {
            self.disabled_actions.insert(name);
        }
    }

    pub fn web_buttons(&self) -> &[WebButton] {
        &self.web_buttons
    }

    pub fn web_button(&self, number: u32) -> Option<&WebButton> {
        self.web_buttons.iter().find(|button| button.number == number)
    }

    pub fn add_web_button(&mut self, target: WebButtonTarget) {
        let highest_number = self.web_buttons.iter().map(|button| button.number).max();
        let number = highest_number.unwrap_or_default().saturating_add(1);
        self.web_buttons.push(WebButton { number, target });
    }

    pub fn change_web_button(&mut self, number: u32, target: WebButtonTarget) {
        if let Some(button) = self.web_buttons.iter_mut().find(|button| button.number == number) {
            button.target = target;
        }
    }

    /// Forgets its place and state too, because a later button can get its number.
    pub fn remove_web_button(&mut self, number: u32) {
        let identifier = ActionIdentifier::WebButton(number).to_string();
        self.web_buttons.retain(|button| button.number != number);
        self.action_order.retain(|ordered| *ordered != identifier);
        self.disabled_actions.remove(&identifier);
    }

    pub fn has_site_button(&self, site: WebSite) -> bool {
        self.site_button_numbers(site).next().is_some()
    }

    pub fn toggle_site_button(&mut self, site: WebSite) {
        let numbers: Vec<u32> = self.site_button_numbers(site).collect();
        if numbers.is_empty() {
            self.add_web_button(WebButtonTarget::Site(site));
        }
        for number in numbers {
            self.remove_web_button(number);
        }
    }

    fn site_button_numbers(&self, site: WebSite) -> impl Iterator<Item = u32> {
        self.web_buttons
            .iter()
            .filter(move |button| button.target == WebButtonTarget::Site(site))
            .map(|button| button.number)
    }

    /// Executable file names such as `KeePass.exe`.
    pub fn excluded_applications(&self) -> &[String] {
        &self.excluded_applications
    }

    pub fn is_application_excluded(&self, executable_name: &str) -> bool {
        let wanted = executable_name.to_lowercase();
        self.excluded_applications
            .iter()
            .any(|excluded| excluded.to_lowercase() == wanted)
    }

    pub fn exclude_application(&mut self, executable_name: &str) {
        if !executable_name.is_empty() && !self.is_application_excluded(executable_name) {
            self.excluded_applications.push(executable_name.to_string());
        }
    }

    pub fn include_application(&mut self, index: usize) {
        if index < self.excluded_applications.len() {
            self.excluded_applications.remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::web_button::{ButtonCondition, CustomPage};

    #[test]
    fn settings_survive_a_round_trip() {
        let shortcut = |text| KeyboardShortcut::parse(text).expect("a shortcut");
        let mut shortcuts = ShortcutAssignments::default();
        shortcuts.set(ShortcutPurpose::ReadScreenText, shortcut("Ctrl + Shift + F9"));
        shortcuts.set(ShortcutPurpose::OpenForSelection, shortcut("Win + Alt + 5"));
        let mut settings = UserSettings {
            language: LanguagePreference::Fixed(UiLanguage::Turkish),
            theme: ThemePreference::Dark,
            accent: AccentPreference::Fixed(RgbaColor::new(0x0A, 0xB0, 0xFF, 0xFF)),
            shortcuts,
            keyboard_selection: KeyboardSelectionMode::Automatic,
            assistant: AiAssistant::Claude,
            target_currency: Currency::from_code("USD"),
            is_startup_default_applied: true,
            is_welcome_completed: true,
            seen_news: ReleaseVersion::parse("1.2.3"),
            updates: UpdateMode::Ask,
            attempted_update: ReleaseVersion::parse("1.3.0"),
            copies_selection: true,
            paste_button: Some(PasteButton::Right),
            calculation_placement: ResultPlacement::Append,
            action_order: vec!["copy_text".to_string(), "cut_text".to_string()],
            ..UserSettings::default()
        };
        settings.toggle_action(ActionIdentifier::BuiltIn("web_search"));
        settings.add_web_button(WebButtonTarget::Site(WebSite::YouTube));
        let page = CustomPage::try_new("Müşteri = 1", "a.com/?q={text}", ButtonCondition::Numbers);
        settings.add_web_button(WebButtonTarget::Custom(page.expect("a page")));
        settings.exclude_application("KeePass.exe");
        settings.exclude_application("Café=Tool.exe");
        assert_eq!(UserSettings::parse(&settings.serialize()), settings);
    }

    #[test]
    fn unreadable_lines_fall_back_to_defaults() {
        let settings = UserSettings::parse("garbage\r\nlanguage=xx\r\ntheme=purple\r\naccent=#12345\r\nscreen_text_shortcut=Ctrl + C\r\nai_assistant=clippy\r\nfuture_option=1\r\n");
        assert_eq!(settings, UserSettings::default());
    }

    #[test]
    fn updates_stay_off_after_the_update_that_installs_them() {
        assert_eq!(UserSettings::parse("check_for_updates=false").updates, UpdateMode::Off);
        assert_eq!(UserSettings::parse("check_for_updates=true").updates, UpdateMode::Automatic);
    }

    #[test]
    fn the_middle_button_still_pastes_after_an_update() {
        let paste_button = |text| UserSettings::parse(text).paste_button;
        assert_eq!(paste_button("middle_button_paste=true"), Some(PasteButton::Middle));
        assert_eq!(paste_button("middle_button_paste=false"), None);
    }

    #[test]
    fn news_are_shown_once_and_only_after_an_update() {
        let mut new_user = UserSettings::default();
        assert!(!new_user.has_unseen_news());
        new_user.complete_welcome();
        assert!(!new_user.has_unseen_news());

        let mut updated_user = UserSettings::parse("welcome_completed=true");
        assert!(updated_user.has_unseen_news());
        updated_user.complete_welcome();
        assert!(!UserSettings::parse(&updated_user.serialize()).has_unseen_news());
        // A version without news of its own.
        assert!(!UserSettings::parse("welcome_completed=true\nseen_news=99.0.0").has_unseen_news());
    }

    #[test]
    fn a_site_is_added_once_and_removed_completely() {
        let mut settings = UserSettings::default();
        settings.toggle_site_button(WebSite::YouTube);
        settings.toggle_site_button(WebSite::GitHub);
        assert!(settings.has_site_button(WebSite::YouTube));
        settings.add_web_button(WebButtonTarget::Site(WebSite::YouTube));
        settings.toggle_site_button(WebSite::YouTube);
        assert!(!settings.has_site_button(WebSite::YouTube));
        assert_eq!(settings.web_buttons().len(), 1);
    }

    #[test]
    fn keys_are_never_used_for_two_shortcuts() {
        let settings = UserSettings::parse("screen_text_shortcut=Win + Shift + Q");
        let taken = KeyboardShortcut::parse("Win + Shift + Q").expect("a shortcut");
        assert_eq!(settings.active_shortcuts(), [(ShortcutPurpose::ReadScreenText, taken)]);
        assert_eq!(UserSettings::default().active_shortcuts().len(), 2);
        assert_eq!(UserSettings::parse("keyboard_selection=off").active_shortcuts().len(), 1);
    }

    #[test]
    fn toggling_an_action_twice_turns_it_back_on() {
        let mut settings = UserSettings::default();
        let copy_text = ActionIdentifier::BuiltIn("copy_text");
        settings.toggle_action(copy_text);
        assert!(!settings.is_action_enabled(copy_text));
        settings.toggle_action(copy_text);
        assert!(settings.is_action_enabled(copy_text));
    }

    #[test]
    fn a_new_button_does_not_inherit_the_state_of_a_removed_one() {
        let mut settings = UserSettings::default();
        settings.add_web_button(WebButtonTarget::Site(WebSite::YouTube));
        settings.add_web_button(WebButtonTarget::Site(WebSite::GitHub));
        let identifier = settings.web_buttons()[1].identifier();
        settings.toggle_action(identifier);
        settings.action_order = vec![identifier.to_string(), "copy_text".to_string()];

        settings.remove_web_button(2);
        settings.add_web_button(WebButtonTarget::Site(WebSite::Spotify));
        assert_eq!(settings.web_buttons()[1].identifier(), identifier);
        assert!(settings.is_action_enabled(identifier));
        assert_eq!(settings.action_order, ["copy_text"]);
    }

    #[test]
    fn excluded_applications_ignore_case_and_duplicates() {
        let mut settings = UserSettings::default();
        settings.exclude_application("KeePass.exe");
        settings.exclude_application("keepass.EXE");
        assert_eq!(settings.excluded_applications().len(), 1);
        assert!(settings.is_application_excluded("KEEPASS.exe"));
        settings.include_application(0);
        assert!(!settings.is_application_excluded("KeePass.exe"));
        settings.include_application(5);
    }
}
