# ADR-0005: SQLite for scan history, not full inventory

**Status:** Accepted · 2026-11-28

## Decision
Persist each scan's session row, totals, top-level children, top-N files and directories, and
the capped issue list. Do **not** persist every file. A full inventory would make the
database grow with the filesystem and would not be needed until the tree view and treemap
arrive.

Sessions follow `running → completed | cancelled | failed`, plus `interrupted` assigned at
startup for sessions left `running`. Report persistence is a single transaction. A failed
write still delivers the report to the UI, with a warning.

## Consequences
- The Storage Explorer tree view and treemap (later milestone) will need either on-demand
  rescans of a subtree or an opt-in, bounded inventory table. That will be decided in a
  later ADR.
- History is small and fast to query.
