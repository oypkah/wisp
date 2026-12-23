//! Recognizes a place on the map, as decimal degrees such as `41.0082, 28.9784`
//! or in degrees, minutes, and seconds such as `41°00'29.5"N 28°58'42.2"E`.

use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

/// About ten meters. Fewer digits are more likely to be two ordinary numbers.
const MINIMUM_FRACTION_DIGITS: usize = 4;
const MAXIMUM_LATITUDE: f64 = 90.0;
const MAXIMUM_LONGITUDE: f64 = 180.0;
const PARTS_PER_UNIT: f64 = 60.0;

const DEGREE_MARKS: &[char] = &['°', 'º'];
const MINUTE_MARKS: &[char] = &['\'', '′', '’'];
const SECOND_MARKS: &[char] = &['"', '″', '”'];
const SEPARATORS: &[char] = &[',', ';'];
/// Positive and negative directions, each in English and Turkish.
const LATITUDE_DIRECTIONS: ([char; 2], [char; 2]) = (['N', 'K'], ['S', 'G']);
const LONGITUDE_DIRECTIONS: ([char; 2], [char; 2]) = (['E', 'D'], ['W', 'B']);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coordinates {
    latitude: f64,
    longitude: f64,
}

/// The way maps expect them in an address.
impl fmt::Display for Coordinates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:.6},{:.6}", self.latitude, self.longitude)
    }
}

impl Coordinates {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text
            .strip_prefix('(')
            .and_then(|inner| inner.strip_suffix(')'))
            .unwrap_or(text);
        let mut characters = text.chars().peekable();
        let latitude = parse_angle(&mut characters, LATITUDE_DIRECTIONS)?;
        let is_separated = take_any(&mut characters, SEPARATORS).is_some();
        let longitude = parse_angle(&mut characters, LONGITUDE_DIRECTIONS)?;
        skip_whitespace(&mut characters);

        let is_marked = latitude.is_marked && longitude.is_marked;
        // Statistics often list two numbers between zero and one.
        let is_decimal_pair = is_separated
            && latitude.has_long_fraction
            && longitude.has_long_fraction
            && (latitude.degrees.abs() >= 1.0 || longitude.degrees.abs() >= 1.0);
        let is_on_earth = latitude.degrees.abs() <= MAXIMUM_LATITUDE
            && longitude.degrees.abs() <= MAXIMUM_LONGITUDE;
        (characters.peek().is_none() && (is_marked || is_decimal_pair) && is_on_earth).then_some(
            Self {
                latitude: latitude.degrees,
                longitude: longitude.degrees,
            },
        )
    }
}

struct Angle {
    degrees: f64,
    has_long_fraction: bool,
    /// Has a degree sign, and minutes or a direction. A degree sign alone could
    /// belong to a temperature.
    is_marked: bool,
}

fn parse_angle(
    characters: &mut Peekable<Chars<'_>>,
    (positive_directions, negative_directions): ([char; 2], [char; 2]),
) -> Option<Angle> {
    let take_direction = |characters: &mut Peekable<Chars<'_>>| {
        if take_any(characters, &positive_directions).is_some() {
            Some(1.0)
        } else {
            take_any(characters, &negative_directions).map(|_| -1.0)
        }
    };
    let leading_direction = take_direction(characters);
    let sign = take_any(characters, &['-', '−', '+']);
    let (mut degrees, fraction_digits) = parse_number(characters)?;
    let has_degree_mark = take_any(characters, DEGREE_MARKS).is_some();

    let mut has_minutes = false;
    if has_degree_mark && next_is_digit(characters) {
        degrees += parse_part(characters, MINUTE_MARKS)? / PARTS_PER_UNIT;
        has_minutes = true;
        if next_is_digit(characters) {
            degrees += parse_part(characters, SECOND_MARKS)? / PARTS_PER_UNIT.powi(2);
        }
    }

    let direction = match leading_direction {
        Some(direction) => Some(direction),
        None => take_direction(characters),
    };
    if direction.is_some() && sign.is_some() {
        return None;
    }
    let is_negative = matches!(sign, Some('-' | '−'));
    Some(Angle {
        degrees: degrees * direction.unwrap_or(if is_negative { -1.0 } else { 1.0 }),
        has_long_fraction: fraction_digits >= MINIMUM_FRACTION_DIGITS,
        is_marked: has_degree_mark && (has_minutes || direction.is_some()),
    })
}

/// Minutes or seconds, which end with their mark.
fn parse_part(characters: &mut Peekable<Chars<'_>>, marks: &[char]) -> Option<f64> {
    let (value, _) = parse_number(characters)?;
    take_any(characters, marks)?;
    (value < PARTS_PER_UNIT).then_some(value)
}

/// The number and how many digits follow its decimal point.
fn parse_number(characters: &mut Peekable<Chars<'_>>) -> Option<(f64, usize)> {
    skip_whitespace(characters);
    let mut literal = String::new();
    while let Some(character) =
        characters.next_if(|character| character.is_ascii_digit() || *character == '.')
    {
        literal.push(character);
    }
    let fraction_digits = literal.split_once('.').map_or(0, |(_, fraction)| fraction.len());
    Some((literal.parse().ok()?, fraction_digits))
}

fn next_is_digit(characters: &mut Peekable<Chars<'_>>) -> bool {
    skip_whitespace(characters);
    characters.peek().is_some_and(char::is_ascii_digit)
}

fn take_any(characters: &mut Peekable<Chars<'_>>, wanted: &[char]) -> Option<char> {
    skip_whitespace(characters);
    characters.next_if(|character| wanted.contains(character))
}

fn skip_whitespace(characters: &mut Peekable<Chars<'_>>) {
    while characters.next_if(|character| character.is_whitespace()).is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_common_notation_is_understood() {
        for text in [
            "41.0082, 28.9784",
            "(41.0082,28.9784)",
            "41.0082° N, 28.9784° E",
            "N 41.0082° E 28.9784°",
            "41°0'29.52\"N 28°58'42.24\"E",
            "41° 0′ 29.52″ K, 28° 58′ 42.24″ D",
        ] {
            let coordinates = Coordinates::parse(text).map(|place| place.to_string());
            assert_eq!(coordinates.as_deref(), Some("41.008200,28.978400"), "{text}");
        }
    }

    #[test]
    fn the_southern_and_western_halves_are_negative() {
        for text in ["-33.8568, -70.2153", "33.8568° S 70.2153° W", "33.8568° G 70.2153° B"] {
            let coordinates = Coordinates::parse(text).map(|place| place.to_string());
            assert_eq!(coordinates.as_deref(), Some("-33.856800,-70.215300"), "{text}");
        }
    }

    #[test]
    fn other_numbers_are_not_a_place() {
        for text in [
            "",
            "41.0082",
            "1.5, 2.5",
            "1.250,75",
            "0.1234, 0.5678",
            "12.3456 78.9012",
            "91.0082, 28.9784",
            "41.0082, 181.9784",
            "41.0082, 28.9784, 3.0000",
            "20° 30°",
            "20°C, 30°C",
            "41°75'00\"N 28°58'42\"E",
            "-41.0082° N, 28.9784° E",
            "192.168.1.1, 10.0.0.1",
        ] {
            assert_eq!(Coordinates::parse(text), None, "{text}");
        }
    }
}
