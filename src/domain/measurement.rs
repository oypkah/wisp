//! Converts measurements between the metric and the American system.

use crate::domain::written_number::{NumberNotation, NumberSeparators};

const FREEZING_POINT_FAHRENHEIT: f64 = 32.0;
const FAHRENHEIT_PER_CELSIUS: f64 = 1.8;
const ABSOLUTE_ZERO_CELSIUS: f64 = -273.15;
const CENTIMETERS_PER_INCH: f64 = 2.54;
const INCHES_PER_FOOT: f64 = 12.0;
const TEMPERATURE_DECIMALS: usize = 1;
const MEASUREMENT_DECIMALS: usize = 2;
/// Smaller results keep more decimals.
const SMALL_VALUE: f64 = 0.1;
const SMALL_VALUE_DECIMALS: usize = 4;

const FOOT_MARKS: &[&str] = &["'", "′", "’"];
const FOOT_ABBREVIATION: &str = "ft";
/// Can be missing after a foot mark, but not after `ft`, as in `800 ft2`.
const INCH_MARKS: &[&str] = &["\"", "″", "”", "''", "in", ""];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeasurementSystem {
    #[default]
    Metric,
    American,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Millimeter,
    Centimeter,
    Meter,
    Kilometer,
    Inch,
    Foot,
    Yard,
    Mile,
    Gram,
    Kilogram,
    Ounce,
    Pound,
    Milliliter,
    Liter,
    FluidOunce,
    Gallon,
    KilometerPerHour,
    MilePerHour,
    SquareMeter,
    Hectare,
    SquareFoot,
    Acre,
    Celsius,
    Fahrenheit,
}

impl Unit {
    const ALL: [Self; 24] = [
        Self::Millimeter,
        Self::Centimeter,
        Self::Meter,
        Self::Kilometer,
        Self::Inch,
        Self::Foot,
        Self::Yard,
        Self::Mile,
        Self::Gram,
        Self::Kilogram,
        Self::Ounce,
        Self::Pound,
        Self::Milliliter,
        Self::Liter,
        Self::FluidOunce,
        Self::Gallon,
        Self::KilometerPerHour,
        Self::MilePerHour,
        Self::SquareMeter,
        Self::Hectare,
        Self::SquareFoot,
        Self::Acre,
        Self::Celsius,
        Self::Fahrenheit,
    ];

