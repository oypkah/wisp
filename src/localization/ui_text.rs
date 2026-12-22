//! Every string the user can see. Each language fills in the whole struct, so a
//! missing translation does not compile.

use windows::core::PCWSTR;

/// Stands for the current shortcut in a translation.
pub const SHORTCUT_PLACEHOLDER: &str = "{shortcut}";

pub struct UiText {
    /// Lets DirectWrite pick the right font for scripts Segoe UI does not cover.
    pub locale_name: PCWSTR,
    /// What Google Translate calls this language.
    pub translation_language: &'static str,
    /// The language's own name, as listed in the settings.
    pub language_name: &'static str,
    pub tray_tooltip_active: &'static str,
    pub tray_tooltip_paused: &'static str,
    /// Used by the tray menu and by the last button on the bar.
    pub label_settings: &'static str,
    /// Used by the tray menu and the settings.
    pub label_read_screen_text: &'static str,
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
    pub tooltip_reveal_path: &'static str,
    pub tooltip_copy_color: &'static str,
    pub tooltip_math_replace: &'static str,
    pub tooltip_math_copy: &'static str,
    pub label_open_link: &'static str,
    pub label_reveal_path: &'static str,
    pub settings_label_math: &'static str,
    pub settings_label_color: &'static str,
    pub settings_label_open: &'static str,
    /// The button for whichever assistant is chosen.
    pub settings_label_ask_assistant: &'static str,
    pub settings_window_title: &'static str,
    pub settings_section_general: &'static str,
    pub settings_section_appearance: &'static str,
    pub settings_section_buttons: &'static str,
    pub settings_section_excluded: &'static str,
    pub settings_start_with_windows: &'static str,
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
