//! The [`Task`] model and its lifecycle rules.
//!
//! # Status transitions
//!
//! "Open" statuses are `Inbox`, `Next`, `Waiting` and `Someday`.
//!
//! | Action                     | Allowed from            | Result                       |
//! | :------------------------- | :---------------------- | :--------------------------- |
//! | `move_to(open status)`     | any open status         | that open status             |
//! | `complete`                 | any open status         | `Done` (sets `completed_at`) |
//! | `archive(reason)`          | every status but `Archived` | `Archived` (sets `archived_at`, `archive_reason`) |
//! | `reopen(open status)`      | `Done`, `Archived`      | that open status             |
//! | `rename` / `set_notes` / `set_project` / `set_due` | every status but `Archived` | unchanged status |
//!
//! The due date (`due`) is plain data: completing, archiving and reopening
//! never change it.
//!
//! `Archived` is frozen: the only way out is an explicit `reopen`. Reopening
//! clears `completed_at`, `archived_at` and `archive_reason`, because the task
//! is live again; the entity ID never changes.

use std::str::FromStr;

use crate::date::Date;
use crate::error::{TaskError, TaskFileError};
use crate::id::{ProjectId, TaskId};
use crate::time::Timestamp;
use crate::validate::{clean_archive_reason, clean_title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    Inbox,
    Next,
    Waiting,
    Someday,
    Done,
    Archived,
}

impl TaskStatus {
    pub const ALL: [TaskStatus; 6] = [
        Self::Inbox,
        Self::Next,
        Self::Waiting,
        Self::Someday,
        Self::Done,
        Self::Archived,
    ];

    /// Stable on-disk name. Never rename these: existing files depend on them.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Next => "next",
            Self::Waiting => "waiting",
            Self::Someday => "someday",
            Self::Done => "done",
            Self::Archived => "archived",
        }
    }

    /// Open = still a live GTD item (not completed, not archived).
    pub fn is_open(self) -> bool {
        matches!(
            self,
            Self::Inbox | Self::Next | Self::Waiting | Self::Someday
        )
    }
}

impl FromStr for TaskStatus {
    type Err = TaskError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == s)
            .ok_or_else(|| TaskError::UnknownStatus(s.to_string()))
    }
}

/// A single GTD task. Fields are private so every change goes through a
/// method that enforces the rules above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    id: TaskId,
    title: String,
    status: TaskStatus,
    project_id: Option<ProjectId>,
    due: Option<Date>,
    notes: String,
    created_at: Timestamp,
    updated_at: Timestamp,
    completed_at: Option<Timestamp>,
    archived_at: Option<Timestamp>,
    archive_reason: Option<String>,
}

/// Raw field values read from storage, before any rule has been checked.
/// Only [`Task::from_parts`] turns this into a [`Task`].
pub(crate) struct TaskParts {
    pub id: TaskId,
    pub title: String,
    pub status: TaskStatus,
    pub project_id: Option<ProjectId>,
    pub due: Option<Date>,
    pub notes: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub completed_at: Option<Timestamp>,
    pub archived_at: Option<Timestamp>,
    pub archive_reason: Option<String>,
}

impl Task {
    /// Rebuild a task from stored fields, enforcing the same lifecycle rules
    /// the transition methods keep, so a corrupt or hand-edited file can never
    /// produce a task that could not exist through the normal API.
    pub(crate) fn from_parts(parts: TaskParts) -> Result<Self, TaskFileError> {
        let TaskParts {
            id,
            title,
            status,
            project_id,
            due,
            notes,
            created_at,
            updated_at,
            completed_at,
            archived_at,
            archive_reason,
        } = parts;

        check_lifecycle(status, completed_at, archived_at, archive_reason.as_deref())?;
        if updated_at < created_at {
            return Err(TaskFileError::Inconsistent(
                "updated_at is earlier than created_at",
            ));
        }
        let archive_reason = archive_reason
            .as_deref()
            .map(clean_archive_reason)
            .transpose()?;

        Ok(Self {
            id,
            title: clean_title(&title)?,
            status,
            project_id,
            due,
            notes,
            created_at,
            updated_at,
            completed_at,
            archived_at,
            archive_reason,
        })
    }

