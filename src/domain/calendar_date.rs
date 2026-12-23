//! A day in the calendar, read from the notations people use.

use crate::constants::date_constants::{
    IGNORED_DATE_WORDS, MAXIMUM_DATE_LENGTH, MAXIMUM_YEAR, MINIMUM_YEAR,
};

const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;
/// From March 1st of the year zero to January 1st, 1970.
const DAYS_BEFORE_UNIX_EPOCH: i64 = 719_468;
const YEAR_DIGITS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CalendarDate {
    pub year: i64,
    pub month: u16,
    pub day: u16,
}

/// The order of the parts in `03/04/2027`, as set in Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateOrder {
    #[default]
    DayMonthYear,
    MonthDayYear,
    YearMonthDay,
}

/// The names of months and weekdays that are recognized, in lower case.
#[derive(Clone, Debug, Default)]
pub struct DateWords {
    /// With the number of the month.
    pub months: Vec<(String, u16)>,
    pub weekdays: Vec<String>,
}

impl CalendarDate {
    /// `None` for days that do not exist.
    pub fn try_new(year: i64, month: u16, day: u16) -> Option<Self> {
        let date = Self { year, month, day };
        let is_plausible = (1..=12).contains(&month) && (1..=31).contains(&day);
        // Only existing days survive the way there and back.
        (is_plausible && Self::from_days(date.days()) == date).then_some(date)
    }

    /// Days since January 1st, 1970.
    /// The algorithm is `days_from_civil` by Howard Hinnant.
    pub const fn days(self) -> i64 {
        // The year starts in March, so that a leap day is its last one.
        let year = if self.month <= 2 { self.year - 1 } else { self.year };
        let era = year.div_euclid(YEARS_PER_ERA);
        let year_of_era = year.rem_euclid(YEARS_PER_ERA);
        let month_from_march = (self.month as i64 + 9) % 12;
        let day_of_year = (153 * month_from_march + 2) / 5 + self.day as i64 - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * DAYS_PER_ERA + day_of_era - DAYS_BEFORE_UNIX_EPOCH
    }

    /// The opposite of `days`, known as `civil_from_days`.
    pub const fn from_days(days: i64) -> Self {
        let days = days + DAYS_BEFORE_UNIX_EPOCH;
        let era = days.div_euclid(DAYS_PER_ERA);
        let day_of_era = days.rem_euclid(DAYS_PER_ERA);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * month_from_march + 2) / 5 + 1) as u16;
        let month = ((month_from_march + 2) % 12 + 1) as u16;
        let year = year_of_era + era * YEARS_PER_ERA + if month <= 2 { 1 } else { 0 };
        Self { year, month, day }
    }

    /// Reads `15 March 2027`, `March 15, 2027`, `15.03.2027`, `15/03/2027`, and
    /// `2027-03-15`. Dates without a year are left out, because they could mean
    /// the next or the last one.
    pub fn parse(text: &str, order: DateOrder, words: &DateWords) -> Option<Self> {
        if text.len() > MAXIMUM_DATE_LENGTH {
            return None;
        }
        let parts = DateParts::read(text, words)?;
        let date = match (parts.month_by_name, parts.numbers.as_slice()) {
            (Some(month), [first, second]) => {
                let (year, day) = if first.is_year() { (first, second) } else { (second, first) };
                (year.is_year() && !day.is_year())
                    .then(|| Self::try_new(year.value.into(), month, day.value))?
            }
            (None, [first, second, third]) if parts.has_regular_separators() => {
                let build = |year: &DateNumber, month: &DateNumber, day: &DateNumber| {
                    Self::try_new(year.value.into(), month.value, day.value)
                };
                if first.is_year() {
                    build(first, second, third)
                } else if !third.is_year() {
                    None
                } else if parts.separators.starts_with('.') {
                    build(third, second, first)
                } else {
                    let day_first = build(third, second, first);
                    let month_first = build(third, first, second);
                    match order {
                        DateOrder::DayMonthYear => day_first.or(month_first),
                        DateOrder::MonthDayYear => month_first.or(day_first),
                        // Only clear when one of the numbers cannot be a month.
                        DateOrder::YearMonthDay if day_first == month_first => day_first,
                        DateOrder::YearMonthDay => day_first.xor(month_first),
                    }
                }
            }
            _ => None,
        }?;
        (MINIMUM_YEAR..=MAXIMUM_YEAR).contains(&date.year).then_some(date)
    }

    /// Reads `2027-03-15` only.
    pub fn parse_iso(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        parts.next().is_none().then(|| Self::try_new(year, month, day))?
    }
}

#[derive(Clone, Copy)]
struct DateNumber {
    value: u16,
    digit_count: usize,
}

impl DateNumber {
    const fn is_year(&self) -> bool {
        self.digit_count == YEAR_DIGITS
    }
}

#[derive(Default)]
struct DateParts {
    numbers: Vec<DateNumber>,
    month_by_name: Option<u16>,
    /// The punctuation between the numbers.
    separators: String,
}

