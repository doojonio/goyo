//! A minimal point in time.
//!
//! Stored in memory as whole seconds since the Unix epoch (UTC). On disk it is
//! RFC 3339 in UTC with a literal `Z` and no fractions: `2026-12-25T10:30:00Z`.
//! That form is human-readable and sorts correctly as plain text.
//!
//! The on-disk form covers the years 0001-9999. [`FromStr`] rejects anything
//! outside that range; [`Display`](fmt::Display) never panics, but values far
//! outside the range will not print a meaningful date.

use std::fmt;
use std::str::FromStr;

use crate::date::{Date, civil_from_days, days_from_civil, parse_digits};
use crate::error::TaskError;

const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(i64);

impl Timestamp {
    pub fn from_unix_seconds(seconds: i64) -> Self {
        Self(seconds)
    }

    pub fn unix_seconds(self) -> i64 {
        self.0
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let days = self.0.div_euclid(SECONDS_PER_DAY);
        let seconds_of_day = self.0.rem_euclid(SECONDS_PER_DAY);
        let (year, month, day) = civil_from_days(days);
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            seconds_of_day / 3600,
            seconds_of_day % 3600 / 60,
            seconds_of_day % 60,
        )
    }
}

impl FromStr for Timestamp {
    type Err = TaskError;

    /// Accepts only the exact form `YYYY-MM-DDTHH:MM:SSZ` (UTC).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || TaskError::InvalidTimestamp(s.to_string());
        let bytes = s.as_bytes();
        // ASCII check first: it makes the byte-index slicing below safe.
        let shape_ok = s.len() == 20
            && s.is_ascii()
            && bytes[10] == b'T'
            && bytes[13] == b':'
            && bytes[16] == b':'
            && bytes[19] == b'Z';
        if !shape_ok {
            return Err(bad());
        }
        let date: Date = s[0..10].parse().map_err(|_| bad())?;
        let hour = parse_digits(&s[11..13]).ok_or_else(bad)?;
        let minute = parse_digits(&s[14..16]).ok_or_else(bad)?;
        let second = parse_digits(&s[17..19]).ok_or_else(bad)?;
        if hour > 23 || minute > 59 || second > 59 {
            return Err(bad());
        }
        let days = days_from_civil(date.year(), date.month(), date.day());
        let seconds_of_day = i64::from(hour * 3600 + minute * 60 + second);
        Ok(Self(days * SECONDS_PER_DAY + seconds_of_day))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn round_trips_seconds() {
        assert_eq!(Timestamp::from_unix_seconds(42).unix_seconds(), 42);
    }

    #[test]
    fn orders_chronologically() {
        assert!(Timestamp::from_unix_seconds(1) < Timestamp::from_unix_seconds(2));
    }

    #[test]
    fn epoch_formats_as_1970() {
        assert_eq!(
            Timestamp::from_unix_seconds(0).to_string(),
            "1970-01-01T00:00:00Z"
        );
        assert_eq!(parse("1970-01-01T00:00:00Z").unix_seconds(), 0);
    }

    #[test]
    fn known_modern_value() {
        // 2026-12-25 is day 20812; 10:30:00 is 37800 seconds into the day.
        let expected = 20_812 * 86_400 + 37_800;
        assert_eq!(parse("2026-12-25T10:30:00Z").unix_seconds(), expected);
        assert_eq!(
            Timestamp::from_unix_seconds(expected).to_string(),
            "2026-12-25T10:30:00Z"
        );
    }

    #[test]
    fn times_before_1970_work() {
        assert_eq!(
            Timestamp::from_unix_seconds(-1).to_string(),
            "1969-12-31T23:59:59Z"
        );
        assert_eq!(parse("1969-12-31T23:59:59Z").unix_seconds(), -1);
    }

    #[test]
    fn display_and_parse_round_trip() {
        for text in [
            "0001-01-01T00:00:00Z",
            "1999-12-31T23:59:59Z",
            "2000-02-29T12:00:00Z",
            "2024-02-29T06:07:08Z",
            "2026-12-31T23:59:59Z",
            "9999-12-31T23:59:59Z",
        ] {
            assert_eq!(parse(text).to_string(), text);
        }
    }

    #[test]
    fn malformed_text_is_rejected() {
        for bad in [
            "2026-12-25T10:30:00z",
            "2026-12-25t10:30:00Z",
            "2026-12-25 10:30:00Z",
            "2026-12-25T10:30:00+00:00",
            "2026-12-25T10:30:00",
            "2026-12-25T10:30Z",
            "2026-12-25T10:30:00.5Z",
            "2026-12-25",
            " 2026-12-25T10:30:00Z",
            "2026-12-25T10:30:00Z ",
            "",
            "now",
        ] {
            assert!(bad.parse::<Timestamp>().is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn out_of_range_fields_are_rejected() {
        for bad in [
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-12-25T24:00:00Z",
            "2026-12-25T10:60:00Z",
            "2026-12-25T10:30:60Z",
            "0000-01-01T00:00:00Z",
        ] {
            assert!(bad.parse::<Timestamp>().is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn error_carries_the_original_text() {
        assert_eq!(
            "soon".parse::<Timestamp>(),
            Err(TaskError::InvalidTimestamp("soon".into()))
        );
    }

    #[test]
    fn display_never_panics_on_extreme_values() {
        let _ = Timestamp::from_unix_seconds(i64::MAX).to_string();
        let _ = Timestamp::from_unix_seconds(i64::MIN).to_string();
    }
}
