//! Concrete [`goyo_core::StorageBackend`] implementations.
//!
//! - [`FsBackend`]: plain files under the synced `data/` folder.
//! - [`MemoryBackend`]: an in-memory fake with identical observable behaviour,
//!   for fast domain-crate tests.
//!
//! Both share one set of path rules (see `path.rs`) so they cannot drift apart.

mod fs;
mod memory;
mod path;

pub use fs::FsBackend;
pub use memory::MemoryBackend;
