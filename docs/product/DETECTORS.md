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

---

# Phase 4: developer ecosystem

Evidence reviewed **2026-11-29**. On top of the policy above:

- An override variable that points at your home folder, or above it, is **refused**: the
  location is reported as not inspected and nothing in it is classified (ADR-0012).
- Low-risk review folders get the classifier's content check. A protected-looking name inside,
  such as a test certificate shipped in a package, raises them to medium risk, so they are not
  offered. The tool's own cleanup command is suggested instead.
- Local AI models are a separate category (`ai_models`) and are never offered.

## npm: `npm.cli`, high confidence

Sources: [npm-cache](https://docs.npmjs.com/cli/v10/commands/npm-cache) ·
[folders](https://docs.npmjs.com/cli/v10/configuring-npm/folders). Root: `~/.npm`, or
`%LocalAppData%\npm-cache` on Windows.

| Classification | Items |
|---|---|
| Verified disposable | `_cacache`: "npm stores cache data in an opaque directory … named `_cacache`"; self-healing; "never be necessary to clear the cache for any reason other than reclaiming disk space"; corrupt data is "refetched … automatically" |
| Unknown | Everything else (`_logs`, `_npx`: not described in the pages reviewed) |

Not detected: a cache moved with `.npmrc` or `npm_config_cache`.

## pnpm: `pnpm.cli`, medium confidence

Sources: [FAQ](https://pnpm.io/faq) ("<pnpm home>/store"; hard links into `node_modules`) ·
[store](https://pnpm.io/cli/store) (`pnpm store prune` "is not harmful"). Detected **only
when `PNPM_HOME` is set**, because per-OS defaults weren't documented in the pages reviewed.
`store/v*` is Needs review, **medium risk, so not offered**: deleting the store isn't
documented, and hard links mean moving it may free little. Use `pnpm store prune`.

## Yarn: `yarnpkg.berry`, high confidence (location)

Source: [yarnrc](https://yarnpkg.com/configuration/yarnrc) (`globalFolder` default
`${HOME}/.yarn/berry`, which holds the global and metadata caches). Its layout isn't
documented, so everything inside is Unknown. Yarn classic isn't detected: its default cache
location isn't documented.

## Dart & Flutter pub cache: `dart.pub-cache`, high confidence

Sources: [environment variables](https://dart.dev/tools/pub/environment-variables)
(`$HOME/.pub-cache`, `%LOCALAPPDATA%\Pub\Cache`, `PUB_CACHE`) ·
[pub cache](https://dart.dev/tools/pub/cmd/pub-cache) ("You can empty the entire system cache
to reclaim extra disk space") · [pub global](https://dart.dev/tools/pub/cmd/pub-global).

| Classification | Items |
|---|---|
| Protected | `bin/` (global executables), `global_packages/` (activated tools) |
| Needs review, low risk | `hosted/`, `git/`: downloaded packages; `dart pub get` fetches them again |
| Unknown | Everything else |

## Gradle: `gradle.user-home`, high confidence

Source: [directory layout](https://docs.gradle.org/current/userguide/directory_layout.html)
(`~/.gradle`, `GRADLE_USER_HOME`; Gradle cleans its own caches: 30 days for downloads, 7 for
created files, unused wrapper distributions deleted).

| Classification | Items |
|---|---|
| Protected | `init.d/`, `gradle.properties` (may hold credentials, per the [Android Studio config docs](https://developer.android.com/studio/intro/studio-config)) |
| Needs review, low risk | `caches/`, `wrapper/` |
| Needs review, medium risk (not offered) | `daemon/`, `jdks/` |

The Gradle daemon runs as `java`, so any running Java process blocks Gradle cleanup.

## Android SDK & Android Studio: `google.android`, high confidence

Sources: [environment variables](https://developer.android.com/tools/variables) ·
[studio config](https://developer.android.com/studio/intro/studio-config) ·
[directories](https://developer.android.com/studio/troubleshoot). The docs never say what is
safe to delete.

| Location | Classification |
|---|---|
| `~/.android/avd` (or `ANDROID_AVD_HOME`) | Protected (emulators) |
| `~/.android/adbkey*` | Protected (classifier name guard) |
| SDK at `ANDROID_HOME`, or the documented Windows default `%LOCALAPPDATA%\Android\Sdk` | Protected, every component |
| `AndroidStudio*` settings and plugins | Protected |
| `AndroidStudio*` system (cache) and logs | Needs review, medium risk, not offered |

Other Google products' folders next to Android Studio's are ignored. The SDK on Linux and
macOS is only found through `ANDROID_HOME`, because its default location isn't documented.

## Ollama: `ollama`, high confidence

Source: [FAQ](https://docs.ollama.com/faq) (`~/.ollama/models` on macOS and Windows,
`/usr/share/ollama/.ollama/models` for the Linux service install, `OLLAMA_MODELS`).
Models are **Protected inventory only**; the `id_ed25519` key pair is protected by the name guard.

## LM Studio: `lmstudio`, low confidence

LM Studio's [docs](https://lmstudio.ai/docs/app/basics/download-model) describe changing the
models folder but **don't document a default**. `~/.lmstudio` and the older
`<cache>/lm-studio` are inspected as commonly used locations. `models/` is Protected; the rest
is Unknown.

## Docker: inventory only (`prohori_adapters::docker`)

Source: [`docker system df`](https://docs.docker.com/reference/cli/docker/system/df/)
(`--format json`). Run only when you press "Check Docker disk usage", through a fixed,
read-only CLI call (ADR-0013). The JSON field names aren't documented, so values are shown
exactly as Docker reports them. Prohori never changes Docker storage or touches its internal
folders. The UI points to [`docker system prune`](https://docs.docker.com/reference/cli/docker/system/prune/),
which you run yourself.
