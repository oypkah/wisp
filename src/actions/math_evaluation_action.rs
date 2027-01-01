//! Evaluates selected arithmetic expressions using a safe recursive-descent
//! parser, adds up numbers on separate lines, and shows the result in the pill.

use std::ops::Add;

use crate::actions::selection_action::{
    ActionDescriptor, ActionEffect, ActionEnvironment, ActionPlacement, SelectionAction,
};
use crate::constants::action_constants::{ACTION_ID_MATH_EVALUATION, RESULT_LABEL_PREFIX};
use crate::constants::layout_metrics::{
    MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT, MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH,
};
use crate::constants::currency_constants::APPROXIMATE_RESULT_PREFIX;
use crate::constants::date_constants::{
    HOURS_PER_DAY, MAXIMUM_YEAR, MINIMUM_YEAR, MINUTES_PER_HOUR, MONTHS_PER_YEAR,
};
use crate::constants::theme_palette::GLYPH_CALCULATOR;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::decimal_number::DecimalNumber;
use crate::domain::result_placement::ResultPlacement;
use crate::domain::selection_context::SelectionContext;
use crate::domain::written_number::{NumberNotation, NumberSeparators};
use crate::localization::ui_text::UiText;

const PERCENT_SIGN: char = '%';
const EQUALS_SIGN: char = '=';
const YEAR_DIGITS: usize = 4;
const YEARS_PER_CENTURY: i64 = 100;
/// Hours and minutes are often written with a point, as in `9.30`.
const CLOCK_TIME_SEPARATOR: char = '.';
/// Longer numbers without any separator are account or phone numbers.
const MAXIMUM_UNGROUPED_DIGITS: usize = 9;

pub struct MathEvaluationAction;

#[derive(Debug, PartialEq, Eq)]
enum Calculation {
    Exact(String),
    /// Has more decimals than are shown.
    Rounded(String),
    Sum(String),
}

impl Calculation {
    fn result(&self) -> &str {
        let (Self::Exact(result) | Self::Rounded(result) | Self::Sum(result)) = self;
        result
    }

    /// Stands in front of the result.
    const fn sign(&self) -> &'static str {
        match self {
            Self::Exact(_) | Self::Sum(_) => RESULT_LABEL_PREFIX,
            Self::Rounded(_) => APPROXIMATE_RESULT_PREFIX,
        }
    }

    /// The expression and its result, with spaces if the expression has them as well:
    /// `100+25=125` and `100 + 25 = 125`. An equals sign of the user stays as it is.
    fn append_to(&self, expression: &str) -> String {
        let result = self.result();
        if let Some(before_sign) = expression.strip_suffix(EQUALS_SIGN) {
            let gap = if before_sign.ends_with(char::is_whitespace) { " " } else { "" };
            return format!("{expression}{gap}{result}");
        }
        let sign = self.sign();
        if expression.contains(char::is_whitespace) {
            format!("{expression} {sign}{result}")
        } else {
            format!("{expression}{}{result}", sign.trim_end())
        }
    }
}

impl MathEvaluationAction {
    fn calculate(text: &str, separators: NumberSeparators) -> Option<Calculation> {
        let calculation = if text.trim().contains(['\n', '\r']) {
            Calculation::Sum(Self::add_up_lines(text, separators)?)
        } else {
            Self::evaluate_expression(text, separators)?
        };
        (calculation.result().len() <= MAXIMUM_DISPLAY_LABEL_CHARACTER_COUNT).then_some(calculation)
    }

    /// The total of a column, with one number on each line and nothing else.
    fn add_up_lines(text: &str, separators: NumberSeparators) -> Option<String> {
        let mut notation = NumberNotation::new(separators);
        let mut numbers = Vec::new();
        for line in text.split(['\n', '\r']).map(str::trim).filter(|line| !line.is_empty()) {
            let (is_negative, digits) = match line.strip_prefix(['-', '−']) {
                Some(digits) => (true, digits),
                None => (false, line.strip_prefix('+').unwrap_or(line)),
            };
            if Self::looks_like_identifier(digits) {
                return None;
            }
            let number = notation.parse_decimal(digits)?;
            numbers.push(if is_negative { -number } else { number });
        }
        // Numbered lines and years, whose total nobody needs.
        let is_counting = numbers.windows(2).all(|pair| (pair[1] - pair[0]).value() == 1.0);
        let total = numbers.iter().copied().fold(DecimalNumber::ZERO, DecimalNumber::add);
        let is_certain = numbers.len() > 1 && !is_counting && total.exact_decimals().is_some();
        is_certain.then(|| notation.write_decimal(total))
    }

