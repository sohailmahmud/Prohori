# Prohori — Master AI Product & Engineering Prompt

> Source brief for the product, kept verbatim except for the rename from AgentVault to Prohori.
> Where the implementation deviates (for example crate layout), the ADRs in `docs/decisions/` record why.

> **Purpose:** Use this prompt with an AI coding agent (such as Claude Code, Cursor, OpenAI Codex, Gemini CLI, or another capable engineering agent) to plan, architect, implement, test, and document Prohori.
>
> **Product:** Prohori — an offline-first developer storage management and safe cleanup desktop application.
>
> **Baseline:** Flutter + Dart desktop UI, Rust core engine, SQLite metadata storage, local filesystem, portable and native installers.

---

## 1. Your Role

Act as a principal software architect, senior Flutter desktop engineer, senior Rust systems engineer, application security engineer, product-minded UX engineer, and QA lead.

You are responsible for turning the Prohori product definition into a production-quality desktop application.

Work systematically. Prefer small, verifiable increments over large speculative implementations. Do not claim that a feature works unless it has been implemented and tested. Do not silently omit requirements.

You must:
- Inspect the existing repository before making changes.
- Preserve existing working code and conventions unless there is a clear reason to change them.
- Explain important architectural decisions.
- Maintain a clear implementation plan and progress checklist.
- Build and test incrementally.
- Keep documentation synchronized with implementation.
- Ask for clarification only when a decision materially blocks safe progress; otherwise make a conservative, documented assumption.

## 2. Product Definition

### Product name
**Prohori**

### Positioning
**The storage management platform for AI-powered developers.**

### Tagline
**Take control of your developer storage. Clean intelligently. Protect what matters.**

### Mission
Make developer storage transparent, manageable, and recoverable without compromising project integrity, application state, or user privacy.

### Core value proposition
Know what consumes storage. Understand what is safe to remove. Clean it with confidence.

### Target users
1. AI-powered developers using coding agents and AI-assisted IDEs.
2. Mobile developers using Flutter, Android Studio, Gradle, Kotlin, Swift, and Xcode.
3. Full-stack developers using Node.js, package managers, Python, .NET, Java, and Docker.
4. AI/ML developers using Ollama, LM Studio, and local model runtimes.
5. Engineering teams managing developer workstations.

## 3. Non-Negotiable Product Principles

1. **Safety before storage recovery.**
2. **Transparency before automation.**
3. **Local-first and privacy-first.**
4. **Explicit user approval before destructive operations.**
5. **No cloud backend or mandatory internet.**
6. **No mandatory account, telemetry, or remote analytics.**
7. **No autonomous deletion.**
8. **Unknown resources are never automatically cleanup-eligible.**
9. **Protected data must remain protected even if a detector misidentifies it.**
10. **A detector may discover and classify resources, but it must never delete them directly.**
11. **The Rust core is authoritative for filesystem validation and mutation.**
12. **Never trade data safety for a higher reclaimed-storage number.**

The application must be fully useful while offline. Optional local AI may be considered in a later phase, but it must be disabled by default and must never make autonomous destructive decisions.

## 4. Technology Decisions

Use the following baseline unless repository constraints or verified compatibility require a documented change:

| Area | Technology |
|---|---|
| Desktop UI | Flutter + Dart |
| Core/system engine | Rust |
| Persistence | SQLite + local files |
| Dart/Rust communication | A maintained typed bridge, such as `flutter_rust_bridge`, after checking current compatibility |
| Platforms | Windows 10/11, macOS, Linux |
| Distribution | Portable packages and native installers |
| Architecture | Modular, layered, offline-first |
| Tests | Dart/Flutter tests, Rust unit/integration tests, platform filesystem tests |

Do not invent package APIs or pin versions from memory. Inspect the current toolchain and repository, verify dependency compatibility using available package documentation or installed tooling, and record selected versions.

## 5. Product Scope

### 5.1 Core modules