    /// The first one is written in results. Capital letters matter, because `5G`
    /// is not a weight and `5M` is not a length.
    const fn symbols(self) -> &'static [&'static str] {
        match self {
            Self::Millimeter => &["mm"],
            Self::Centimeter => &["cm"],
            Self::Meter => &["m"],
            Self::Kilometer => &["km"],
            Self::Inch => &["in", "\"", "″", "”"],
            Self::Foot => &["ft"],
            Self::Yard => &["yd"],
            Self::Mile => &["mi"],
            Self::Gram => &["g"],
            Self::Kilogram => &["kg"],
            Self::Ounce => &["oz"],
            Self::Pound => &["lb", "lbs"],
            Self::Milliliter => &["ml", "mL"],
            Self::Liter => &["L", "l"],
            Self::FluidOunce => &["fl oz"],
            Self::Gallon => &["gal"],
            Self::KilometerPerHour => &["km/h", "kmh", "kph", "km/sa"],
            Self::MilePerHour => &["mph"],
            Self::SquareMeter => &["m²", "m2"],
            Self::Hectare => &["ha"],
            Self::SquareFoot => &["ft²", "ft2", "sq ft", "sqft"],
            Self::Acre => &["ac"],
            Self::Celsius => &["°C", "º C", "° C", "℃"],
            Self::Fahrenheit => &["°F", "º F", "° F", "℉"],
        }
    }

    /// The unit of the other system, and how many of them make up this one.
    /// Temperatures are calculated separately.
    const fn counterpart(self) -> (Self, f64) {
        match self {
            Self::Millimeter => (Self::Inch, 1.0 / 25.4),
            Self::Centimeter => (Self::Inch, 1.0 / CENTIMETERS_PER_INCH),
            Self::Meter => (Self::Foot, 1.0 / 0.3048),
            Self::Kilometer => (Self::Mile, 1.0 / 1.609_344),
            Self::Inch => (Self::Centimeter, CENTIMETERS_PER_INCH),
            Self::Foot => (Self::Meter, 0.3048),
            Self::Yard => (Self::Meter, 0.9144),
            Self::Mile => (Self::Kilometer, 1.609_344),
            Self::Gram => (Self::Ounce, 1.0 / 28.349_523_125),
            Self::Kilogram => (Self::Pound, 1.0 / 0.453_592_37),
            Self::Ounce => (Self::Gram, 28.349_523_125),
            Self::Pound => (Self::Kilogram, 0.453_592_37),
            Self::Milliliter => (Self::FluidOunce, 1.0 / 29.573_529_562_5),
            Self::Liter => (Self::Gallon, 1.0 / 3.785_411_784),
            Self::FluidOunce => (Self::Milliliter, 29.573_529_562_5),
            Self::Gallon => (Self::Liter, 3.785_411_784),
            Self::KilometerPerHour => (Self::MilePerHour, 1.0 / 1.609_344),
            Self::MilePerHour => (Self::KilometerPerHour, 1.609_344),
            Self::SquareMeter => (Self::SquareFoot, 1.0 / 0.092_903_04),
            Self::Hectare => (Self::Acre, 1.0 / 0.404_685_642_24),
            Self::SquareFoot => (Self::SquareMeter, 0.092_903_04),
            Self::Acre => (Self::Hectare, 0.404_685_642_24),
            Self::Celsius => (Self::Fahrenheit, FAHRENHEIT_PER_CELSIUS),
            Self::Fahrenheit => (Self::Celsius, 1.0 / FAHRENHEIT_PER_CELSIUS),
        }
    }

    const fn system(self) -> MeasurementSystem {
        match self {
            Self::Millimeter
            | Self::Centimeter
            | Self::Meter
            | Self::Kilometer
            | Self::Gram
            | Self::Kilogram
            | Self::Milliliter
            | Self::Liter
            | Self::KilometerPerHour
            | Self::SquareMeter
            | Self::Hectare
            | Self::Celsius => MeasurementSystem::Metric,
            _ => MeasurementSystem::American,
        }
    }

    const fn is_temperature(self) -> bool {
        matches!(self, Self::Celsius | Self::Fahrenheit)
    }

    /// `names` are lower-case words such as `miles`.
    fn find(name: &str, names: &[&[(&str, Self)]]) -> Option<Self> {
        let by_symbol = Self::ALL.into_iter().find(|unit| unit.symbols().contains(&name));
        by_symbol.or_else(|| {
            let lower = name.to_lowercase();
            let mut known_names = names.iter().copied().flatten();
            known_names.find(|(known, _)| *known == lower).map(|&(_, unit)| unit)
        })
    }
}

/// Converts `5 mi` to `8.05 km`, but only into the system the user is used to.
pub fn convert_measurement(
    text: &str,
    separators: NumberSeparators,
    familiar_system: MeasurementSystem,
    names: &[&[(&str, Unit)]],
) -> Option<String> {
    let mut notation = NumberNotation::new(separators);
    let (value, unit) = parse_feet_and_inches(text, &mut notation)
        .or_else(|| parse_measurement(text, &mut notation, names))?;
    if unit.system() == familiar_system {
        return None;
    }

    let (target, factor) = unit.counterpart();
    let converted = match unit {
        Unit::Celsius if value < ABSOLUTE_ZERO_CELSIUS => return None,
        Unit::Celsius => value * factor + FREEZING_POINT_FAHRENHEIT,
        Unit::Fahrenheit => (value - FREEZING_POINT_FAHRENHEIT) * factor,
        _ => value * factor,
    };
    if unit == Unit::Fahrenheit && converted < ABSOLUTE_ZERO_CELSIUS {
        return None;
    }
    let decimals = if unit.is_temperature() {
        TEMPERATURE_DECIMALS
    } else if converted < SMALL_VALUE {
        SMALL_VALUE_DECIMALS
    } else {
        MEASUREMENT_DECIMALS
    };
    Some(format!("{} {}", notation.write_rounded(converted, decimals), target.symbols()[0]))
}