    /// A new task always starts in the inbox. The caller supplies the ID and
    /// the time; this function never reads the clock.
    pub fn new(id: TaskId, title: &str, now: Timestamp) -> Result<Self, TaskError> {
        Ok(Self {
            id,
            title: clean_title(title)?,
            status: TaskStatus::Inbox,
            project_id: None,
            due: None,
            notes: String::new(),
            created_at: now,
            updated_at: now,
            completed_at: None,
            archived_at: None,
            archive_reason: None,
        })
    }

    pub fn id(&self) -> &TaskId {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn status(&self) -> TaskStatus {
        self.status
    }

    pub fn project_id(&self) -> Option<&ProjectId> {
        self.project_id.as_ref()
    }

    pub fn due(&self) -> Option<Date> {
        self.due
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }

    pub fn completed_at(&self) -> Option<Timestamp> {
        self.completed_at
    }

    pub fn archived_at(&self) -> Option<Timestamp> {
        self.archived_at
    }

    pub fn archive_reason(&self) -> Option<&str> {
        self.archive_reason.as_deref()
    }

    pub fn is_archived(&self) -> bool {
        self.status == TaskStatus::Archived
    }

    // --- status transitions -------------------------------------------------

    /// Move between open lists (inbox / next / waiting / someday).
    /// Use [`Task::complete`] / [`Task::archive`] for the other statuses.
    pub fn move_to(&mut self, target: TaskStatus, now: Timestamp) -> Result<(), TaskError> {
        if !target.is_open() {
            return Err(self.not_allowed(match target {
                TaskStatus::Done => "move to done (use complete)",
                _ => "move to archived (use archive)",
            }));
        }
        if !self.status.is_open() {
            return Err(self.not_allowed("move"));
        }
        self.status = target;
        self.touch(now);
        Ok(())
    }

    pub fn complete(&mut self, now: Timestamp) -> Result<(), TaskError> {
        if !self.status.is_open() {
            return Err(self.not_allowed("complete"));
        }
        self.status = TaskStatus::Done;
        self.completed_at = Some(now);
        self.touch(now);
        Ok(())
    }

    /// Archive keeps the task (and its ID) forever; it only records why.
    pub fn archive(&mut self, reason: &str, now: Timestamp) -> Result<(), TaskError> {
        if self.is_archived() {
            return Err(self.not_allowed("archive"));
        }
        let reason = clean_archive_reason(reason)?;
        self.status = TaskStatus::Archived;
        self.archived_at = Some(now);
        self.archive_reason = Some(reason);
        self.touch(now);
        Ok(())
    }

    /// Bring a `Done` or `Archived` task back into an open list.
    pub fn reopen(&mut self, target: TaskStatus, now: Timestamp) -> Result<(), TaskError> {
        if self.status.is_open() {
            return Err(self.not_allowed("reopen"));
        }
        if !target.is_open() {
            return Err(self.not_allowed("reopen into a non-open status"));
        }
        self.status = target;
        self.completed_at = None;
        self.archived_at = None;
        self.archive_reason = None;
        self.touch(now);
        Ok(())
    }

    // --- edits --------------------------------------------------------------

    pub fn rename(&mut self, title: &str, now: Timestamp) -> Result<(), TaskError> {
        self.ensure_editable("rename")?;
        self.title = clean_title(title)?;
        self.touch(now);
        Ok(())
    }

    pub fn set_notes(&mut self, notes: &str, now: Timestamp) -> Result<(), TaskError> {
        self.ensure_editable("edit notes of")?;
        self.notes = notes.to_string();
        self.touch(now);
        Ok(())
    }

    /// Link to a project, or pass `None` to detach. Whether the project
    /// actually exists is checked by the command layer, not here.
    pub fn set_project(
        &mut self,
        project_id: Option<ProjectId>,
        now: Timestamp,
    ) -> Result<(), TaskError> {
        self.ensure_editable("change project of")?;
        self.project_id = project_id;
        self.touch(now);
        Ok(())
    }

    /// Set or clear (`None`) the due date.
    pub fn set_due(&mut self, due: Option<Date>, now: Timestamp) -> Result<(), TaskError> {
        self.ensure_editable("change due date of")?;
        self.due = due;
        self.touch(now);
        Ok(())
    }

    // --- helpers ------------------------------------------------------------

    fn touch(&mut self, now: Timestamp) {
        self.updated_at = now;
    }

    fn ensure_editable(&self, action: &'static str) -> Result<(), TaskError> {
        if self.is_archived() {
            Err(self.not_allowed(action))
        } else {
            Ok(())
        }
    }

    fn not_allowed(&self, action: &'static str) -> TaskError {
        TaskError::NotAllowed {
            status: self.status.as_str(),
            action,
        }
    }
}

/// Which of `completed_at` / `archived_at` / `archive_reason` each status allows.
fn check_lifecycle(
    status: TaskStatus,
    completed_at: Option<Timestamp>,
    archived_at: Option<Timestamp>,
    archive_reason: Option<&str>,
) -> Result<(), TaskFileError> {
    let problem = match status {
        _ if status.is_open()
            && (completed_at.is_some() || archived_at.is_some() || archive_reason.is_some()) =>
        {
            Some("open task must not have completed_at, archived_at or archive_reason")
        }
        TaskStatus::Done if completed_at.is_none() => Some("done task needs completed_at"),
        TaskStatus::Done if archived_at.is_some() || archive_reason.is_some() => {
            Some("done task must not have archived_at or archive_reason")
        }
        TaskStatus::Archived if archived_at.is_none() => Some("archived task needs archived_at"),
        TaskStatus::Archived if archive_reason.is_none() => {
            Some("archived task needs archive_reason")
        }
        _ => None,
    };
    match problem {
        Some(problem) => Err(TaskFileError::Inconsistent(problem)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0";
    const PROJECT: &str = "prj_01j8x9n5p7q9r1s3t5v7w9x1y3";

    fn ts(seconds: i64) -> Timestamp {
        Timestamp::from_unix_seconds(seconds)
    }

    fn new_task() -> Task {
        Task::new(TaskId::parse(ID).unwrap(), "Buy milk", ts(100)).unwrap()
    }

    /// Build a task that is in `status`, using only the public API.
    fn task_in(status: TaskStatus) -> Task {
        let mut task = new_task();
        match status {
            TaskStatus::Inbox => {}
            TaskStatus::Next | TaskStatus::Waiting | TaskStatus::Someday => {
                task.move_to(status, ts(200)).unwrap();
            }
            TaskStatus::Done => task.complete(ts(200)).unwrap(),
            TaskStatus::Archived => task.archive("obsolete", ts(200)).unwrap(),
        }
        assert_eq!(task.status(), status);
        task
    }

    #[test]
    fn status_names_round_trip() {
        for status in TaskStatus::ALL {
            assert_eq!(status.as_str().parse::<TaskStatus>(), Ok(status));
        }
    }

    #[test]
    fn unknown_status_is_rejected() {
        assert_eq!(
            "later".parse::<TaskStatus>(),
            Err(TaskError::UnknownStatus("later".into()))
        );
        assert!("Inbox".parse::<TaskStatus>().is_err());
    }

    #[test]
    fn new_task_starts_in_inbox_with_clean_title() {
        let task = Task::new(TaskId::parse(ID).unwrap(), "  Buy milk ", ts(100)).unwrap();
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.status(), TaskStatus::Inbox);
        assert_eq!(task.created_at(), ts(100));
        assert_eq!(task.updated_at(), ts(100));
        assert!(task.project_id().is_none());
        assert!(task.completed_at().is_none() && task.archived_at().is_none());
    }

    #[test]
    fn new_task_rejects_bad_titles() {
        let id = || TaskId::parse(ID).unwrap();
        assert_eq!(Task::new(id(), "  ", ts(1)), Err(TaskError::EmptyTitle));
        assert_eq!(
            Task::new(id(), "a\nb", ts(1)),
            Err(TaskError::MultilineTitle)
        );
    }

    #[test]
    fn move_to_works_between_all_open_statuses() {
        let open: Vec<_> = TaskStatus::ALL
            .into_iter()
            .filter(|s| s.is_open())
            .collect();
        for from in &open {
            for to in &open {
                let mut task = task_in(*from);
                task.move_to(*to, ts(300)).unwrap();
                assert_eq!(task.status(), *to);
                assert_eq!(task.updated_at(), ts(300));
            }
        }
    }

    #[test]
    fn move_to_rejects_done_and_archived_targets() {
        for target in [TaskStatus::Done, TaskStatus::Archived] {
            let mut task = task_in(TaskStatus::Inbox);
            assert!(task.move_to(target, ts(300)).is_err());
            assert_eq!(task.status(), TaskStatus::Inbox);
        }
    }

    #[test]
    fn move_to_is_rejected_from_done_and_archived() {
        for from in [TaskStatus::Done, TaskStatus::Archived] {
            let mut task = task_in(from);
            assert!(task.move_to(TaskStatus::Next, ts(300)).is_err());
            assert_eq!(task.status(), from);
        }
    }

    #[test]
    fn complete_is_allowed_only_from_open_statuses() {
        for from in TaskStatus::ALL {
            let mut task = task_in(from);
            let result = task.complete(ts(300));
            if from.is_open() {
                result.unwrap();
                assert_eq!(task.status(), TaskStatus::Done);
                assert_eq!(task.completed_at(), Some(ts(300)));
            } else {
                assert!(result.is_err(), "complete from {from:?} should fail");
                assert_eq!(task.status(), from);
            }
        }
    }

    #[test]
    fn archive_is_allowed_from_everything_but_archived() {
        for from in TaskStatus::ALL {
            let mut task = task_in(from);
            let result = task.archive("not needed", ts(300));
            if from == TaskStatus::Archived {
                assert!(result.is_err());
            } else {
                result.unwrap();
                assert_eq!(task.status(), TaskStatus::Archived);
                assert_eq!(task.archived_at(), Some(ts(300)));
                assert_eq!(task.archive_reason(), Some("not needed"));
            }
        }
    }

    #[test]
    fn archive_requires_a_reason_and_changes_nothing_without_one() {
        let mut task = task_in(TaskStatus::Next);
        assert_eq!(
            task.archive("  ", ts(300)),
            Err(TaskError::EmptyArchiveReason)
        );
        assert_eq!(task.status(), TaskStatus::Next);
        assert!(task.archived_at().is_none());
        assert_eq!(task.updated_at(), ts(200));
    }

    #[test]
    fn archiving_a_done_task_keeps_completed_at() {
        let mut task = task_in(TaskStatus::Done);
        task.archive("cleanup", ts(300)).unwrap();
        assert_eq!(task.completed_at(), Some(ts(200)));
        assert_eq!(task.archived_at(), Some(ts(300)));
    }

    #[test]
    fn archived_task_keeps_id_and_data() {
        let mut task = new_task();
        task.set_project(Some(ProjectId::parse(PROJECT).unwrap()), ts(150))
            .unwrap();
        task.archive("cancelled", ts(300)).unwrap();
        assert_eq!(task.id().to_string(), ID);
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.project_id().unwrap().to_string(), PROJECT);
        assert_eq!(task.created_at(), ts(100));
    }

    #[test]
    fn reopen_is_allowed_only_from_done_and_archived() {
        for from in TaskStatus::ALL {
            let mut task = task_in(from);
            let result = task.reopen(TaskStatus::Next, ts(400));
            if from.is_open() {
                assert!(result.is_err(), "reopen from {from:?} should fail");
            } else {
                result.unwrap();
                assert_eq!(task.status(), TaskStatus::Next);
                assert!(task.completed_at().is_none());
                assert!(task.archived_at().is_none());
                assert!(task.archive_reason().is_none());
                assert_eq!(task.updated_at(), ts(400));
            }
        }
    }

    #[test]
    fn reopen_rejects_non_open_targets() {
        let mut task = task_in(TaskStatus::Done);
        assert!(task.reopen(TaskStatus::Done, ts(400)).is_err());
        assert!(task.reopen(TaskStatus::Archived, ts(400)).is_err());
        assert_eq!(task.status(), TaskStatus::Done);
    }

    #[test]
    fn edits_work_on_open_and_done_tasks() {
        for from in [TaskStatus::Inbox, TaskStatus::Done] {
            let mut task = task_in(from);
            task.rename(" Buy oat milk ", ts(300)).unwrap();
            task.set_notes("2 litres", ts(310)).unwrap();
            task.set_project(Some(ProjectId::parse(PROJECT).unwrap()), ts(320))
                .unwrap();
            assert_eq!(task.title(), "Buy oat milk");
            assert_eq!(task.notes(), "2 litres");
            assert!(task.project_id().is_some());
            assert_eq!(task.updated_at(), ts(320));
            task.set_project(None, ts(330)).unwrap();
            assert!(task.project_id().is_none());
        }
    }

    fn due(text: &str) -> Option<Date> {
        Some(text.parse().unwrap())
    }

    #[test]
    fn new_task_has_no_due_date() {
        assert_eq!(new_task().due(), None);
    }

    #[test]
    fn due_date_can_be_set_and_cleared() {
        for from in [TaskStatus::Inbox, TaskStatus::Next, TaskStatus::Done] {
            let mut task = task_in(from);
            task.set_due(due("2026-12-31"), ts(300)).unwrap();
            assert_eq!(task.due(), due("2026-12-31"));
            assert_eq!(task.updated_at(), ts(300));
            task.set_due(None, ts(310)).unwrap();
            assert_eq!(task.due(), None);
            assert_eq!(task.updated_at(), ts(310));
        }
    }

    #[test]
    fn archived_tasks_cannot_change_due_date() {
        let mut task = new_task();
        task.set_due(due("2026-12-31"), ts(150)).unwrap();
        task.archive("cancelled", ts(200)).unwrap();
        assert!(task.set_due(None, ts(300)).is_err());
        assert_eq!(task.due(), due("2026-12-31"));
        assert_eq!(task.updated_at(), ts(200));
    }

    #[test]
    fn due_date_survives_complete_archive_and_reopen() {
        let mut task = new_task();
        task.set_due(due("2026-12-31"), ts(150)).unwrap();
        task.complete(ts(200)).unwrap();
        assert_eq!(task.due(), due("2026-12-31"));
        task.archive("cleanup", ts(250)).unwrap();
        assert_eq!(task.due(), due("2026-12-31"));
        task.reopen(TaskStatus::Next, ts(300)).unwrap();
        assert_eq!(task.due(), due("2026-12-31"));
    }

    #[test]
    fn failed_rename_leaves_task_unchanged() {
        let mut task = new_task();
        assert_eq!(task.rename("", ts(300)), Err(TaskError::EmptyTitle));
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.updated_at(), ts(100));
    }