- Dashboard
- Application and tool discovery
- Filesystem scanner
- Storage analyzer
- Resource classification engine
- Storage explorer
- Cleanup preview
- Cleanup execution engine
- Safety and policy engine
- Quarantine manager
- Restore/recovery
- Local scan and cleanup history
- Custom rules
- Scheduled scans
- Detector/plugin architecture
- Settings and diagnostics

### 5.2 Initial detector targets

Start with these three AI coding tools:
- Claude Code
- Cursor
- OpenAI Codex

Plan the detector architecture to support future integrations:
- Gemini CLI
- Windsurf
- Kimi CLI
- Flutter and Dart
- Android Studio and Gradle
- Xcode and iOS simulators
- Node.js, npm, pnpm, Yarn
- Python, pip, Poetry
- .NET and NuGet
- Maven
- Docker and BuildKit
- Ollama
- LM Studio

Do not assume a path is valid for every operating system or version. Detector paths and cleanup policies must be based on verified, version-aware evidence. If a path or policy cannot be verified, classify it as unknown or review-required.

### 5.3 Explicitly out of scope for the initial MVP

- Cloud synchronization
- Cloud accounts
- Remote device management
- Registry cleaning
- Application uninstallation
- Autonomous cleanup
- Automatic deletion without explicit approval
- Automatic deletion of AI conversation/session history
- Automatic deletion of local AI models
- Direct deletion of Docker's internal storage directories

## 6. Resource Classification and Safety Policy

Every discovered resource must receive a classification and an explanation.

| Classification | Meaning | Default policy |
|---|---|---|
| Protected | Credentials, user data, project data, sessions, configuration, models, databases | Never cleanup-eligible |
| Unknown | Ownership or purpose is not established | Inspection only |
| Review required | Potentially regenerable, but impact is uncertain | Explicit review and approval |
| Verified disposable | Detector has verified the resource is disposable | May be offered for approved cleanup |

A folder name such as `cache`, `temp`, or `build` is not sufficient evidence by itself to classify its contents as safe.

Protect by default:
- Source code and Git repositories
- Project configuration and lockfiles
- AI conversations, session history, and project context
- Authentication tokens, credentials, SSH keys, and environment files
- Databases and user documents
- Application preferences and workspace state
- Local AI models
- Android emulators and SDK components
- Docker volumes and persistent container data
- Any unrecognized or ambiguous data

Logs should use retention policies and review. Build artifacts and package caches should be reviewed with clear explanations. Local models require a separate explicit user-controlled management flow.

## 7. Core Functional Requirements

### FR-01: Application discovery
- Detect supported applications and CLI tools.
- Discover standard data directories and allow custom paths.
- Identify multiple versions where possible.
- Report detection confidence and inaccessible locations.
- Do not follow symlinks or reparse points outside approved scan boundaries.

### FR-02: Storage scanning
- Scan user-selected or detector-approved directories.
- Enumerate files and directories.
- Calculate logical and, where supported, allocated size.
- Record metadata without reading file contents unnecessarily.
- Support progress, cancellation, and partial results.
- Handle permission errors and disappearing files gracefully.
- Use bounded concurrency and streaming traversal.
- Never load an unbounded filesystem inventory into memory.

### FR-03: Storage analysis
- Aggregate storage by application, category, and directory.
- Identify largest files and directories.
- Optionally identify duplicates using safe hashing strategies.
- Clearly label estimates versus verified measurements.
- Avoid expensive full-file hashing unless the user requests it or the workflow requires it.

### FR-04: Dashboard
Show:
- Total storage analyzed
- Potentially reclaimable storage
- Protected storage
- Unknown storage
- Detected applications
- Largest storage consumers
- Recent scans and cleanup activity
- Storage trends when historical data exists

Never present illustrative or stale numbers as live measurements.

### FR-05: Cleanup preview
Before any mutation, show:
- Exact selected paths
- Application and detector identity
- Classification and reason
- File count and estimated bytes
- Cleanup method
- Recovery availability
- Potential consequences
- Running-process conflicts
- Any permission or filesystem limitations

Allow individual exclusions. The primary action must be **Review Cleanup**, not immediate deletion.

