# Prohori User Guide

Prohori shows what is using your disk: AI coding agents, build tools, dependency caches,
containers and local models. It can move items that are safe to remove into a quarantine
you can undo. It never deletes anything unless you delete it from quarantine yourself.

Prohori works fully offline. It has no account, no telemetry and makes no network requests.

> Version 0.1.0: Linux is verified. macOS and Windows are previews with cleanup turned off;
> see the [README](../../README.md#installation) for installing them.

## Install (Linux)

- **Debian/Ubuntu:** `sudo apt install ./prohori_0.1.0_amd64.deb`, then start **Prohori** from
  your app menu or run `prohori`.
- **Any distribution:** extract `prohori-0.1.0-linux-x64.tar.gz` and run `prohori-0.1.0-linux-x64/prohori`.
  It needs GTK 3.

Check the download first: `sha256sum -c SHA256SUMS`, and if `.asc` files are provided,
`gpg --verify <file>.asc <file>`.

To uninstall the package: `sudo apt remove prohori`. Your history and quarantine stay in
`~/.local/share/dev.prohori.prohori/` until you remove that folder. **Restore or permanently
delete quarantined items before removing it.**

## The sections

The sidebar lists the sections. Each page has a toolbar at the top with its title and
actions.

| Section | What it does |
|---|---|
| **Overview** | Totals from your latest detection: protected, unknown, needs review and verified disposable. Shows a trend once you have two detections. |
| **Applications** | **Detect applications** finds supported tools and explains what each folder stores, with a link to its source. Read-only. Docker's own disk report is available on request. |
| **Explorer** | Scan any folder (**Start scan**) to see its largest files and folders. Read-only. |
| **Cleanup** | **Review cleanup** builds a preview of what can be moved to quarantine. |
| **Quarantine** | Restore items, or delete them permanently. |
| **Insights** | Storage over time, by tool and by folder. Copy a report to the clipboard, optionally with paths removed. |
| **Automation** | Scheduled read-only scans while the app is open, and your own rules. |
| **Settings** | Theme (follows the system by default; or always dark or light), privacy, and Diagnostics (where your data and quarantine are stored). |

### Keyboard shortcuts

| Shortcut (Linux, Windows) | macOS | Opens |
|---|---|---|
| Ctrl+1 … Ctrl+7 | ⌘1 … ⌘7 | Overview, Applications, Explorer, Cleanup, Quarantine, Insights, Automation |
| Ctrl+, | ⌘, | Settings |

Tab and Shift+Tab move between controls; Enter or Space activates the focused one.

## What the classifications mean

- **Protected:** credentials, sessions, settings, your content, models, or anything a rule
  protects. Never offered for cleanup.
- **Unknown:** Prohori cannot prove what it is. Never offered for cleanup.
- **Needs review:** probably safe, but you must read the explanation and tick
  *I have reviewed this item and accept the consequences above* before it can move.
- **Verified disposable:** the tool's own documentation says it is a cache that is rebuilt
  automatically.

## Cleaning up safely

1. Close the tools whose data you want to clean. Prohori will not move data for a tool that
   is running.
2. In **Cleanup**, choose **Review cleanup**. Read each item; expand it to see why it is
   offered and what happens if you remove it.
3. Select items. Acknowledge any that need review.
4. Choose **Move to quarantine…** and confirm. The approval is valid once, for 15 minutes.
5. Immediately before each move, Prohori checks the item again. If anything changed (new
   files, the tool started, a rule now protects it), that item is skipped and the reason
   is shown.

Items in quarantine still use disk space. Quarantine is not a backup.

### Restore

In **Quarantine**, select items and choose **Restore**. Nothing is ever overwritten: if
something now exists at the original location, you choose whether to keep the item in
quarantine or restore it next to the original under a new name.

### Delete permanently

In **Quarantine**, select items, choose **Delete permanently…** and type `DELETE`. This
cannot be undone.

If Prohori was closed during a move, it finishes or rolls back the move the next time it
starts. Items it cannot resolve show **Needs attention** with an explanation.

## Your rules

In **Automation**:
- **Protect a folder…**: nothing at, inside or containing it can ever be offered.
- **Add folder for review…**: it can be offered, but only as *needs review*, and only if Prohori
  does not already classify it. You cannot mark anything as disposable.

Rules are re-read immediately before every move.

## Scheduled scans

Scheduled scans only run while Prohori is open, and only read. They never clean up.

## Your data

History, rules and the quarantine are stored in `~/.local/share/dev.prohori.prohori/`
(owner-only). Prohori stores paths, sizes and counts, never file contents.
Settings › Diagnostics shows the exact path.

## Getting help

Bugs: open an issue on the project repository. Security or data-safety problems: see
`SECURITY.md`. Never attach real user data; describe the folder layout instead.
