//! What dates and times contain besides numbers and names.

/// `Wednesday, September 15th, 2027` and its translations are shorter.
pub const MAXIMUM_DATE_LENGTH: usize = 64;
/// Older dates often belong to another calendar.
pub const MINIMUM_YEAR: i64 = 1800;
pub const MAXIMUM_YEAR: i64 = 2200;

/// English and French ordinals, prepositions, and words for year, month, and
/// day, all in lower case.
pub const IGNORED_DATE_WORDS: &[&str] = &[
    "st", "nd", "rd", "th", "er", "of", "de", "del", "do", "г", "года", "р", "року", "r", "roku",
    "年", "月", "日", "년", "월", "일",
];

pub const MAXIMUM_TIME_LENGTH: usize = 32;
pub const MINUTES_PER_HOUR: i64 = 60;
pub const HOURS_PER_DAY: i64 = 24;
pub const MINUTES_PER_DAY: i64 = HOURS_PER_DAY * MINUTES_PER_HOUR;
pub const MONTHS_PER_YEAR: i64 = 12;

/// Without `BST`, `CST`, and `IST`, which stand for several time zones.
pub const FIXED_TIME_ZONES: &[(&str, i64)] = &[
    ("UTC", 0),
    ("GMT", 0),
    ("EST", -5 * MINUTES_PER_HOUR),
    ("EDT", -4 * MINUTES_PER_HOUR),
    ("CDT", -5 * MINUTES_PER_HOUR),
    ("MST", -7 * MINUTES_PER_HOUR),
    ("MDT", -6 * MINUTES_PER_HOUR),
    ("PST", -8 * MINUTES_PER_HOUR),
    ("PDT", -7 * MINUTES_PER_HOUR),
    ("CET", MINUTES_PER_HOUR),
    ("CEST", 2 * MINUTES_PER_HOUR),
    ("EET", 2 * MINUTES_PER_HOUR),
    ("EEST", 3 * MINUTES_PER_HOUR),
    ("MSK", 3 * MINUTES_PER_HOUR),
    ("TRT", 3 * MINUTES_PER_HOUR),
    ("JST", 9 * MINUTES_PER_HOUR),
    ("KST", 9 * MINUTES_PER_HOUR),
    ("AEST", 10 * MINUTES_PER_HOUR),
    ("AEDT", 11 * MINUTES_PER_HOUR),
];
/// American abbreviations that mean summer or winter time, whichever applies.
pub const SEASONAL_TIME_ZONES: &[(&str, &str)] = &[
    ("ET", "America/New_York"),
    ("CT", "America/Chicago"),
    ("MT", "America/Denver"),
    ("PT", "America/Los_Angeles"),
];
/// Can be followed by a difference, as in `UTC+3`.
pub const ZONES_WITH_DIFFERENCE: &[&str] = &["UTC", "GMT"];
pub const MAXIMUM_ZONE_DIFFERENCE_HOURS: i64 = 14;