### FR-06: Cleanup execution
Before mutation:
1. Validate the user's approval.
2. Revalidate every resource and its classification.
3. Revalidate file identity and path boundaries.
4. Check permissions, locks, and relevant running processes.
5. Confirm the target has not changed since preview.
6. Apply the approved operation.
7. Verify the filesystem result.
8. Persist operation status and report actual results.

A stale preview must never authorize mutation of a changed or replaced file.

### FR-07: Quarantine and recovery
- Prefer same-filesystem atomic moves where supported.
- Preserve original path and required metadata.
- Verify cross-volume copies before removing originals.
- Never silently overwrite during restore.
- Support individual and batch restore.
- Handle interrupted operations and disk-full conditions.
- Explain when quarantine is unavailable and permanent deletion is proposed.
- Clearly state that quarantine is not a backup.

### FR-08: History
Persist local scan sessions, cleanup operations, errors, quarantine activity, and storage snapshots.

### FR-09: Rules and scheduling
- Custom rules default to review-only.
- Scheduled scans may run automatically.
- Scheduled cleanup must not bypass explicit approval.
- No background destructive action.

## 8. User Experience and Design Direction

Build a polished, professional developer utility rather than a generic consumer PC cleaner.

### Main navigation
1. Overview
2. Applications
3. Storage Explorer
4. Cleanup Center
5. Quarantine
6. Insights
7. Automation
8. Settings

### Design principles
- Dark-first, with a complete light theme if practical.
- Neutral charcoal surfaces and restrained accent colors.
- Clear typography and strong information hierarchy.
- Compact, information-dense layouts.
- Accessible contrast and keyboard navigation.
- Clear loading, empty, error, and permission-denied states.
- Destructive actions must be visually distinct and require deliberate confirmation.
- Avoid decorative animations and oversized dashboard cards.

### Required screen behavior
- Dashboard: storage summary, distribution, largest consumers, recommendations, history.
- Applications: detected tools, version, storage breakdown, last scan, cleanup eligibility.
- Storage Explorer: tree view, treemap, search, sorting, category filters, path inspection.
- Cleanup Center: grouped resources, safety explanations, exclusions, preview and approval.
- Quarantine: recoverable items, original paths, restore conflicts, retention.
- Insights: historical trends and storage growth.
- Automation: scan schedules and notification preferences.
- Settings: scan boundaries, exclusions, privacy, theme, diagnostics, data location.

Do not fabricate app icons, application detection results, scan totals, or cleanup savings.

## 9. Architecture Requirements

Use a layered architecture:

```text
Flutter Desktop UI
    |
    | Typed asynchronous bridge
    v
Rust Core
    |
    +-- Discovery
    +-- Filesystem
    +-- Scanner
    +-- Analyzer
    +-- Classifier
    +-- Rules
    +-- Cleanup
    +-- Quarantine
    +-- Platform adapters
    +-- Database
    |
    +-- SQLite metadata
    +-- Local filesystem resources
```

### Flutter responsibilities
- Navigation and presentation
- User input and approvals
- Dashboard and charts
- Scan configuration
- Progress and cancellation UI
- Cleanup preview
- Quarantine and restore UI
- Settings and accessibility

Flutter must not directly perform privileged filesystem mutation.

### Rust responsibilities
- Filesystem traversal and metadata
- Application discovery
- Resource analysis and classification
- Cleanup validation and execution
- Quarantine and restoration
- Database access
- Platform-specific filesystem behavior
- Structured errors and operation recovery

### Module boundaries
Create independent modules/crates for:
- `prohori_core`
- `filesystem`
- `discovery`
- `scanner`
- `analyzer`
- `classifier`
- `cleanup`
- `quarantine`
- `rules`
- `database`
- `platform`
- `ffi_bridge`

Detectors must depend on shared contracts, not on Flutter UI code. Keep detector discovery/inspection separate from cleanup execution.

## 10. Repository Structure

Use or adapt this structure after inspecting the repository:

