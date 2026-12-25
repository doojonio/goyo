//! Splitting a file into its front matter and its body.
//!
//! ```text
//! +++
//! key = "value"      <- front matter (TOML)
//! +++
//!
//! Free-form text.    <- body
//! ```
//!
//! This module knows nothing about TOML or tasks, so projects can reuse it.
//!
//! Layout rules:
//! - The first line must be exactly `+++`; no BOM, no leading spaces.
//! - The front matter ends at the next line that is exactly `+++`.
//!   Later `+++` lines belong to the body.
//! - If the body is not empty, one blank line separates it from the closing
//!   `+++`. That single separator is not part of the body.

use crate::error::TaskFileError;

const DELIMITER: &str = "+++";

/// Is this line (with or without its line break) exactly `+++`?
fn is_delimiter(line: &str) -> bool {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    line == DELIMITER
}

/// Returns `(front_matter_text, body)`, both borrowed from `text`.
pub(crate) fn split(text: &str) -> Result<(&str, &str), TaskFileError> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().ok_or(TaskFileError::MissingFrontMatter)?;
    if !is_delimiter(first) {
        return Err(TaskFileError::MissingFrontMatter);
    }

    let front_start = first.len();
    let mut offset = front_start;
    for line in lines {
        if is_delimiter(line) {
            let front = &text[front_start..offset];
            let rest = &text[offset + line.len()..];
            let body = rest
                .strip_prefix('\n')
                .or_else(|| rest.strip_prefix("\r\n"))
                .unwrap_or(rest);
            return Ok((front, body));
        }
        offset += line.len();
    }
    Err(TaskFileError::UnclosedFrontMatter)
}

/// Inverse of [`split`]: always writes `\n` line breaks around the delimiters.
pub(crate) fn join(front: &str, body: &str) -> String {
    let mut out = String::with_capacity(front.len() + body.len() + 16);
    out.push_str(DELIMITER);
    out.push('\n');
    out.push_str(front);
    if !front.is_empty() && !front.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(DELIMITER);
    out.push('\n');
    if !body.is_empty() {
        out.push('\n');
        out.push_str(body);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_front_matter_and_body() {
        let text = "+++\na = 1\nb = 2\n+++\n\nHello\nworld\n";
        assert_eq!(split(text), Ok(("a = 1\nb = 2\n", "Hello\nworld\n")));
    }

    #[test]
    fn empty_body_is_allowed() {
        assert_eq!(split("+++\na = 1\n+++\n"), Ok(("a = 1\n", "")));
        assert_eq!(split("+++\na = 1\n+++"), Ok(("a = 1\n", "")));
    }

    #[test]
    fn empty_front_matter_is_allowed() {
        assert_eq!(split("+++\n+++\n\nbody"), Ok(("", "body")));
    }

    #[test]
    fn later_delimiters_belong_to_the_body() {
        let text = "+++\na = 1\n+++\n\ntext\n+++\nmore\n";
        assert_eq!(split(text), Ok(("a = 1\n", "text\n+++\nmore\n")));
    }

    #[test]
    fn only_one_blank_line_is_removed_from_the_body() {
        let text = "+++\na = 1\n+++\n\n\n\nindented later";
        assert_eq!(split(text), Ok(("a = 1\n", "\n\nindented later")));
    }

    #[test]
    fn body_without_a_blank_separator_is_kept_whole() {
        assert_eq!(split("+++\na = 1\n+++\ntext"), Ok(("a = 1\n", "text")));
    }

    #[test]
    fn crlf_files_are_understood() {
        let text = "+++\r\na = 1\r\n+++\r\n\r\nbody\r\nline two\r\n";
        assert_eq!(split(text), Ok(("a = 1\r\n", "body\r\nline two\r\n")));
    }

    #[test]
    fn missing_opening_delimiter_is_rejected() {
        for bad in [
            "",
            "a = 1\n+++\n",
            " +++\na = 1\n+++\n",
            "\n+++\na = 1\n+++\n",
            "\u{feff}+++\na = 1\n+++\n",
            "++++\na = 1\n+++\n",
            "+++ \na = 1\n+++\n",
            "+++a\n",
        ] {
            assert_eq!(
                split(bad),
                Err(TaskFileError::MissingFrontMatter),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn missing_closing_delimiter_is_rejected() {
        for bad in [
            "+++\n",
            "+++\na = 1\n",
            "+++\na = 1\n ++\n",
            "+++\na = 1\n+++ \n",
        ] {
            assert_eq!(
                split(bad),
                Err(TaskFileError::UnclosedFrontMatter),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn join_writes_the_documented_layout() {
        assert_eq!(join("a = 1\n", ""), "+++\na = 1\n+++\n");
        assert_eq!(join("a = 1\n", "text"), "+++\na = 1\n+++\n\ntext");
        assert_eq!(join("a = 1", ""), "+++\na = 1\n+++\n");
    }

    #[test]
    fn split_inverts_join() {
        for body in [
            "",
            "text",
            "text\n",
            "\nleading blank",
            "\n\n\nmany blanks",
            "a\r\nb\r\n",
            "\r\nstarts with crlf",
            "+++\nlooks like a delimiter\n+++\n",
            "고요",
        ] {
            let text = join("a = 1\n", body);
            assert_eq!(split(&text), Ok(("a = 1\n", body)), "{body:?}");
        }
    }
}
