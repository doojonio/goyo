//! One behaviour spec, run against every backend, so they cannot drift apart.

use goyo_core::{StorageBackend, StorageError};
use goyo_storage::{FsBackend, MemoryBackend};

fn backend_contract(b: &mut dyn StorageBackend) {
    missing_things(b);
    write_and_overwrite(b);
    append_only_logs(b);
    listing(b);
    invalid_paths(b);
}

fn missing_things(b: &mut dyn StorageBackend) {
    assert_eq!(
        b.read("tasks/missing.md"),
        Err(StorageError::NotFound("tasks/missing.md".into()))
    );
    assert_eq!(b.list("tasks"), Ok(vec![]));
}

fn write_and_overwrite(b: &mut dyn StorageBackend) {
    b.write("tasks/tsk_a.md", "first").unwrap();
    assert_eq!(b.read("tasks/tsk_a.md").unwrap(), "first");

    b.write("tasks/tsk_a.md", "second").unwrap();
    assert_eq!(b.read("tasks/tsk_a.md").unwrap(), "second");
}

fn append_only_logs(b: &mut dyn StorageBackend) {
    let log = "money/2026-12.jsonl";
    b.append_line(log, "{\"n\":1}").unwrap();
    b.append_line(log, "{\"n\":2}").unwrap();
    assert_eq!(b.read(log).unwrap(), "{\"n\":1}\n{\"n\":2}\n");

    // A line break would split one record into two: reject, and change nothing.
    for bad in ["a\nb", "a\r\nb", "a\r", "\n"] {
        assert_eq!(
            b.append_line(log, bad),
            Err(StorageError::InvalidLine(log.into())),
            "{bad:?} should be rejected"
        );
    }
    assert_eq!(b.read(log).unwrap(), "{\"n\":1}\n{\"n\":2}\n");

    assert!(b.append_line("money/other.jsonl", "a\nb").is_err());
    assert!(matches!(
        b.read("money/other.jsonl"),
        Err(StorageError::NotFound(_))
    ));
}

fn listing(b: &mut dyn StorageBackend) {
    b.write("tasks/tsk_c.md", "c").unwrap();
    b.write("tasks/tsk_b.md", "b").unwrap();
    b.write("habits/definitions/hab_x.json", "{}").unwrap();
    b.write("habits/logs/2026-12.jsonl", "").unwrap();

    // Sorted, direct children only.
    assert_eq!(
        b.list("tasks").unwrap(),
        ["tsk_a.md", "tsk_b.md", "tsk_c.md"]
    );
    assert_eq!(b.list("habits").unwrap(), ["definitions", "logs"]);
    assert_eq!(b.list("habits/logs").unwrap(), ["2026-12.jsonl"]);
    assert_eq!(b.list("").unwrap(), ["habits", "money", "tasks"]);
}

fn invalid_paths(b: &mut dyn StorageBackend) {
    for bad in [
        "/abs",
        "../x",
        "a/../b",
        "a//b",
        "a/./b",
        "a\\b",
        "trailing/",
        ".hidden",
        "a/.hidden/b",
        "tasks/tsk_a.sync-conflict-20261225-101010-ABCDEFG.md",
    ] {
        let invalid = StorageError::InvalidPath(bad.to_string());
        assert_eq!(b.read(bad).unwrap_err(), invalid, "read {bad:?}");
        assert_eq!(b.write(bad, "x").unwrap_err(), invalid, "write {bad:?}");
        assert_eq!(
            b.append_line(bad, "x").unwrap_err(),
            invalid,
            "append {bad:?}"
        );
        assert_eq!(b.list(bad).unwrap_err(), invalid, "list {bad:?}");
    }
    assert!(matches!(b.read(""), Err(StorageError::InvalidPath(_))));
}

#[test]
fn memory_backend_follows_the_contract() {
    backend_contract(&mut MemoryBackend::new());
}

#[test]
fn fs_backend_follows_the_contract() {
    let dir = tempfile::TempDir::new().unwrap();
    backend_contract(&mut FsBackend::new(dir.path().join("vault")));
}
