# AGENTS.md — Goyo Coding Agent Rules

## Developer Context & Teaching Style
- The developer has a background in **Python, Perl, and Angular** and limited Rust experience.
- Keep functions small, modular, and readable.
- After making changes, briefly explain key Rust concepts used (e.g., ownership/borrowing, `&str` vs `String`, `Result<T, E>`, GPUI views/state updates) mapped to Python/Angular equivalents.
- Before writing code, briefly summarize the file plan and verify that `gpui` / `gpui_platform` dependencies match current crates.io / `zed-industries/gpui` conventions.

## Architecture & Module Boundaries
- `goyo-core` must remain **pure Rust with zero UI dependencies**. It owns typed entity IDs, domain traits (`StorageBackend`), validation, and unit tests.
- Domain operations (creating tasks, logging habits, recording expenses, linking notes, archiving) must be exposed as **explicit Rust functions/commands** in their domain crates (`goyo-tasks`, `goyo-habits`, `goyo-money`, `goyo-notes`). Both manual Vim keybindings and a future optional `goyo-ai` crate will invoke these same commands.
- Do not build AI/LLM features now. A future offline LLM will only propose typed action structs for user confirmation—never mutate files directly or generate IDs/timestamps.
- Keep the workspace modular so features can be added incrementally without coupling `goyo-ui` to storage internals.

## Data, Entity IDs & Syncthing Safety
- All entities use a **short typed prefix + time-sortable unique ID** (ULID or UUIDv7):
  - `tsk_` (`TaskId`), `prj_` (`ProjectId`), `nte_` (`NoteId`), `hab_` (`HabitId`), `txn_` (`TxnId`).
- Source of truth lives in `data/` as plain-text, Syncthing-friendly files (Markdown/JSON/JSONL).
- Task/project/note files are Markdown with **TOML front matter** between `+++` lines (not YAML). Parse into a private serde struct, then build the domain type through a validating constructor; never let a file produce a state the normal API forbids.
- Never put an active SQLite database in the synced `data/` folder. A local derived SQLite index (`index.sqlite`) lives outside sync (ignored via `.stignore` and `.gitignore`) and must be rebuildable from `data/`.
- Never silently delete history. Use explicit lifecycle/archive fields (`status`, `archived_at`, `archive_reason`) and keep entity IDs stable so cross-links (`[[nte_...]]`, `task_id`, `project_id`) never break.
- Never rewrite or delete old monthly append logs (`habits/logs/YYYY-MM.jsonl`, `money/YYYY-MM.jsonl`) when archiving.

## Scope & Testing Discipline
- Work in small vertical slices. Do not build unrequested features or skip ahead in the roadmap.
- Add unit tests in `goyo-core` (and domain crates) for ID generation/parsing, state transitions, and validation.
- Keep `Cargo.toml` dependencies lean and explain why any new crate is added.
