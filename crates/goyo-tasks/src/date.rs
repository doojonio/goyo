//! A calendar date without a time of day, used for due dates.
//!
//! Written as `YYYY-MM-DD` (e.g. `2026-12-31`). It has no time zone on purpose:
//! "due Friday" means Friday wherever you are.
//!
//! The civil-calendar helpers at the bottom are shared with
//! [`Timestamp`](crate::time::Timestamp) for its text form.

use std::fmt;
use std::str::FromStr;

use crate::error::TaskError;

const MIN_YEAR: i32 = 1;
const MAX_YEAR: i32 = 9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // Field order matters: the derived `Ord` compares year, then month, then
    // day, which is exactly chronological order.
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// Validates that this is a real date (leap years included).
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, TaskError> {
        let valid = (MIN_YEAR..=MAX_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        if valid {
            Ok(Self { year, month, day })
        } else {
            Err(TaskError::InvalidDate(format!(
                "{year:04}-{month:02}-{day:02}"
            )))
        }
    }

    pub fn year(self) -> i32 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = TaskError;

    /// Accepts only the exact form `YYYY-MM-DD`.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || TaskError::InvalidDate(s.to_string());
        // ASCII check first: it makes the byte-index slicing below safe.
        if s.len() != 10 || !s.is_ascii() || s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' {
            return Err(bad());
        }
        let year = parse_digits(&s[0..4]).ok_or_else(bad)?;
        let month = parse_digits(&s[5..7]).ok_or_else(bad)?;
        let day = parse_digits(&s[8..10]).ok_or_else(bad)?;
        // Re-map so the error always carries the original text.
        Self::new(year as i32, month as u8, day as u8).map_err(|_| bad())
    }
}

// --- shared civil-calendar helpers ------------------------------------------

/// Parse text made only of ASCII digits (no sign, no spaces).
pub(crate) fn parse_digits(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    }
}

/// Days since 1970-01-01 for a (valid) civil date. Negative before 1970.
/// Algorithm: Howard Hinnant's `days_from_civil`.
pub(crate) fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    // Treat Jan/Feb as months 13/14 of the previous year so the leap day is
    // the last day of the "year".
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let month_from_march = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Inverse of [`days_from_civil`]. Algorithm: Howard Hinnant's `civil_from_days`.
pub(crate) fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year as i32, month as u8, day as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn valid_dates_are_accepted() {
        let d = Date::new(2026, 12, 31).unwrap();
        assert_eq!((d.year(), d.month(), d.day()), (2026, 12, 31));
    }

    #[test]
    fn leap_days_follow_the_gregorian_rules() {
        assert!(Date::new(2024, 2, 29).is_ok());
        assert!(Date::new(2000, 2, 29).is_ok());
        assert!(Date::new(2023, 2, 29).is_err());
        assert!(Date::new(1900, 2, 29).is_err());
        assert!(Date::new(2100, 2, 29).is_err());
    }

    #[test]
    fn month_lengths_are_enforced() {
        assert!(Date::new(2026, 4, 30).is_ok());
        assert!(Date::new(2026, 4, 31).is_err());
        assert!(Date::new(2026, 1, 31).is_ok());
        assert!(Date::new(2026, 1, 32).is_err());
    }

    #[test]
    fn out_of_range_parts_are_rejected() {
        assert!(Date::new(2026, 0, 1).is_err());
        assert!(Date::new(2026, 13, 1).is_err());
        assert!(Date::new(2026, 1, 0).is_err());
        assert!(Date::new(0, 1, 1).is_err());
        assert!(Date::new(10_000, 1, 1).is_err());
        assert!(Date::new(1, 1, 1).is_ok());
        assert!(Date::new(9999, 12, 31).is_ok());
    }

    #[test]
    fn display_and_parse_round_trip() {
        for text in ["2026-12-31", "2024-02-29", "0001-01-01", "9999-12-31"] {
            assert_eq!(date(text).to_string(), text);
        }
    }

    #[test]
    fn malformed_text_is_rejected() {
        for bad in [
            "2026-1-5",
            "2026/12/31",
            " 2026-12-31",
            "2026-12-31 ",
            "2026-12-3",
            "20261231",
            "2026-12-31T00:00:00Z",
            "+026-12-31",
            "2026-1２-31",
            "",
            "tomorrow",
        ] {
            assert!(bad.parse::<Date>().is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn impossible_dates_in_text_are_rejected_with_the_original_text() {
        assert_eq!(
            "2026-02-30".parse::<Date>(),
            Err(TaskError::InvalidDate("2026-02-30".into()))
        );
    }

    #[test]
    fn orders_chronologically() {
        assert!(date("2026-12-31") < date("2027-01-01"));
        assert!(date("2026-02-01") < date("2026-11-01"));
        assert!(date("2026-05-09") < date("2026-05-10"));
        assert_eq!(date("2026-05-09"), date("2026-05-09"));
    }

    #[test]
    fn civil_helpers_know_the_epoch_and_a_recent_day() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
        assert_eq!(days_from_civil(2026, 1, 1), 20_454);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn civil_helpers_round_trip_over_the_whole_supported_range() {
        let first = days_from_civil(1, 1, 1);
        let last = days_from_civil(9999, 12, 31);
        let mut previous = first - 1;
        for days in first..=last {
            let (y, m, d) = civil_from_days(days);
            assert!(Date::new(y, m, d).is_ok(), "{y}-{m}-{d} from {days}");
            assert_eq!(days_from_civil(y, m, d), days);
            assert_eq!(days, previous + 1);
            previous = days;
        }
    }
}
