//! Pure-Rust foundations for Goyo. No UI dependencies and no domain-specific
//! knowledge: entity prefixes such as `tsk_` live in the domain crates.

pub mod id;
pub mod storage;

pub use id::{IdError, PrefixedId};
pub use storage::{StorageBackend, StorageError};
