# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

> **Status:** Windows signing through SignPath is **set up in CI but not yet active**. It turns
> on once the project is accepted by the SignPath Foundation and the repository settings below
> are added. Until then, Windows files are published unsigned and named `-unsigned`.

## What is signed

| Platform | Signed files | How |
|---|---|---|
| Windows | `prohori.exe` and the installer `prohori-<version>-windows-x64-setup.exe` | SignPath, from builds made by GitHub Actions on GitHub-hosted runners (`.github/workflows/release.yml`) |
| macOS | The app bundle | Ad-hoc only for now; Developer ID signing and notarization run when their secrets are configured |
| Linux | Packages | `SHA256SUMS`; detached GPG signatures when a key is configured |

Only binaries built from this repository's source are signed with the SignPath Foundation
certificate. Third-party binaries bundled with the app (the Flutter engine and plugin DLLs)
are not signed with it. Every signed file must carry the product name **Prohori**, the company
**The Prohori Authors** and the release's version; SignPath refuses to sign files that don't.

## Team roles

| Role | Who | Responsibility |
|---|---|---|
| Committers and reviewers | [Repository collaborators with write access](https://github.com/sohailmahmud/Prohori/graphs/contributors) | May change the source; every change from people outside this group is reviewed by a member of it before merging |
| Approvers | [Repository owner](https://github.com/sohailmahmud) | Manually approves every signing request in SignPath |

All team members use multi-factor authentication for GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless
specifically requested by the user or the person installing or operating it.

Prohori makes no network requests at all: it has no telemetry, analytics, update checks or
accounts. Its only optional external process is Docker's own `docker system df` command, run
on your request and reading local information only.

## How a signed release is made

1. A maintainer starts the **Release** workflow (`Actions › Release › Run workflow`, tag
   `v<version>`) or pushes the tag.
2. GitHub Actions runs every CI gate and builds the app on GitHub-hosted runners.
3. The workflow submits `prohori.exe` to SignPath. An approver reviews and approves the
   request in SignPath; the signed file comes back to the same workflow run.
4. The installer is built from the signed app and submitted to SignPath; an approver approves
   the second request.
5. The workflow checks both signatures and publishes the release with `SHA256SUMS`.

Each release therefore needs **two approvals** in SignPath. The workflow waits up to an hour for
each.

---

## Setup (project owner)

Do these once. Nothing here goes into the repository files; secrets stay in GitHub and SignPath.

### 1. Apply to the SignPath Foundation

Apply at <https://signpath.org/apply>. The Foundation's conditions
(<https://signpath.org/terms>) and where Prohori stands:

| Condition | Status |
|---|---|
| OSI-approved license, no proprietary components | ✅ Apache-2.0; all dependencies permissive (`scripts/third_party_licenses.py`) |
| Actively maintained, already released | ✅ 0.1.0 released; publish the installer once (unsigned) before applying, as the form to be signed must already be released |
| Functionality described on the download page | ✅ README and release notes |
| Built from source in CI on GitHub-hosted runners | ✅ `release.yml` |
| Signs only own binaries; metadata restrictions | ✅ `packaging/signpath/*.xml` |
| No malware, no hacking tools, no data collection | ✅ no network access at all |
| Announces system changes; offers uninstallation | ✅ installer with uninstaller; it never removes your data or quarantine |
| Code signing policy on the home page, roles, privacy statement | ✅ this page, linked from the README |
| MFA for all team members on GitHub and SignPath | ⬜ you: enable and keep enabled |
| Manual approval of every release | ⬜ you: configure the signing policy with approval (step 2) |

### 2. Configure SignPath

In the SignPath web app, after acceptance:

1. **Trusted build system:** add the predefined **GitHub.com** trusted build system to the
   organization and link it to the project.
2. **Project:** slug `prohori`, linked to this repository.
3. **Artifact configurations:** create two, pasting the XML from this repository:
   - slug `windows-app`: `packaging/signpath/windows-app.xml`
   - slug `windows-installer`: `packaging/signpath/windows-installer.xml`
4. **Signing policy:** slug `release-signing`, using the SignPath Foundation certificate, with
   manual approval by the approvers listed above.
5. **CI user:** create a user with *submitter* permission on that signing policy, and an API
   token for it.

Optionally install the SignPath GitHub App on the repository (only needed for audit-log based
policies).

### 3. Configure the GitHub repository

In **Settings › Secrets and variables › Actions**:

| Kind | Name | Value |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | the CI user's API token |
| Variable | `SIGNPATH_ORGANIZATION_ID` | your SignPath organization ID |
| Variable (optional) | `SIGNPATH_PROJECT_SLUG` | only if not `prohori` |
| Variable (optional) | `SIGNPATH_SIGNING_POLICY_SLUG` | only if not `release-signing` |

Once `SIGNPATH_API_TOKEN` and `SIGNPATH_ORGANIZATION_ID` exist, the next release run signs
automatically and the Windows files lose their `-unsigned` suffix.

### Not yet verified

The SignPath steps have not run yet (they need the account above). SignPath's documentation
does not say whether files a configuration doesn't list are passed through unchanged; the
workflow replaces the whole app folder with SignPath's output, so check the first signed
release's zip contents. The installer itself is built in CI on every change.
