# Tracker and first M0 foundation — 2 December 2026

## Verified repository

The owner supplied <https://github.com/koros/FileSync>. It was empty and public with
issues enabled. Existing Git credentials authenticate as `koros` with admin,
maintain, push, triage and pull permissions. Used the official GitHub REST API
through curl with credential delivery on stdin; no credential was printed or
persisted. Python's default CA configuration failed verification, so curl's
working system trust was used without disabling TLS checks.

Initialized local `main`, set the supplied `origin`, and pushed the initial
specification/backlog commit `3eb66e5`. Its four Markdown hard-break lines are
preserved from the original; `.gitattributes` allows Markdown line-end spaces.

## Tracker

Created 68 issues and 9 milestones. Created 27 of 29 required labels and reused
the existing `good first issue` and `help wanted` labels, preserving their edits.
All initial issue milestones, labels and textual real-number dependencies passed
remote validation. `github-tracker.json` records initial counts and actual links.
`tracker-reconciliation.json` records a subsequent reconciliation.

The owner explicitly approved Apache-2.0. Added the official unmodified license,
NOTICE, governance/contribution/security/conduct documents and accepted license
ADR. No mandatory CLA/DCO is selected. Independent security review is not claimed.

## Foundation evidence

- Official Rust stable manifest: 1.100.1, dated 27 November 2026.
- `rustc +1.100.1 --version`: 1.100.1 (20ddd0171 2026-11-25).
- Toolchain installation succeeded; subsequent rustup self-update check timed out.
- `cargo build --workspace --locked`: passed.
- `cargo fmt --all -- --check`: passed.
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: passed.
- `cargo test --workspace --all-targets --all-features --locked`: 2 process tests passed.
- `cargo doc --workspace --no-deps --locked`: passed.
- `python3 -m unittest discover -s tests/planning -q`: 10 tests passed.
- Official LICENSE matches downloaded Apache text byte-for-byte.

The server binary only supports `--version`; no application runtime is present.
Issues remain open pending acceptance verification and linked PR review. Next
scopes: FS-003 local checks, FS-004 CI, then FS-005/006/007 and FS-008 in dependency
order. No application release or security guarantees are claimed.
