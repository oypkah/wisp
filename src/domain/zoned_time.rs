//! Recognizes a time in a named time zone, such as `15:00 PST` or `3 PM ET`.

use crate::constants::date_constants::{
    FIXED_TIME_ZONES, MAXIMUM_TIME_LENGTH, MAXIMUM_ZONE_DIFFERENCE_HOURS, MINUTES_PER_DAY,
    MINUTES_PER_HOUR, SEASONAL_TIME_ZONES, ZONES_WITH_DIFFERENCE,
};

const HOURS_PER_HALF_DAY: i64 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeZone {
    /// Minutes ahead of UTC.
    Fixed(i64),
    /// A place whose clocks change with the season.
    Seasonal(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZonedTime {
    pub minutes_of_day: i64,
    pub zone: TimeZone,
}

impl ZonedTime {
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAXIMUM_TIME_LENGTH {
            return None;
        }
        let zone_start = text.find(|character: char| character.is_ascii_uppercase())?;
        // `3 PM ET`: the first capital letters are not the time zone yet.
        let zone_start = ["AM", "PM", "A.M.", "P.M."]
            .iter()
            .find(|half| text[zone_start..].starts_with(**half))
            .map_or(zone_start, |half| zone_start + half.len());
        let (time, zone) = text.split_at(zone_start);
        Some(Self {
            minutes_of_day: parse_time(time.trim().trim_end_matches('(').trim())?,
            zone: parse_zone(zone.trim().trim_start_matches('(').trim_end_matches(')'))?,
        })
    }

    /// Minutes since January 1st, 1970, for this time on the day it is now in
    /// its own time zone.
    pub const fn utc_minutes(self, zone_offset: i64, current_utc_minutes: i64) -> i64 {
        let days = (current_utc_minutes + zone_offset).div_euclid(MINUTES_PER_DAY);
        days * MINUTES_PER_DAY + self.minutes_of_day - zone_offset
    }
}

/// Needs minutes, or a half of the day. A number alone could be anything.
fn parse_time(text: &str) -> Option<i64> {
    let lower = text.to_ascii_lowercase().replace("a.m.", "am").replace("p.m.", "pm");
    let (clock, half_day_start) = if let Some(clock) = lower.strip_suffix("am") {
        (clock, Some(0))
    } else if let Some(clock) = lower.strip_suffix("pm") {
        (clock, Some(HOURS_PER_HALF_DAY))
    } else {
        (lower.as_str(), None)
    };
    let (hour, minute) = match clock.trim().split_once([':', '.']) {
        Some((hour, minute)) if minute.len() == 2 => (hour, parse_digits(minute)?),
        None if half_day_start.is_some() => (clock.trim(), 0),
        _ => return None,
    };
    let hour = (hour.len() <= 2).then(|| parse_digits(hour))??;
    let hour = match half_day_start {
        Some(start) if (1..=HOURS_PER_HALF_DAY).contains(&hour) => {
            hour % HOURS_PER_HALF_DAY + start
        }
        Some(_) => return None,
        None => hour,
    };
    let minutes = hour * MINUTES_PER_HOUR + minute;
    (minute < MINUTES_PER_HOUR && minutes < MINUTES_PER_DAY).then_some(minutes)
}

fn parse_zone(name: &str) -> Option<TimeZone> {
    if let Some(&(_, offset)) = FIXED_TIME_ZONES.iter().find(|(known, _)| *known == name) {
        return Some(TimeZone::Fixed(offset));
    }
    if let Some(&(_, place)) = SEASONAL_TIME_ZONES.iter().find(|(known, _)| *known == name) {
        return Some(TimeZone::Seasonal(place));
    }
    let difference = ZONES_WITH_DIFFERENCE.iter().find_map(|zone| name.strip_prefix(zone))?.trim();
    let (sign, difference) = match difference.strip_prefix('+') {
        Some(difference) => (1, difference),
        None => (-1, difference.strip_prefix(['-', '−'])?),
    };
    let (hours, minutes) = difference.split_once(':').unwrap_or((difference, "0"));
    let hours = parse_digits(hours.trim())?;
    let minutes = parse_digits(minutes)?;
    (hours <= MAXIMUM_ZONE_DIFFERENCE_HOURS && minutes < MINUTES_PER_HOUR)
        .then_some(TimeZone::Fixed(sign * (hours * MINUTES_PER_HOUR + minutes)))
}

/// Unlike `str::parse`, refuses a sign.
fn parse_digits(text: &str) -> Option<i64> {
    text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: i64, minute: i64, zone: TimeZone) -> Option<ZonedTime> {
        Some(ZonedTime { minutes_of_day: hour * 60 + minute, zone })
    }

    #[test]
    fn reads_times_with_a_time_zone() {
        let new_york = TimeZone::Seasonal("America/New_York");
        for (text, expected) in [
            ("15:00 PST", at(15, 0, TimeZone::Fixed(-480))),
            ("9.30 CET", at(9, 30, TimeZone::Fixed(60))),
            ("3 PM ET", at(15, 0, new_york)),
            ("3:30 p.m. ET", at(15, 30, new_york)),
            ("12 AM ET", at(0, 0, new_york)),
            ("12pm ET", at(12, 0, new_york)),
            ("10:15 A.M. (ET)", at(10, 15, new_york)),
            ("18:00 (UTC)", at(18, 0, TimeZone::Fixed(0))),
            ("18:00 UTC+3", at(18, 0, TimeZone::Fixed(180))),
            ("18:00 GMT -5:30", at(18, 0, TimeZone::Fixed(-330))),
        ] {
            assert_eq!(ZonedTime::parse(text), expected, "{text}");
        }
    }

    #[test]
    fn other_text_is_not_a_time() {
        for text in [
            "15:00", "3 PM", "15 PST", "25:00 PST", "15:60 PST", "13 PM ET", "0 AM ET", "15:00 CST",
            "15:00 UTC+", "15:00 UTC+15", "15:00 EST+2", "15:00 pst", "ET", "AM ET", ":30 PST",
            "15:0 PST", "1:15:00 PST",
        ] {
            assert_eq!(ZonedTime::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_time_belongs_to_the_current_day_of_its_zone() {
        let time = ZonedTime { minutes_of_day: 15 * 60, zone: TimeZone::Fixed(-480) };
        // 02:00 UTC is still the day before in California.
        let current = 10 * MINUTES_PER_DAY + 2 * 60;
        assert_eq!(time.utc_minutes(-480, current), 9 * MINUTES_PER_DAY + 23 * 60);
    }
}
