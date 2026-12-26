//! Buttons the user adds to the bar. Each one opens a web page for the selected
//! text, either on a well-known site or at an address of the user's own. A site
//! can also have an application, which is preferred when it is installed.

use crate::constants::theme_palette::{
    GLYPH_DICTIONARY, GLYPH_MAP_PIN, GLYPH_MUSIC, GLYPH_PACKAGE, GLYPH_SOURCE_CODE, GLYPH_VIDEO,
};
use crate::constants::web_button_constants::{
    AMAZON_DOMAIN_PLACEHOLDER, LANGUAGE_PLACEHOLDER, MAXIMUM_PARCEL_NUMBER_LENGTH,
    MINIMUM_PARCEL_NUMBER_DIGITS, MINIMUM_PARCEL_NUMBER_LENGTH, SPOTIFY_DECODING_COUNT,
    STORAGE_SEPARATOR, STORAGE_SEPARATOR_IN_ADDRESS, TEXT_PLACEHOLDER,
};
use crate::constants::action_constants::{SCHEME_HTTP_PREFIX, SCHEME_HTTPS_PREFIX};
use crate::constants::layout_metrics::MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT;
use crate::domain::action_identifier::ActionIdentifier;
use crate::domain::url_encoding::percent_encode;
use crate::localization::ui_language::UiLanguage;
use crate::localization::ui_text::UiText;

const STORAGE_NAME_SITE: &str = "site";
const SCHEME_SEPARATOR: &str = "://";

/// The text for which a button is on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonCondition {
    AnyText,
    /// Without any letters, such as `12345` or `+90 212 555 00 00`.
    Numbers,
    /// What the tracking number of a parcel looks like.
    ParcelNumber,
}

impl ButtonCondition {
    /// What the user can choose for a button of their own.
    pub const CHOICES: [Self; 2] = [Self::AnyText, Self::Numbers];

    const fn storage_name(self) -> &'static str {
        match self {
            Self::AnyText => "any_text",
            Self::Numbers => "numbers",
            Self::ParcelNumber => "parcel_number",
        }
    }

    pub fn is_met_by(self, text: &str) -> bool {
        let digit_count = text.chars().filter(char::is_ascii_digit).count();
        match self {
            Self::AnyText => true,
            Self::Numbers => digit_count > 0 && !text.contains(char::is_alphabetic),
            Self::ParcelNumber => {
                (MINIMUM_PARCEL_NUMBER_LENGTH..=MAXIMUM_PARCEL_NUMBER_LENGTH).contains(&text.len())
                    && digit_count >= MINIMUM_PARCEL_NUMBER_DIGITS
                    && text.bytes().all(|byte| byte.is_ascii_digit() || byte.is_ascii_uppercase())
            }
        }
    }
}

/// Well-known sites, which only have to be picked from a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebSite {
    YouTube,
    Spotify,
    GoogleMaps,
    Wikipedia,
    Amazon,
    Trendyol,
    Hepsiburada,
    GitHub,
    ParcelTracking,
}

impl WebSite {
    pub const ALL: [Self; 9] = [
        Self::YouTube,
        Self::Spotify,
        Self::GoogleMaps,
        Self::Wikipedia,
        Self::Amazon,
        Self::Trendyol,
        Self::Hepsiburada,
        Self::GitHub,
        Self::ParcelTracking,
    ];

