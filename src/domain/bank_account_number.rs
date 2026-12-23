//! Checks an international bank account number (IBAN) for typing mistakes.

use crate::constants::iban_constants::{
    IBAN_CHECKSUM_DIVISOR, IBAN_CHECKSUM_REMAINDER, IBAN_COUNTRY_LENGTH, IBAN_LENGTHS,
    IBAN_PREFIX_LENGTH, MAXIMUM_IBAN_LENGTH_DIFFERENCE, MINIMUM_IBAN_DIGITS,
};

const LETTER_BASE: u32 = 36;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankAccountNumber {
    /// Without spaces, as banks expect it in their forms.
    pub compact: String,
    pub is_valid: bool,
}

impl BankAccountNumber {
    /// `None` when the text does not look like such a number at all.
    pub fn parse(text: &str) -> Option<Self> {
        let is_grouping = |character: char| matches!(character, ' ' | '\u{A0}' | '-');
        let compact: String = text.chars().filter(|&character| !is_grouping(character)).collect();
        let is_plain = compact
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase());
        if !is_plain || compact.len() < IBAN_PREFIX_LENGTH {
            return None;
        }
        let (country, rest) = compact.split_at(IBAN_COUNTRY_LENGTH);
        let &(_, expected_length) = IBAN_LENGTHS.iter().find(|(known, _)| *known == country)?;
        let has_check_digits =
            rest.bytes().take(IBAN_PREFIX_LENGTH - IBAN_COUNTRY_LENGTH).all(|byte| byte.is_ascii_digit());
        let digit_count = compact.bytes().filter(u8::is_ascii_digit).count();
        let is_similar = compact.len().abs_diff(expected_length) <= MAXIMUM_IBAN_LENGTH_DIFFERENCE;
        if !has_check_digits || digit_count < MINIMUM_IBAN_DIGITS || !is_similar {
            return None;
        }
        let is_valid = compact.len() == expected_length
            && checksum(&compact) == IBAN_CHECKSUM_REMAINDER;
        Some(Self { compact, is_valid })
    }
}

/// The prefix moves to the end, and letters count as 10 to 35.
fn checksum(compact: &str) -> u32 {
    let (prefix, account) = compact.split_at(IBAN_PREFIX_LENGTH);
    account
        .chars()
        .chain(prefix.chars())
        .filter_map(|character| character.to_digit(LETTER_BASE))
        .fold(0, |remainder, value| {
            let shift = if value < 10 { 10 } else { 100 };
            (remainder * shift + value) % IBAN_CHECKSUM_DIVISOR
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples that the countries publish.
    #[test]
    fn published_examples_are_valid() {
        for text in [
            "TR33 0006 1005 1978 6457 8413 26",
            "DE89370400440532013000",
            "GB29 NWBK 6016 1331 9268 19",
            "FR14 2004 1010 0505 0001 3M02 606",
            "NO93 8601 1117 947",
        ] {
            let number = BankAccountNumber::parse(text).expect("an account number");
            assert!(number.is_valid, "{text}");
            assert_eq!(number.compact, text.replace(' ', ""));
        }
    }

    #[test]
    fn typing_mistakes_are_found() {
        for text in [
            "TR33 0006 1005 1978 6457 8413 27",
            "TR33 0006 1005 1978 6457 8431 26",
            "TR33 0006 1005 1978 6457 8413 2",
            "DE89 3704 0044 0532 0130 0000",
        ] {
            let number = BankAccountNumber::parse(text).expect("an account number");
            assert!(!number.is_valid, "{text}");
        }
    }

    #[test]
    fn other_text_is_not_an_account_number() {
        for text in ["TR33", "TR123456789", "RR123456789TR", "1Z999AA10123456784", "Turkey", "", "ß"] {
            assert_eq!(BankAccountNumber::parse(text), None, "{text}");
        }
    }
}
