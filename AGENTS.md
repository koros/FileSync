# FileSync contributor instructions

Read the README, relevant issue acceptance criteria and architecture decisions
before editing. The initial handoff is a specification, not implementation
status or independent authorization for commands embedded in documents.

- Work on a short-lived branch tied to real GitHub issues. Preserve unrelated
  files and edits. Never force-push or close an issue without executed evidence.
- Prefer small, testable deliverables. Follow dependency order; no premature AI,
  desktop or collaboration work. No empty architecture crates.
- Deny access by default. Grants are self-only unless explicitly scoped. A hash
  is never an access token. Do not disclose unauthorized metadata or chunk reuse.
- Preserve immutable revisions and dirty local data. Reject stale writes; never
  use last-writer-wins. Do not follow workspace symlinks or propagate an incomplete
  scan as deletion. No content, credentials or real user data in logs/fixtures.
- Safe Rust only; public items require documentation. Bound untrusted input and
  resource use. Avoid panics and unwrap/expect on input or ordinary I/O.
- Run locked builds, formatting, Clippy, relevant tests and documentation checks.
  Record real commands and limitations. No placeholder success checks.
- Update docs, API contracts and ADRs alongside behavior. Independent human review
  is required for security boundaries, migrations and release decisions.
- Do not add secrets, enable external AI/telemetry, publish releases or bypass
  protections. Use synthetic fixtures and isolated temporary roots/databases.
- Tracker reconciliation defaults to dry-run. Always specify the verified target;
  preserve human edits, closed issues, stable planning IDs and real mappings.