    #[test]
    fn archived_tasks_cannot_be_edited() {
        let mut task = task_in(TaskStatus::Archived);
        assert!(task.rename("New", ts(300)).is_err());
        assert!(task.set_notes("x", ts(300)).is_err());
        assert!(task.set_project(None, ts(300)).is_err());
        assert!(task.set_due(None, ts(300)).is_err());
        assert_eq!(task.title(), "Buy milk");
    }

    #[test]
    fn not_allowed_error_reads_well() {
        let mut task = task_in(TaskStatus::Archived);
        let err = task.complete(ts(300)).unwrap_err();
        assert_eq!(err.to_string(), "cannot complete (status is archived)");
    }

    // --- from_parts ---------------------------------------------------------

    fn parts(status: TaskStatus) -> TaskParts {
        let (completed_at, archived_at, archive_reason) = match status {
            TaskStatus::Done => (Some(ts(200)), None, None),
            TaskStatus::Archived => (None, Some(ts(300)), Some("obsolete".to_string())),
            _ => (None, None, None),
        };
        TaskParts {
            id: TaskId::parse(ID).unwrap(),
            title: "Buy milk".into(),
            status,
            project_id: None,
            due: None,
            notes: String::new(),
            created_at: ts(100),
            updated_at: ts(300),
            completed_at,
            archived_at,
            archive_reason,
        }
    }

