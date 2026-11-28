# ADR-0004: Scanner traversal and concurrency model

**Status:** Accepted · 2026-11-28

## Options considered
1. `walkdir` / `jwalk`: mature, but computing post-order directory totals needs per-directory
   state, and jwalk's parallel ordering complicates bounded aggregation.
2. Global work queue of directories with a parent arena: balances well, but live memory grows
   with the number of open directories across the whole tree.
3. **Partition by root children, iterative DFS per worker (chosen).**

## Decision
The root's immediate subdirectories become work units in a shared queue. Each of
`concurrency` workers walks one unit at a time with an explicit stack. Each directory listing
is read completely and its handle closed before descending. Totals use atomics (also used for
progress). Top-N and issues are kept per worker and merged.

The scanner uses `std` only: no third-party traversal dependency.

## Consequences
- Memory is bounded by the depth × pending siblings of each worker's current path, plus fixed caps.
- File descriptors are O(workers), regardless of depth.
- Parallelism is coarse: a single dominant subtree (for example one huge `node_modules`) is
  walked by one thread. Follow-up: split large units dynamically (work stealing at depth > 1)
  once benchmarks on representative trees justify the complexity.
- Results are deterministic regardless of concurrency (tested).
