//! Task <-> Markdown file with TOML front matter.
//!
//! ```text
//! +++
//! id = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0"
//! title = "Buy oat milk"
//! status = "next"
//! project = "prj_01j8x9n5p7q9r1s3t5v7w9x1y3"
//! due = 2026-12-31
//! created_at = 2026-12-25T10:30:00Z
//! updated_at = 2026-12-25T11:02:10Z
//! +++
//!
//! 2 litres, the barista kind.
//! ```
//!
//! - Optional keys (`project`, `due`, `completed_at`, `archived_at`,
//!   `archive_reason`) are omitted when unset.
//! - Keys are always written in the order above, so diffs stay small.
//! - The body is the task's notes, stored exactly.
//! - Unknown keys are an error: an older app must not silently drop fields a
//!   newer app wrote to a synced file.
//!
//! Reading goes `text -> TaskFile (serde) -> TaskParts -> Task`. The last step
//! re-checks every lifecycle rule, so a hand-edited file cannot create an
//! impossible task.

use std::fmt::Display;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use toml::value::Datetime;

use crate::error::TaskFileError;
use crate::front_matter;
use crate::task::{Task, TaskParts};

/// The front matter as plain data. The field order here is the key order on
/// disk, because serde writes struct fields in declaration order.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskFile {
    id: String,
    title: String,
    status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    due: Option<Datetime>,
    created_at: Datetime,
    updated_at: Datetime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    completed_at: Option<Datetime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    archived_at: Option<Datetime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    archive_reason: Option<String>,
}

impl Task {
    /// The whole file text for this task. Cannot fail: every field is a
    /// string or a date, which TOML can always represent.
    pub fn to_markdown(&self) -> String {
        let file = TaskFile::from(self);
        let front = toml::to_string(&file).expect("task front matter is always serializable");
        front_matter::join(&front, self.notes())
    }

    /// Read a task from file text, checking every rule.
    pub fn from_markdown(text: &str) -> Result<Self, TaskFileError> {
        let (front, body) = front_matter::split(text)?;
        let file: TaskFile =
            toml::from_str(front).map_err(|error| TaskFileError::InvalidToml(error.to_string()))?;
        Task::from_parts(file.into_parts(body)?)
    }
}

impl From<&Task> for TaskFile {
    fn from(task: &Task) -> Self {
        Self {
            id: task.id().to_string(),
            title: task.title().to_string(),
            status: task.status().as_str().to_string(),
            project: task.project_id().map(ToString::to_string),
            due: task.due().map(|due| datetime(&due)),
            created_at: datetime(&task.created_at()),
            updated_at: datetime(&task.updated_at()),
            completed_at: task.completed_at().map(|at| datetime(&at)),
            archived_at: task.archived_at().map(|at| datetime(&at)),
            archive_reason: task.archive_reason().map(ToString::to_string),
        }
    }
}

impl TaskFile {
    fn into_parts(self, notes: &str) -> Result<TaskParts, TaskFileError> {
        Ok(TaskParts {
            id: parse_field("id", &self.id)?,
            title: self.title,
            status: parse_field("status", &self.status)?,
            project_id: self
                .project
                .map(|text| parse_field("project", &text))
                .transpose()?,
            due: parse_datetime("due", self.due)?,
            notes: notes.to_string(),
            created_at: parse_required_datetime("created_at", self.created_at)?,
            updated_at: parse_required_datetime("updated_at", self.updated_at)?,
            completed_at: parse_datetime("completed_at", self.completed_at)?,
            archived_at: parse_datetime("archived_at", self.archived_at)?,
            archive_reason: self.archive_reason,
        })
    }
}

/// Our `Date` / `Timestamp` text is always valid TOML, so this cannot fail.
fn datetime(value: &impl Display) -> Datetime {
    Datetime::from_str(&value.to_string()).expect("our date text is a valid TOML datetime")
}

