//! Dates without time zones: seconds since 1970 to a calendar date in UTC and back.

use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: u64 = 86_400;
const DAYS_FROM_YEAR_ZERO_TO_1970: i64 = 719_468;
const DAYS_PER_ERA: i64 = 146_097;
const YEARS_PER_ERA: i64 = 400;
const MONTHS: [&str; 12] =
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

pub fn now() -> u64 {
    // A clock before 1970 is wrong anyway.
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// `2026-12-24 23:59:01 UTC`
pub fn format_utc(seconds: u64) -> String {
    let (year, month, day) = date_of((seconds / SECONDS_PER_DAY) as i64);
    let time = seconds % SECONDS_PER_DAY;
    let (hour, minute, second) = (time / 3600, time / 60 % 60, time % 60);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}

/// Reads the date of a cookie: day, month name, year and time in any order. Dates before 1970 are 0.
pub fn parse_cookie_date(text: &str) -> Option<u64> {
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != ':').filter(|word| !word.is_empty()) {
        if word.contains(':') {
            time = time.or(parse_time(word));
        } else if let Ok(number) = word.parse::<i64>() {
            let slot = if day.is_none() && number <= 31 { &mut day } else { &mut year };
            slot.get_or_insert(number);
        } else if let Some(name) = word.get(..3) {
            let position = MONTHS.iter().position(|month| name.eq_ignore_ascii_case(month));
            month = month.or(position.map(|position| position as i64 + 1));
        }
    }
    let year = match year? {
        short @ 0..=69 => short + 2000,
        short @ 70..=99 => short + 1900,
        year @ 1601..=9999 => year,
        _ => return None,
    };
    let days = days_since_1970(year, month?, day.filter(|day| *day >= 1)?);
    Some(u64::try_from(days).map_or(0, |days| days * SECONDS_PER_DAY + time.unwrap_or(0)))
}

fn parse_time(text: &str) -> Option<u64> {
    let mut parts = text.split(':').map(|part| part.parse::<u64>().ok().filter(|part| *part < 60));
    let (hour, minute, second) = (parts.next()??, parts.next()??, parts.next()??);
    Some(hour * 3600 + minute * 60 + second)
}

/// The usual conversion for the Gregorian calendar, with years that start in March so that the leap
/// day comes last.
fn date_of(days: i64) -> (i64, i64, i64) {
    let days = days + DAYS_FROM_YEAR_ZERO_TO_1970;
    let era = days.div_euclid(DAYS_PER_ERA);
    let day_of_era = days.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * YEARS_PER_ERA + i64::from(month <= 2);
    (year, month, day)
}

fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(YEARS_PER_ERA);
    let year_of_era = year.rem_euclid(YEARS_PER_ERA);
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * DAYS_PER_ERA + day_of_era - DAYS_FROM_YEAR_ZERO_TO_1970
}

#[cfg(test)]
mod tests;
