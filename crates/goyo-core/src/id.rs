//! Generic prefixed entity IDs: `<prefix>_<ulid>`, e.g. `tsk_01j8x9k2m4n6p8q0r2s4t6v8w0`.
//!
//! This module knows nothing about tasks, notes, etc. Domain crates pick their
//! own prefix (`"tsk"`, `"nte"`, ...) and wrap [`PrefixedId`] in a typed newtype.
//!
//! IDs are always written in lowercase so that string comparison and
//! `[[nte_...]]` cross-link lookups are exact. Mixed-case input is rejected.

use std::fmt;
use std::str::FromStr;

use ulid::Ulid;

const SEPARATOR: char = '_';
const MAX_PREFIX_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// Prefix must be 1..=8 lowercase ASCII letters.
    InvalidPrefix(String),
    /// No `_` between prefix and unique part.
    MissingSeparator(String),
    /// Unique part is not a canonical lowercase ULID.
    InvalidUnique(String),
    /// A valid ID, but with a different prefix than the caller required.
    UnexpectedPrefix { expected: String, found: String },
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPrefix(p) => write!(
                f,
                "invalid prefix {p:?}: expected 1-{MAX_PREFIX_LEN} lowercase ASCII letters"
            ),
            Self::MissingSeparator(s) => write!(f, "missing '{SEPARATOR}' separator in {s:?}"),
            Self::InvalidUnique(u) => {
                write!(f, "invalid unique part {u:?}: expected lowercase ULID")
            }
            Self::UnexpectedPrefix { expected, found } => {
                write!(f, "expected prefix {expected:?} but found {found:?}")
            }
        }
    }
}

impl std::error::Error for IdError {}

/// Check that `prefix` is 1..=8 lowercase ASCII letters.
pub fn validate_prefix(prefix: &str) -> Result<(), IdError> {
    let ok = !prefix.is_empty()
        && prefix.len() <= MAX_PREFIX_LEN
        && prefix.chars().all(|c| c.is_ascii_lowercase());
    if ok {
        Ok(())
    } else {
        Err(IdError::InvalidPrefix(prefix.to_string()))
    }
}

/// A validated `<prefix>_<ulid>` identifier.
///
/// Field order matters: derived `Ord` compares prefix first, then the ULID,
/// so IDs of the same kind sort by creation time.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrefixedId {
    prefix: String,
    unique: Ulid,
}

impl PrefixedId {
    /// Generate a brand-new ID for `prefix` using the current time.
    pub fn generate(prefix: &str) -> Result<Self, IdError> {
        Self::from_parts(prefix, Ulid::generate())
    }

    /// Build an ID from an existing ULID (useful for deterministic tests).
    pub fn from_parts(prefix: &str, unique: Ulid) -> Result<Self, IdError> {
        validate_prefix(prefix)?;
        Ok(Self {
            prefix: prefix.to_string(),
            unique,
        })
    }

    /// Parse `<prefix>_<ulid>` text.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        let (prefix, unique_text) = text
            .split_once(SEPARATOR)
            .ok_or_else(|| IdError::MissingSeparator(text.to_string()))?;
        validate_prefix(prefix)?;

        let unique = Ulid::from_string(unique_text)
            .map_err(|_| IdError::InvalidUnique(unique_text.to_string()))?;
        if unique_text != lowercase_ulid(&unique) {
            return Err(IdError::InvalidUnique(unique_text.to_string()));
        }
        Ok(Self {
            prefix: prefix.to_string(),
            unique,
        })
    }

    /// Parse and additionally require a specific prefix (what typed domain IDs use).
    pub fn parse_with_prefix(text: &str, expected: &str) -> Result<Self, IdError> {
        let id = Self::parse(text)?;
        if id.prefix == expected {
            Ok(id)
        } else {
            Err(IdError::UnexpectedPrefix {
                expected: expected.to_string(),
                found: id.prefix,
            })
        }
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn unique(&self) -> Ulid {
        self.unique
    }
}

fn lowercase_ulid(unique: &Ulid) -> String {
    unique.to_string().to_ascii_lowercase()
}

impl fmt::Display for PrefixedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{SEPARATOR}{}",
            self.prefix,
            lowercase_ulid(&self.unique)
        )
    }
}

impl FromStr for PrefixedId {
    type Err = IdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0";

    #[test]
    fn generate_formats_prefix_and_lowercase_ulid() {
        let id = PrefixedId::generate("tsk").unwrap();
        let text = id.to_string();
        assert!(text.starts_with("tsk_"));
        assert_eq!(text.len(), "tsk_".len() + 26);
        assert_eq!(text, text.to_ascii_lowercase());
    }

    #[test]
    fn generated_ids_are_unique() {
        let a = PrefixedId::generate("nte").unwrap();
        let b = PrefixedId::generate("nte").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn generate_rejects_bad_prefix() {
        for bad in ["", "TSK", "ts1", "ts_k", "toolongprefix", "tsk "] {
            assert_eq!(
                PrefixedId::generate(bad),
                Err(IdError::InvalidPrefix(bad.to_string())),
                "prefix {bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn display_and_parse_round_trip() {
        let id = PrefixedId::generate("hab").unwrap();
        let parsed: PrefixedId = id.to_string().parse().unwrap();
        assert_eq!(parsed, id);
    }

    #[test]
    fn parse_readme_style_id() {
        let id = PrefixedId::parse(SAMPLE).unwrap();
        assert_eq!(id.prefix(), "tsk");
        assert_eq!(id.to_string(), SAMPLE);
    }

    #[test]
    fn parse_rejects_missing_separator() {
        assert!(matches!(
            PrefixedId::parse("tsk01j8x9k2m4n6p8q0r2s4t6v8w0"),
            Err(IdError::MissingSeparator(_))
        ));
    }

    #[test]
    fn parse_rejects_bad_unique_part() {
        for bad in [
            "tsk_",
            "tsk_short",
            "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0extra",
            "tsk_!!j8x9k2m4n6p8q0r2s4t6v8w0",
        ] {
            assert!(
                matches!(PrefixedId::parse(bad), Err(IdError::InvalidUnique(_))),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn parse_rejects_uppercase() {
        assert!(matches!(
            PrefixedId::parse("tsk_01J8X9K2M4N6P8Q0R2S4T6V8W0"),
            Err(IdError::InvalidUnique(_))
        ));
        assert!(matches!(
            PrefixedId::parse("TSK_01j8x9k2m4n6p8q0r2s4t6v8w0"),
            Err(IdError::InvalidPrefix(_))
        ));
    }

    #[test]
    fn parse_with_prefix_enforces_expected_prefix() {
        assert!(PrefixedId::parse_with_prefix(SAMPLE, "tsk").is_ok());
        assert_eq!(
            PrefixedId::parse_with_prefix(SAMPLE, "prj"),
            Err(IdError::UnexpectedPrefix {
                expected: "prj".into(),
                found: "tsk".into(),
            })
        );
    }

    #[test]
    fn ids_sort_by_creation_time() {
        let earlier = PrefixedId::from_parts("tsk", Ulid::from_parts(1_000, 7)).unwrap();
        let later = PrefixedId::from_parts("tsk", Ulid::from_parts(2_000, 1)).unwrap();
        assert!(earlier < later);
        assert!(earlier.to_string() < later.to_string());
    }
}
