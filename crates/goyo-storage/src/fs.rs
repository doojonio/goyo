//! Plain-file backend rooted at the synced `data/` folder.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use goyo_core::{StorageBackend, StorageError};

use crate::path;

/// Prefix of in-flight temp files. It starts with `.`, so `list` hides it and
/// `data/.stignore` can exclude it from Syncthing.
const TEMP_PREFIX: &str = ".goyo-tmp-";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct FsBackend {
    root: PathBuf,
}

impl FsBackend {
    /// `root` is the data folder. It is created lazily on first write.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn join(&self, segments: &[&str]) -> PathBuf {
        let mut full = self.root.clone();
        for segment in segments {
            full.push(segment);
        }
        full
    }

    fn file_path(&self, path: &str) -> Result<PathBuf, StorageError> {
        Ok(self.join(&path::file_segments(path)?))
    }

    fn dir_path(&self, dir: &str) -> Result<PathBuf, StorageError> {
        Ok(self.join(&path::dir_segments(dir)?))
    }
}

fn map_io(path: &str, err: io::Error) -> StorageError {
    match err.kind() {
        io::ErrorKind::NotFound => StorageError::NotFound(path.to_string()),
        _ => StorageError::Io(format!("{path}: {err}")),
    }
}

/// Create the parent directory of `target` (which always has one: it is under the root).
fn ensure_parent(path: &str, target: &Path) -> Result<(), StorageError> {
    match target.parent() {
        Some(parent) => fs::create_dir_all(parent).map_err(|e| map_io(path, e)),
        None => Ok(()),
    }
}

fn temp_path_beside(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_name = format!("{TEMP_PREFIX}{name}-{}-{n}", std::process::id());
    target.with_file_name(temp_name)
}

fn write_synced(temp: &Path, contents: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(temp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()
}

impl StorageBackend for FsBackend {
    fn read(&self, path: &str) -> Result<String, StorageError> {
        fs::read_to_string(self.file_path(path)?).map_err(|e| map_io(path, e))
    }

    /// Atomic: write a temp file next to the target, then rename it into place,
    /// so Syncthing (or a crash) never sees a half-written document.
    fn write(&mut self, path: &str, contents: &str) -> Result<(), StorageError> {
        let target = self.file_path(path)?;
        ensure_parent(path, &target)?;

        let temp = temp_path_beside(&target);
        let result = write_synced(&temp, contents).and_then(|()| fs::rename(&temp, &target));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result.map_err(|e| map_io(path, e))
    }

    fn append_line(&mut self, path: &str, line: &str) -> Result<(), StorageError> {
        let target = self.file_path(path)?;
        if line.contains(['\n', '\r']) {
            return Err(StorageError::InvalidLine(path.to_string()));
        }
        ensure_parent(path, &target)?;

        // One `write_all` of "line\n" so a record is never split across writes.
        let mut record = String::with_capacity(line.len() + 1);
        record.push_str(line);
        record.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&target)
            .map_err(|e| map_io(path, e))?;
        file.write_all(record.as_bytes())
            .map_err(|e| map_io(path, e))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, StorageError> {
        let entries = match fs::read_dir(self.dir_path(dir)?) {
            Ok(entries) => entries,
            // A fresh vault has no `tasks/` yet: treat "missing" as "empty".
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(map_io(dir, e)),
        };

        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| map_io(dir, e))?;
            // Non-UTF-8 names can't be valid Goyo paths, so they are skipped.
            if let Ok(name) = entry.file_name().into_string()
                && path::is_visible_name(&name)
            {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn backend() -> (TempDir, FsBackend) {
        let dir = TempDir::new().unwrap();
        let backend = FsBackend::new(dir.path().join("vault"));
        (dir, backend)
    }

    fn raw_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn write_creates_parent_directories_and_leaves_no_temp_files() {
        let (tmp, mut b) = backend();
        b.write("tasks/tsk_a.md", "hello").unwrap();
        b.write("tasks/tsk_a.md", "replaced").unwrap();

        assert_eq!(b.read("tasks/tsk_a.md").unwrap(), "replaced");
        assert_eq!(raw_names(&tmp.path().join("vault/tasks")), ["tsk_a.md"]);
    }

    #[test]
    fn traversal_cannot_escape_the_root() {
        let (tmp, mut b) = backend();
        let err = b.write("../evil.txt", "x").unwrap_err();
        assert_eq!(err, StorageError::InvalidPath("../evil.txt".into()));
        assert!(!tmp.path().join("evil.txt").exists());
    }

    #[test]
    fn list_hides_temp_hidden_and_conflict_files() {
        let (tmp, mut b) = backend();
        b.write("tasks/tsk_a.md", "a").unwrap();
        let dir = tmp.path().join("vault/tasks");
        fs::write(dir.join(".goyo-tmp-tsk_b.md-1-0"), "partial").unwrap();
        fs::write(dir.join(".hidden"), "").unwrap();
        fs::write(
            dir.join("tsk_a.sync-conflict-20261225-101010-ABCDEFG.md"),
            "",
        )
        .unwrap();

        assert_eq!(b.list("tasks").unwrap(), ["tsk_a.md"]);
    }

    #[test]
    fn append_keeps_existing_content_written_outside_goyo() {
        let (tmp, mut b) = backend();
        let dir = tmp.path().join("vault/money");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("2026-12.jsonl"), "{\"old\":1}\n").unwrap();

        b.append_line("money/2026-12.jsonl", "{\"new\":2}").unwrap();

        assert_eq!(
            b.read("money/2026-12.jsonl").unwrap(),
            "{\"old\":1}\n{\"new\":2}\n"
        );
    }

    #[test]
    fn rejected_append_does_not_create_the_file() {
        let (tmp, mut b) = backend();
        assert!(b.append_line("money/2026-12.jsonl", "a\nb").is_err());
        assert!(!tmp.path().join("vault/money").exists());
    }
}
