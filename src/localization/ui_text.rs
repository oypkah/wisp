//! Every string the user can see. Each language fills in the whole struct, so a
//! missing translation does not compile.

use windows::core::PCWSTR;

use crate::update::release::ReleaseVersion;

/// Stands for the current shortcut in a translation.
pub const SHORTCUT_PLACEHOLDER: &str = "{shortcut}";
/// Stands for the number of a new version in a translation.
pub const VERSION_PLACEHOLDER: &str = "{version}";

pub fn insert_version(translation: &str, version: ReleaseVersion) -> String {
    translation.replace(VERSION_PLACEHOLDER, &version.to_string())
}

pub struct UiText {
    /// Lets DirectWrite pick the right font for scripts Segoe UI does not cover.
    pub locale_name: PCWSTR,
    /// What Google Translate calls this language.
    pub translation_language: &'static str,
    /// The language's own name, as listed in the settings.
    pub language_name: &'static str,
    /// The Amazon store most people who read this language use.
    pub amazon_domain: &'static str,
    /// What the user types where the selected text belongs in an address.
    pub selection_placeholder: &'static str,
    pub tray_tooltip_active: &'static str,
    pub tray_tooltip_paused: &'static str,
    /// Used by the tray menu and by the last button on the bar.
    pub label_settings: &'static str,
    /// Used by the tray menu and the settings.
    pub label_read_screen_text: &'static str,
    /// Contains `VERSION_PLACEHOLDER`.
    pub tray_menu_update: &'static str,
    pub tray_menu_pause: &'static str,
    pub tray_menu_resume: &'static str,
    pub tray_menu_quit: &'static str,
    pub startup_failure_message: &'static str,
    pub tooltip_cut: &'static str,
    pub tooltip_copy: &'static str,
    pub tooltip_paste: &'static str,
    pub tooltip_change_case: &'static str,
    pub tooltip_clean_whitespace: &'static str,
    pub tooltip_translate: &'static str,
    pub tooltip_web_search: &'static str,
    pub tooltip_ask_chatgpt: &'static str,
    /// Gemini takes no text from Wisp, so the user pastes it there.
    pub tooltip_open_gemini: &'static str,
    pub tooltip_ask_claude: &'static str,
    pub tooltip_open_link: &'static str,
    pub tooltip_open_map: &'static str,
    pub tooltip_reveal_path: &'static str,
    pub tooltip_copy_color: &'static str,
    pub tooltip_math_replace: &'static str,
    pub tooltip_math_copy: &'static str,
    pub label_open_link: &'static str,
    pub label_open_map: &'static str,
    pub label_reveal_path: &'static str,
    /// Names a button on the bar and in the settings.
    pub label_track_parcel: &'static str,
    pub settings_label_math: &'static str,
    pub settings_label_color: &'static str,
    pub settings_label_open: &'static str,
    /// The button for whichever assistant is chosen.
    pub settings_label_ask_assistant: &'static str,
    pub settings_window_title: &'static str,
    /// The titles of the pages are also the entries of the list next to them.
    pub settings_page_general: &'static str,
    pub settings_page_appearance: &'static str,
    pub settings_page_buttons: &'static str,
    pub settings_page_applications: &'static str,
    /// One line of explanation below the title of a page or the label of a setting.
    pub settings_hint_general: &'static str,
    pub settings_hint_appearance: &'static str,
    pub settings_hint_buttons: &'static str,
    pub settings_hint_applications: &'static str,
    pub settings_hint_start_with_windows: &'static str,
    pub settings_hint_check_for_updates: &'static str,
    pub settings_hint_read_screen_text: &'static str,
    pub settings_hint_assistant: &'static str,
    pub settings_hint_language: &'static str,
    pub settings_hint_theme: &'static str,
    pub settings_hint_accent: &'static str,
    pub settings_start_with_windows: &'static str,
    pub settings_check_for_updates: &'static str,
    /// Contains `VERSION_PLACEHOLDER`.
    pub settings_update_available: &'static str,
    /// The button that installs the update.
    pub settings_install_update: &'static str,
    /// Shown while the update is downloaded.
    pub settings_update_downloading: &'static str,
    /// Shown while the settings wait for the keys of a new shortcut.
    pub settings_shortcut_prompt: &'static str,
    /// The keys would get in the way of typing.
    pub settings_shortcut_rejected: &'static str,
    /// Names the choice between the AI chats, also in the welcome window.
    pub settings_assistant: &'static str,
    pub settings_theme: &'static str,
    pub settings_theme_system: &'static str,
    pub settings_theme_light: &'static str,
    pub settings_theme_dark: &'static str,
    pub settings_accent: &'static str,
    pub settings_language: &'static str,
    pub settings_language_system: &'static str,
    pub settings_no_excluded_applications: &'static str,
    pub settings_add_application: &'static str,
    pub settings_browse_application: &'static str,
    pub settings_application_file_filter: &'static str,
    pub settings_add_button: &'static str,
    /// Starts the dialog for a button of the user's own and is its title.
    pub settings_own_button: &'static str,
    pub button_name: &'static str,
    pub button_address: &'static str,
    /// Contains `selection_placeholder`.
    pub button_address_hint: &'static str,
    /// Asks for which text the button appears.
    pub button_condition: &'static str,
    pub button_for_any_text: &'static str,
    pub button_for_numbers: &'static str,
    pub button_save: &'static str,
    pub button_cancel: &'static str,
    pub message_no_screen_text: &'static str,
    pub message_no_recognition_language: &'static str,
    pub welcome_title: &'static str,
    pub welcome_subtitle: &'static str,
    pub welcome_practice_hint: &'static str,
    /// Replaces the hint once the bar has opened.
    pub welcome_practice_done: &'static str,
    /// Belongs to a picture. Contains `SHORTCUT_PLACEHOLDER`.
    pub welcome_screen_text_hint: &'static str,
    /// Replaces the hint once the text of the picture has been read.
    pub welcome_screen_text_done: &'static str,
    /// Tells where to find Wisp. The `^` is the arrow that shows hidden icons.
    pub welcome_location: &'static str,
    pub welcome_close: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::ui_language::UiLanguage;

    #[test]
    fn every_address_hint_shows_the_placeholder_to_type() {
        for language in UiLanguage::ALL {
            let text = language.text();
            let hint = text.button_address_hint;
            assert!(hint.contains(text.selection_placeholder), "{language:?}: {hint}");
        }
    }

    #[test]
    fn every_translation_names_the_new_version() {
        for language in UiLanguage::ALL {
            let text = language.text();
            for translation in [text.tray_menu_update, text.settings_update_available] {
                assert!(translation.contains(VERSION_PLACEHOLDER), "{language:?}: {translation}");
            }
        }
    }
}
