//! Evaluates selected arithmetic expressions using a safe recursive-descent
//! parser, adds up numbers on separate lines, and shows the result in the pill.

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_MATH_EVALUATION, RESULT_LABEL_PREFIX};
use crate::constants::layout_metrics::{
    MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT, MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH,
};
use crate::constants::theme_palette::GLYPH_CALCULATOR;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::selection_context::SelectionContext;
use crate::domain::written_number::{NumberNotation, NumberSeparators};
use crate::localization::ui_text::UiText;

const PERCENT_SIGN: char = '%';
const PERCENT: f64 = 0.01;
/// Longer numbers without any separator are account or phone numbers.
const MAXIMUM_UNGROUPED_DIGITS: usize = 9;

pub struct MathEvaluationAction;

#[derive(Debug, PartialEq, Eq)]
enum Calculation {
    Expression(String),
    Sum(String),
}

impl MathEvaluationAction {
    fn calculate(text: &str, separators: NumberSeparators) -> Option<Calculation> {
        let calculation = if text.trim().contains(['\n', '\r']) {
            Calculation::Sum(Self::add_up_lines(text, separators)?)
        } else {
            Calculation::Expression(Self::evaluate_expression(text, separators)?)
        };
        let (Calculation::Expression(result) | Calculation::Sum(result)) = &calculation;
        (result.len() <= MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT).then_some(calculation)
    }

    /// The total of a column, with one number on each line and nothing else.
    fn add_up_lines(text: &str, separators: NumberSeparators) -> Option<String> {
        let mut notation = NumberNotation::new(separators);
        let mut numbers = Vec::new();
        for line in text.split(['\n', '\r']).map(str::trim).filter(|line| !line.is_empty()) {
            let (sign, digits) = match line.strip_prefix(['-', '−']) {
                Some(digits) => (-1.0, digits),
                None => (1.0, line.strip_prefix('+').unwrap_or(line)),
            };
            if Self::looks_like_identifier(digits) {
                return None;
            }
            numbers.push(sign * notation.parse(digits)?);
        }
        // Numbered lines and years, whose total nobody needs.
        let is_counting = numbers.windows(2).all(|pair| pair[1] - pair[0] == 1.0);
        (numbers.len() > 1 && !is_counting).then(|| notation.write_exact(numbers.iter().sum()))
    }

    fn looks_like_identifier(digits: &str) -> bool {
        let is_whole_number = digits.bytes().all(|byte| byte.is_ascii_digit());
        let has_leading_zero = digits.len() > 1 && digits.starts_with('0');
        is_whole_number && (has_leading_zero || digits.len() > MAXIMUM_UNGROUPED_DIGITS)
    }

    fn evaluate_expression(raw_input: &str, separators: NumberSeparators) -> Option<String> {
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
            .any(|ch| matches!(ch, '+' | '-' | '*' | '/' | PERCENT_SIGN | '×' | '÷'));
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

        let mut parser = ArithmeticParser::new(&normalized, separators);
        let term = parser.parse_addition_subtraction()?;
        parser.skip_whitespace();
        if !parser.is_at_end() || term.is_percentage || !term.value.is_finite() {
            return None;
        }

        let formatted = parser.notation.write_exact(term.value);
        // Avoid redundant results when the expression didn't simplify anything.
        (formatted != normalized).then_some(formatted)
    }

    /// Whole numbers joined by `-` or `/` without spaces are often phone
    /// numbers, ranges, or dates (`555-1234`, `3-5`, `22/12`, `12/2026`).
    /// A single `-` counts as subtraction when the first number is not the
    /// smaller one and neither starts with zero (`1450-200`). Ending the
    /// selection with `=` or adding spaces always calculates, except for
    /// percentages, whose ranges are often written with spaces (`10 - 20 %`).
    fn looks_like_code_or_date(text: &str) -> bool {
        let without_percent_signs: String;
        let text = if text.contains(PERCENT_SIGN) {
            without_percent_signs = text
                .chars()
                .filter(|&ch| ch != PERCENT_SIGN && !ch.is_whitespace())
                .collect();
            &without_percent_signs
        } else {
            text
        };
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
}

impl SelectionAction for MathEvaluationAction {
    fn identifier(&self) -> ActionIdentifier {
        ACTION_ID_MATH_EVALUATION
    }

    fn settings_label(&self, text: &UiText) -> &'static str {
        text.settings_label_math
    }

