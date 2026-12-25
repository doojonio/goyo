//! A minimal point in time.
//!
//! Stored as whole seconds since the Unix epoch (UTC). This slice only needs
//! ordering and equality; the human-readable on-disk representation is decided
//! together with the file format.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_seconds() {
        assert_eq!(Timestamp::from_unix_seconds(42).unix_seconds(), 42);
    }

    #[test]
    fn orders_chronologically() {
        assert!(Timestamp::from_unix_seconds(1) < Timestamp::from_unix_seconds(2));
    }
}
