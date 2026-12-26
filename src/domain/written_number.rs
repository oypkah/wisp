//! Reads numbers in the notations people use and writes results the same way.

use crate::domain::decimal_number::DecimalNumber;

const FALLBACK_DECIMAL_SEPARATOR: char = '.';
/// Between groups of three digits, besides the comma and the point. The second
/// and third one are spaces that do not break the line.
const OTHER_GROUPING_SEPARATORS: &[char] = &[' ', '\u{A0}', '\u{202F}', '\'', '’'];
const DIGITS_PER_GROUP: usize = 3;
/// Of rounded results, after the zeros in front.
const SIGNIFICANT_DECIMALS: usize = 4;

/// The separators set in Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberSeparators {
    pub decimal: char,
    pub grouping: char,
}

impl NumberSeparators {
    /// Windows accepts the same character for both, which makes numbers such as
    /// `1,234,56` unreadable, so the usual grouping replaces it.
    pub fn new(decimal: char, grouping: char) -> Self {
        if grouping == decimal {
            Self::with_decimal(decimal)
        } else {
            Self { decimal, grouping }
        }
    }

    pub fn with_decimal(decimal: char) -> Self {
        Self { decimal, grouping: opposite_separator(decimal) }
    }
}

impl Default for NumberSeparators {
    fn default() -> Self {
        Self::with_decimal(FALLBACK_DECIMAL_SEPARATOR)
    }
}

/// Remembers how the numbers of a selection are written.
pub struct NumberNotation {
    regional: NumberSeparators,
    saw_decimal_comma: bool,
    saw_decimal_point: bool,
    saw_digit_grouping: bool,
}

impl NumberNotation {
    pub fn new(regional: NumberSeparators) -> Self {
        Self {
            regional,
            saw_decimal_comma: false,
            saw_decimal_point: false,
            saw_digit_grouping: false,
        }
    }

    /// The separator the selection itself uses; falls back to the one set in
    /// Windows when the selection is unclear.
    fn decimal_separator(&self) -> char {
        match (self.saw_decimal_comma, self.saw_decimal_point) {
            (true, false) => ',',
            (false, true) => '.',
            _ => self.regional.decimal,
        }
    }

    fn grouping_separator(&self) -> char {
        if self.decimal_separator() == self.regional.decimal {
            self.regional.grouping
        } else {
            opposite_separator(self.decimal_separator())
        }
    }

    fn note_decimal_separator(&mut self, separator: char) {
        if separator == ',' {
            self.saw_decimal_comma = true;
        } else {
            self.saw_decimal_point = true;
        }
    }

    /// Reads `1.450,50`, `1,450.50`, `1 450,50`, `1450.5`, and `1450,5`. A lone
    /// separator such as in `1.450` is ambiguous and is resolved by Windows.
    pub fn parse(&mut self, literal: &str) -> Option<f64> {
        self.parse_decimal(literal).map(DecimalNumber::value)
    }

    /// The same as `parse`, for numbers to calculate with.
    pub fn parse_decimal(&mut self, literal: &str) -> Option<DecimalNumber> {
        let cleaned = self.remove_other_grouping(literal)?;
        let is_number = cleaned.contains(|character: char| character.is_ascii_digit())
            && cleaned.chars().all(|character| {
                character.is_ascii_digit() || matches!(character, ',' | '.')
            });
        if !is_number {
            return None;
        }
        let comma_count = cleaned.matches(',').count();
        let point_count = cleaned.matches('.').count();

        let decimal_separator = if comma_count > 0 && point_count > 0 {
            // With both present, the last one marks the decimals.
            Some(if cleaned.rfind(',') > cleaned.rfind('.') { ',' } else { '.' })
        } else if comma_count + point_count == 1 {
            let separator = if comma_count == 1 { ',' } else { '.' };
            let is_grouping = separator != self.regional.decimal
                && is_valid_digit_grouping(&cleaned, separator);
            (!is_grouping).then_some(separator)
        } else {
            None
        };

        let (whole_part, fraction) = match decimal_separator {
            Some(separator) => {
                self.note_decimal_separator(separator);
                cleaned.rsplit_once(separator)?
            }
            None => (cleaned.as_str(), "0"),
        };
        if fraction.is_empty() {
            return None;
        }

        let group_separator = match decimal_separator {
            Some(separator) => opposite_separator(separator),
            None if comma_count > 0 => ',',
            None => '.',
        };
        if whole_part.contains(group_separator) {
            if !is_valid_digit_grouping(whole_part, group_separator) {
                return None;
            }
            self.saw_digit_grouping = true;
            self.note_decimal_separator(opposite_separator(group_separator));
        }

        let whole_digits = whole_part.replace(group_separator, "");
        let value = format!("0{whole_digits}.{fraction}").parse().ok()?;
        Some(DecimalNumber::new(value, fraction.trim_end_matches('0').len()))
    }

