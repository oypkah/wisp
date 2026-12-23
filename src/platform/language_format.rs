//! Words and dates in the interface language, written by Windows, which knows the
//! grammar of every language.

use std::ffi::CString;

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, LOCALE_SMONTHDAY, U_ZERO_ERROR, UCURR_LONG_NAME,
    UDAT_REL_UNIT_DAY, UDAT_STYLE_LONG, UDISPCTX_CAPITALIZATION_NONE, ucurr_getName,
    ureldatefmt_close, ureldatefmt_format, ureldatefmt_open,
};
use windows::core::{HSTRING, PCSTR, PCWSTR};

use crate::domain::calendar_date::CalendarDate;
use crate::domain::currency::Currency;
use crate::platform::local_time::has_succeeded;
use crate::platform::user_locale::{decode_null_terminated, locale_text};

const WEEKDAY_FORMAT: &str = "dddd";
const MAXIMUM_TEXT_LENGTH: usize = 128;

/// Such as `Monday`.
pub fn weekday_name(date: CalendarDate, locale_name: PCWSTR) -> String {
    capitalize(&write_date(date, locale_name, WEEKDAY_FORMAT))
}

/// Such as `December 22`.
pub fn month_and_day(date: CalendarDate, locale_name: PCWSTR) -> String {
    write_date(date, locale_name, &locale_text(locale_name, LOCALE_SMONTHDAY))
}

fn write_date(date: CalendarDate, locale_name: PCWSTR, format: &str) -> String {
    let date = SYSTEMTIME {
        wYear: date.year as u16,
        wMonth: date.month,
        wDay: date.day,
        ..Default::default()
    };
    let mut buffer = [0u16; MAXIMUM_TEXT_LENGTH];
    let written_length = unsafe {
        GetDateFormatEx(
            locale_name,
            ENUM_DATE_FORMATS_FLAGS::default(),
            Some(&date),
            &HSTRING::from(format),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    decode_null_terminated(&buffer, written_length)
}

/// Such as `today`, `tomorrow`, `in 82 days`, or `3 days ago`.
pub fn relative_day(days: i64, locale_name: PCWSTR) -> Option<String> {
    let locale = icu_locale(locale_name)?;
    let mut status = U_ZERO_ERROR;
    let mut buffer = [0u16; MAXIMUM_TEXT_LENGTH];
    let length = unsafe {
        let formatter = ureldatefmt_open(
            PCSTR(locale.as_ptr().cast()),
            std::ptr::null_mut(),
            UDAT_STYLE_LONG,
            UDISPCTX_CAPITALIZATION_NONE,
            &mut status,
        );
        if formatter.is_null() {
            return None;
        }
        let length = ureldatefmt_format(
            formatter,
            days as f64,
            UDAT_REL_UNIT_DAY,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            &mut status,
        );
        ureldatefmt_close(formatter);
        length
    };
    let text = buffer.get(..usize::try_from(length).ok()?)?;
    has_succeeded(status).then(|| String::from_utf16_lossy(text))
}

/// Such as `Turkish Lira`.
pub fn currency_name(currency: Currency, locale_name: PCWSTR) -> Option<String> {
    let locale = icu_locale(locale_name)?;
    let code = HSTRING::from(currency.to_string());
    let mut status = U_ZERO_ERROR;
    let mut length = 0;
    unsafe {
        let name = ucurr_getName(
            code.as_ptr(),
            PCSTR(locale.as_ptr().cast()),
            UCURR_LONG_NAME,
            std::ptr::null_mut(),
            &mut length,
            &mut status,
        );
        let length = usize::try_from(length).ok()?;
        (has_succeeded(status) && !name.is_null())
            .then(|| capitalize(&String::from_utf16_lossy(std::slice::from_raw_parts(name, length))))
    }
}

/// Many languages write these words in lower case, but here they start a line.
fn capitalize(text: &str) -> String {
    let mut letters = text.chars();
    let first_letter = letters.next().map(char::to_uppercase);
    first_letter.into_iter().flatten().chain(letters).collect()
}

fn icu_locale(locale_name: PCWSTR) -> Option<CString> {
    CString::new(unsafe { locale_name.to_string() }.ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::english::ENGLISH;
    use crate::localization::russian::RUSSIAN;
    use crate::localization::turkish::TURKISH;

    #[test]
    fn windows_writes_dates_in_the_interface_language() {
        let date = CalendarDate::try_new(2027, 3, 15).expect("a date");
        assert_eq!(weekday_name(date, TURKISH.locale_name), "Pazartesi");
        assert_eq!(weekday_name(date, ENGLISH.locale_name), "Monday");
        assert_eq!(weekday_name(date, RUSSIAN.locale_name), "Понедельник");
        assert_eq!(month_and_day(date, TURKISH.locale_name), "15 Mart");
        assert_eq!(month_and_day(date, ENGLISH.locale_name), "March 15");
    }

    #[test]
    fn windows_knows_the_plural_forms() {
        let relative = |days, locale_name| relative_day(days, locale_name).expect("a text");
        assert_eq!(relative(82, TURKISH.locale_name), "82 gün sonra");
        assert_eq!(relative(0, TURKISH.locale_name), "bugün");
        assert_eq!(relative(1, ENGLISH.locale_name), "tomorrow");
        assert_eq!(relative(-3, ENGLISH.locale_name), "3 days ago");
        assert_eq!(relative(82, RUSSIAN.locale_name), "через 82 дня");
        assert_eq!(relative(85, RUSSIAN.locale_name), "через 85 дней");
    }

    #[test]
    fn every_currency_has_a_name() {
        for currency in Currency::all() {
            let name = currency_name(currency, TURKISH.locale_name).expect("a name");
            assert_ne!(name, currency.to_string());
        }
    }
}
