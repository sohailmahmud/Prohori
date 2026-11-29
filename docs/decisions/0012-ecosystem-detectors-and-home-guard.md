# ADR-0012: Ecosystem detectors, and refusing roots at or above home

**Status:** Accepted · 2026-11-29

## Context
Phase 4 adds npm, pnpm, Yarn, the Dart pub cache, Gradle, the Android SDK and Android Studio,
Ollama and LM Studio. Many honour override variables (`PUB_CACHE`, `GRADLE_USER_HOME`,
`ANDROID_HOME`, `OLLAMA_MODELS`, …). Writing them exposed a latent Phase 2 flaw: an override
pointing at `$HOME` (for example `PUB_CACHE=$HOME`) would apply a tool's rules to the user's
own folders. A personal `~/git` would then be classified as the pub cache's `git/`.

## Decision
1. `RootSpec.home`: any root that is the home folder, an ancestor of it, or a filesystem root
   is **not inspected** (lexical and canonical comparison). It is reported as a location with
   the reason. This applies to every detector, including the Phase 2 ones.
2. New name matches: `Prefix` (versioned folders such as `AndroidStudio2025.1`) and `Any`.
   `Any` may only *protect*: the engine turns a non-protected `Any` rule into Unknown (and
   asserts in debug builds).
3. `report_unmatched: false` for shared parents (`~/.config/Google`), so other products are
   never attributed to the tool.
4. The classifier's content check now also covers **low-risk review folders**, the only review
   items cleanup can offer. A protected-looking name inside raises the risk to medium, so the
   folder is no longer offered. For disposable folders, a protected name now also raises the
   risk. The entry limit rises to 1,000,000 so package caches can be checked fully.
5. `offerable()` has a single definition (`prohori_classifier`), used by cleanup.
6. Local models get their own category, `ai_models`, and are never offered.

## Consequences
Most package caches end up as low-risk review items, or medium risk if a downloaded package
ships something like a test certificate. Only npm's `_cacache` is verified disposable,
matching what vendors actually document. Locations whose defaults aren't documented (Yarn
classic, pnpm without `PNPM_HOME`, Android SDK on Linux/macOS without `ANDROID_HOME`, LM
Studio's defaults) are either not detected or detected with low confidence. This is recorded
in DETECTORS.md.
