# ADR-0015: Read-only scheduler, history and clipboard reports

**Status:** Accepted · 2026-11-30

## Scheduler
- Intervals are off, 6 hours, daily or weekly (settings in migration 0004). A scheduled run
  performs detection and re-scans the folders you chose. **Both are read-only paths.**
- It runs on an in-process thread that checks once a minute, only while Prohori is open.
  There is no OS service, no launch agent and no system notifications; results appear in the
  app. A schedule that has never run is due at the next check. The attempt time is recorded
  before running, so a failing run isn't retried every minute.
- A source-guard test fails the build if `scheduler.rs` mentions any file-changing subsystem
  (cleanup, quarantine, purge, restore, approve, move/remove calls). Scheduled cleanup does not
  exist; cleanup always goes through preview, approval and revalidation (ADR-0010).

## History (Insights)
Built only from **completed** detection runs and folder scans; cancelled, failed or interrupted
runs never appear as dips. The UI shows no chart until there are two detections. The chart
uses a palette validated for both themes (lightness, chroma, colorblind and normal-vision
separation in stacking order), with hover values, a legend carrying values, and a table view.

## Reports
Markdown built from stored measurements, **copied to the clipboard**, so Prohori still writes
no files outside its quarantine and database. *Full* mode shows paths with home as `~`.
*Redacted* mode removes every path: user-chosen folders become "folder #n" or "your review
rule", and tool items show only their own names (for example `cache`). A test checks that no
home path, `~/`, or user folder name leaks.
