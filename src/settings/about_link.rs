//! What the page about Wisp offers to open.

use crate::constants::about_constants::{
    LICENSE_URL, PRIVACY_URL, RELEASE_NOTES_URL_PREFIX, REPORT_PROBLEM_URL,
    SETTINGS_FOLDER_DISPLAY_PATH, SOURCE_CODE_DISPLAY_ADDRESS, SOURCE_CODE_URL,
};
use crate::constants::theme_palette::{
    GLYPH_DOCUMENT, GLYPH_FEEDBACK, GLYPH_FOLDER, GLYPH_LOCK, GLYPH_NEWS, GLYPH_SOURCE_CODE,
};
use crate::constants::update_constants::RELEASE_TAG_PREFIX;
use crate::localization::ui_text::UiText;
use crate::platform::shell_launcher::{open_file_explorer, open_url};
use crate::platform::user_data::user_data_folder;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutLink {
    ReleaseNotes,
    SourceCode,
    ReportProblem,
    Privacy,
    License,
    SettingsFolder,
}

impl AboutLink {
    pub const ALL: [Self; 6] = [
        Self::ReleaseNotes,
        Self::SourceCode,
        Self::ReportProblem,
        Self::Privacy,
        Self::License,
        Self::SettingsFolder,
    ];

    pub const fn label(self, text: &UiText) -> &'static str {
        match self {
            Self::ReleaseNotes => text.about_release_notes,
            Self::SourceCode => text.about_source_code,
            Self::ReportProblem => text.about_report_problem,
            Self::Privacy => text.about_privacy,
            Self::License => text.about_license,
            Self::SettingsFolder => text.about_settings_folder,
        }
    }

    pub const fn hint(self, text: &UiText) -> &'static str {
        match self {
            Self::ReleaseNotes => text.about_hint_release_notes,
            Self::SourceCode => SOURCE_CODE_DISPLAY_ADDRESS,
            Self::ReportProblem => text.about_hint_report_problem,
            Self::Privacy => text.about_hint_privacy,
            Self::License => text.about_hint_license,
            Self::SettingsFolder => SETTINGS_FOLDER_DISPLAY_PATH,
        }
    }

    pub const fn glyph(self) -> char {
        match self {
            Self::ReleaseNotes => GLYPH_NEWS,
            Self::SourceCode => GLYPH_SOURCE_CODE,
            Self::ReportProblem => GLYPH_FEEDBACK,
            Self::Privacy => GLYPH_LOCK,
            Self::License => GLYPH_DOCUMENT,
            Self::SettingsFolder => GLYPH_FOLDER,
        }
    }

    pub fn open(self) {
        match self {
            Self::ReleaseNotes => open_url(&release_notes_url()),
            Self::SourceCode => open_url(SOURCE_CODE_URL),
            Self::ReportProblem => open_url(REPORT_PROBLEM_URL),
            Self::Privacy => open_url(PRIVACY_URL),
            Self::License => open_url(LICENSE_URL),
            Self::SettingsFolder => {
                if let Some(folder) = user_data_folder() {
                    open_file_explorer(&format!("\"{}\"", folder.display()));
                }
            }
        }
    }
}

fn release_notes_url() -> String {
    format!("{RELEASE_NOTES_URL_PREFIX}{RELEASE_TAG_PREFIX}{}", env!("CARGO_PKG_VERSION"))
}
