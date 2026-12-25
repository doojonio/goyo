//! Storage abstraction. Domain crates talk to this trait; concrete backends
//! (plain files today, maybe hosted sync later) live elsewhere.
//!
//! Paths are relative to the data root and use `/` separators,
//! e.g. `"habits/logs/2026-12.jsonl"`.
//!
//! There is intentionally no `delete`: Goyo never silently deletes history.
//! Removal is modelled as lifecycle fields (`status`, `archived_at`, ...).

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageError {
    NotFound(String),
    InvalidPath(String),
    /// An appended log line contained a line break, which would split one
    /// record into two. Carries the target path.
    InvalidLine(String),
    Io(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => write!(f, "not found: {path}"),
            Self::InvalidPath(path) => write!(f, "invalid path: {path}"),
            Self::InvalidLine(path) => {
                write!(f, "invalid line for {path}: must not contain a line break")
            }
            Self::Io(message) => write!(f, "I/O error: {message}"),
        }
    }
}

impl std::error::Error for StorageError {}

pub trait StorageBackend {
    /// Read a whole text document.
    fn read(&self, path: &str) -> Result<String, StorageError>;

    /// Create or replace a text document (tasks, notes, habit definitions).
    fn write(&mut self, path: &str, contents: &str) -> Result<(), StorageError>;

    /// Append one line to an append-only log (habit logs, money ledger).
    fn append_line(&mut self, path: &str, line: &str) -> Result<(), StorageError>;

    /// List the entry names directly inside a directory.
    fn list(&self, dir: &str) -> Result<Vec<String>, StorageError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trait_is_object_safe() {
        fn _accepts_dyn(_backend: &dyn StorageBackend) {}
    }

    #[test]
    fn errors_display_readably() {
        let err = StorageError::NotFound("tasks/x.md".into());
        assert_eq!(err.to_string(), "not found: tasks/x.md");
    }

    #[test]
    fn invalid_line_error_names_the_path() {
        let err = StorageError::InvalidLine("money/2026-12.jsonl".into());
        assert_eq!(
            err.to_string(),
            "invalid line for money/2026-12.jsonl: must not contain a line break"
        );
    }
}
