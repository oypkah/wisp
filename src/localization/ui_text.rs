//! Every string the user can see. Each language fills in the whole struct, so a
//! missing translation does not compile.

use windows::core::PCWSTR;

pub struct UiText {
    /// Lets DirectWrite pick the right font for scripts Segoe UI does not cover.
    pub locale_name: PCWSTR,
    /// The language's own name, as listed in the settings.
    pub language_name: &'static str,
    pub tray_tooltip_active: &'static str,
    pub tray_tooltip_paused: &'static str,
    /// Used by the tray menu and by the last button on the bar.
    pub label_settings: &'static str,
    pub tray_menu_pause: &'static str,
    pub tray_menu_resume: &'static str,
    pub tray_menu_quit: &'static str,
    pub startup_failure_message: &'static str,
    pub tooltip_cut: &'static str,
    pub tooltip_copy: &'static str,
    pub tooltip_paste: &'static str,
    pub tooltip_change_case: &'static str,
    pub tooltip_clean_whitespace: &'static str,
    pub tooltip_web_search: &'static str,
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
    pub settings_window_title: &'static str,
    pub settings_section_general: &'static str,
    pub settings_section_buttons: &'static str,
    pub settings_section_excluded: &'static str,
    pub settings_start_with_windows: &'static str,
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
    pub welcome_title: &'static str,
    pub welcome_subtitle: &'static str,
    pub welcome_practice_hint: &'static str,
    /// Replaces the hint once the bar has opened.
    pub welcome_practice_done: &'static str,
    /// Tells where to find Wisp. The `^` is the arrow that shows hidden icons.
    pub welcome_location: &'static str,
    pub welcome_close: &'static str,
}
