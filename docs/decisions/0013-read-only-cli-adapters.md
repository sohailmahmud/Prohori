# ADR-0013: Read-only CLI adapters (Docker)

**Status:** Accepted · 2026-11-29

## Context
The brief requires Docker support "via supported interfaces" and forbids direct deletion of
Docker's internal storage. It allows a tool's official CLI for inspection only "through a
narrowly scoped, documented adapter with timeouts, argument validation, and no shell
interpolation". Detectors themselves may not run commands (source guard).

## Decision
A separate crate, `prohori_adapters`, holds CLI adapters. The only one so far runs
`docker system df --format json`:
- **Executable:** resolved from `PATH` by Prohori, absolute directories only; relative entries
  are ignored.
- **Arguments:** a fixed list; no user input, no shell. A test asserts the exact arguments
  and that no mutating subcommand appears.
- **Environment:** cleared, then an allowlist (PATH, HOME, Docker connection variables,
  Windows profile variables). A test proves other variables don't leak.
- **Limits:** stdin closed, stdout and stderr capped at 1 MiB, killed after 15 seconds.
- **Parsing:** lenient (JSON lines or an array). The field names aren't documented, so values
  are shown verbatim as reported by Docker.
- **When it runs:** only when the user presses "Check Docker disk usage", never during
  detection or in the background.
- **Never:** mutating Docker commands, or touching `/var/lib/docker` or Docker Desktop's disk
  image. The UI points to `docker system prune`, which the user runs themselves.

## Consequences
Docker figures are not persisted and are not part of the Overview totals. Docker Desktop's
disk-image paths are not documented and are not inspected.
