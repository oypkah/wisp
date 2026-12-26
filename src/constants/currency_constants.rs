//! Where exchange rates come from and how amounts of money are written.

use std::time::Duration;

/// Published by the European Central Bank on every working day, for one euro.
pub const EXCHANGE_RATES_URL: &str =
    "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
pub const EXCHANGE_RATES_FILE_NAME: &str = "exchange_rates.xml";
pub const MAXIMUM_EXCHANGE_RATES_LENGTH: usize = 64 * 1024;
/// After a failed download, before another selection tries again.
pub const EXCHANGE_RATES_RETRY_DELAY: Duration = Duration::from_secs(60);

/// Older rates that cannot be renewed are shown with their date.
pub const MAXIMUM_UNDATED_RATE_AGE_DAYS: i64 = 3;
/// Even older ones are not used at all.
pub const MAXIMUM_RATE_AGE_DAYS: i64 = 31;

/// Larger amounts are no real money, and their result would not fit into the bar.
pub const MAXIMUM_AMOUNT: f64 = 1e12;

pub const APPROXIMATE_RESULT_PREFIX: &str = "≈ ";
pub const PENDING_RESULT_LABEL: &str = "≈ …";
/// Multiplied by the amount, this is about as long as the result will be.
pub const PENDING_RESULT_FACTOR: f64 = 50.0;
/// Between a result and the date of its exchange rate.
pub const RATE_DATE_SEPARATOR: &str = " · ";

/// The currencies with a rate, and the symbol and decimals used for results.
pub const CURRENCIES: &[(&str, Option<&str>, usize)] = &[
    ("EUR", Some("€"), 2),
    ("USD", Some("$"), 2),
    ("GBP", Some("£"), 2),
    ("TRY", Some("₺"), 2),
    ("AUD", None, 2),
    ("BRL", Some("R$"), 2),
    ("CAD", None, 2),
    ("CHF", None, 2),
    ("CNY", None, 2),
    ("CZK", Some("Kč"), 2),
    ("DKK", None, 2),
    ("HKD", None, 2),
    ("HUF", Some("Ft"), 0),
    ("IDR", None, 0),
    ("ILS", Some("₪"), 2),
    ("INR", Some("₹"), 2),
    ("ISK", None, 0),
    ("JPY", Some("¥"), 0),
    ("KRW", Some("₩"), 0),
    ("MXN", None, 2),
    ("MYR", None, 2),
    ("NOK", None, 2),
    ("NZD", None, 2),
    ("PHP", Some("₱"), 2),
    ("PLN", Some("zł"), 2),
    ("RON", None, 2),
    ("SEK", None, 2),
    ("SGD", None, 2),
    ("THB", Some("฿"), 2),
    ("ZAR", None, 2),
];

/// Other ways to write a currency, which mean the same everywhere.
pub const OTHER_CURRENCY_MARKS: &[(&str, &str)] =
    &[("US$", "USD"), ("TL", "TRY"), ("usd", "USD"), ("eur", "EUR")];
/// Where one of these is the user's own currency, the symbol means that one.
pub const SHARED_CURRENCY_SYMBOLS: &[(&str, &[&str])] = &[
    ("$", &["AUD", "CAD", "HKD", "MXN", "NZD", "SGD"]),
    ("¥", &["CNY"]),
    ("kr", &["DKK", "ISK", "NOK", "SEK"]),
];
