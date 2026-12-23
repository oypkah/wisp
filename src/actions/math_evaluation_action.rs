//! Evaluates selected arithmetic expressions using a safe recursive-descent
//! parser and displays the computed result directly inside the pill.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_MATH_EVALUATION, MATH_RESULT_LABEL_PREFIX};
use crate::constants::layout_metrics::{
    MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT, MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH,
};
use crate::constants::theme_palette::GLYPH_CALCULATOR;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::localization::ui_text::UiText;
use crate::platform::user_locale::user_decimal_separator;

pub struct MathEvaluationAction;

impl MathEvaluationAction {
    pub fn evaluate_expression(raw_input: &str) -> Option<String> {
        Self::evaluate_with_decimal_separator(raw_input, user_decimal_separator())
    }

    fn evaluate_with_decimal_separator(
        raw_input: &str,
        locale_decimal_separator: char,
    ) -> Option<String> {
        if raw_input.len() > MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH {
            return None;
        }
        let trimmed = raw_input.trim().trim_end_matches('=').trim();
        let is_explicit_calculation = raw_input.trim_end().ends_with('=');
        if trimmed.is_empty()
            || trimmed.contains(['\n', '\r'])
            || (!is_explicit_calculation && Self::looks_like_code_or_date(trimmed))
        {
            return None;
        }

        let has_binary_operator = trimmed
            .chars()
            .skip(1)
            .any(|ch| matches!(ch, '+' | '-' | '*' | '/' | '%' | '×' | '÷'));
        if !has_binary_operator {
            return None;
        }

        let normalized: String = trimmed
            .chars()
            .map(|ch| match ch {
                '×' => '*',
                '÷' => '/',
                _ => ch,
            })
            .collect();

        let mut parser = ArithmeticParser::new(&normalized, locale_decimal_separator);
        let value = parser.parse_addition_subtraction()?;
        parser.skip_whitespace();
        if !parser.is_at_end() || !value.is_finite() {
            return None;
        }

        let formatted = Self::format_number(
            value,
            parser.written_decimal_separator(),
            parser.saw_digit_grouping,
        );
        // Avoid redundant results when the expression didn't simplify anything.
        (formatted != normalized).then_some(formatted)
    }

    /// Whole numbers joined by `-` or `/` without spaces are often phone
    /// numbers, ranges, or dates (`555-1234`, `3-5`, `22/12`, `12/2026`).
    /// A single `-` counts as subtraction when the first number is not the
    /// smaller one and neither starts with zero (`1450-200`). Ending the
    /// selection with `=` or adding spaces always calculates.
    fn looks_like_code_or_date(text: &str) -> bool {
        let parts: Vec<&str> = text.split(['-', '/']).collect();
        let are_all_whole_numbers = parts.len() >= 2
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()));
        if !are_all_whole_numbers {
            return false;
        }

        if let [minuend, subtrahend] = parts[..]
            && text.contains('-')
        {
            let has_leading_zero = |number: &str| number.len() > 1 && number.starts_with('0');
            // Without leading zeros, a longer number is larger and equally
            // long numbers sort alphabetically, so huge inputs cannot overflow.
            let is_ascending = (minuend.len(), minuend) < (subtrahend.len(), subtrahend);
            return is_ascending || has_leading_zero(minuend) || has_leading_zero(subtrahend);
        }

        let is_day_and_month_like = parts.iter().all(|part| part.len() <= 2);
        let is_month_and_year = parts.len() == 2 && parts[0].len() <= 2 && parts[1].len() == 4;
        text.contains('-') || parts.len() == 3 || is_day_and_month_like || is_month_and_year
    }

    fn format_number(value: f64, decimal_separator: char, use_grouping: bool) -> String {
        let rounded_check = (value - value.round()).abs();
        let plain = if rounded_check < 1e-9 && value.abs() < 1e15 {
            format!("{}", value.round() as i64)
        } else {
            // Keep four significant digits for results such as 0.00001.
            let leading_zeros = (-value.abs().log10()).floor().max(0.0) as usize;
            let formatted = format!("{value:.precision$}", precision = 4 + leading_zeros);
            formatted
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        };

        let (whole_part, fraction) = match plain.split_once('.') {
            Some((whole_part, fraction)) => (whole_part, Some(fraction)),
            None => (plain.as_str(), None),
        };
        let mut output = String::with_capacity(plain.len() + plain.len() / 3);
        for (index, ch) in whole_part.chars().enumerate() {
            let remaining_digits = whole_part.len() - index;
            let follows_digit = output.ends_with(|previous: char| previous.is_ascii_digit());
            if use_grouping && follows_digit && remaining_digits.is_multiple_of(3) {
                output.push(opposite_separator(decimal_separator));
            }
            output.push(ch);
        }
        if let Some(fraction) = fraction {
            output.push(decimal_separator);
            output.push_str(fraction);
        }
        output
    }
}