fn parse_field<T>(field: &'static str, text: &str) -> Result<T, TaskFileError>
where
    T: FromStr,
    T::Err: Display,
{
    text.parse()
        .map_err(|error: T::Err| TaskFileError::InvalidField {
            field,
            reason: error.to_string(),
        })
}

/// TOML datetimes are re-printed and handed to our own parsers, so exactly one
/// place (`Date` / `Timestamp`) decides which forms are acceptable.
fn parse_required_datetime<T>(field: &'static str, value: Datetime) -> Result<T, TaskFileError>
where
    T: FromStr,
    T::Err: Display,
{
    parse_field(field, &value.to_string())
}

fn parse_datetime<T>(
    field: &'static str,
    value: Option<Datetime>,
) -> Result<Option<T>, TaskFileError>
where
    T: FromStr,
    T::Err: Display,
{
    value
        .map(|value| parse_required_datetime(field, value))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;
    use crate::id::{ProjectId, TaskId};
    use crate::task::TaskStatus;
    use crate::time::Timestamp;

    const ID: &str = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0";
    const PROJECT: &str = "prj_01j8x9n5p7q9r1s3t5v7w9x1y3";
    const NOTE_LINK: &str = "[[nte_01j8x9q8r0s2t4u6v8w0x2y4z6]]";

    const MINIMAL: &str = "\
id = \"tsk_01j8x9k2m4n6p8q0r2s4t6v8w0\"
title = \"Buy milk\"
status = \"inbox\"
created_at = 2026-12-25T10:30:00Z
updated_at = 2026-12-25T10:30:00Z
";

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn new_task(title: &str) -> Task {
        Task::new(
            TaskId::parse(ID).unwrap(),
            title,
            at("2026-12-25T10:30:00Z"),
        )
        .unwrap()
    }

    /// A task in `status`, optionally with project, due date and notes.
    fn task_in(status: TaskStatus, decorated: bool) -> Task {
        let mut task = new_task("Buy milk");
        if decorated {
            let now = at("2026-12-25T10:45:00Z");
            task.set_project(Some(ProjectId::parse(PROJECT).unwrap()), now)
                .unwrap();
            task.set_due(Some("2026-12-31".parse::<Date>().unwrap()), now)
                .unwrap();
            task.set_notes(&format!("2 litres\nSee {NOTE_LINK}\n"), now)
                .unwrap();
        }
        let later = at("2026-12-26T08:00:00Z");
        match status {
            TaskStatus::Inbox => {}
            TaskStatus::Next | TaskStatus::Waiting | TaskStatus::Someday => {
                task.move_to(status, later).unwrap();
            }
            TaskStatus::Done => task.complete(later).unwrap(),
            TaskStatus::Archived => task.archive("no longer needed", later).unwrap(),
        }
        task
    }

    fn round_trip(task: &Task) -> Task {
        let text = task.to_markdown();
        Task::from_markdown(&text).unwrap_or_else(|error| panic!("{error}\n---\n{text}"))
    }

    fn file(front: &str) -> String {
        format!("+++\n{front}+++\n")
    }

    fn with_line(base: &str, old: &str, new: &str) -> String {
        assert!(base.contains(old), "{old:?} not in base");
        base.replace(old, new)
    }

    fn field_error(text: &str, expected_field: &str) {
        match Task::from_markdown(text) {
            Err(TaskFileError::InvalidField { field, .. }) => assert_eq!(field, expected_field),
            other => panic!("expected InvalidField({expected_field}), got {other:?}"),
        }
    }

    // --- writing ------------------------------------------------------------

    #[test]
    fn minimal_task_is_written_compactly() {
        assert_eq!(
            new_task("Buy milk").to_markdown(),
            format!("+++\n{MINIMAL}+++\n")
        );
    }

    #[test]
    fn fully_populated_task_has_the_documented_layout() {
        let mut task = new_task("Buy oat milk");
        let now = at("2026-12-25T12:00:00Z");
        task.set_project(Some(ProjectId::parse(PROJECT).unwrap()), now)
            .unwrap();
        task.set_due(Some("2026-12-31".parse().unwrap()), now)
            .unwrap();
        task.set_notes(
            &format!("2 litres, the barista kind.\nSee {NOTE_LINK}\n"),
            now,
        )
        .unwrap();
        task.complete(now).unwrap();
        task.archive("no longer needed", at("2026-12-26T08:00:00Z"))
            .unwrap();

        let expected = format!(
            "\
+++
id = \"{ID}\"
title = \"Buy oat milk\"
status = \"archived\"
project = \"{PROJECT}\"
due = 2026-12-31
created_at = 2026-12-25T10:30:00Z
updated_at = 2026-12-26T08:00:00Z
completed_at = 2026-12-25T12:00:00Z
archived_at = 2026-12-26T08:00:00Z
archive_reason = \"no longer needed\"
+++

2 litres, the barista kind.
See {NOTE_LINK}
"
        );
        assert_eq!(task.to_markdown(), expected);
    }

    #[test]
    fn optional_keys_are_omitted_when_unset() {
        let text = new_task("Buy milk").to_markdown();
        for key in [
            "project",
            "due",
            "completed_at",
            "archived_at",
            "archive_reason",
        ] {
            assert!(!text.contains(key), "{key} should be omitted:\n{text}");
        }
    }

    // --- round trips --------------------------------------------------------

    #[test]
    fn every_status_round_trips_plain_and_decorated() {
        for status in TaskStatus::ALL {
            for decorated in [false, true] {
                let task = task_in(status, decorated);
                assert_eq!(round_trip(&task), task, "{status:?} decorated={decorated}");
            }
        }
    }

    #[test]
    fn archived_after_done_round_trips_with_both_timestamps() {
        let mut task = task_in(TaskStatus::Done, true);
        task.archive("cleanup", at("2026-12-27T08:00:00Z")).unwrap();
        let back = round_trip(&task);
        assert_eq!(back, task);
        assert!(back.completed_at().is_some() && back.archived_at().is_some());
    }

    #[test]
    fn reopened_task_round_trips() {
        let mut task = task_in(TaskStatus::Archived, true);
        task.reopen(TaskStatus::Next, at("2026-12-28T08:00:00Z"))
            .unwrap();
        assert_eq!(round_trip(&task), task);
    }

    #[test]
    fn notes_round_trip_exactly() {
        for notes in [
            "",
            "one line",
            "ends with newline\n",
            "two\nlines\n",
            "\nstarts with a blank line",
            "\n\n\nmany blank lines first",
            "windows\r\nline breaks\r\n",
            "\r\nstarts with crlf",
            "+++\nlooks like a delimiter\n+++\n",
            "links to [[nte_01j8x9q8r0s2t4u6v8w0x2y4z6]] and [[tsk_01j8x9k2m4n6p8q0r2s4t6v8w0]]",
            "고요 \u{1F33F}",
            "trailing spaces   \n  ",
        ] {
            let mut task = new_task("Buy milk");
            task.set_notes(notes, at("2026-12-25T11:00:00Z")).unwrap();
            assert_eq!(round_trip(&task).notes(), notes, "{notes:?}");
        }
    }

    #[test]
    fn awkward_titles_round_trip() {
        let long = "x".repeat(10_000);
        for title in [
            "say \"hi\": #1 \\",
            "it's 'quoted'",
            "key = value",
            "[table]",
            "+++",
            "tab\tinside",
            "bell\u{7}char",
            "고요 \u{1F33F}",
            "line # not a comment",
            long.as_str(),
        ] {
            let task = new_task(title);
            assert_eq!(round_trip(&task).title(), title, "{title:?}");
        }
    }

    #[test]
    fn archive_reason_with_awkward_characters_round_trips() {
        let mut task = new_task("Buy milk");
        task.archive("\"quoted\": # not a comment \\", at("2026-12-26T08:00:00Z"))
            .unwrap();
        assert_eq!(round_trip(&task), task);
    }

    #[test]
    fn writing_twice_gives_identical_text() {
        let task = task_in(TaskStatus::Archived, true);
        let once = task.to_markdown();
        assert_eq!(round_trip(&task).to_markdown(), once);
    }

    // --- reading hand-written files ----------------------------------------

    #[test]
    fn minimal_file_is_read() {
        let task = Task::from_markdown(&file(MINIMAL)).unwrap();
        assert_eq!(task.id().to_string(), ID);
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.status(), TaskStatus::Inbox);
        assert_eq!(task.notes(), "");
        assert!(task.project_id().is_none() && task.due().is_none());
    }

    #[test]
    fn comments_blank_lines_and_key_order_do_not_matter() {
        let text = "\
+++
# edited by hand

updated_at = 2026-12-25T10:30:00Z   # same as created
created_at = 2026-12-25T10:30:00Z

status = \"next\"
title = 'Buy milk'
due = 2026-12-31
id = \"tsk_01j8x9k2m4n6p8q0r2s4t6v8w0\"
+++

body
";
        let task = Task::from_markdown(text).unwrap();
        assert_eq!(task.status(), TaskStatus::Next);
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.due(), Some("2026-12-31".parse().unwrap()));
        assert_eq!(task.notes(), "body\n");
    }

    #[test]
    fn crlf_files_are_read() {
        let text = format!("+++\n{MINIMAL}+++\n\nbody\n").replace('\n', "\r\n");
        let task = Task::from_markdown(&text).unwrap();
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.notes(), "body\r\n");
    }

    #[test]
    fn titles_are_cleaned_like_the_normal_api() {
        let text = file(&with_line(MINIMAL, "\"Buy milk\"", "\"  Buy milk  \""));
        assert_eq!(Task::from_markdown(&text).unwrap().title(), "Buy milk");
    }

    // --- rejections ---------------------------------------------------------

    #[test]
    fn text_without_front_matter_is_rejected() {
        assert_eq!(
            Task::from_markdown("just some text"),
            Err(TaskFileError::MissingFrontMatter)
        );
        assert_eq!(
            Task::from_markdown(""),
            Err(TaskFileError::MissingFrontMatter)
        );
    }

    #[test]
    fn unclosed_front_matter_is_rejected() {
        assert_eq!(
            Task::from_markdown(&format!("+++\n{MINIMAL}")),
            Err(TaskFileError::UnclosedFrontMatter)
        );
    }

    #[test]
    fn broken_toml_is_rejected() {
        for front in [
            "title = \n",
            "title = \"unterminated\n",
            "= 5\n",
            "id id id\n",
        ] {
            assert!(
                matches!(
                    Task::from_markdown(&file(front)),
                    Err(TaskFileError::InvalidToml(_))
                ),
                "{front:?}"
            );
        }
    }

    #[test]
    fn missing_required_keys_are_rejected() {
        for key in ["id", "title", "status", "created_at", "updated_at"] {
            let front: String = MINIMAL
                .lines()
                .filter(|line| !line.starts_with(key))
                .map(|line| format!("{line}\n"))
                .collect();
            assert!(
                matches!(
                    Task::from_markdown(&file(&front)),
                    Err(TaskFileError::InvalidToml(_))
                ),
                "missing {key}"
            );
        }
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let text = file(&format!("{MINIMAL}colour = \"red\"\n"));
        match Task::from_markdown(&text) {
            Err(TaskFileError::InvalidToml(message)) => assert!(message.contains("colour")),
            other => panic!("expected InvalidToml, got {other:?}"),
        }
    }

    #[test]
    fn wrong_id_prefixes_are_rejected() {
        field_error(&file(&with_line(MINIMAL, ID, PROJECT)), "id");
        field_error(&file(&with_line(MINIMAL, ID, "tsk_nope")), "id");
        let text = file(&format!("{MINIMAL}project = \"{ID}\"\n"));
        field_error(&text, "project");
    }

    #[test]
    fn unknown_status_is_rejected() {
        for status in ["later", "Inbox", ""] {
            let text = file(&with_line(MINIMAL, "\"inbox\"", &format!("\"{status}\"")));
            field_error(&text, "status");
        }
    }

    #[test]
    fn bad_dates_and_timestamps_are_rejected() {
        // A datetime where only a date is allowed, and the reverse.
        field_error(
            &file(&format!("{MINIMAL}due = 2026-12-31T10:00:00Z\n")),
            "due",
        );
        field_error(
            &file(&with_line(
                MINIMAL,
                "created_at = 2026-12-25T10:30:00Z",
                "created_at = 2026-12-25",
            )),
            "created_at",
        );
        // Offsets, local times and fractions are not our on-disk form.
        for bad in [
            "2026-12-25T10:30:00+01:00",
            "2026-12-25T10:30:00",
            "2026-12-25T10:30:00.5Z",
        ] {
            let text = file(&with_line(
                MINIMAL,
                "updated_at = 2026-12-25T10:30:00Z",
                &format!("updated_at = {bad}"),
            ));
            field_error(&text, "updated_at");
        }
    }

    #[test]
    fn impossible_calendar_values_are_rejected() {
        for front in [
            format!("{MINIMAL}due = 2026-02-30\n"),
            format!("{MINIMAL}due = 2026-13-01\n"),
            with_line(MINIMAL, "10:30:00Z\nupdated", "25:30:00Z\nupdated"),
        ] {
            assert!(Task::from_markdown(&file(&front)).is_err(), "{front}");
        }
    }

    #[test]
    fn wrong_value_types_are_rejected() {
        for front in [
            format!("{MINIMAL}due = \"2026-12-31\"\n"),
            with_line(MINIMAL, "\"Buy milk\"", "42"),
            with_line(MINIMAL, "\"inbox\"", "true"),
        ] {
            assert!(
                matches!(
                    Task::from_markdown(&file(&front)),
                    Err(TaskFileError::InvalidToml(_))
                ),
                "{front}"
            );
        }
    }

    #[test]
    fn empty_and_multiline_titles_are_rejected() {
        let blank = file(&with_line(MINIMAL, "\"Buy milk\"", "\"   \""));
        assert_eq!(
            Task::from_markdown(&blank),
            Err(TaskFileError::Rule(crate::TaskError::EmptyTitle))
        );
        let multiline = file(&with_line(MINIMAL, "\"Buy milk\"", "\"a\\nb\""));
        assert_eq!(
            Task::from_markdown(&multiline),
            Err(TaskFileError::Rule(crate::TaskError::MultilineTitle))
        );
    }

    #[test]
    fn inconsistent_lifecycle_is_rejected() {
        let done_without_time = file(&with_line(MINIMAL, "\"inbox\"", "\"done\""));
        assert_eq!(
            Task::from_markdown(&done_without_time),
            Err(TaskFileError::Inconsistent("done task needs completed_at"))
        );

        let archived_without_reason = file(&format!(
            "{}archived_at = 2026-12-26T08:00:00Z\n",
            with_line(MINIMAL, "\"inbox\"", "\"archived\"")
        ));
        assert_eq!(
            Task::from_markdown(&archived_without_reason),
            Err(TaskFileError::Inconsistent(
                "archived task needs archive_reason"
            ))
        );

        let inbox_with_completed = file(&format!("{MINIMAL}completed_at = 2026-12-26T08:00:00Z\n"));
        assert!(matches!(
            Task::from_markdown(&inbox_with_completed),
            Err(TaskFileError::Inconsistent(_))
        ));
    }

    #[test]
    fn updated_before_created_is_rejected() {
        let text = file(&with_line(
            MINIMAL,
            "updated_at = 2026-12-25T10:30:00Z",
            "updated_at = 2026-12-25T10:29:59Z",
        ));
        assert_eq!(
            Task::from_markdown(&text),
            Err(TaskFileError::Inconsistent(
                "updated_at is earlier than created_at"
            ))
        );
    }
}
