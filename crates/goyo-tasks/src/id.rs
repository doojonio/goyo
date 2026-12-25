//! Typed entity IDs for this crate: `tsk_...` and `prj_...`.
//!
//! Each is a thin wrapper ("newtype") around [`goyo_core::PrefixedId`], so the
//! compiler refuses to pass a `ProjectId` where a `TaskId` is expected.

use std::fmt;
use std::str::FromStr;

use goyo_core::{IdError, PrefixedId};

/// Declares a typed ID wrapper. A `macro_rules!` macro is compile-time code
/// generation, like a template: it stamps out the same impl for each ID type.
macro_rules! typed_id {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(PrefixedId);

        impl $name {
            pub const PREFIX: &'static str = $prefix;

            /// Create a brand-new ID using the current time.
            pub fn generate() -> Self {
                // The prefix is a compile-time constant covered by a unit test,
                // so this cannot fail at runtime.
                let id = PrefixedId::generate(Self::PREFIX)
                    .expect("ID prefix constant is valid");
                Self(id)
            }

            /// Parse text such as `tsk_01j8...`; rejects any other prefix.
            pub fn parse(text: &str) -> Result<Self, IdError> {
                PrefixedId::parse_with_prefix(text, Self::PREFIX).map(Self)
            }

            pub fn as_prefixed(&self) -> &PrefixedId {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::parse(s)
            }
        }
    };
}

typed_id!(
    /// Identifies a task, e.g. `tsk_01j8x9k2m4n6p8q0r2s4t6v8w0`.
    TaskId,
    "tsk"
);

typed_id!(
    /// Identifies a project, e.g. `prj_01j8x9n5p7q9r1s3t5v7w9x1y3`.
    ProjectId,
    "prj"
);

#[cfg(test)]
mod tests {
    use super::*;
    use goyo_core::id::validate_prefix;

    const TASK_SAMPLE: &str = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0";
    const PROJECT_SAMPLE: &str = "prj_01j8x9n5p7q9r1s3t5v7w9x1y3";

    #[test]
    fn prefix_constants_are_valid() {
        assert!(validate_prefix(TaskId::PREFIX).is_ok());
        assert!(validate_prefix(ProjectId::PREFIX).is_ok());
    }

    #[test]
    fn generated_ids_have_the_right_prefix() {
        assert!(TaskId::generate().to_string().starts_with("tsk_"));
        assert!(ProjectId::generate().to_string().starts_with("prj_"));
    }

    #[test]
    fn generated_ids_are_unique() {
        assert_ne!(TaskId::generate(), TaskId::generate());
    }

    #[test]
    fn parse_and_display_round_trip() {
        let task = TaskId::parse(TASK_SAMPLE).unwrap();
        assert_eq!(task.to_string(), TASK_SAMPLE);
        let project: ProjectId = PROJECT_SAMPLE.parse().unwrap();
        assert_eq!(project.to_string(), PROJECT_SAMPLE);
    }

    #[test]
    fn parse_rejects_the_wrong_prefix() {
        assert!(matches!(
            TaskId::parse(PROJECT_SAMPLE),
            Err(IdError::UnexpectedPrefix { .. })
        ));
        assert!(matches!(
            ProjectId::parse(TASK_SAMPLE),
            Err(IdError::UnexpectedPrefix { .. })
        ));
    }

    #[test]
    fn parse_rejects_garbage() {
        assert!(TaskId::parse("tsk_nope").is_err());
        assert!(TaskId::parse("nope").is_err());
    }
}
