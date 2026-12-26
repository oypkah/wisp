//! Placeholders and limits of the buttons that open a web page.

/// Stands for the selected text. Translations show their own word for it.
pub const TEXT_PLACEHOLDER: &str = "{text}";
pub const LANGUAGE_PLACEHOLDER: &str = "{language}";
pub const AMAZON_DOMAIN_PLACEHOLDER: &str = "{amazon_domain}";

/// How often the application of Spotify decodes the text in an address. Encoded
/// only once, spaces become plus signs; encoded twice, `%100` is damaged.
pub const SPOTIFY_DECODING_COUNT: usize = 3;

/// Between the parts of a button in the settings file.
pub const STORAGE_SEPARATOR: char = '|';
pub const STORAGE_SEPARATOR_IN_ADDRESS: &str = "%7C";

/// Shorter numbers are more likely to be something else.
pub const MINIMUM_PARCEL_NUMBER_LENGTH: usize = 10;
pub const MAXIMUM_PARCEL_NUMBER_LENGTH: usize = 34;
pub const MINIMUM_PARCEL_NUMBER_DIGITS: usize = 6;

pub const MAXIMUM_BUTTON_NAME_LENGTH: usize = 30;
pub const MAXIMUM_BUTTON_ADDRESS_LENGTH: usize = 1_000;
/// Shown in the empty address field.
pub const EXAMPLE_ADDRESS: &str = "https://www.example.com/search?q={text}";
