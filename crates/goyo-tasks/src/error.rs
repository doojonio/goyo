//! Errors for domain rules (validation and state transitions) of tasks and projects.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    EmptyTitle,
    /// Titles live on one line of the front matter, so line breaks are rejected.
    MultilineTitle,
    EmptyArchiveReason,
    MultilineArchiveReason,
    /// Text in a `status` field that is not a known status.
    UnknownStatus(String),
    /// Not a real calendar date in `YYYY-MM-DD` form.
    InvalidDate(String),
    /// Not a UTC timestamp in `YYYY-MM-DDTHH:MM:SSZ` form.
    InvalidTimestamp(String),
    /// The requested action is not allowed from the entity's current status.
    NotAllowed {
        status: &'static str,
        action: &'static str,
    },
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => write!(f, "title must not be empty"),
            Self::MultilineTitle => write!(f, "title must not contain a line break"),
            Self::EmptyArchiveReason => write!(f, "archive reason must not be empty"),
            Self::MultilineArchiveReason => {
                write!(f, "archive reason must not contain a line break")
            }
            Self::UnknownStatus(text) => write!(f, "unknown status {text:?}"),
            Self::InvalidDate(text) => {
                write!(
                    f,
                    "invalid date {text:?}: expected a real date as YYYY-MM-DD"
                )
            }
            Self::InvalidTimestamp(text) => write!(
                f,
                "invalid timestamp {text:?}: expected UTC as YYYY-MM-DDTHH:MM:SSZ"
            ),
            Self::NotAllowed { status, action } => {
                write!(f, "cannot {action} (status is {status})")
            }
        }
    }
}

impl std::error::Error for TaskError {}

/// Everything that can go wrong turning a file's text into a task.
///
/// Kept separate from [`TaskError`] (domain rules) so callers can tell
/// "this file is broken" apart from "this action is not allowed".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskFileError {
    /// The text does not start with a `+++` line.
    MissingFrontMatter,
    /// The opening `+++` has no closing `+++` line.
    UnclosedFrontMatter,
    /// The front matter is not valid TOML for a task (message from the parser).
    InvalidToml(String),
    /// One field holds a value we cannot read (`field` names the TOML key).
    InvalidField { field: &'static str, reason: String },
    /// A domain rule was broken, e.g. an empty title.
    Rule(TaskError),
    /// The fields contradict each other, e.g. `status = "done"` without `completed_at`.
    Inconsistent(&'static str),
}

impl fmt::Display for TaskFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFrontMatter => write!(f, "file must start with a +++ line"),
            Self::UnclosedFrontMatter => write!(f, "front matter is missing its closing +++ line"),
            Self::InvalidToml(message) => write!(f, "invalid front matter: {message}"),
            Self::InvalidField { field, reason } => write!(f, "invalid {field}: {reason}"),
            Self::Rule(error) => write!(f, "{error}"),
            Self::Inconsistent(problem) => write!(f, "inconsistent task: {problem}"),
        }
    }
}

impl std::error::Error for TaskFileError {}

impl From<TaskError> for TaskFileError {
    fn from(error: TaskError) -> Self {
        Self::Rule(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_errors_read_well() {
        assert_eq!(
            TaskError::InvalidDate("2026-02-30".into()).to_string(),
            "invalid date \"2026-02-30\": expected a real date as YYYY-MM-DD"
        );
    }

    #[test]
    fn file_errors_read_well() {
        assert_eq!(
            TaskFileError::MissingFrontMatter.to_string(),
            "file must start with a +++ line"
        );
        assert_eq!(
            TaskFileError::UnclosedFrontMatter.to_string(),
            "front matter is missing its closing +++ line"
        );
        assert_eq!(
            TaskFileError::InvalidField {
                field: "due",
                reason: "bad".into()
            }
            .to_string(),
            "invalid due: bad"
        );
        assert_eq!(
            TaskFileError::Inconsistent("done without completed_at").to_string(),
            "inconsistent task: done without completed_at"
        );
    }

    #[test]
    fn domain_errors_convert_into_file_errors() {
        let error: TaskFileError = TaskError::EmptyTitle.into();
        assert_eq!(error, TaskFileError::Rule(TaskError::EmptyTitle));
        assert_eq!(error.to_string(), "title must not be empty");
    }
}
