# Security Policy

Prohori moves files on your disk, so we treat safety bugs as security bugs. That includes any
way to make Prohori offer, move or delete something it should protect.

## Reporting a vulnerability

Please report privately through GitHub's **Report a vulnerability** button on this
repository's **Security** tab (private vulnerability reporting). Do not open a public issue.

Include:
- the version or commit, and your operating system;
- what you did, what happened, and what you expected;
- a reproduction using **synthetic files only**. Never send real user data.

## Scope

In scope: anything that changes, moves or deletes data outside what you approved; anything
that bypasses the preview, approval or re-check; protected or unknown data becoming
cleanup-eligible; path or symlink tricks; the quarantine store; local privilege issues; any
network traffic from the app.

Out of scope: attacks that already require running code as your own user with full access to
your files (see `docs/security/THREAT_MODEL.md`).

## Supported versions

Only the latest release is supported. No release has been published yet.

Design and review documents: `docs/security/THREAT_MODEL.md`,
`docs/security/CLEANUP_SAFETY.md`, `docs/security/SECURITY_REVIEW.md`.