impl SelectionAction for MathEvaluationAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_MATH_EVALUATION
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_math
    }

    fn settings_glyph(&self) -> char {
        GLYPH_CALCULATOR
    }

    fn is_contextual_highlight(&self) -> bool {
        true
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let result_text = Self::evaluate_expression(context.trimmed_text())?;
        if result_text.len() > MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT {
            return None;
        }
        let display_label = format!("{MATH_RESULT_LABEL_PREFIX}{result_text}");
        let tooltip = if context.can_be_edited() {
            environment.text.tooltip_math_replace
        } else {
            environment.text.tooltip_math_copy
        };
        Some(ActionDescriptor::accented_label(
            ACTION_ID_MATH_EVALUATION,
            tooltip,
            GLYPH_CALCULATOR,
            display_label,
        ))
    }

    fn execute(
        &self,
        context: &SelectionContext,
        _environment: &ActionEnvironment,
    ) -> ActionEffect {
        Self::evaluate_expression(context.trimmed_text())
            .map_or(ActionEffect::None, |result_text| {
                ActionEffect::replace_or_copy(context, &result_text)
            })
    }
}

const fn opposite_separator(separator: char) -> char {
    if separator == ',' { '.' } else { ',' }
}

/// `1.450.000` style: one to three leading digits, then groups of exactly three.
fn is_valid_digit_grouping(text: &str, group_separator: char) -> bool {
    let mut groups = text.split(group_separator);
    let first_group = groups.next().unwrap_or_default();
    matches!(first_group.len(), 1..=3)
        && !first_group.starts_with('0')
        && groups.all(|group| group.len() == 3)
}

struct ArithmeticParser<'a> {
    bytes: &'a [u8],
    cursor: usize,
    locale_decimal_separator: char,
    saw_decimal_comma: bool,
    saw_decimal_point: bool,
    saw_digit_grouping: bool,
}

impl<'a> ArithmeticParser<'a> {
    fn new(source: &'a str, locale_decimal_separator: char) -> Self {
        Self {
            bytes: source.as_bytes(),
            cursor: 0,
            locale_decimal_separator,
            saw_decimal_comma: false,
            saw_decimal_point: false,
            saw_digit_grouping: false,
        }
    }

    /// The separator the selection itself uses, so the result matches its
    /// style; falls back to the user's locale when the selection is unclear.
    fn written_decimal_separator(&self) -> char {
        match (self.saw_decimal_comma, self.saw_decimal_point) {
            (true, false) => ',',
            (false, true) => '.',
            _ => self.locale_decimal_separator,
        }
    }

    fn note_decimal_separator(&mut self, separator: char) {
        if separator == ',' {
            self.saw_decimal_comma = true;
        } else {
            self.saw_decimal_point = true;
        }
    }

    /// Reads `1.450,50`, `1,450.50`, `1450.5`, and `1450,5`. A lone separator
    /// such as in `1.450` is ambiguous and is resolved by the user's locale.
    fn parse_number_literal(&mut self, literal: &str) -> Option<f64> {
        let cleaned: String = literal.chars().filter(|&ch| ch != '_').collect();
        let comma_count = cleaned.matches(',').count();
        let point_count = cleaned.matches('.').count();

        let decimal_separator = if comma_count > 0 && point_count > 0 {
            // With both present, the last one marks the decimals.
            Some(if cleaned.rfind(',') > cleaned.rfind('.') { ',' } else { '.' })
        } else if comma_count + point_count == 1 {
            let separator = if comma_count == 1 { ',' } else { '.' };
            let is_grouping = separator != self.locale_decimal_separator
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
        format!("0{whole_digits}.{fraction}").parse().ok()
    }

    fn is_at_end(&self) -> bool {
        self.cursor >= self.bytes.len()
    }

    fn skip_whitespace(&mut self) {
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_whitespace() {
                self.cursor += 1;
            } else {
                break;
            }
        }
    }

    fn parse_addition_subtraction(&mut self) -> Option<f64> {
        let mut accumulator = self.parse_multiplication_division()?;
        loop {
            self.skip_whitespace();
            match self.bytes.get(self.cursor).copied() {
                Some(b'+') => {
                    self.cursor += 1;
                    accumulator += self.parse_multiplication_division()?;
                }
                Some(b'-') => {
                    self.cursor += 1;
                    accumulator -= self.parse_multiplication_division()?;
                }
                _ => break,
            }
        }
        Some(accumulator)
    }

    fn parse_multiplication_division(&mut self) -> Option<f64> {
        let mut accumulator = self.parse_unary()?;
        loop {
            self.skip_whitespace();
            match self.bytes.get(self.cursor).copied() {
                Some(b'*') => {
                    self.cursor += 1;
                    accumulator *= self.parse_unary()?;
                }
                Some(b'/') => {
                    self.cursor += 1;
                    let divisor = self.parse_unary()?;
                    if divisor.abs() < f64::EPSILON {
                        return None;
                    }
                    accumulator /= divisor;
                }
                Some(b'%') => {
                    self.cursor += 1;
                    let divisor = self.parse_unary()?;
                    if divisor.abs() < f64::EPSILON {
                        return None;
                    }
                    accumulator %= divisor;
                }
                _ => break,
            }
        }
        Some(accumulator)
    }

