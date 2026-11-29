# Detector Evidence Record

Every path and classification a detector uses must cite a source. Evidence was last reviewed
**2026-11-29**. Re-review it, and bump the detector `version`, whenever a tool changes its
storage layout.

Policy (see [ADR-0006](../decisions/0006-detector-evidence-policy.md)):

- **Official docs say keep, or the data is AI session/user content** → Protected.
- **The tool manages or sweeps it itself** → Needs review. The tool's own retention is the
  safer remover.
- **Official docs say it is regenerated** → Verified disposable, but only after the classifier's
  guards pass ([ADR-0007](../decisions/0007-classifier-safety-guards.md)).
- **Community reports** can justify *protecting* data, never marking it disposable.
- **Undocumented names** → Unknown, inspection only.

## Claude Code: `anthropic.claude-code` v1.0.0, high confidence

Sources: [claude-directory](https://code.claude.com/docs/en/claude-directory) ·
[authentication](https://code.claude.com/docs/en/authentication) ·
[setup](https://code.claude.com/docs/en/setup)

| Location | Linux / macOS | Windows |
|---|---|---|
| Config and session data | `~/.claude` or `$CLAUDE_CONFIG_DIR` | `%USERPROFILE%\.claude` |
| Account state | `~/.claude.json` (inside `$CLAUDE_CONFIG_DIR` when set) | `%USERPROFILE%\.claude.json` |
| Native installation | `~/.local/share/claude` | `%USERPROFILE%\.local\share\claude` |

| Classification | Items |
|---|---|
| Protected | `.credentials.json`, `.claude.json`, `settings.json`, `CLAUDE.md`, `keybindings.json`, `themes/`, `rules/`, `skills/`, `commands/`, `agents/`, `workflows/`, `output-styles/`, `agent-memory/`, `jobs/`, `daemon/`, `plugins/`, `projects/`, `history.jsonl`, `file-history/`, `plans/`, `uploads/`, `dev-mods/`, `tasks/`, `paste-cache/`, `backups/` |
| Needs review | `debug/`, `session-env/`, `shell-snapshots/`, `sessions/`, `image-cache/`, `feedback-bundles/`, `feedback/`, `usage-data/`, `seed-admin/`, `stats-cache.json`, `remote-settings.json`, `policy-limits*.json`, legacy `todos/`, `statsig/`, `logs/`, installer `versions/` |
| Verified disposable | `cache/`: "Cached changelog for /release-notes … Refreshed in the background." |
| Unknown | Anything else, for example `ide/`, which the docs don't mention |

The app version comes from the names under `~/.local/share/claude/versions/`, never from file
contents. npm installs are not inspected. On macOS, credentials normally live in the Keychain,
which Prohori does not inspect.

## OpenAI Codex CLI: `openai.codex-cli` v1.0.0, high confidence (medium on Windows)

Sources: [config-advanced](https://learn.chatgpt.com/docs/config-file/config-advanced) ·
[environment-variables](https://learn.chatgpt.com/docs/config-file/environment-variables) ·
[auth](https://learn.chatgpt.com/docs/auth). The developers.openai.com/codex pages redirect here.

Root: `$CODEX_HOME`, default `~/.codex`. The docs give no Windows-specific path, so
`%USERPROFILE%\.codex` is inferred. `$CODEX_SQLITE_HOME` is inspected when it is set to a
different location.

| Classification | Items |
|---|---|
| Protected | `auth.json`, `config.toml`, `*.config.toml` profiles, `hooks.json`, `history.jsonl`, `sessions/`, `skills/` |
| Needs review | `packages/` (standalone package cache) |
| Verified disposable | None: the docs never say a file is safe to delete |
| Unknown | Everything else, including `log/`, whose default location is undocumented. SQLite files become Protected through the classifier's name guard |

## Cursor: `anysphere.cursor` v1.0.0, medium confidence

**No official documentation of Cursor's data directories was found.** Sources are community
reports: [deleting state.vscdb loses chat history](https://forum.cursor.com/t/deleting-global-state-vscdb-causes-infinite-loading-chat-in-projects-history-not-recoverable-without-corrupted-backup/153220) ·
[state.vscdb best practices](https://forum.cursor.com/t/best-practices-with-state-vscdb-and-state-vscdb-backup-in-cursor/156848).

| Location | Linux | macOS | Windows |
|---|---|---|---|
| User data | `$XDG_CONFIG_HOME/Cursor` or `~/.config/Cursor` | `~/Library/Application Support/Cursor` | `%APPDATA%\Cursor` |
| Home folder | `~/.cursor` | `~/.cursor` | `%USERPROFILE%\.cursor` |

| Classification | Items |
|---|---|
| Protected | `User/` (settings and chat-history databases), `~/.cursor/projects`, `mcp.json`, `argv.json` |
| Unknown | Everything else, including `Cache/`, `CachedData/`, `logs/` and `extensions/`, because a folder name is not evidence |

Data moved with `--user-data-dir` is not detected, and the installed version is not determined.
