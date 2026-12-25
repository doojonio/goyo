//! Input checks shared by tasks and projects.

use crate::error::TaskError;

/// Trim `raw` and require a non-empty, single-line result.
fn single_line(raw: &str, empty: TaskError, multiline: TaskError) -> Result<String, TaskError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Err(empty)
    } else if trimmed.contains(['\n', '\r']) {
        Err(multiline)
    } else {
        Ok(trimmed.to_string())
    }
}

pub(crate) fn clean_title(raw: &str) -> Result<String, TaskError> {
    single_line(raw, TaskError::EmptyTitle, TaskError::MultilineTitle)
}

pub(crate) fn clean_archive_reason(raw: &str) -> Result<String, TaskError> {
    single_line(
        raw,
        TaskError::EmptyArchiveReason,
        TaskError::MultilineArchiveReason,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_is_trimmed() {
        assert_eq!(clean_title("  Buy milk \n").unwrap(), "Buy milk");
    }

    #[test]
    fn blank_title_is_rejected() {
        for bad in ["", "   ", "\n\t "] {
            assert_eq!(clean_title(bad), Err(TaskError::EmptyTitle), "{bad:?}");
        }
    }

    #[test]
    fn multiline_title_is_rejected() {
        assert_eq!(clean_title("a\nb"), Err(TaskError::MultilineTitle));
        assert_eq!(clean_title("a\rb"), Err(TaskError::MultilineTitle));
    }

    #[test]
    fn archive_reason_follows_same_rules() {
        assert_eq!(clean_archive_reason(" done "), Ok("done".to_string()));
        assert_eq!(
            clean_archive_reason(" "),
            Err(TaskError::EmptyArchiveReason)
        );
        assert_eq!(
            clean_archive_reason("a\nb"),
            Err(TaskError::MultilineArchiveReason)
        );
    }
}