    /// Turns `1 450,50` and `1'450.50` into numbers without groups.
    fn remove_other_grouping(&mut self, literal: &str) -> Option<String> {
        let ungrouped = literal.replace('_', "");
        let Some(separator) = ungrouped.chars().find(|ch| OTHER_GROUPING_SEPARATORS.contains(ch))
        else {
            return Some(ungrouped);
        };
        let whole_part = ungrouped.split([',', '.']).next().unwrap_or_default();
        if !is_valid_digit_grouping(whole_part, separator) {
            return None;
        }
        self.saw_digit_grouping = true;
        Some(ungrouped.replace(separator, ""))
    }

    /// Writes every decimal of an exact number. Groups the digits only if the
    /// selection does.
    pub fn write_decimal(&self, number: DecimalNumber) -> String {
        let value = number.value();
        let precision = number.exact_decimals().unwrap_or_else(|| {
            let leading_zeros = (-value.abs().log10()).floor().max(0.0) as usize;
            SIGNIFICANT_DECIMALS + leading_zeros
        });
        let plain = format!("{value:.precision$}");
        self.write_separators(without_trailing_zeros(&plain), self.saw_digit_grouping)
    }

    /// For converted values, which are rarely whole numbers.
    pub fn write_rounded(&self, value: f64, maximum_decimals: usize) -> String {
        let rounded = format!("{value:.maximum_decimals$}");
        self.write_separators(without_trailing_zeros(&rounded), true)
    }

    /// For amounts of money, which keep their zeros.
    pub fn write_with_decimals(&self, value: f64, decimals: usize) -> String {
        self.write_separators(&format!("{value:.decimals$}"), true)
    }

    fn write_separators(&self, plain: &str, use_grouping: bool) -> String {
        let (whole_part, fraction) = match plain.split_once('.') {
            Some((whole_part, fraction)) => (whole_part, Some(fraction)),
            None => (plain, None),
        };
        let mut output = String::with_capacity(plain.len() + plain.len() / DIGITS_PER_GROUP);
        for (index, character) in whole_part.chars().enumerate() {
            let remaining_digits = whole_part.len() - index;
            let follows_digit = output.ends_with(|previous: char| previous.is_ascii_digit());
            if use_grouping && follows_digit && remaining_digits.is_multiple_of(DIGITS_PER_GROUP) {
                output.push(self.grouping_separator());
            }
            output.push(character);
        }
        if let Some(fraction) = fraction {
            output.push(self.decimal_separator());
            output.push_str(fraction);
        }
        output
    }
}

fn without_trailing_zeros(plain: &str) -> &str {
    let shortened =
        if plain.contains('.') { plain.trim_end_matches('0').trim_end_matches('.') } else { plain };
    // A small negative number that was rounded to zero.
    if shortened == "-0" { "0" } else { shortened }
}

const fn opposite_separator(separator: char) -> char {
    if separator == ',' { '.' } else { ',' }
}

/// `1.450.000` style: one to three leading digits, then groups of exactly three.
fn is_valid_digit_grouping(text: &str, group_separator: char) -> bool {
    let mut groups = text.split(group_separator);
    let first_group = groups.next().unwrap_or_default();
    matches!(first_group.len(), 1..=DIGITS_PER_GROUP)
        && !first_group.starts_with('0')
        && groups.all(|group| group.len() == DIGITS_PER_GROUP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_and_groups_never_share_a_separator() {
        let shared = NumberSeparators::new(',', ',');
        assert_eq!(NumberNotation::new(shared).write_with_decimals(1234.5, 2), "1.234,50");
        let spaced = NumberSeparators::new(',', '\u{A0}');
        assert_eq!(NumberNotation::new(spaced).write_with_decimals(1234.5, 2), "1\u{A0}234,50");
    }

    #[test]
    fn reads_digits_grouped_with_spaces_or_apostrophes() {
        for (literal, expected) in [
            ("1 450,50", Some(1450.5)),
            ("1\u{A0}250\u{A0}000", Some(1_250_000.0)),
            ("1'450.50", Some(1450.5)),
            ("1 45", None),
            ("12 3456", None),
            ("", None),
            (",", None),
            ("12a", None),
        ] {
            let mut notation = NumberNotation::new(NumberSeparators::with_decimal(','));
            assert_eq!(notation.parse(literal), expected, "{literal:?}");
        }
    }

    #[test]
    fn converted_values_use_the_separators_of_windows() {
        let french = NumberSeparators { decimal: ',', grouping: '\u{202F}' };
        let notation = NumberNotation::new(french);
        assert_eq!(notation.write_rounded(1609.344, 2), "1\u{202F}609,34");
        assert_eq!(notation.write_rounded(100.0, 2), "100");
        assert_eq!(notation.write_with_decimals(2573.1, 2), "2\u{202F}573,10");
        assert_eq!(notation.write_with_decimals(8000.0, 0), "8\u{202F}000");
    }

    #[test]
    fn results_follow_the_notation_of_the_selection() {
        let mut notation = NumberNotation::new(NumberSeparators::with_decimal(','));
        assert_eq!(notation.parse("1,450.50"), Some(1450.5));
        assert_eq!(notation.write_rounded(2331.96, 2), "2,331.96");
    }
}
