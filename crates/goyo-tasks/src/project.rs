//! The [`Project`] model: a named outcome that tasks can belong to.
//!
//! Membership is stored on the task (`Task::project_id`), never on the project,
//! so there is exactly one source of truth.
//!
//! # Status transitions
//!
//! "Open" statuses are `Active` and `Someday`. The rules mirror tasks:
//!
//! | Action              | Allowed from                | Result |
//! | :------------------ | :-------------------------- | :----- |
//! | `move_to(open)`     | `Active`, `Someday`         | that open status |
//! | `complete`          | `Active`, `Someday`         | `Done` |
//! | `archive(reason)`   | every status but `Archived` | `Archived` |
//! | `reopen(open)`      | `Done`, `Archived`          | that open status |
//! | `rename` / `set_notes` | every status but `Archived` | unchanged |
//!
//! Whether a project may be completed while it still has open tasks is a
//! cross-entity rule and is handled by the command layer.

use std::str::FromStr;

use crate::error::TaskError;
use crate::id::ProjectId;
use crate::time::Timestamp;
use crate::validate::{clean_archive_reason, clean_title};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectStatus {
    Active,
    Someday,
    Done,
    Archived,
}

impl ProjectStatus {
    pub const ALL: [ProjectStatus; 4] = [Self::Active, Self::Someday, Self::Done, Self::Archived];

    /// Stable on-disk name. Never rename these: existing files depend on them.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Someday => "someday",
            Self::Done => "done",
            Self::Archived => "archived",
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Self::Active | Self::Someday)
    }
}

