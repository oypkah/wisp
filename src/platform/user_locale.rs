//! Regional settings and display language of the signed-in Windows user.

use windows::Win32::Globalization::{
    GetLocaleInfoEx, GetUserDefaultLocaleName, GetUserPreferredUILanguages, LOCALE_IDATE,
    LOCALE_IMEASURE, LOCALE_RETURN_GENITIVE_NAMES, LOCALE_SABBREVMONTHNAME1, LOCALE_SDAYNAME1,
    LOCALE_SDECIMAL, LOCALE_SINTLSYMBOL, LOCALE_SMONTHNAME1, LOCALE_STHOUSAND, MUI_LANGUAGE_NAME,
};
use windows::core::{PCWSTR, PWSTR, w};

use crate::domain::calendar_date::{DateOrder, DateWords};
use crate::domain::currency::Currency;
use crate::domain::measurement::MeasurementSystem;
use crate::domain::regional_format::RegionalFormat;
use crate::domain::written_number::NumberSeparators;
use crate::localization::ui_language::{LanguagePreference, UiLanguage};
use crate::localization::ui_text::UiText;

const MAXIMUM_LOCALE_NAME_LENGTH: usize = 85;
const MAXIMUM_LANGUAGE_LIST_LENGTH: usize = 1024;
const MAXIMUM_LOCALE_TEXT_LENGTH: usize = 128;
/// The values of `LOCALE_IMEASURE` and `LOCALE_IDATE`.
const AMERICAN_MEASUREMENT_SYSTEM: &str = "1";
const MONTH_FIRST_DATES: &str = "0";
const YEAR_FIRST_DATES: &str = "2";
const MONTHS_PER_YEAR: u16 = 12;
const DAYS_PER_WEEK: u32 = 7;
/// English dates are common in every language.
const ENGLISH_LOCALE_NAME: PCWSTR = w!("en-US");
/// Selects the settings of the current user.
const USER_LOCALE_NAME: PCWSTR = PCWSTR::null();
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

/// The formats configured in Windows, which are independent of its language.
pub fn user_regional_format() -> RegionalFormat {
    let default = RegionalFormat::default();
    let first_character = |kind| locale_text(USER_LOCALE_NAME, kind).chars().next();
    let decimal = first_character(LOCALE_SDECIMAL).unwrap_or(default.separators.decimal);
    let grouping = first_character(LOCALE_STHOUSAND).unwrap_or(decimal);
    RegionalFormat {
        separators: NumberSeparators::new(decimal, grouping),
        measurement_system: match locale_text(USER_LOCALE_NAME, LOCALE_IMEASURE).as_str() {
            AMERICAN_MEASUREMENT_SYSTEM => MeasurementSystem::American,
            _ => MeasurementSystem::Metric,
        },
        date_order: match locale_text(USER_LOCALE_NAME, LOCALE_IDATE).as_str() {
            MONTH_FIRST_DATES => DateOrder::MonthDayYear,
            YEAR_FIRST_DATES => DateOrder::YearMonthDay,
            _ => DateOrder::DayMonthYear,
        },
        currency: Currency::from_code(&locale_text(USER_LOCALE_NAME, LOCALE_SINTLSYMBOL))
            .unwrap_or(default.currency),
    }
}

/// The names of months and weekdays in the language of Wisp, in that of the
/// region, and in English.
pub fn known_date_words(interface_locale_name: PCWSTR) -> DateWords {
    let mut words = DateWords::default();
    for locale_name in [interface_locale_name, USER_LOCALE_NAME, ENGLISH_LOCALE_NAME] {
        for month in 1..=MONTHS_PER_YEAR {
            let offset = u32::from(month - 1);
            for first_name in [LOCALE_SMONTHNAME1, LOCALE_SABBREVMONTHNAME1] {
                // Slavic languages use another form of the name inside a date.
                for form in [0, LOCALE_RETURN_GENITIVE_NAMES] {
                    let name = locale_text(locale_name, (first_name + offset) | form);
                    let name = name.trim_end_matches('.').to_lowercase();
                    // Chinese, Japanese, and Korean names start with the number.
                    if !name.is_empty() && !name.contains(|ch: char| ch.is_ascii_digit()) {
                        words.months.push((name, month));
                    }
                }
            }
        }
        words.weekdays.extend((0..DAYS_PER_WEEK).map(|offset| {
            locale_text(locale_name, LOCALE_SDAYNAME1 + offset).to_lowercase()
        }));
    }
    words
}

/// One of the texts Windows keeps for a locale, named by a `LOCALE_` constant.
pub fn locale_text(locale_name: PCWSTR, kind: u32) -> String {
    let mut buffer = [0u16; MAXIMUM_LOCALE_TEXT_LENGTH];
    let written_length = unsafe { GetLocaleInfoEx(locale_name, kind, Some(&mut buffer)) };
    decode_null_terminated(&buffer, written_length)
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
pub fn decode_null_terminated(buffer: &[u16], written_length: i32) -> String {
    let text_length = (written_length.max(1) - 1) as usize;
    String::from_utf16_lossy(&buffer[..text_length.min(buffer.len())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::calendar_date::CalendarDate;

    #[test]
    fn dates_are_read_in_every_interface_language() {
        let samples = [
            (UiLanguage::Turkish, "15 Mart 2027"),
            (UiLanguage::German, "15. März 2027"),
            (UiLanguage::French, "15 mars 2027"),
            (UiLanguage::Spanish, "15 de marzo de 2027"),
            (UiLanguage::Portuguese, "15 de março de 2027"),
            (UiLanguage::Italian, "15 marzo 2027"),
            (UiLanguage::Dutch, "15 maart 2027"),
            (UiLanguage::Polish, "15 marca 2027"),
            (UiLanguage::Russian, "15 марта 2027 г."),
            (UiLanguage::Ukrainian, "15 березня 2027 р."),
            (UiLanguage::Japanese, "2027年3月15日"),
            (UiLanguage::Korean, "2027년 3월 15일 월요일"),
            (UiLanguage::ChineseSimplified, "2027年3月15日 星期一"),
            (UiLanguage::English, "Monday, March 15, 2027"),
        ];
        let expected = CalendarDate::try_new(2027, 3, 15);
        for (language, text) in samples {
            let words = known_date_words(language.text().locale_name);
            assert_eq!(CalendarDate::parse(text, DateOrder::DayMonthYear, &words), expected, "{text}");
        }
    }
}
