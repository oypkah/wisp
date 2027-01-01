//! Every string the user can see. Each language fills in the whole struct, so a
//! missing translation does not compile.

use std::fmt::Display;

use windows::core::PCWSTR;

use crate::domain::measurement::Unit;
use crate::domain::paste_button::PasteButton;
use crate::domain::result_placement::ResultPlacement;

/// Stands for the current shortcut in a translation.
pub const SHORTCUT_PLACEHOLDER: &str = "{shortcut}";
/// Stands for the number of a version in a translation.
pub const VERSION_PLACEHOLDER: &str = "{version}";
/// Stands for a month and a day in a translation.
pub const DATE_PLACEHOLDER: &str = "{date}";

pub fn insert_version(translation: &str, version: impl Display) -> String {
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
    /// Lower-case names of units that are converted. The symbols and the English
    /// names are recognized in every language.
    pub unit_names: &'static [(&'static str, Unit)],
    /// Lower-case names of currencies with their code or symbol. A `$` can also
    /// mean the user's own dollar.
    pub currency_names: &'static [(&'static str, &'static str)],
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
    /// For a selection that Wisp has copied by itself.
    pub tooltip_copied: &'static str,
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
    pub tooltip_write_email: &'static str,
    pub tooltip_copy_color: &'static str,
    pub tooltip_result_replace: &'static str,
    pub tooltip_result_copy: &'static str,
    /// The result of a calculation is written behind it.
    pub tooltip_result_append: &'static str,
    /// Contains `DATE_PLACEHOLDER`.
    pub tooltip_rate_date: &'static str,
    pub tooltip_iban_copy: &'static str,
    pub tooltip_iban_invalid: &'static str,
    pub label_open_link: &'static str,
    pub label_open_map: &'static str,
    pub label_reveal_path: &'static str,
    pub label_write_email: &'static str,
    /// Stands in front of a colon and the result.
    pub label_sum: &'static str,
    pub label_iban_valid: &'static str,
    pub label_iban_invalid: &'static str,
    /// Shown instead of an amount.
    pub label_rates_unavailable: &'static str,
    /// Names a button on the bar and in the settings.
    pub label_track_parcel: &'static str,
    pub settings_label_math: &'static str,
    pub settings_label_color: &'static str,
    pub settings_label_open: &'static str,
    pub settings_label_units: &'static str,
    pub settings_label_currency: &'static str,
    pub settings_label_dates: &'static str,
    pub settings_label_bank_account: &'static str,
    /// The button for whichever assistant is chosen.
    pub settings_label_ask_assistant: &'static str,
    pub settings_window_title: &'static str,
    /// The titles of the pages are also the entries of the list next to them.
    pub settings_page_general: &'static str,
    pub settings_page_appearance: &'static str,
    pub settings_page_results: &'static str,
    pub settings_page_buttons: &'static str,
    pub settings_page_applications: &'static str,
    pub settings_page_about: &'static str,
    /// One line of explanation below the title of a page or the label of a setting.
    pub settings_hint_general: &'static str,
    pub settings_hint_appearance: &'static str,
    pub settings_hint_results: &'static str,
    pub settings_hint_buttons: &'static str,
    pub settings_hint_applications: &'static str,
    pub settings_hint_about: &'static str,
    pub settings_hint_start_with_windows: &'static str,
    pub settings_hint_updates_ask: &'static str,
    /// Replaces the hint while updates are installed without a question.
    pub settings_hint_updates_automatic: &'static str,
    pub settings_hint_copy_on_selection: &'static str,
    pub settings_hint_mouse_paste: &'static str,
    pub settings_hint_right_button_paste: &'static str,
    pub settings_hint_read_screen_text: &'static str,
    pub settings_hint_assistant: &'static str,
    pub settings_hint_language: &'static str,
    pub settings_hint_theme: &'static str,
    pub settings_hint_accent: &'static str,
    /// Examples of text that has a result.
    pub settings_hint_math: &'static str,
    pub settings_hint_units: &'static str,
    pub settings_hint_currency: &'static str,
    pub settings_hint_dates: &'static str,
    pub settings_hint_color: &'static str,
    pub settings_hint_open: &'static str,
    pub settings_hint_bank_account: &'static str,
    pub settings_start_with_windows: &'static str,
    /// Asks what happens with new versions: nothing, a question, or an update.
    pub settings_updates: &'static str,
    pub settings_updates_ask: &'static str,
    pub settings_copy_on_selection: &'static str,
    pub settings_mouse_paste: &'static str,
    pub settings_middle_button: &'static str,
    pub settings_right_button: &'static str,
    /// Contains `VERSION_PLACEHOLDER`.
    pub settings_update_available: &'static str,
    /// The button that installs the update.
    pub settings_install_update: &'static str,
    /// Shown while the update is downloaded.
    pub settings_update_downloading: &'static str,
    /// Shown while the settings wait for the keys of a new shortcut.
    pub settings_shortcut_prompt: &'static str,
    /// The keys would get in the way of typing or belong to the other shortcut.
    pub settings_shortcut_rejected: &'static str,
    /// Asks when the bar opens for text that is selected with the keyboard.
    pub settings_keyboard_selection: &'static str,
    pub settings_hint_keyboard_selection: &'static str,
    /// Replaces the hint while a keyboard hook is needed.
    pub settings_hint_keyboard_listening: &'static str,
    /// The first and the last of the choices for the keyboard and for updates.
    pub settings_off: &'static str,
    pub settings_automatic: &'static str,
    pub settings_keyboard_selection_shortcut: &'static str,
    /// Names the shortcut that opens the bar.
    pub settings_selection_shortcut: &'static str,
    pub settings_hint_selection_shortcut: &'static str,
    /// Stands below the name of Wisp in every page. Contains `VERSION_PLACEHOLDER`.
    pub settings_version: &'static str,
    /// One sentence below the name of Wisp.
    pub about_description: &'static str,
    pub about_release_notes: &'static str,
    pub about_hint_release_notes: &'static str,
    pub about_source_code: &'static str,
    pub about_report_problem: &'static str,
    pub about_hint_report_problem: &'static str,
    pub about_privacy: &'static str,
    pub about_hint_privacy: &'static str,
    pub about_license: &'static str,
    pub about_hint_license: &'static str,
    pub about_settings_folder: &'static str,
    /// Names the choice between the AI chats, also in the welcome window.
    pub settings_assistant: &'static str,
    pub settings_theme: &'static str,
    pub settings_theme_system: &'static str,
    pub settings_theme_light: &'static str,
    pub settings_theme_dark: &'static str,
    pub settings_accent: &'static str,
    /// Asks where the result of a calculation is written. An example stands below it.
    pub settings_write_calculation: &'static str,
    pub settings_replace_calculation: &'static str,
    pub settings_continue_calculation: &'static str,
    /// The name of the currency stands below it.
    pub settings_target_currency: &'static str,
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
    /// Leads to the next step of the welcome window.
    pub welcome_next: &'static str,
    pub welcome_back: &'static str,
    pub welcome_personalize_title: &'static str,
    pub welcome_personalize_subtitle: &'static str,
    /// Names a switch.
    pub welcome_update_automatically: &'static str,
    pub welcome_buttons_title: &'static str,
    pub welcome_buttons_subtitle: &'static str,
    /// Tells where the buttons for other websites are added.
    pub welcome_buttons_note: &'static str,
    /// Stands below `about_release_notes` after an update. Contains `VERSION_PLACEHOLDER`.
    pub news_subtitle: &'static str,
}

