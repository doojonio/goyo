# Goyo

**Goyo** (from Korean *고요* — stillness, serenity) is an open-source, fast, modular personal productivity desktop app written in **Rust** with **GPUI** (Zed's UI framework).

It starts as a lean, Everdo-style GTD task manager (no notebooks, no areas, Vim-style navigation) and expands modularly into Zettelkasten notes, daily habits/challenges, and everyday expense tracking—all backed by Syncthing-friendly plain-text files and cross-linked by stable entity IDs.

## Folder Structure

```text
goyo/
├── Cargo.toml
├── .gitignore
├── AGENTS.md
├── README.md
├── crates/
│   ├── goyo-core/
│   ├── goyo-storage/
│   ├── goyo-tasks/
│   ├── goyo-notes/
│   ├── goyo-habits/
│   ├── goyo-money/
│   └── goyo-ui/
└── data/
    ├── .stignore
    ├── tasks/
    │   └── tsk_01j8x9k2m4n6p8q0r2s4t6v8w0.md
    ├── projects/
    │   └── prj_01j8x9n5p7q9r1s3t5u7v9w1x3.md
    ├── notes/
    │   └── nte_01j8x9q8r0s2t4u6v8w0x2y4z6.md
    ├── habits/
    │   ├── definitions/
    │   │   ├── hab_01j8x9t1u3v5w7x9y1z3a5b7c9.json
    │   │   └── hab_01j8x9w4x6y8z0a2b4c6d8e0f2.json
    │   └── logs/
    │       └── 2026-12.jsonl
    └── money/
        └── 2026-12.jsonl
```

### Folder Notes
- `Cargo.toml` — Rust workspace root coordinating all Goyo crates.
- `.gitignore` — Excludes `target/` and local cache directories.
- `AGENTS.md` — Persistent architecture and workflow rules for coding agents.
- `crates/goyo-core` — Pure Rust generic helpers (such as prefixed-ID formatting/parsing/validation), shared traits (`StorageBackend`), and unit tests, with zero UI dependencies and no domain-specific entity knowledge.
- `crates/goyo-storage` — File read/write operations and the local derived SQLite index.
- `crates/goyo-tasks` — Everdo-style GTD engine (projects, next actions, inbox/someday/log).
- `crates/goyo-notes` — Zettelkasten notes with ID-based cross-links.
- `crates/goyo-habits` — Habit definitions and daily/numeric check-ins.
- `crates/goyo-money` — Everyday expense/transaction tracking with optional task/note links.
- `crates/goyo-ui` — GPUI desktop app and Vim-style navigation/keybindings.
- `data/` — Syncthing-synced vault folder (`.stignore` excludes local index/lock files).

## Entity IDs

All entities use a typed prefix + time-sortable unique ID (ULID/UUIDv7). `goyo-core` supplies generic prefixed-ID mechanics, while each domain module owns its own ID type and prefix:

| Entity | Module | Format Example |
| :--- | :--- | :--- |
| Task | `goyo-tasks` | `tsk_01j8x9k2m4n6p8q0r2s4t6v8w0` |
| Project | `goyo-tasks` | `prj_01j8x9n5p7q9r1s3t5u7v9w1x3` |
| Note | `goyo-notes` | `nte_01j8x9q8r0s2t4u6v8w0x2y4z6` |
| Habit / Challenge | `goyo-habits` | `hab_01j8x9t1u3v5w7x9y1z3a5b7c9` |
| Transaction | `goyo-money` | `txn_01j8x9z7a9b1c3d5e7f9g1h3j5` |

## File Format

Tasks, projects and notes are Markdown files with **TOML front matter** between `+++` lines. The front matter holds the structured fields; the body is free-form text (a task's notes).

```markdown
+++
id = "tsk_01j8x9k2m4n6p8q0r2s4t6v8w0"
title = "Buy oat milk"
status = "next"
project = "prj_01j8x9n5p7q9r1s3t5u7v9w1x3"
due = 2026-12-31
created_at = 2026-12-25T10:30:00Z
updated_at = 2026-12-25T11:02:10Z
+++

2 litres, the barista kind.
See [[nte_01j8x9q8r0s2t4u6v8w0x2y4z6]]
```

- Optional keys (`project`, `due`, `completed_at`, `archived_at`, `archive_reason`) are omitted when unset.
- `due` is a date without a time (`YYYY-MM-DD`); timestamps are UTC (`YYYY-MM-DDTHH:MM:SSZ`).
- Keys are always written in the same order so Syncthing diffs stay small.
- Unknown keys are rejected, so an older app never silently drops fields written by a newer one.
- Habit definitions are JSON; habit logs and money ledgers are append-only JSONL.

## Archiving & Lifecycle

- Archiving is driven by explicit metadata (`status`, `archived_at`, `archive_reason`) rather than destructive deletion.
- IDs remain stable when archived so cross-links (e.g., `[[nte_...]]`, `task_id`) continue to resolve.
- Monthly append logs (`habits/logs/YYYY-MM.jsonl`, `money/YYYY-MM.jsonl`) are kept untouched when definitions or projects are archived so history and streaks stay accurate.
- The local SQLite index stores `is_archived` / `archived_at` for fast default filtering (`WHERE is_archived = 0`).

## Roadmap

1. **Core & GPUI Skeleton** — Cargo workspace, generic prefixed-ID helpers, `StorageBackend` trait, minimal 3-pane GPUI window with Vim-style navigation.
2. **GTD Tasks (`goyo-tasks`)** — Everdo-style inbox, next actions, someday, projects, search, and Vim keybindings (no notebooks, no areas).
3. **Google Calendar Sync** — Sync due tasks with Google Calendar.
4. **Zettelkasten Notes (`goyo-notes`)** — Linked notes (`[[nte_...]]`) connected to tasks and projects.
5. **Habits & Challenges (`goyo-habits`)** — Boolean and numeric daily check-ins (e.g., no sugar, exercise, steps, meditation).
6. **Everyday Finance (`goyo-money`)** — Basic daily spend/income tracking with optional task/note links.
7. **Future Extensions** — Lightweight Android companion app, optional offline LLM (`goyo-ai`) proposing typed actions for user confirmation, and optional hosted sync behind `StorageBackend`.