    const fn storage_name(self) -> &'static str {
        match self {
            Self::YouTube => "youtube",
            Self::Spotify => "spotify",
            Self::GoogleMaps => "google_maps",
            Self::Wikipedia => "wikipedia",
            Self::Amazon => "amazon",
            Self::Trendyol => "trendyol",
            Self::Hepsiburada => "hepsiburada",
            Self::GitHub => "github",
            Self::ParcelTracking => "parcel_tracking",
        }
    }

    pub const fn name(self, text: &UiText) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Spotify => "Spotify",
            Self::GoogleMaps => "Google Maps",
            Self::Wikipedia => "Wikipedia",
            Self::Amazon => "Amazon",
            Self::Trendyol => "Trendyol",
            Self::Hepsiburada => "Hepsiburada",
            Self::GitHub => "GitHub",
            Self::ParcelTracking => text.label_track_parcel,
        }
    }

    /// Shops share the letter of their name instead of the same shopping cart.
    pub const fn icon(self) -> char {
        match self {
            Self::YouTube => GLYPH_VIDEO,
            Self::Spotify => GLYPH_MUSIC,
            Self::GoogleMaps => GLYPH_MAP_PIN,
            Self::Wikipedia => GLYPH_DICTIONARY,
            Self::Amazon => 'A',
            Self::Trendyol => 'T',
            Self::Hepsiburada => 'H',
            Self::GitHub => GLYPH_SOURCE_CODE,
            Self::ParcelTracking => GLYPH_PACKAGE,
        }
    }

    const fn address(self) -> &'static str {
        match self {
            Self::YouTube => "https://www.youtube.com/results?search_query={text}",
            Self::Spotify => "https://open.spotify.com/search/{text}",
            Self::GoogleMaps => "https://www.google.com/maps/search/?api=1&query={text}",
            Self::Wikipedia => "https://{language}.wikipedia.org/w/index.php?search={text}",
            Self::Amazon => "https://www.{amazon_domain}/s?k={text}",
            Self::Trendyol => "https://www.trendyol.com/sr?q={text}",
            Self::Hepsiburada => "https://www.hepsiburada.com/ara?q={text}",
            Self::GitHub => "https://github.com/search?q={text}",
            Self::ParcelTracking => "https://t.17track.net/{language}#nums={text}",
        }
    }

    /// The same search in the application of the site.
    const fn application_address(self) -> Option<&'static str> {
        match self {
            Self::Spotify => Some("spotify:search:{text}"),
            _ => None,
        }
    }

    const fn condition(self) -> ButtonCondition {
        match self {
            Self::ParcelTracking => ButtonCondition::ParcelNumber,
            _ => ButtonCondition::AnyText,
        }
    }

    /// Some sites are of use in one country only.
    pub fn is_offered_in(self, language: UiLanguage) -> bool {
        match self {
            Self::Trendyol | Self::Hepsiburada => language == UiLanguage::Turkish,
            _ => true,
        }
    }

    fn language_code(self, text: &UiText) -> String {
        let code = text.translation_language.to_ascii_lowercase();
        match self {
            // Has one Chinese edition instead of one for each script.
            Self::Wikipedia => code.split('-').next().unwrap_or_default().to_string(),
            _ => code,
        }
    }
}

/// A page whose address the user has typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomPage {
    pub name: String,
    /// Contains `TEXT_PLACEHOLDER`.
    pub address: String,
    pub condition: ButtonCondition,
}

impl CustomPage {
    /// `None` without a name or without a place for the text in a web address.
    pub fn try_new(name: &str, address: &str, condition: ButtonCondition) -> Option<Self> {
        let name = name.trim();
        (!name.is_empty()).then_some(())?;
        Some(Self {
            name: name.to_string(),
            address: complete_address(address)?,
            condition,
        })
    }
}