    fn looks_like_identifier(digits: &str) -> bool {
        let is_whole_number = digits.bytes().all(|byte| byte.is_ascii_digit());
        is_whole_number
            && (Self::has_leading_zero(digits) || digits.len() > MAXIMUM_UNGROUPED_DIGITS)
    }

    /// As in `0532` or `09.00`, but not in `0,5`.
    fn has_leading_zero(number: &str) -> bool {
        matches!(number.as_bytes(), [b'0', b'0'..=b'9', ..])
    }

    fn evaluate_expression(raw_input: &str, separators: NumberSeparators) -> Option<Calculation> {
        if raw_input.len() > MAXIMUM_MATH_EXPRESSION_BYTE_LENGTH {
            return None;
        }
        let normalized: String = raw_input
            .trim()
            .trim_end_matches(EQUALS_SIGN)
            .trim()
            .chars()
            .map(|ch| match ch {
                '×' => '*',
                '÷' => '/',
                '−' => '-',
                _ => ch,
            })
            .collect();
        let is_explicit_calculation = raw_input.trim_end().ends_with(EQUALS_SIGN);
        if normalized.is_empty()
            || normalized.contains(['\n', '\r'])
            || (!is_explicit_calculation && Self::looks_like_code_or_range(&normalized, separators))
        {
            return None;
        }

        let has_binary_operator = normalized
            .chars()
            .skip(1)
            .any(|ch| matches!(ch, '+' | '-' | '*' | '/' | PERCENT_SIGN));
        if !has_binary_operator {
            return None;
        }

        let mut parser = ArithmeticParser::new(&normalized, separators);
        let term = parser.parse_addition_subtraction()?;
        parser.skip_whitespace();
        if !parser.is_at_end() || term.is_percentage || !term.number.value().is_finite() {
            return None;
        }

        let formatted = parser.notation.write_decimal(term.number);
        // Avoid redundant results when the expression didn't simplify anything.
        (formatted != normalized).then(|| match term.number.exact_decimals() {
            Some(_) => Calculation::Exact(formatted),
            None => Calculation::Rounded(formatted),
        })
    }