    fn settings_hint(&self, text: &UiText) -> &'static str {
        text.settings_hint_math
    }

    fn settings_glyph(&self) -> char {
        GLYPH_CALCULATOR
    }

    fn placement(&self) -> ActionPlacement {
        ActionPlacement::Result
    }

    fn evaluate(
        &self,
        context: &SelectionContext,
        environment: &ActionEnvironment,
    ) -> Option<ActionDescriptor> {
        let text = environment.text;
        let calculation =
            Self::calculate(context.trimmed_text(), environment.region.separators)?;
        let (display_label, tooltip) = match calculation {
            Calculation::Expression(result) => {
                (format!("{RESULT_LABEL_PREFIX}{result}"), environment.result_tooltip(context))
            }
            Calculation::Sum(result) => {
                (format!("{}: {result}", text.label_sum), text.tooltip_result_copy)
            }
        };
        Some(ActionDescriptor::accented_label(
            ACTION_ID_MATH_EVALUATION,
            tooltip,
            GLYPH_CALCULATOR,
            display_label,
        ))
    }

    fn execute(&self, context: &SelectionContext, environment: &ActionEnvironment) -> ActionEffect {
        match Self::calculate(context.trimmed_text(), environment.region.separators) {
            Some(Calculation::Expression(result)) => {
                ActionEffect::replace_or_copy(context, &result)
            }
            // A total belongs below the numbers, not in their place.
            Some(Calculation::Sum(result)) => ActionEffect::CopyText(result),
            None => ActionEffect::None,
        }
    }
}

#[derive(Clone, Copy)]
struct Term {
    value: f64,
    /// Written with a percent sign, so it takes its size from what stands before it.
    is_percentage: bool,
}

impl Term {
    const fn number(value: f64) -> Self {
        Self { value, is_percentage: false }
    }

    const fn percentage(value: f64) -> Self {
        Self { value: value * PERCENT, is_percentage: true }
    }
}

struct ArithmeticParser<'a> {
    bytes: &'a [u8],
    cursor: usize,
    notation: NumberNotation,
}