impl FromStr for ProjectStatus {
    type Err = TaskError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == s)
            .ok_or_else(|| TaskError::UnknownStatus(s.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    id: ProjectId,
    title: String,
    status: ProjectStatus,
    notes: String,
    created_at: Timestamp,
    updated_at: Timestamp,
    completed_at: Option<Timestamp>,
    archived_at: Option<Timestamp>,
    archive_reason: Option<String>,
}

impl Project {
    /// A new project starts `Active`. Caller supplies the ID and the time.
    pub fn new(id: ProjectId, title: &str, now: Timestamp) -> Result<Self, TaskError> {
        Ok(Self {
            id,
            title: clean_title(title)?,
            status: ProjectStatus::Active,
            notes: String::new(),
            created_at: now,
            updated_at: now,
            completed_at: None,
            archived_at: None,
            archive_reason: None,
        })
    }

    pub fn id(&self) -> &ProjectId {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn status(&self) -> ProjectStatus {
        self.status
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
        self.status == ProjectStatus::Archived
    }

    // --- status transitions -------------------------------------------------

    /// Switch between `Active` and `Someday`.
    pub fn move_to(&mut self, target: ProjectStatus, now: Timestamp) -> Result<(), TaskError> {
        if !target.is_open() {
            return Err(self.not_allowed(match target {
                ProjectStatus::Done => "move to done (use complete)",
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
        self.status = ProjectStatus::Done;
        self.completed_at = Some(now);
        self.touch(now);
        Ok(())
    }

    pub fn archive(&mut self, reason: &str, now: Timestamp) -> Result<(), TaskError> {
        if self.is_archived() {
            return Err(self.not_allowed("archive"));
        }
        let reason = clean_archive_reason(reason)?;
        self.status = ProjectStatus::Archived;
        self.archived_at = Some(now);
        self.archive_reason = Some(reason);
        self.touch(now);
        Ok(())
    }

    pub fn reopen(&mut self, target: ProjectStatus, now: Timestamp) -> Result<(), TaskError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "prj_01j8x9n5p7q9r1s3t5v7w9x1y3";

    fn ts(seconds: i64) -> Timestamp {
        Timestamp::from_unix_seconds(seconds)
    }

    fn new_project() -> Project {
        Project::new(ProjectId::parse(ID).unwrap(), "Plan trip", ts(100)).unwrap()
    }

    fn project_in(status: ProjectStatus) -> Project {
        let mut project = new_project();
        match status {
            ProjectStatus::Active => {}
            ProjectStatus::Someday => project.move_to(status, ts(200)).unwrap(),
            ProjectStatus::Done => project.complete(ts(200)).unwrap(),
            ProjectStatus::Archived => project.archive("obsolete", ts(200)).unwrap(),
        }
        assert_eq!(project.status(), status);
        project
    }

    #[test]
    fn status_names_round_trip() {
        for status in ProjectStatus::ALL {
            assert_eq!(status.as_str().parse::<ProjectStatus>(), Ok(status));
        }
        assert!("inbox".parse::<ProjectStatus>().is_err());
    }

    #[test]
    fn new_project_is_active_with_clean_title() {
        let project = Project::new(ProjectId::parse(ID).unwrap(), " Plan trip ", ts(100)).unwrap();
        assert_eq!(project.title(), "Plan trip");
        assert_eq!(project.status(), ProjectStatus::Active);
        assert_eq!(project.created_at(), ts(100));
    }

    #[test]
    fn new_project_rejects_bad_titles() {
        let id = || ProjectId::parse(ID).unwrap();
        assert_eq!(Project::new(id(), "", ts(1)), Err(TaskError::EmptyTitle));
        assert_eq!(
            Project::new(id(), "a\nb", ts(1)),
            Err(TaskError::MultilineTitle)
        );
    }

    #[test]
    fn move_to_switches_between_active_and_someday() {
        let mut project = new_project();
        project.move_to(ProjectStatus::Someday, ts(300)).unwrap();
        assert_eq!(project.status(), ProjectStatus::Someday);
        project.move_to(ProjectStatus::Active, ts(310)).unwrap();
        assert_eq!(project.status(), ProjectStatus::Active);
        assert!(project.move_to(ProjectStatus::Done, ts(320)).is_err());
        assert!(project.move_to(ProjectStatus::Archived, ts(320)).is_err());
    }

    #[test]
    fn transitions_follow_the_table_for_every_status() {
        for from in ProjectStatus::ALL {
            let open = from.is_open();

            let mut p = project_in(from);
            assert_eq!(p.complete(ts(300)).is_ok(), open, "complete from {from:?}");

            let mut p = project_in(from);
            assert_eq!(
                p.move_to(ProjectStatus::Someday, ts(300)).is_ok(),
                open,
                "move from {from:?}"
            );

            let mut p = project_in(from);
            assert_eq!(
                p.archive("why", ts(300)).is_ok(),
                from != ProjectStatus::Archived,
                "archive from {from:?}"
            );

            let mut p = project_in(from);
            assert_eq!(
                p.reopen(ProjectStatus::Active, ts(300)).is_ok(),
                !open,
                "reopen from {from:?}"
            );
        }
    }

    #[test]
    fn archive_records_reason_and_time_and_keeps_id() {
        let mut project = new_project();
        project.archive(" shelved ", ts(300)).unwrap();
        assert_eq!(project.archived_at(), Some(ts(300)));
        assert_eq!(project.archive_reason(), Some("shelved"));
        assert_eq!(project.id().to_string(), ID);
    }

    #[test]
    fn archive_requires_a_reason() {
        let mut project = new_project();
        assert_eq!(
            project.archive("", ts(300)),
            Err(TaskError::EmptyArchiveReason)
        );
        assert_eq!(project.status(), ProjectStatus::Active);
    }

    #[test]
    fn reopen_clears_lifecycle_fields() {
        let mut project = project_in(ProjectStatus::Done);
        project.archive("old", ts(300)).unwrap();
        assert!(project.completed_at().is_some());
        project.reopen(ProjectStatus::Someday, ts(400)).unwrap();
        assert_eq!(project.status(), ProjectStatus::Someday);
        assert!(project.completed_at().is_none());
        assert!(project.archived_at().is_none());
        assert!(project.archive_reason().is_none());
    }

    #[test]
    fn reopen_rejects_non_open_targets() {
        let mut project = project_in(ProjectStatus::Done);
        assert!(project.reopen(ProjectStatus::Done, ts(400)).is_err());
        assert!(project.reopen(ProjectStatus::Archived, ts(400)).is_err());
    }

    #[test]
    fn edits_are_blocked_only_when_archived() {
        let mut project = project_in(ProjectStatus::Done);
        project.rename("Plan big trip", ts(300)).unwrap();
        project.set_notes("Japan", ts(310)).unwrap();
        assert_eq!(project.title(), "Plan big trip");
        assert_eq!(project.notes(), "Japan");

        let mut archived = project_in(ProjectStatus::Archived);
        assert!(archived.rename("x", ts(300)).is_err());
        assert!(archived.set_notes("x", ts(300)).is_err());
    }
}