    fn inconsistent(parts: TaskParts) -> &'static str {
        match Task::from_parts(parts) {
            Err(TaskFileError::Inconsistent(problem)) => problem,
            other => panic!("expected Inconsistent, got {other:?}"),
        }
    }

    #[test]
    fn from_parts_accepts_a_consistent_task_in_every_status() {
        for status in TaskStatus::ALL {
            let task = Task::from_parts(parts(status)).unwrap();
            assert_eq!(task.status(), status);
            assert_eq!(task.title(), "Buy milk");
        }
    }

    #[test]
    fn from_parts_keeps_every_field() {
        let mut p = parts(TaskStatus::Archived);
        p.project_id = Some(ProjectId::parse(PROJECT).unwrap());
        p.due = due("2026-12-31");
        p.notes = "2 litres".into();
        p.completed_at = Some(ts(200));
        let task = Task::from_parts(p).unwrap();
        assert_eq!(task.project_id().unwrap().to_string(), PROJECT);
        assert_eq!(task.due(), due("2026-12-31"));
        assert_eq!(task.notes(), "2 litres");
        assert_eq!(task.completed_at(), Some(ts(200)));
        assert_eq!(task.archived_at(), Some(ts(300)));
        assert_eq!(task.archive_reason(), Some("obsolete"));
        assert_eq!(task.created_at(), ts(100));
        assert_eq!(task.updated_at(), ts(300));
    }

    #[test]
    fn from_parts_cleans_title_and_reason_like_the_normal_api() {
        let mut p = parts(TaskStatus::Archived);
        p.title = "  Buy milk ".into();
        p.archive_reason = Some(" obsolete ".into());
        let task = Task::from_parts(p).unwrap();
        assert_eq!(task.title(), "Buy milk");
        assert_eq!(task.archive_reason(), Some("obsolete"));
    }

    #[test]
    fn from_parts_rejects_bad_titles_and_reasons() {
        let mut p = parts(TaskStatus::Inbox);
        p.title = " ".into();
        assert_eq!(
            Task::from_parts(p),
            Err(TaskFileError::Rule(TaskError::EmptyTitle))
        );

        let mut p = parts(TaskStatus::Inbox);
        p.title = "a\nb".into();
        assert_eq!(
            Task::from_parts(p),
            Err(TaskFileError::Rule(TaskError::MultilineTitle))
        );

        let mut p = parts(TaskStatus::Archived);
        p.archive_reason = Some("  ".into());
        assert_eq!(
            Task::from_parts(p),
            Err(TaskFileError::Rule(TaskError::EmptyArchiveReason))
        );
    }

    #[test]
    fn from_parts_rejects_lifecycle_fields_on_open_tasks() {
        for status in [
            TaskStatus::Inbox,
            TaskStatus::Next,
            TaskStatus::Waiting,
            TaskStatus::Someday,
        ] {
            let mut p = parts(status);
            p.completed_at = Some(ts(200));
            inconsistent(p);
            let mut p = parts(status);
            p.archived_at = Some(ts(200));
            inconsistent(p);
            let mut p = parts(status);
            p.archive_reason = Some("why".into());
            inconsistent(p);
        }
    }

    #[test]
    fn from_parts_rejects_done_without_completed_at() {
        let mut p = parts(TaskStatus::Done);
        p.completed_at = None;
        assert_eq!(inconsistent(p), "done task needs completed_at");
    }

    #[test]
    fn from_parts_rejects_archive_fields_on_done_tasks() {
        let mut p = parts(TaskStatus::Done);
        p.archived_at = Some(ts(300));
        inconsistent(p);
        let mut p = parts(TaskStatus::Done);
        p.archive_reason = Some("why".into());
        inconsistent(p);
    }

    #[test]
    fn from_parts_rejects_archived_without_time_or_reason() {
        let mut p = parts(TaskStatus::Archived);
        p.archived_at = None;
        assert_eq!(inconsistent(p), "archived task needs archived_at");
        let mut p = parts(TaskStatus::Archived);
        p.archive_reason = None;
        assert_eq!(inconsistent(p), "archived task needs archive_reason");
    }

    #[test]
    fn from_parts_rejects_updated_before_created() {
        let mut p = parts(TaskStatus::Inbox);
        p.created_at = ts(500);
        p.updated_at = ts(499);
        assert_eq!(inconsistent(p), "updated_at is earlier than created_at");
    }
}