impl<'a> ArithmeticParser<'a> {
    fn new(source: &'a str, separators: NumberSeparators) -> Self {
        Self {
            bytes: source.as_bytes(),
            cursor: 0,
            notation: NumberNotation::new(separators),
        }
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

    fn parse_addition_subtraction(&mut self) -> Option<Term> {
        let mut accumulator = self.parse_multiplication_division()?;
        loop {
            self.skip_whitespace();
            let sign = match self.bytes.get(self.cursor) {
                Some(b'+') => 1.0,
                Some(b'-') => -1.0,
                _ => return Some(accumulator),
            };
            self.cursor += 1;
            let operand = self.parse_multiplication_division()?;
            // `10% + 5` has no clear meaning.
            if accumulator.is_percentage {
                return None;
            }
            let base = if operand.is_percentage { accumulator.value } else { 1.0 };
            accumulator.value += sign * base * operand.value;
        }
    }

    fn parse_multiplication_division(&mut self) -> Option<Term> {
        let mut accumulator = self.parse_unary()?;
        loop {
            let was_after_whitespace = self.cursor;
            self.skip_whitespace();
            let follows_whitespace = self.cursor > was_after_whitespace;
            let Some(&operator @ (b'*' | b'/' | b'%')) = self.bytes.get(self.cursor) else {
                return Some(accumulator);
            };
            self.cursor += 1;
            // `1250 %20` could be a remainder or a missing plus sign.
            let precedes_digit = self.bytes.get(self.cursor).is_some_and(u8::is_ascii_digit);
            if operator == b'%' && follows_whitespace && precedes_digit {
                return None;
            }
            let operand = self.parse_unary()?.value;
            if operator != b'*' && operand.abs() < f64::EPSILON {
                return None;
            }
            accumulator = Term::number(match operator {
                b'*' => accumulator.value * operand,
                b'/' => accumulator.value / operand,
                _ => accumulator.value % operand,
            });
        }
    }

    fn parse_unary(&mut self) -> Option<Term> {
        self.skip_whitespace();
        match self.bytes.get(self.cursor) {
            Some(b'+') => {
                self.cursor += 1;
                self.parse_unary()
            }
            Some(b'-') => {
                self.cursor += 1;
                self.parse_unary().map(|term| Term { value: -term.value, ..term })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<Term> {
        self.skip_whitespace();
        match self.bytes.get(self.cursor) {
            Some(b'(') => {
                self.cursor += 1;
                let inner = self.parse_addition_subtraction()?;
                self.skip_whitespace();
                if self.bytes.get(self.cursor) != Some(&b')') {
                    return None;
                }
                self.cursor += 1;
                Some(inner)
            }
            // The Turkish notation, `%20`.
            Some(b'%') => {
                self.cursor += 1;
                self.parse_number().map(Term::percentage)
            }
            _ => {
                let number = self.parse_number()?;
                Some(if self.take_trailing_percent_sign() {
                    Term::percentage(number)
                } else {
                    Term::number(number)
                })
            }
        }
    }

    /// A percent sign in front of another number is the remainder operator.
    fn take_trailing_percent_sign(&mut self) -> bool {
        let next_after = |mut index: usize| {
            while self.bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                index += 1;
            }
            index
        };
        let sign_index = next_after(self.cursor);
        if self.bytes.get(sign_index) != Some(&b'%') {
            return false;
        }
        let following = self.bytes.get(next_after(sign_index + 1));
        let is_percent_sign = matches!(following, None | Some(b'+' | b'-' | b'*' | b'/' | b')'));
        if is_percent_sign {
            self.cursor = sign_index + 1;
        }
        is_percent_sign
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start_index = self.cursor;
        while matches!(self.bytes.get(self.cursor), Some(b'0'..=b'9' | b'.' | b',' | b'_')) {
            self.cursor += 1;
        }
        let literal = std::str::from_utf8(&self.bytes[start_index..self.cursor]).ok()?;
        self.notation.parse(literal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_on_separate_lines_are_not_a_calculation() {
        for text in ["120\n-30", "120\r-30", "120\r\n-30"] {
            assert_eq!(english(text), None, "{text:?}");
        }
    }

    #[test]
    fn evaluates_arithmetic_with_precedence_and_parentheses() {
        assert_eq!(
            english("1450 * 1.20"),
            Some("1740".to_string())
        );
        assert_eq!(
            english("(250 + 50) / 4"),
            Some("75".to_string())
        );
    }

    fn turkish(expression: &str) -> Option<String> {
        MathEvaluationAction::evaluate_expression(expression, NumberSeparators::with_decimal(','))
    }

    fn english(expression: &str) -> Option<String> {
        MathEvaluationAction::evaluate_expression(expression, NumberSeparators::with_decimal('.'))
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
        assert!(english("2026-12-22").is_none());
        assert!(english("22/12/2026").is_none());
        assert!(english("42").is_none());
    }

    #[test]
    fn percentages_take_their_size_from_the_number_before() {
        assert_eq!(turkish("1.250 + %20").as_deref(), Some("1.500"));
        assert_eq!(turkish("1.250 + 20%").as_deref(), Some("1.500"));
        assert_eq!(turkish("1.250 - 20 %").as_deref(), Some("1.000"));
        assert_eq!(turkish("100 + 50 + %10").as_deref(), Some("165"));
        assert_eq!(turkish("%18 * 1250").as_deref(), Some("225"));
        assert_eq!(turkish("1250 * 18%").as_deref(), Some("225"));
        assert_eq!(turkish("(1.000 + %20) * 2").as_deref(), Some("2.400"));
        assert_eq!(english("100-20%").as_deref(), Some("80"));
        assert_eq!(english("10 % 3").as_deref(), Some("1"));
        assert_eq!(english("17%5").as_deref(), Some("2"));
    }

    #[test]
    fn unclear_percentages_have_no_result() {
        let texts = [
            "20%", "-20%", "%20", "10-20%", "10 - 20 %", "%10-20", "%10 - %20", "20% + 10%",
            "10% + 5", "1250 %20", "100 + %", "(20%)",
        ];
        for text in texts {
            assert_eq!(turkish(text), None, "{text}");
        }
    }

    fn total(text: &str) -> Option<String> {
        MathEvaluationAction::add_up_lines(text, NumberSeparators::with_decimal(','))
    }

    #[test]
    fn adds_up_numbers_on_separate_lines() {
        assert_eq!(total("1.250\r\n2.000\r\n1.270").as_deref(), Some("4.520"));
        assert_eq!(total("12,50\n\n  7,25 \n-3").as_deref(), Some("16,75"));
        assert_eq!(total("120\n+30").as_deref(), Some("150"));
        assert_eq!(total("0,1\n0,2").as_deref(), Some("0,3"));
    }

    #[test]
    fn other_lists_are_not_added_up() {
        let texts = [
            "120", "120\nTotal", "1\n2\n3", "2024\n2025\n2026", "05321234567\n05321234568",
            "120\n30 kg", "5321234567\n5321234999", "15.03.2027\n16.03.2027",
        ];
        for text in texts {
            assert_eq!(total(text), None, "{text:?}");
        }
    }
}