impl DateParts {
    /// `None` when the text contains anything that does not belong to a date.
    fn read(text: &str, words: &DateWords) -> Option<Self> {
        let mut parts = Self::default();
        let mut rest = text;
        while let Some(character) = rest.chars().next() {
            let token_end = |belongs: fn(char) -> bool| {
                rest.find(|other: char| !belongs(other)).unwrap_or(rest.len())
            };
            let length = if character.is_ascii_digit() {
                let digit_count = token_end(|other| other.is_ascii_digit());
                let value = rest[..digit_count].parse().ok()?;
                let is_valid_length = digit_count <= 2 || digit_count == YEAR_DIGITS;
                is_valid_length.then(|| parts.numbers.push(DateNumber { value, digit_count }))?;
                digit_count
            } else if character.is_alphabetic() {
                let word_length = token_end(char::is_alphabetic);
                parts.take_word(&rest[..word_length].to_lowercase(), words)?;
                word_length
            } else {
                match character {
                    '.' | '/' | '-' if parts.numbers.len() < 3 => parts.separators.push(character),
                    '.' | ',' | ' ' | '\u{A0}' => {}
                    _ => return None,
                }
                character.len_utf8()
            };
            rest = &rest[length..];
        }
        Some(parts)
    }

    fn take_word(&mut self, word: &str, words: &DateWords) -> Option<()> {
        // Dots end abbreviations here, as in `15. Mar. 2027`.
        if let Some(&(_, month)) = words.months.iter().find(|(name, _)| name == word) {
            return self.month_by_name.replace(month).is_none().then_some(());
        }
        let is_expected = IGNORED_DATE_WORDS.contains(&word)
            || words.weekdays.iter().any(|weekday| weekday == word);
        is_expected.then_some(())
    }

    /// Three numbers are only a date with the same punctuation twice, or with the
    /// Chinese, Japanese, or Korean words for year, month, and day.
    fn has_regular_separators(&self) -> bool {
        matches!(self.separators.as_str(), ".." | "//" | "--" | "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> DateWords {
        let months = [("march", 3), ("mar", 3), ("mart", 3), ("marzo", 3), ("märz", 3)];
        DateWords {
            months: months.map(|(name, month)| (name.to_string(), month)).to_vec(),
            weekdays: vec!["monday".to_string(), "pazartesi".to_string()],
        }
    }

    fn parse(text: &str, order: DateOrder) -> Option<(i64, u16, u16)> {
        CalendarDate::parse(text, order, &words()).map(|date| (date.year, date.month, date.day))
    }

    #[test]
    fn days_are_counted_across_leap_years() {
        let days = |year, month, day| CalendarDate::try_new(year, month, day).expect("a date").days();
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2000, 3, 1), 11_017);
        assert_eq!(days(2027, 3, 15) - days(2026, 12, 23), 82);
        assert_eq!(days(2024, 3, 1) - days(2024, 2, 28), 2);
        for days in -60_000..60_000 {
            assert_eq!(CalendarDate::from_days(days).days(), days);
        }
        assert_eq!(CalendarDate::try_new(2027, 2, 29), None);
        assert_eq!(CalendarDate::try_new(2027, 13, 1), None);
    }

    #[test]
    fn reads_the_usual_notations() {
        for text in [
            "15 March 2027", "March 15, 2027", "Monday, March 15th, 2027", "15 Mart 2027",
            "15 Mart 2027 Pazartesi", "15. März 2027", "15 de marzo de 2027", "15. Mar. 2027",
            "15.03.2027", "15. 3. 2027", "15/03/2027", "15-03-2027", "2027-03-15", "2027/3/15",
            "2027年3月15日", "2027년 3월 15일", "2027. 3. 15.",
        ] {
            for order in [DateOrder::DayMonthYear, DateOrder::MonthDayYear, DateOrder::YearMonthDay] {
                assert_eq!(parse(text, order), Some((2027, 3, 15)), "{text} {order:?}");
            }
        }
    }

    #[test]
    fn the_order_in_windows_decides_unclear_dates() {
        assert_eq!(parse("03/04/2027", DateOrder::DayMonthYear), Some((2027, 4, 3)));
        assert_eq!(parse("03/04/2027", DateOrder::MonthDayYear), Some((2027, 3, 4)));
        assert_eq!(parse("03/04/2027", DateOrder::YearMonthDay), None);
        assert_eq!(parse("03.04.2027", DateOrder::MonthDayYear), Some((2027, 4, 3)));
        assert_eq!(parse("03/15/2027", DateOrder::DayMonthYear), Some((2027, 3, 15)));
    }

    #[test]
    fn other_text_is_not_a_date() {
        for text in [
            "15 March", "March 2027", "15.03", "15.03.27", "1.2.3", "31.02.2027", "15 2027",
            "15.03.2027 14:30", "15.03-2027", "March March 15 2027", "Room 15 March 2027",
            "15 03 2027 4", "3/15/20271", "15.03.0027",
        ] {
            assert_eq!(parse(text, DateOrder::DayMonthYear), None, "{text}");
        }
    }
}