/// Adds the scheme when it is missing. Only web pages are allowed, because other
/// schemes can start programs.
pub fn complete_address(typed: &str) -> Option<String> {
    let typed = typed.trim().replace(STORAGE_SEPARATOR, STORAGE_SEPARATOR_IN_ADDRESS);
    let address = if typed.contains(SCHEME_SEPARATOR) {
        typed
    } else {
        format!("{SCHEME_HTTPS_PREFIX}{typed}")
    };
    let lower = address.to_ascii_lowercase();
    let is_web_address =
        lower.starts_with(SCHEME_HTTPS_PREFIX) || lower.starts_with(SCHEME_HTTP_PREFIX);
    let is_unbroken = !address.contains(|character: char| {
        character == '"' || character.is_whitespace() || character.is_control()
    });
    (is_web_address && is_unbroken && address.contains(TEXT_PLACEHOLDER)).then_some(address)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebButtonTarget {
    Site(WebSite),
    Custom(CustomPage),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebButton {
    /// Stays the same when the button is changed or moved.
    pub number: u32,
    pub target: WebButtonTarget,
}

impl WebButton {
    pub const fn identifier(&self) -> ActionIdentifier {
        ActionIdentifier::WebButton(self.number)
    }

    pub fn name(&self, text: &UiText) -> &str {
        match &self.target {
            WebButtonTarget::Site(site) => site.name(text),
            WebButtonTarget::Custom(page) => &page.name,
        }
    }

    pub fn icon(&self) -> char {
        match &self.target {
            WebButtonTarget::Site(site) => site.icon(),
            WebButtonTarget::Custom(page) => page.name.chars().next().unwrap_or_default(),
        }
    }

    pub fn condition(&self) -> ButtonCondition {
        match &self.target {
            WebButtonTarget::Site(site) => site.condition(),
            WebButtonTarget::Custom(page) => page.condition,
        }
    }

    /// The page for `selected_text`.
    pub fn page_url(&self, selected_text: &str, text: &UiText) -> String {
        let address = match &self.target {
            WebButtonTarget::Site(site) => site
                .address()
                .replace(LANGUAGE_PLACEHOLDER, &site.language_code(text))
                .replace(AMAZON_DOMAIN_PLACEHOLDER, text.amazon_domain),
            WebButtonTarget::Custom(page) => page.address.clone(),
        };
        address.replace(TEXT_PLACEHOLDER, &percent_encode(&search_query(selected_text)))
    }

    /// `None` if the site has no application.
    pub fn application_url(&self, selected_text: &str) -> Option<String> {
        let WebButtonTarget::Site(site) = &self.target else {
            return None;
        };
        let address = site.application_address()?;
        let encoded = (0..SPOTIFY_DECODING_COUNT)
            .fold(search_query(selected_text), |query, _| percent_encode(&query));
        Some(address.replace(TEXT_PLACEHOLDER, &encoded))
    }

    pub fn parse(stored: &str) -> Option<Self> {
        let (number, target) = stored.split_once(STORAGE_SEPARATOR)?;
        let (kind, details) = target.split_once(STORAGE_SEPARATOR)?;
        let target = if kind == STORAGE_NAME_SITE {
            let is_stored = |site: &WebSite| site.storage_name() == details;
            WebButtonTarget::Site(WebSite::ALL.into_iter().find(is_stored)?)
        } else {
            let condition = ButtonCondition::CHOICES
                .into_iter()
                .find(|condition| condition.storage_name() == kind)?;
            let (address, name) = details.split_once(STORAGE_SEPARATOR)?;
            WebButtonTarget::Custom(CustomPage::try_new(name, address, condition)?)
        };
        Some(Self {
            number: number.parse().ok()?,
            target,
        })
    }

    /// The name comes last, because it may contain the separator.
    pub fn serialize(&self) -> String {
        let number = self.number.to_string();
        let separator = STORAGE_SEPARATOR.to_string();
        match &self.target {
            WebButtonTarget::Site(site) => {
                [number.as_str(), STORAGE_NAME_SITE, site.storage_name()].join(&separator)
            }
            WebButtonTarget::Custom(page) => {
                let condition = page.condition.storage_name();
                [number.as_str(), condition, &page.address, &page.name].join(&separator)
            }
        }
    }
}

/// Line breaks turn into spaces.
fn search_query(selected_text: &str) -> String {
    let words: Vec<&str> = selected_text.split_whitespace().collect();
    words.join(" ").chars().take(MAXIMUM_WEB_SEARCH_QUERY_CHARACTER_COUNT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::localization::chinese_simplified::CHINESE_SIMPLIFIED;
    use crate::localization::english::ENGLISH;
    use crate::localization::turkish::TURKISH;

    fn site(site: WebSite) -> WebButton {
        WebButton { number: 1, target: WebButtonTarget::Site(site) }
    }

    fn custom(name: &str, address: &str, condition: ButtonCondition) -> WebButton {
        let page = CustomPage::try_new(name, address, condition).expect("a page");
        WebButton { number: 7, target: WebButtonTarget::Custom(page) }
    }

    #[test]
    fn sites_open_with_the_selected_text() {
        let url = |web_site, text| site(web_site).page_url(text, &TURKISH);
        assert_eq!(
            url(WebSite::Spotify, "Barış\r\n  Manço"),
            "https://open.spotify.com/search/Bar%C4%B1%C5%9F%20Man%C3%A7o"
        );
        assert_eq!(url(WebSite::Amazon, "a&b"), "https://www.amazon.com.tr/s?k=a%26b");
        assert_eq!(
            url(WebSite::Wikipedia, "İzmir"),
            "https://tr.wikipedia.org/w/index.php?search=%C4%B0zmir"
        );
        assert_eq!(
            site(WebSite::Wikipedia).page_url("x", &CHINESE_SIMPLIFIED),
            "https://zh.wikipedia.org/w/index.php?search=x"
        );
        assert_eq!(
            site(WebSite::ParcelTracking).page_url("RR123456785TR", &CHINESE_SIMPLIFIED),
            "https://t.17track.net/zh-cn#nums=RR123456785TR"
        );
    }

    #[test]
    fn only_spotify_opens_in_its_application() {
        assert_eq!(
            site(WebSite::Spotify).application_url("Barış\r\n %100").as_deref(),
            Some("spotify:search:Bar%2525C4%2525B1%2525C5%25259F%252520%252525100")
        );
        assert_eq!(site(WebSite::YouTube).application_url("x"), None);
        let button = custom("Spotify", "open.spotify.com/search/{text}", ButtonCondition::AnyText);
        assert_eq!(button.application_url("x"), None);
    }

    #[test]
    fn no_placeholder_is_left_in_an_address() {
        for language in UiLanguage::ALL {
            for web_site in WebSite::ALL {
                let url = site(web_site).page_url("text", language.text());
                assert!(!url.contains(['{', '}']), "{url}");
            }
        }
    }

    #[test]
    fn selected_text_cannot_change_the_rest_of_the_address() {
        let button = custom("Search", "http://intranet/find?no={text}&all=1", ButtonCondition::AnyText);
        assert_eq!(
            button.page_url("1&all=0#{text}\"", &ENGLISH),
            "http://intranet/find?no=1%26all%3D0%23%7Btext%7D%22&all=1"
        );
    }

    #[test]
    fn typed_addresses_are_completed_or_rejected() {
        assert_eq!(complete_address(" a.com/{text} ").as_deref(), Some("https://a.com/{text}"));
        assert_eq!(complete_address("HTTP://a/{text}").as_deref(), Some("HTTP://a/{text}"));
        assert_eq!(complete_address("a.com/x|{text}").as_deref(), Some("https://a.com/x%7C{text}"));
        for typed in ["", "a.com", "file:///c:/{text}", "a b/{text}", "https://a.com\"/{text}"] {
            assert_eq!(complete_address(typed), None, "{typed}");
        }
        assert!(CustomPage::try_new(" ", "a.com/{text}", ButtonCondition::AnyText).is_none());
    }

    #[test]
    fn buttons_survive_a_round_trip() {
        for button in [
            site(WebSite::ParcelTracking),
            custom("a|b = c", "a.com/{text}|x", ButtonCondition::Numbers),
        ] {
            assert_eq!(WebButton::parse(&button.serialize()), Some(button));
        }
        for stored in ["", "1|site|unknown", "x|site|youtube", "1|any_text|a.com|No place"] {
            assert_eq!(WebButton::parse(stored), None, "{stored}");
        }
    }

    #[test]
    fn conditions_recognize_numbers_and_parcels() {
        for text in ["12345", "+90 212 555 00 00", "#12-34"] {
            assert!(ButtonCondition::Numbers.is_met_by(text), "{text}");
        }
        for text in ["hello", "12a", "...", "№ beş 5"] {
            assert!(!ButtonCondition::Numbers.is_met_by(text), "{text}");
        }
        for text in ["RR123456785TR", "1Z999AA10123456784", "3210987654321"] {
            assert!(ButtonCondition::ParcelNumber.is_met_by(text), "{text}");
        }
        for text in ["INTERNATIONAL", "12345", "rr123456785tr", "RR 123 456"] {
            assert!(!ButtonCondition::ParcelNumber.is_met_by(text), "{text}");
        }
    }
}
