//! The clock and the time zones of Windows.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{
    GetTimeFormatEx, TIME_NOSECONDS, U_ZERO_ERROR, UCAL_DEFAULT, UCAL_DST_OFFSET,
    UCAL_ZONE_OFFSET, UErrorCode, ucal_close, ucal_get, ucal_open, ucal_setMillis,
};
use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
use windows::core::{PCSTR, PCWSTR};

use crate::constants::date_constants::{MINUTES_PER_DAY, MINUTES_PER_HOUR};
use crate::domain::calendar_date::CalendarDate;
use crate::domain::zoned_time::{TimeZone, ZonedTime};
use crate::platform::user_locale::decode_null_terminated;

const SECONDS_PER_MINUTE: u64 = 60;
const MILLISECONDS_PER_MINUTE: i64 = 60_000;
const MAXIMUM_TIME_TEXT_LENGTH: usize = 32;

/// A time on the clock of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub date: CalendarDate,
    pub minutes_of_day: i64,
}

pub fn today() -> CalendarDate {
    local_time_at(SystemTime::now()).map_or(CalendarDate::from_days(0), |time| time.date)
}

pub fn local_time_at(moment: SystemTime) -> Option<LocalTime> {
    local_time_of_utc(utc_minutes(moment)?)
}

/// Converts a time in another zone, on the day it is now there.
pub fn local_time_of(time: ZonedTime) -> Option<LocalTime> {
    let current = utc_minutes(SystemTime::now())?;
    let offset = match time.zone {
        TimeZone::Fixed(offset) => offset,
        TimeZone::Seasonal(place) => current_offset_of(place, current)?,
    };
    local_time_of_utc(time.utc_minutes(offset, current))
}

/// Writes a time the way it is set in Windows, such as `02:00` or `2:00 AM`.
pub fn write_time(time: LocalTime) -> String {
    let mut buffer = [0u16; MAXIMUM_TIME_TEXT_LENGTH];
    let time = system_time(time);
    let written_length = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(&time),
            PCWSTR::null(),
            Some(&mut buffer),
        )
    };
    decode_null_terminated(&buffer, written_length)
}

fn utc_minutes(moment: SystemTime) -> Option<i64> {
    let elapsed = moment.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(elapsed.as_secs() / SECONDS_PER_MINUTE).ok()
}

fn local_time_of_utc(utc_minutes: i64) -> Option<LocalTime> {
    let universal = system_time(LocalTime {
        date: CalendarDate::from_days(utc_minutes.div_euclid(MINUTES_PER_DAY)),
        minutes_of_day: utc_minutes.rem_euclid(MINUTES_PER_DAY),
    });
    let mut local = SYSTEMTIME::default();
    unsafe { SystemTimeToTzSpecificLocalTime(None, &universal, &mut local) }.ok()?;
    Some(LocalTime {
        date: CalendarDate::try_new(local.wYear.into(), local.wMonth, local.wDay)?,
        minutes_of_day: i64::from(local.wHour) * MINUTES_PER_HOUR + i64::from(local.wMinute),
    })
}

fn system_time(time: LocalTime) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: time.date.year as u16,
        wMonth: time.date.month,
        wDay: time.date.day,
        wHour: (time.minutes_of_day / MINUTES_PER_HOUR) as u16,
        wMinute: (time.minutes_of_day % MINUTES_PER_HOUR) as u16,
        ..Default::default()
    }
}

/// Minutes ahead of UTC, from the time zone data in Windows.
fn current_offset_of(place: &str, current_utc_minutes: i64) -> Option<i64> {
    let zone_name: Vec<u16> = place.encode_utf16().collect();
    let mut status = U_ZERO_ERROR;
    let mut milliseconds = 0;
    unsafe {
        let calendar = ucal_open(
            zone_name.as_ptr(),
            zone_name.len() as i32,
            PCSTR::null(),
            UCAL_DEFAULT,
            &mut status,
        );
        if calendar.is_null() {
            return None;
        }
        let moment = current_utc_minutes * MILLISECONDS_PER_MINUTE;
        ucal_setMillis(calendar, moment as f64, &mut status);
        for field in [UCAL_ZONE_OFFSET, UCAL_DST_OFFSET] {
            milliseconds += i64::from(ucal_get(calendar.cast_const().cast(), field, &mut status));
        }
        ucal_close(calendar);
    }
    has_succeeded(status).then_some(milliseconds / MILLISECONDS_PER_MINUTE)
}

/// Warnings are negative.
pub const fn has_succeeded(status: UErrorCode) -> bool {
    status.0 <= U_ZERO_ERROR.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn american_zones_follow_the_season() {
        let minutes = |year, month| {
            CalendarDate::try_new(year, month, 15).expect("a date").days() * MINUTES_PER_DAY
        };
        assert_eq!(current_offset_of("America/New_York", minutes(2027, 1)), Some(-300));
        assert_eq!(current_offset_of("America/New_York", minutes(2027, 7)), Some(-240));
        assert_eq!(current_offset_of("America/Los_Angeles", minutes(2027, 1)), Some(-480));
    }

    #[test]
    fn different_zones_are_the_same_moment() {
        let convert = |text| local_time_of(ZonedTime::parse(text).expect("a time"));
        let utc = convert("12:00 UTC").expect("a local time");
        assert_eq!(convert("15:00 UTC+3").map(|time| time.minutes_of_day), Some(utc.minutes_of_day));
        assert!(utc.date.days().abs_diff(today().days()) <= 1);
        assert!(!write_time(utc).is_empty());
    }
}
