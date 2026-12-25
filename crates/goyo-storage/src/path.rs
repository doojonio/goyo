//! Path rules shared by every backend.
//!
//! A storage path is relative to the data root, uses `/` separators and is made
//! only of *visible* segments. That keeps callers from escaping the vault
//! (`..`, absolute paths) and from creating files that `list` would hide.

use goyo_core::StorageError;

/// Names that `list` shows and that may be written.
///
/// Hidden names (leading `.`) cover our own temp files (`.goyo-tmp-*`) and
/// Syncthing's. `.sync-conflict-` files are what Syncthing creates when two
/// devices edit the same file; they are skipped until the domain layer has a
/// policy for resolving them.
pub(crate) fn is_visible_name(name: &str) -> bool {
    !name.starts_with('.') && !name.contains(".sync-conflict-")
}

fn is_valid_segment(segment: &str) -> bool {
    !segment.is_empty() && is_visible_name(segment) && !segment.contains(['\\', '\0', ':'])
}

/// Validate a file path and return its segments.
pub(crate) fn file_segments(path: &str) -> Result<Vec<&str>, StorageError> {
    segments(path, false)
}

/// Validate a directory path. The empty string means the data root.
pub(crate) fn dir_segments(path: &str) -> Result<Vec<&str>, StorageError> {
    segments(path, true)
}

fn segments(path: &str, allow_root: bool) -> Result<Vec<&str>, StorageError> {
    if path.is_empty() && allow_root {
        return Ok(Vec::new());
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts.iter().all(|part| is_valid_segment(part)) {
        Ok(parts)
    } else {
        Err(StorageError::InvalidPath(path.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_nested_relative_paths() {
        assert_eq!(
            file_segments("habits/logs/2026-12.jsonl").unwrap(),
            ["habits", "logs", "2026-12.jsonl"]
        );
        assert_eq!(file_segments("tasks/x.md").unwrap(), ["tasks", "x.md"]);
    }

    #[test]
    fn rejects_unsafe_or_hidden_paths() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../b",
            "a//b",
            "a/./b",
            "a\\b",
            "trailing/",
            ".hidden",
            "a/.hidden/b",
            ".goyo-tmp-x",
            "tasks/x.sync-conflict-20261225-101010-ABCDEFG.md",
            "a:b",
            "a\0b",
        ] {
            assert_eq!(
                file_segments(bad),
                Err(StorageError::InvalidPath(bad.to_string())),
                "{bad:?} should be rejected"
            );
        }
    }

    #[test]
    fn empty_dir_means_root_but_empty_file_is_invalid() {
        assert_eq!(dir_segments("").unwrap(), Vec::<&str>::new());
        assert!(file_segments("").is_err());
        assert!(dir_segments("../x").is_err());
    }
}