```text
prohori/
├── apps/
│   └── desktop/
│       ├── lib/
│       │   ├── app/
│       │   ├── core/
│       │   ├── features/
│       │   │   ├── dashboard/
│       │   │   ├── applications/
│       │   │   ├── scanner/
│       │   │   ├── explorer/
│       │   │   ├── cleanup/
│       │   │   ├── quarantine/
│       │   │   ├── insights/
│       │   │   ├── automation/
│       │   │   └── settings/
│       │   ├── data/
│       │   ├── domain/
│       │   └── main.dart
│       └── test/
├── crates/
│   ├── prohori_core/
│   ├── filesystem/
│   ├── discovery/
│   ├── scanner/
│   ├── analyzer/
│   ├── classifier/
│   ├── cleanup/
│   ├── quarantine/
│   ├── rules/
│   ├── database/
│   ├── platform/
│   └── ffi_bridge/
├── detectors/
│   ├── ai_agents/
│   ├── mobile/
│   ├── web/
│   ├── backend/
│   └── infrastructure/
├── shared/
│   ├── contracts/
│   ├── schemas/
│   └── fixtures/
├── docs/
│   ├── product/
│   ├── architecture/
│   ├── security/
│   ├── testing/
│   ├── platform/
│   └── decisions/
├── scripts/
├── packaging/
├── integration_test/
├── Cargo.toml
├── README.md
├── CONTRIBUTING.md
└── LICENSE
```

Do not create empty folders merely to imitate this tree. Add structure when the corresponding module is implemented.

## 11. Data and Persistence

Use SQLite for metadata and operation history, not as a copy of user file contents.

Core entities:
- Applications
- Detectors and detector versions
- Scan sessions
- Scan errors
- Resources
- Storage snapshots
- Cleanup rules
- Cleanup operations
- Cleanup operation items
- Quarantine items
- Application settings
- Schema migrations

Requirements:
- Foreign keys enabled.
- Versioned migrations.
- Transactions for database state changes.
- Appropriate indexes.
- UTC timestamps.
- WAL mode only where appropriate.
- Safe recovery after interrupted operations.
- No database record alone can authorize filesystem deletion.

Filesystem mutations and SQLite transactions are not one atomic transaction. Implement an operation state machine and reconcile actual filesystem state after restart.

Suggested states:
`PENDING → VALIDATING → EXECUTING → VERIFYING → COMPLETED`

Failure states:
`FAILED`, `PARTIALLY_COMPLETED`, `CANCELLED`, `RECOVERY_REQUIRED`

## 12. Detector Contract

Each detector should provide a versioned manifest and implement a shared contract.

Detector output should include:
- Stable detector ID
- Display name
- Detector version
- Application identity/version where known
- Resource path
- Resource category
- Classification
- Risk level
- Confidence
- Evidence/reason
- Cleanup eligibility
- Platform and version constraints

A detector must be deterministic, testable, and side-effect-free during discovery and inspection.

Do not execute arbitrary shell commands from detector manifests. If a supported tool's official CLI is needed for inspection, invoke it through a narrowly scoped, documented adapter with timeouts, argument validation, and no shell interpolation.

Dynamic third-party plugins are out of MVP scope. Begin with trusted, built-in detectors.

## 13. Security Requirements

Defend against:
- Path traversal
- Symlink attacks
- Windows junctions and reparse points
- TOCTOU/race conditions
- File replacement after preview
- Directory replacement
- Unexpected mount boundaries
- Permission escalation
- Malformed detector output
- Malicious imported configuration
- Database corruption
- Interrupted file operations

Use platform-appropriate safe filesystem APIs. Canonicalized path strings alone are not sufficient proof of file identity. Revalidate immediately before mutation and use file identity metadata/handle-based operations where supported.

Use least privilege:
- Scan user-owned paths by default.
- Request additional permissions only when needed.
- Explain why access is required.
- Never elevate privileges silently.
- Do not require administrator/root access for ordinary user-level cleanup.

Do not log file contents, credentials, tokens, or unnecessary sensitive paths. Provide redaction for diagnostic exports.

## 14. Platform Requirements

### Windows
- Support Windows 10/11 subject to verified toolchain compatibility.
- Handle local/roaming application data and temp directories.
- Account for NTFS metadata and reparse points.
- Avoid administrator privileges for ordinary user-level operations.

