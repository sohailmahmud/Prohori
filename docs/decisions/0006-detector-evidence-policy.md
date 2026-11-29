# ADR-0006: Detector evidence policy

**Status:** Accepted · 2026-11-29

## Context
The brief requires classifications based on verified, version-aware evidence. It also says that
unverifiable paths are Unknown or review-required, and that a folder name is never enough.
Research found detailed official docs for Claude Code, partial docs for Codex, and none for
Cursor.

## Decision
- Detectors are built-in Rust code with a static, versioned `DetectorManifest` (id, version,
  platforms, evidence review date, source URLs). Each classification rule cites its source, and
  `docs/product/DETECTORS.md` records the evidence.
- Evidence kinds: *official documentation*, *community report*, *Prohori policy*. Only official
  documentation can support "verified disposable". Any kind can support "protected".
- Data a tool sweeps or manages itself (for example Claude Code's `cleanupPeriodDays` sweep, or
  the native installer pruning old versions) is **Needs review**, not disposable. The tool's own
  retention mechanism is the safer remover, and duplicating it gains little.
- AI conversations, transcripts, prompt history and memory are always Protected, even when the
  tool ages them out itself (per the brief: no automatic deletion of AI conversation history).
- Detectors inspect only names and `lstat` metadata. They never read file contents (for example
  `~/.claude.json`, which holds account details), never follow links, and never run tool CLIs.
  A test fails if `File::open`, `read_to_string`, `Command` or mutating APIs appear in the
  discovery crate's source.
- Environment overrides are honoured: `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `CODEX_SQLITE_HOME`,
  `XDG_*`.

## Consequences
Today only Claude Code's `cache/` (a few hundred KiB) is verified disposable. The large items are
Protected or Needs review. That is honest: "potentially reclaimable" stays small until vendors
document more, or Phase 3 adds a reviewed flow for Needs-review items.
