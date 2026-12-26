//! Recognizes amounts of money and converts them with the rates of the European
//! Central Bank.

use std::fmt;

use crate::constants::currency_constants::{
    CURRENCIES, MAXIMUM_AMOUNT, OTHER_CURRENCY_MARKS, SHARED_CURRENCY_SYMBOLS,
};
use crate::domain::calendar_date::CalendarDate;
use crate::domain::written_number::{NumberNotation, NumberSeparators};

const RATE_DATE_ATTRIBUTE: &str = "time=";
const RATE_CURRENCY_ATTRIBUTE: &str = "currency=";
const RATE_VALUE_ATTRIBUTE: &str = "rate=";

/// One of the currencies that have an exchange rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Currency {
    code: &'static str,
    symbol: Option<&'static str>,
    decimals: usize,
}

impl fmt::Display for Currency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code)
    }
}

impl Currency {
    pub const EURO: Self = Self::from_entry(CURRENCIES[0]);

    const fn from_entry(entry: (&'static str, Option<&'static str>, usize)) -> Self {
        Self { code: entry.0, symbol: entry.1, decimals: entry.2 }
    }

    pub fn all() -> impl Iterator<Item = Self> {
        CURRENCIES.iter().copied().map(Self::from_entry)
    }

    pub const fn symbol(self) -> Option<&'static str> {
        self.symbol
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::all().find(|currency| currency.code == code)
    }

    /// Finds a code, a symbol, or a name. `own_currency` decides what `$` means for
    /// a Canadian.
    fn from_mark(mark: &str, own_currency: Self, names: &[&[(&str, &str)]]) -> Option<Self> {
        let lower = mark.to_lowercase();
        let mut known_names = names.iter().copied().flatten();
        let other_mark = OTHER_CURRENCY_MARKS
            .iter()
            .find(|(known, _)| *known == mark)
            .or_else(|| known_names.find(|(name, _)| *name == lower));
        let mark = other_mark.map_or(mark, |(_, clear_mark)| clear_mark);
        let shared = SHARED_CURRENCY_SYMBOLS.iter().find(|(symbol, _)| *symbol == mark);
        if shared.is_some_and(|(_, codes)| codes.contains(&own_currency.code)) {
            return Some(own_currency);
        }
        Self::all().find(|currency| currency.code == mark || currency.symbol == Some(mark))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoneyAmount {
    pub value: f64,
    pub currency: Currency,
}

impl MoneyAmount {
    /// Reads `$50`, `50 USD`, `1.250,50 €`, and `50 dollars`. `names` are
    /// lower-case words with the code or symbol of their currency.
    pub fn parse(
        text: &str,
        notation: &mut NumberNotation,
        own_currency: Currency,
        names: &[&[(&str, &str)]],
    ) -> Option<Self> {
        let first_digit = text.find(|character: char| character.is_ascii_digit())?;
        let last_digit = text.rfind(|character: char| character.is_ascii_digit())?;
        let leading_mark = text[..first_digit].trim();
        let trailing_mark = text[last_digit + 1..].trim();
        let currency_of = |mark| Currency::from_mark(mark, own_currency, names);
        let currency = match (leading_mark, trailing_mark) {
            ("", mark) | (mark, "") => currency_of(mark)?,
            // `$50 USD`, or `$50 CAD`, where the code is the clearer one.
            (symbol, code) => {
                currency_of(symbol)?;
                Currency::from_code(code)?
            }
        };
        let value = notation.parse(&text[first_digit..=last_digit])?;
        (value > 0.0 && value <= MAXIMUM_AMOUNT).then_some(Self { value, currency })
    }

    /// `$2,573.11` with a decimal point and `2.573,11 €` with a decimal comma.
    pub fn write(&self, notation: &NumberNotation, separators: NumberSeparators) -> String {
        let number = notation.write_with_decimals(self.value, self.currency.decimals);
        match self.currency.symbol {
            Some(symbol) if separators.decimal != ',' => format!("{symbol}{number}"),
            Some(symbol) => format!("{number} {symbol}"),
            None => format!("{number} {}", self.currency.code),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExchangeRates {
    pub date: CalendarDate,
    /// What one euro costs.
    rates: Vec<(Currency, f64)>,
}

impl ExchangeRates {
    /// Reads the XML file of the European Central Bank, whose lines look like
    /// `<Cube currency='USD' rate='1.1712'/>` below one with the date.
    pub fn parse(description: &str) -> Option<Self> {
        let date = CalendarDate::parse_iso(attribute(description, RATE_DATE_ATTRIBUTE)?)?;
        let rates: Vec<(Currency, f64)> = description
            .split('<')
            .filter_map(|element| {
                let currency = Currency::from_code(attribute(element, RATE_CURRENCY_ATTRIBUTE)?)?;
                let rate: f64 = attribute(element, RATE_VALUE_ATTRIBUTE)?.parse().ok()?;
                (rate.is_finite() && rate > 0.0).then_some((currency, rate))
            })
            .collect();
        (!rates.is_empty()).then_some(Self { date, rates })
    }

    fn rate(&self, currency: Currency) -> Option<f64> {
        if currency == Currency::EURO {
            return Some(1.0);
        }
        self.rates.iter().find(|(known, _)| *known == currency).map(|&(_, rate)| rate)
    }

    pub fn convert(&self, amount: MoneyAmount, target: Currency) -> Option<MoneyAmount> {
        let euros = amount.value / self.rate(amount.currency)?;
        Some(MoneyAmount { value: euros * self.rate(target)?, currency: target })
    }
}

/// The quoted value after `name`, which includes the equals sign.
fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, value) = text.split_once(name)?;
    let quote = value.chars().next().filter(|character| matches!(character, '\'' | '"'))?;
    value[quote.len_utf8()..].split(quote).next()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const DESCRIPTION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
        <gesmes:Envelope><gesmes:subject>Reference rates</gesmes:subject><Cube>
        <Cube time='2026-12-22'>
        <Cube currency='USD' rate='1.2500'/><Cube currency='JPY' rate='180.00'/>
        <Cube currency='TRY' rate='50.0000'/><Cube currency='XXX' rate='2'/>
        </Cube></Cube></gesmes:Envelope>";
    const NAMES: &[&[(&str, &str)]] = &[&[("dollars", "$"), ("dolar", "$")]];

    fn currency(code: &str) -> Currency {
        Currency::from_code(code).expect("a currency")
    }

    fn parse(text: &str, own_currency: &str) -> Option<(f64, String)> {
        let mut notation = NumberNotation::new(NumberSeparators::with_decimal(','));
        MoneyAmount::parse(text, &mut notation, currency(own_currency), NAMES)
            .map(|amount| (amount.value, amount.currency.to_string()))
    }

    #[test]
    fn reads_amounts_of_money() {
        for (text, value, code) in [
            ("$50", 50.0, "USD"),
            ("50$", 50.0, "USD"),
            ("50 USD", 50.0, "USD"),
            ("USD 50", 50.0, "USD"),
            ("US$ 50", 50.0, "USD"),
            ("$50 USD", 50.0, "USD"),
            ("$50 CAD", 50.0, "CAD"),
            ("50 Dollars", 50.0, "USD"),
            ("50 dolar", 50.0, "USD"),
            ("1.250,50 €", 1250.5, "EUR"),
            ("€1,250.50", 1250.5, "EUR"),
            ("1 250,50 zł", 1250.5, "PLN"),
            ("¥800", 800.0, "JPY"),
            ("100 TL", 100.0, "TRY"),
        ] {
            assert_eq!(parse(text, "TRY"), Some((value, code.to_string())), "{text}");
        }
    }

    #[test]
    fn shared_symbols_mean_the_own_currency_first() {
        assert_eq!(parse("$50", "CAD"), Some((50.0, "CAD".to_string())));
        assert_eq!(parse("50 dollars", "CAD"), Some((50.0, "CAD".to_string())));
        assert_eq!(parse("50 kr", "SEK"), Some((50.0, "SEK".to_string())));
        assert_eq!(parse("¥50", "CNY"), Some((50.0, "CNY".to_string())));
        assert_eq!(parse("50 kr", "TRY"), None);
    }

    #[test]
    fn other_text_is_not_an_amount() {
        for text in [
            "50", "$", "$0", "$50-60", "50 try", "50 all", "$50k", "$50 now", "about $50", "-$50",
            "$1.2.3", "50 USD 60", "$50 €x", "$9999999999999999999",
        ] {
            assert_eq!(parse(text, "TRY"), None, "{text}");
        }
    }

    #[test]
    fn converts_through_the_euro() {
        let rates = ExchangeRates::parse(DESCRIPTION).expect("rates");
        assert_eq!(rates.date, CalendarDate { year: 2026, month: 12, day: 22 });
        let amount = |value, code| MoneyAmount { value, currency: currency(code) };
        assert_eq!(rates.convert(amount(50.0, "USD"), currency("TRY")), Some(amount(2000.0, "TRY")));
        assert_eq!(rates.convert(amount(10.0, "EUR"), currency("USD")), Some(amount(12.5, "USD")));
        assert_eq!(rates.convert(amount(1.0, "GBP"), currency("USD")), None);
    }

    #[test]
    fn unreadable_rates_are_refused() {
        for description in ["", "<html>Not found</html>", "<Cube time='2026-12-22'>", "time='x'"] {
            assert_eq!(ExchangeRates::parse(description), None, "{description}");
        }
    }

    #[test]
    fn results_are_written_the_way_the_user_is_used_to() {
        let write = |value, code, decimal| {
            let separators = NumberSeparators::with_decimal(decimal);
            let amount = MoneyAmount { value, currency: currency(code) };
            amount.write(&NumberNotation::new(separators), separators)
        };
        assert_eq!(write(2573.114, "TRY", ','), "2.573,11 ₺");
        assert_eq!(write(2573.1, "USD", '.'), "$2,573.10");
        assert_eq!(write(8000.4, "JPY", '.'), "¥8,000");
        assert_eq!(write(12.0, "CHF", '.'), "12.00 CHF");
    }
}