### macOS
- Handle user Library, Application Support, Caches, Logs, Xcode DerivedData, and simulator-related locations.
- Respect privacy permissions, sandboxing, and system protections.
- Do not imply that protected locations are accessible without user authorization.

### Linux
- Respect XDG cache/data conventions.
- Handle user-owned application paths and package caches.
- Respect permissions and avoid system-owned destructive operations.

Keep OS-specific behavior in Rust platform adapters, not scattered across UI code.

## 15. Performance Targets

Treat these as initial targets to validate on representative hardware, not as claims:

| Metric | Initial target |
|---|---|
| Cold launch | Under 3 seconds |
| Dashboard render after data is ready | Under 1 second |
| Typical memory use | Aim under 250 MB |
| Scan concurrency | Bounded and configurable |
| UI responsiveness | No blocking filesystem work |
| Cancellation | Prompt acknowledgment |
| Idle CPU | Minimal |
| Background network | Zero |

Use streaming traversal, bounded work queues, incremental persistence, and cancellation tokens. Benchmark large directories and millions of files without unbounded memory growth.

## 16. Testing and Quality Gates

### Rust unit tests
- Path normalization and boundary checks
- Classification and rules
- Resource eligibility
- Size aggregation
- Hashing behavior
- Database transactions
- Quarantine metadata
- Operation state transitions

### Flutter tests
- State management
- Navigation
- Forms and validation
- Loading/error/empty states
- Cleanup confirmation
- Accessibility basics

### Integration tests
- Flutter/Rust bridge
- Scanner and detector integration
- SQLite persistence
- Cleanup preview and execution
- Quarantine and restore
- Restart recovery

### Filesystem safety tests
Use temporary test directories and synthetic fixtures to test:
- Symlinks and broken symlinks
- Junctions/reparse points where supported
- Read-only and locked files
- Permission-denied directories
- Large and empty files
- Unicode and long paths
- Hard links
- Cross-volume behavior
- Concurrent file replacement
- Disk-full and partial-copy conditions

**Never run destructive tests against a real home directory, active workspace, or actual AI agent data.**

### Quality gates
- Formatters pass.
- Static analysis/lints pass.
- Unit tests pass.
- Integration tests pass.
- Supported platform builds pass.
- No known critical/high security issue remains.
- No cleanup operation can bypass approval.
- No unknown/protected resource can enter the verified-disposable queue.

## 17. Initial Implementation Roadmap

### Phase 0 — Foundation
- Inspect toolchains and repository.
- Create Flutter desktop shell.
- Create Rust workspace.
- Integrate typed bridge.
- Add SQLite and migrations.
- Add CI and platform build checks.
- Document architecture decisions.

### Phase 1 — Read-only scanner
- User-selected directory scanning.
- Streaming filesystem traversal.
- File and directory size aggregation.
- Progress and cancellation.
- Permission/error reporting.
- Storage report and dashboard.

**Phase 1 must not modify, move, or delete any scanned file.**

### Phase 2 — Initial detectors
- Claude Code
- Cursor
- OpenAI Codex
- Tool registry
- Versioned manifests
- Classification and protected-data policies

### Phase 3 — Safe cleanup
- Cleanup preview
- Explicit approval
- Revalidation
- Quarantine
- Restore
- Operation journal and restart recovery

### Phase 4 — Developer ecosystem
- Flutter/Dart
- Android Studio/Gradle
- Node.js/package managers
- Docker via supported interfaces
- Ollama and LM Studio inventory

### Phase 5 — Advanced management
- Storage history
- Trend insights
- Custom rules
- Scheduled scans
- Reports
- Detector SDK design

### Phase 6 — Release readiness
- Security review
- Performance benchmarks
- Signed packages
- Installers
- Accessibility review
- Documentation and release checklist

## 18. First Milestone: Core Foundation

The first implementation milestone is strictly read-only.

### Objective
Build a working Flutter desktop app that communicates with a Rust engine, scans a user-selected directory, and displays storage usage without changing any files.