    fn parse_unary(&mut self) -> Option<f64> {
        self.skip_whitespace();
        match self.bytes.get(self.cursor).copied() {
            Some(b'+') => {
                self.cursor += 1;
                self.parse_unary()
            }
            Some(b'-') => {
                self.cursor += 1;
                self.parse_unary().map(|value| -value)
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        self.skip_whitespace();
        if self.bytes.get(self.cursor) == Some(&b'(') {
            self.cursor += 1;
            let inner_value = self.parse_addition_subtraction()?;
            self.skip_whitespace();
            if self.bytes.get(self.cursor) != Some(&b')') {
                return None;
            }
            self.cursor += 1;
            return Some(inner_value);
        }

        let start_index = self.cursor;
        let mut saw_digit = false;

        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_digit() {
                saw_digit = true;
                self.cursor += 1;
            } else if matches!(byte, b'.' | b',' | b'_') {
                self.cursor += 1;
            } else {
                break;
            }
        }

        if !saw_digit {
            return None;
        }

        let literal = std::str::from_utf8(&self.bytes[start_index..self.cursor]).ok()?;
        self.parse_number_literal(literal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_on_separate_lines_are_not_a_calculation() {
        for text in ["120\n-30", "120\r-30", "120\r\n-30"] {
            assert_eq!(MathEvaluationAction::evaluate_expression(text), None, "{text:?}");
        }
    }

    #[test]
    fn evaluates_arithmetic_with_precedence_and_parentheses() {
        assert_eq!(
            MathEvaluationAction::evaluate_expression("1450 * 1.20"),
            Some("1740".to_string())
        );
        assert_eq!(
            MathEvaluationAction::evaluate_expression("(250 + 50) / 4"),
            Some("75".to_string())
        );
    }

    fn turkish(expression: &str) -> Option<String> {
        MathEvaluationAction::evaluate_with_decimal_separator(expression, ',')
    }

    fn english(expression: &str) -> Option<String> {
        MathEvaluationAction::evaluate_with_decimal_separator(expression, '.')
    }

    #[test]
    fn reads_and_writes_turkish_number_formats() {
        assert_eq!(turkish("1.450 * 2").as_deref(), Some("2.900"));
        assert_eq!(turkish("1.450,50 * 2").as_deref(), Some("2.901"));
        assert_eq!(turkish("12.500 + 1.000,25").as_deref(), Some("13.500,25"));
        assert_eq!(turkish("1.250.000 / 4").as_deref(), Some("312.500"));
        assert_eq!(turkish("1450 / 4").as_deref(), Some("362,5"));
        assert_eq!(turkish("0.125 * 2").as_deref(), Some("0.25"));
        assert_eq!(turkish("100 - 1.450").as_deref(), Some("-1.350"));
        assert_eq!(turkish("100.000 * -1").as_deref(), Some("-100.000"));
    }

    #[test]
    fn reads_and_writes_english_number_formats() {
        assert_eq!(english("1,450 * 2").as_deref(), Some("2,900"));
        assert_eq!(english("1.450 * 2").as_deref(), Some("2.9"));
        assert_eq!(english("1,450.50 * 2").as_deref(), Some("2,901"));
    }

    #[test]
    fn rejects_malformed_numbers() {
        assert!(turkish("1.45.0 * 2").is_none());
        assert!(turkish("192.168.1.1 / 24").is_none());
        assert!(turkish("5, * 2").is_none());
    }

    #[test]
    fn calculates_unspaced_subtraction_when_the_first_number_is_larger() {
        assert_eq!(turkish("1450-200").as_deref(), Some("1250"));
        assert_eq!(turkish("200-150").as_deref(), Some("50"));
        assert_eq!(turkish("10-9").as_deref(), Some("1"));
        for text in ["2024-2025", "9-10", "150-200", "0532-123", "1234-05", "2026-12-22"] {
            assert!(turkish(text).is_none(), "{text}");
        }
    }

    #[test]
    fn ignores_phone_numbers_ranges_and_short_dates() {
        for text in ["555-1234", "0212-555-1234", "3-5", "22/12", "22/12/26", "12/2026"] {
            assert!(turkish(text).is_none(), "{text}");
        }
        assert_eq!(turkish("555 - 1234").as_deref(), Some("-679"));
        assert_eq!(turkish("22/11=").as_deref(), Some("2"));
        assert_eq!(turkish("100/4").as_deref(), Some("25"));
    }

    #[test]
    fn keeps_small_results_and_hides_floating_point_noise() {
        assert_eq!(english("1/100000").as_deref(), Some("0.00001"));
        assert_eq!(english("0.1 + 0.2 - 0.3").as_deref(), Some("0"));
    }

    #[test]
    fn deeply_nested_input_is_rejected_before_parsing() {
        assert!(turkish(&format!("{}1+1", "(".repeat(50_000))).is_none());
    }

    #[test]
    fn ignores_iso_dates_and_plain_numbers() {
        assert!(MathEvaluationAction::evaluate_expression("2026-12-22").is_none());
        assert!(MathEvaluationAction::evaluate_expression("22/12/2026").is_none());
        assert!(MathEvaluationAction::evaluate_expression("42").is_none());
    }
}