fn parse_measurement(
    text: &str,
    notation: &mut NumberNotation,
    names: &[&[(&str, Unit)]],
) -> Option<(f64, Unit)> {
    let (is_negative, unsigned) = match text.strip_prefix(['-', '−']) {
        Some(unsigned) => (true, unsigned),
        None => (false, text),
    };
    let last_digit = unsigned.rfind(|character: char| character.is_ascii_digit())?;
    // Digits in `m2` belong to the unit.
    let name_start = unsigned
        .find(|character: char| character.is_alphabetic() || matches!(character, '°' | 'º' | '℃' | '℉'))
        .unwrap_or(last_digit + 1);
    let (number, name) = unsigned.split_at(name_start);
    let unit = Unit::find(name.trim(), names)?;
    let value = notation.parse(number.trim())?;
    (!is_negative || unit.is_temperature())
        .then_some((if is_negative { -value } else { value }, unit))
}

/// Body heights such as `5'11"` or `5 ft 11 in`, as a number of inches.
fn parse_feet_and_inches(text: &str, notation: &mut NumberNotation) -> Option<(f64, Unit)> {
    let by_mark = FOOT_MARKS.iter().find_map(|mark| text.split_once(mark));
    let by_abbreviation = || {
        let parts = text.split_once(FOOT_ABBREVIATION)?;
        parts.1.ends_with(char::is_alphabetic).then_some(parts)
    };
    let (feet, rest) = by_mark.or_else(by_abbreviation)?;
    let rest = rest.trim();
    let feet: u32 = feet.trim().parse().ok()?;
    let inches = INCH_MARKS
        .iter()
        .find_map(|mark| notation.parse(rest.strip_suffix(mark)?.trim_end()))?;
    (inches < INCHES_PER_FOOT)
        .then_some((f64::from(feet) * INCHES_PER_FOOT + inches, Unit::Inch))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: &[&[(&str, Unit)]] = &[&[("miles", Unit::Mile), ("mil", Unit::Mile)]];

    fn to_metric(text: &str) -> Option<String> {
        let separators = NumberSeparators::with_decimal(',');
        convert_measurement(text, separators, MeasurementSystem::Metric, NAMES)
    }

    fn to_american(text: &str) -> Option<String> {
        let separators = NumberSeparators::with_decimal('.');
        convert_measurement(text, separators, MeasurementSystem::American, NAMES)
    }

    #[test]
    fn converts_american_units() {
        for (text, expected) in [
            ("5 mi", "8,05 km"),
            ("5 mil", "8,05 km"),
            ("5 Miles", "8,05 km"),
            ("1.000 mi", "1.609,34 km"),
            ("27\"", "68,58 cm"),
            ("6 ft", "1,83 m"),
            ("150 lbs", "68,04 kg"),
            ("12 fl oz", "354,88 ml"),
            ("60mph", "96,56 km/h"),
            ("800 sq ft", "74,32 m²"),
            ("800 ft2", "74,32 m²"),
            ("72 °F", "22,2 °C"),
            ("72°F", "22,2 °C"),
            ("-40 °F", "-40 °C"),
            ("32℉", "0 °C"),
            ("31,95 °F", "0 °C"),
        ] {
            assert_eq!(to_metric(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn converts_body_heights() {
        for text in ["5'11\"", "5′11″", "5' 11\"", "5’11”", "5 ft 11 in", "5'11"] {
            assert_eq!(to_metric(text).as_deref(), Some("180,34 cm"), "{text}");
        }
        assert_eq!(to_metric("5'13\""), None);
    }

    #[test]
    fn converts_metric_units_for_americans() {
        for (text, expected) in [
            ("5 km", "3.11 mi"),
            ("1.80 m", "5.91 ft"),
            ("1 mm", "0.0394 in"),
            ("70 kg", "154.32 lb"),
            ("100 m²", "1,076.39 ft²"),
            ("20 °C", "68 °F"),
        ] {
            assert_eq!(to_american(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn familiar_units_and_other_text_have_no_result() {
        for text in [
            "5 km", "20 °C", "5", "mi", "5 M", "-5 mi", "5 mi 3", "5 mix", "5 6 mi", "5°", "'",
            "-500 °F", "1.2.3 mi", "it's 5",
        ] {
            assert_eq!(to_metric(text), None, "{text}");
        }
        for text in ["5G", "5 M", "5 mi", "72 °F"] {
            assert_eq!(to_american(text), None, "{text}");
        }
    }
}