impl UiText {
    pub const fn paste_button_name(&self, choice: Option<PasteButton>) -> &'static str {
        match choice {
            None => self.settings_off,
            Some(PasteButton::Middle) => self.settings_middle_button,
            Some(PasteButton::Right) => self.settings_right_button,
        }
    }

    pub const fn result_placement_name(&self, placement: ResultPlacement) -> &'static str {
        match placement {
            ResultPlacement::Replace => self.settings_replace_calculation,
            ResultPlacement::Append => self.settings_continue_calculation,
        }
    }

    pub const fn mouse_paste_hint(&self, choice: Option<PasteButton>) -> &'static str {
        match choice {
            Some(PasteButton::Right) => self.settings_hint_right_button_paste,
            None | Some(PasteButton::Middle) => self.settings_hint_mouse_paste,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::currency::Currency;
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
    fn every_name_of_a_unit_or_currency_can_be_found() {
        for language in UiLanguage::ALL {
            let text = language.text();
            assert!(text.tooltip_rate_date.contains(DATE_PLACEHOLDER), "{language:?}");
            for (name, _) in text.unit_names {
                assert_eq!(*name, name.to_lowercase(), "{language:?}");
            }
            for (name, mark) in text.currency_names {
                assert_eq!(*name, name.to_lowercase(), "{language:?}");
                assert!(*mark == "$" || Currency::from_code(mark).is_some(), "{name}: {mark}");
            }
        }
    }

    #[test]
    fn every_translation_names_the_version() {
        for language in UiLanguage::ALL {
            let text = language.text();
            for translation in [
                text.tray_menu_update,
                text.settings_update_available,
                text.settings_version,
                text.news_subtitle,
            ] {
                assert!(translation.contains(VERSION_PLACEHOLDER), "{language:?}: {translation}");
            }
        }
    }
}
