//! Errors for domain rules (validation and state transitions) of tasks and projects.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    EmptyTitle,
    /// Titles live on one line of the front matter, so line breaks are rejected.
    MultilineTitle,
    EmptyArchiveReason,
    MultilineArchiveReason,
    /// Text in a `status:` field that is not a known status.
    UnknownStatus(String),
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
            Self::NotAllowed { status, action } => {
                write!(f, "cannot {action} (status is {status})")
            }
        }
    }
}

impl std::error::Error for TaskError {}
