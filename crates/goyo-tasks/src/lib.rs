//! Everdo-style GTD engine: tasks and projects.
//!
//! This crate is pure domain logic. It has no UI dependencies and never
//! touches the filesystem directly; persistence goes through
//! [`goyo_core::StorageBackend`] (added in a later slice).
//!
//! Nothing in here reads the clock or invents IDs on its own: callers pass
//! `now: Timestamp` in. That keeps tests deterministic and means a future
//! `goyo-ai` crate can only *propose* actions, never stamp data itself.

pub mod error;
pub mod id;
pub mod project;
pub mod task;
pub mod time;

mod validate;

pub use error::TaskError;
pub use id::{ProjectId, TaskId};
pub use project::{Project, ProjectStatus};
pub use task::{Task, TaskStatus};
pub use time::Timestamp;