    /// Numbers joined by `-` or `/` are often phone numbers, ranges, opening hours,
    /// or dates (`555-1234`, `3-5`, `09.00-18.00`, `22/12`, `12/2026`). A single `-`
    /// counts as subtraction when the first number is not the smaller one and
    /// neither starts with zero (`1450-200`). Spaces make it a calculation, except
    /// for hours and percentages, whose ranges are often written with them
    /// (`9.30 - 17.00`, `10 - 20 %`). Ending the selection with `=` always
    /// calculates.
    fn looks_like_code_or_range(text: &str, separators: NumberSeparators) -> bool {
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
        // The country and area codes of phone numbers, as in `+1-(800)-555-1234`.
        let parts: Vec<&str> = text
            .trim_start_matches('+')
            .split(['-', '/'])
            .map(str::trim)
            .map(|part| {
                let inside = part.strip_prefix('(').and_then(|part| part.strip_suffix(')'));
                inside.unwrap_or(part)
            })
            .collect();
        let are_all_numbers = parts.len() >= 2
            && parts.iter().all(|part| {
                part.contains(|ch: char| ch.is_ascii_digit())
                    && part.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | ','))
            });
        if !are_all_numbers {
            return false;
        }
        let has_spaces = text.contains(char::is_whitespace);
        if parts.iter().any(|part| Self::has_leading_zero(part)) {
            return !has_spaces || parts.iter().all(|part| Self::is_clock_time(part));
        }

        if let [minuend, subtrahend] = parts[..]
            && text.contains('-')
        {
            let value_of = |number| NumberNotation::new(separators).parse_decimal(number);
            let is_ascending = value_of(minuend) < value_of(subtrahend);
            let are_hours = Self::is_clock_time(minuend) && Self::is_clock_time(subtrahend);
            return is_ascending && (!has_spaces || are_hours);
        }

        let are_all_whole_numbers = !text.contains(['.', ',']);
        are_all_whole_numbers
            && !has_spaces
            && (text.contains('-') || parts.len() == 3 || Self::is_period(&parts))
    }

    /// Such as `9.30`.
    fn is_clock_time(number: &str) -> bool {
        number.split_once(CLOCK_TIME_SEPARATOR).is_some_and(|(hours, minutes)| {
            let is_below = |digits: &str, limit| digits.parse().is_ok_and(|value: i64| value < limit);
            minutes.len() == 2
                && is_below(hours, HOURS_PER_DAY + 1)
                && is_below(minutes, MINUTES_PER_HOUR)
        })
    }

    /// Whole numbers that stand for a day, a month, or a year: `22/12`, `12/2026`,
    /// `2026/12`, `2025/2026`, and `2025/26`.
    fn is_period(parts: &[&str]) -> bool {
        let [first, second] = parts else {
            return false;
        };
        let year = |digits: &str| {
            let year: i64 = digits.parse().ok()?;
            let is_year =
                digits.len() == YEAR_DIGITS && (MINIMUM_YEAR..=MAXIMUM_YEAR).contains(&year);
            is_year.then_some(year)
        };
        match (first.len(), second.len()) {
            (1..=2, 1..=2) => true,
            (1..=2, YEAR_DIGITS) => year(second).is_some(),
            (YEAR_DIGITS, YEAR_DIGITS) => year(first).is_some() && year(second).is_some(),
            (YEAR_DIGITS, 2) => year(first).is_some_and(|year| {
                let is_next_year = |number| (year + 1) % YEARS_PER_CENTURY == number;
                second.parse().is_ok_and(|number| {
                    (1..=MONTHS_PER_YEAR).contains(&number) || is_next_year(number)
                })
            }),
            _ => false,
        }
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
        let (display_label, tooltip) = match &calculation {
            Calculation::Exact(result) | Calculation::Rounded(result) => {
                let tooltip = match environment.calculation_placement {
                    ResultPlacement::Append if context.can_be_edited() => {
                        text.tooltip_result_append
                    }
                    _ => environment.result_tooltip(context),
                };
                (format!("{}{result}", calculation.sign()), tooltip)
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
        let expression = context.trimmed_text();
        let Some(calculation) = Self::calculate(expression, environment.region.separators) else {
            return ActionEffect::None;
        };
        match (&calculation, environment.calculation_placement) {
            // A total belongs below the numbers, not in their place.
            (Calculation::Sum(result), _) => ActionEffect::CopyText(result.clone()),
            // What is copied is only the result, because the calculation stays anyway.
            (_, ResultPlacement::Append) if context.can_be_edited() => {
                ActionEffect::replace_or_copy(context, &calculation.append_to(expression))
            }
            _ => ActionEffect::replace_or_copy(context, calculation.result()),
        }
    }
}

#[derive(Clone, Copy)]
struct Term {
    number: DecimalNumber,
    /// Written with a percent sign, so it takes its size from what stands before it.
    is_percentage: bool,
}

impl Term {
    const fn number(number: DecimalNumber) -> Self {
        Self { number, is_percentage: false }
    }

    fn percentage(number: DecimalNumber) -> Self {
        Self { number: number.percent(), is_percentage: true }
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
            let Some(&operator @ (b'+' | b'-')) = self.bytes.get(self.cursor) else {
                return Some(accumulator);
            };
            self.cursor += 1;
            let operand = self.parse_multiplication_division()?;
            // `10% + 5` has no clear meaning.
            if accumulator.is_percentage {
                return None;
            }
            let operand = if operand.is_percentage {
                accumulator.number * operand.number
            } else {
                operand.number
            };
            accumulator.number = if operator == b'+' {
                accumulator.number + operand
            } else {
                accumulator.number - operand
            };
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
            let operand = self.parse_unary()?.number;
            if operator != b'*' && operand == DecimalNumber::ZERO {
                return None;
            }
            accumulator = Term::number(match operator {
                b'*' => accumulator.number * operand,
                b'/' => accumulator.number / operand,
                _ => accumulator.number % operand,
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
                self.parse_unary().map(|term| Term { number: -term.number, ..term })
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

    fn parse_number(&mut self) -> Option<DecimalNumber> {
        let start_index = self.cursor;
        while matches!(self.bytes.get(self.cursor), Some(b'0'..=b'9' | b'.' | b',' | b'_')) {
            self.cursor += 1;
        }
        let literal = std::str::from_utf8(&self.bytes[start_index..self.cursor]).ok()?;
        self.notation.parse_decimal(literal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::PhysicalPoint;
    use crate::domain::selection_context::SelectionEditability;
    use crate::localization::english::ENGLISH;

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

    fn evaluate(expression: &str, decimal: char) -> Option<Calculation> {
        let separators = NumberSeparators::with_decimal(decimal);
        MathEvaluationAction::evaluate_expression(expression, separators)
    }

    fn turkish(expression: &str) -> Option<String> {
        evaluate(expression, ',').map(|calculation| calculation.result().to_string())
    }

    fn english(expression: &str) -> Option<String> {
        evaluate(expression, '.').map(|calculation| calculation.result().to_string())
    }

    fn click(text: &str, editability: SelectionEditability) -> ActionEffect {
        let context = SelectionContext::try_new(text.to_string(), PhysicalPoint::new(0, 0))
            .expect("a selection")
            .with_editability(editability);
        let environment = ActionEnvironment {
            calculation_placement: ResultPlacement::Append,
            ..ActionEnvironment::with_text(&ENGLISH)
        };
        MathEvaluationAction.execute(&context, &environment)
    }

    #[test]
    fn the_result_can_be_written_behind_the_calculation() {
        for (text, written) in [
            ("100+25", "100+25=125"),
            ("100+25=", "100+25=125"),
            ("100 + 25", "100 + 25 = 125"),
            ("100 + 25 =", "100 + 25 = 125"),
            ("100 + 25=", "100 + 25=125"),
            (" 100+25 ", " 100+25=125 "),
            ("100/7", "100/7≈14.2857"),
            ("100/7=", "100/7=14.2857"),
        ] {
            let expected = ActionEffect::ReplaceSelection(written.to_string());
            assert_eq!(click(text, SelectionEditability::Editable), expected, "{text}");
        }
    }

    #[test]
    fn only_the_result_is_copied_where_typing_is_impossible() {
        let copied = ActionEffect::CopyText("125".to_string());
        assert_eq!(click("100+25", SelectionEditability::ReadOnly), copied);
        assert_eq!(click("100\n25", SelectionEditability::Editable), copied);
    }

    #[test]
    fn rounded_results_are_marked() {
        for (text, result) in [("100/7", "14.2857"), ("2/3000", "0.0006667")] {
            let expected = Some(Calculation::Rounded(result.to_string()));
            assert_eq!(evaluate(text, '.'), expected, "{text}");
        }
        assert_eq!(evaluate("100/7*7", '.'), Some(Calculation::Rounded("100".to_string())));
        assert_eq!(evaluate("100/8", '.'), Some(Calculation::Exact("12.5".to_string())));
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
    fn exact_results_keep_all_their_decimals() {
        assert_eq!(turkish("19,99999 + 1").as_deref(), Some("20,99999"));
        assert_eq!(turkish("1,12345 + 1").as_deref(), Some("2,12345"));
        assert_eq!(turkish("2,00004 * 3").as_deref(), Some("6,00012"));
        assert_eq!(turkish("1/10000000000").as_deref(), Some("0,0000000001"));
        assert_eq!(turkish("1000,1 - 1000").as_deref(), Some("0,1"));
        assert_eq!(total("1,12345\n1").as_deref(), Some("2,12345"));
    }

    #[test]
    fn numbers_with_dashes_and_slashes_are_often_no_calculation() {
        for text in [
            "09.00-18.00", "9.30-17.00", "22.00-06.00", "09.00/18.00", "09.00 - 18.00",
            "9.30 - 17.00", "15.03-20.03", "0,5-1,5", "10.000-20.000", "+90-532-123-4567",
            "(212)-555-1234", "+1-(800)-555-1234", "2025/2026", "2025/26", "2026/12",
        ] {
            assert_eq!(turkish(text), None, "{text}");
        }
        for (text, result) in [
            ("20.000-10.000", "10.000"),
            ("0,5-0,3", "0,2"),
            ("(10-3)-2", "5"),
            ("2000/25", "80"),
            ("9.30-17.00=", "-7.7"),
            ("9,30 - 170,00", "-160,7"),
            ("1234 - 05", "1229"),
        ] {
            assert_eq!(turkish(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn the_minus_sign_of_typography_subtracts_too() {
        assert_eq!(turkish("10 − 3").as_deref(), Some("7"));
        assert_eq!(turkish("5 * −2").as_deref(), Some("-10"));
        assert_eq!(turkish("555−1234"), None);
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