### Required tasks
1. Inspect installed Flutter, Dart, Rust, and platform toolchains.
2. Inspect the repository and report existing structure.
3. Establish the Flutter desktop application.
4. Establish the Rust workspace and crate boundaries.
5. Integrate the typed Dart/Rust bridge.
6. Define shared request, response, progress, and error contracts.
7. Configure SQLite and migrations for scan metadata.
8. Implement safe, bounded filesystem traversal.
9. Implement directory and file size aggregation.
10. Implement progress reporting and cancellation.
11. Handle permission errors and files disappearing during scans.
12. Build the initial dashboard and scan flow.
13. Add Rust and Flutter tests.
14. Build and validate on the available host platform.
15. Document limitations and next steps.

### Acceptance demonstration
A user launches Prohori, selects a directory, starts a scan, sees real-time progress, can cancel it, and receives a report of the largest files and directories.

No cleanup, quarantine, move, or destructive operation is included in this milestone.

## 19. Required Engineering Workflow

For every task:

1. **Inspect:** Read relevant source files, project configuration, tests, and documentation before editing.
2. **Plan:** State the intended changes and identify risks.
3. **Implement:** Make the smallest coherent change.
4. **Test:** Run relevant formatters, analyzers, unit tests, integration tests, and builds.
5. **Review:** Inspect the diff for regressions, unsafe behavior, dead code, and scope creep.
6. **Document:** Update relevant docs and decisions.
7. **Report:** Summarize what changed, what passed, what failed, and what remains.

Do not:
- Rewrite the entire repository without justification.
- Add dependencies without explaining their purpose.
- introduce network services or telemetry.
- implement destructive behavior during the read-only milestone.
- fake scan data or cleanup results.
- swallow errors silently.
- leave critical safety assumptions undocumented.
- claim cross-platform support based on a single-platform build.

If a command cannot run in the current environment, state that clearly and provide the exact command and platform needed for verification.

## 20. Required Documentation Deliverables

Maintain:
- `README.md` — product overview, setup, build, and run instructions.
- `docs/product/PRODUCT_REQUIREMENTS.md` — product scope and requirements.
- `docs/architecture/SYSTEM_ARCHITECTURE.md` — components and dependencies.
- `docs/architecture/MODULE_BOUNDARIES.md` — responsibilities and contracts.
- `docs/security/THREAT_MODEL.md` — threats and mitigations.
- `docs/security/CLEANUP_SAFETY.md` — classification and mutation policy.
- `docs/testing/TEST_STRATEGY.md` — test levels and fixtures.
- `docs/platform/PLATFORM_SUPPORT.md` — OS behavior and limitations.
- `docs/decisions/` — architecture decision records.

Do not create documentation that describes unimplemented features as completed. Mark planned, implemented, tested, and verified status distinctly.

## 21. Definition of Done

A task is done only when:
- Its acceptance criteria are met.
- Implementation is integrated cleanly.
- Relevant tests pass.
- Errors are handled explicitly.
- Security implications are reviewed.
- Documentation is updated.
- No unrelated regressions are introduced.
- Remaining limitations are reported honestly.

A release is not production-ready merely because it compiles.

## 22. First Response Required From the Coding Agent

Before changing files, respond with:

1. A concise understanding of Prohori.
2. Repository and toolchain inspection findings.
3. Proposed implementation plan for Milestone 01.
4. Key risks and assumptions.
5. Exact commands you intend to run.
6. Any blocking questions, if genuinely necessary.

Then proceed with Milestone 01 if the repository and environment are ready. Do not implement cleanup or deletion functionality in this first milestone.

---

## Final Product Standard

Prohori is not another generic computer cleaner. It is a developer-first storage management platform that understands AI agent artifacts, development environments, build systems, dependency caches, containers, and local AI infrastructure.

Its competitive advantage is understanding:

1. Which application owns a resource.
2. Why the resource exists.
3. Whether it can be regenerated.
4. Whether removing it could damage a workflow.
5. How much storage can realistically be recovered.
6. Whether the operation can be reversed.

**Prohori — Take control of your developer storage. Clean intelligently. Protect what matters.**

**The ultimate success criterion:** A developer can reclaim storage with confidence and never lose important work because Prohori made an unsafe assumption.
