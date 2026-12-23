//! Regional settings and display language of the signed-in Windows user.

use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, GetUserPreferredUILanguages, LOCALE_SDECIMAL,
    MUI_LANGUAGE_NAME,
};
use windows::core::{PCWSTR, PWSTR};

use crate::localization::ui_language::{LanguagePreference, UiLanguage};
use crate::localization::ui_text::UiText;

const MAXIMUM_LOCALE_NAME_LENGTH: usize = 85;
const MAXIMUM_LANGUAGE_LIST_LENGTH: usize = 1024;
const MAXIMUM_SEPARATOR_LENGTH: usize = 8;
const FALLBACK_DECIMAL_SEPARATOR: char = '.';
const TURKIC_LANGUAGE_PREFIXES: &[&str] = &["tr", "az"];

pub fn resolve_ui_text(preference: LanguagePreference) -> &'static UiText {
    resolve_ui_language(preference).text()
}

pub fn resolve_ui_language(preference: LanguagePreference) -> UiLanguage {
    match preference {
        LanguagePreference::System => {
            UiLanguage::from_preferred_tags(&windows_display_language_tags())
        }
        LanguagePreference::Fixed(language) => language,
    }
}

/// Display languages such as `tr-TR`, most preferred first. This is the language
/// of Windows itself, which may differ from the regional format used below.
fn windows_display_language_tags() -> Vec<String> {
    let mut language_count = 0;
    let mut buffer = [0u16; MAXIMUM_LANGUAGE_LIST_LENGTH];
    let mut buffer_length = buffer.len() as u32;
    let query_result = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut language_count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut buffer_length,
        )
    };
    if query_result.is_err() {
        return Vec::new();
    }
    // Null-terminated names, one after the other.
    String::from_utf16_lossy(&buffer)
        .split('\0')
        .take(language_count as usize)
        .map(str::to_string)
        .collect()
}

/// Decimal separator configured in Windows: `,` for Turkish, `.` for English.
pub fn user_decimal_separator() -> char {
    let mut buffer = [0u16; MAXIMUM_SEPARATOR_LENGTH];
    // A null locale name selects the current user's settings.
    let written_length =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut buffer)) };
    decode_null_terminated(&buffer, written_length)
        .chars()
        .next()
        .unwrap_or(FALLBACK_DECIMAL_SEPARATOR)
}

/// Whether the user's language distinguishes dotted `i/İ` from dotless `ı/I`.
pub fn user_language_has_dotless_i() -> bool {
    let mut buffer = [0u16; MAXIMUM_LOCALE_NAME_LENGTH];
    let written_length = unsafe { GetUserDefaultLocaleName(&mut buffer) };
    let locale_name = decode_null_terminated(&buffer, written_length);
    let language = locale_name.split('-').next().unwrap_or_default();
    TURKIC_LANGUAGE_PREFIXES
        .iter()
        .any(|prefix| language.eq_ignore_ascii_case(prefix))
}

/// `written_length` includes the terminating null and is zero on failure.
fn decode_null_terminated(buffer: &[u16], written_length: i32) -> String {
    let text_length = (written_length.max(1) - 1) as usize;
    String::from_utf16_lossy(&buffer[..text_length.min(buffer.len())])
}
