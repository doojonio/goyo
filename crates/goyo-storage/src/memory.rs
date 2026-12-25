//! In-memory backend for tests. Same path rules and results as `FsBackend`.

use std::collections::{BTreeMap, BTreeSet};

use goyo_core::{StorageBackend, StorageError};

use crate::path;

#[derive(Debug, Default)]
pub struct MemoryBackend {
    /// Normalised path (`"tasks/x.md"`) -> file contents.
    files: BTreeMap<String, String>,
}

impl MemoryBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

fn key(path: &str) -> Result<String, StorageError> {
    Ok(path::file_segments(path)?.join("/"))
}

impl StorageBackend for MemoryBackend {
    fn read(&self, path: &str) -> Result<String, StorageError> {
        self.files
            .get(&key(path)?)
            .cloned()
            .ok_or_else(|| StorageError::NotFound(path.to_string()))
    }

    fn write(&mut self, path: &str, contents: &str) -> Result<(), StorageError> {
        self.files.insert(key(path)?, contents.to_string());
        Ok(())
    }

    fn append_line(&mut self, path: &str, line: &str) -> Result<(), StorageError> {
        let key = key(path)?;
        if line.contains(['\n', '\r']) {
            return Err(StorageError::InvalidLine(path.to_string()));
        }
        let entry = self.files.entry(key).or_default();
        entry.push_str(line);
        entry.push('\n');
        Ok(())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, StorageError> {
        let segments = path::dir_segments(dir)?;
        let prefix = if segments.is_empty() {
            String::new()
        } else {
            format!("{}/", segments.join("/"))
        };
        // BTreeSet = sorted + de-duplicated (several files share one subfolder).
        let names: BTreeSet<&str> = self
            .files
            .keys()
            .filter_map(|file| file.strip_prefix(&prefix))
            .filter_map(|rest| rest.split('/').next())
            .collect();
        Ok(names.into_iter().map(String::from).collect())
    }
}
