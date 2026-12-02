# Local quality gates and CI — 2 December 2026

Foundation PR: <https://github.com/koros/FileSync/pull/69> (open for review).
The official Apache-2.0 text, governance and minimal build are available there.
Private vulnerability reporting was enabled successfully through GitHub's API.
Issue #1 records the owner decision and no longer carries pending-decision labels.
No issue has been closed.

Second full remote tracker apply: 29 labels, 9 milestones and 68 issues reused;
zero creations. The report is tracker-reconciliation.json. Existing human edits
and closed states are preserved by tests and reconciliation policy.

## Actual validation

- `python scripts/check all`: passed (using the pinned .venv).
- Python suite: 14 tests passed, including deliberately failing formatting,
  lint, Markdown, secret and malformed/duplicate config fixtures.
- Rust suite: 2 process tests passed.
- `python scripts/check coverage`: passed the 80% line gate after correcting
  missing report-directory creation; actual skeleton coverage was 100% of 8 lines.
- `cargo llvm-cov report --summary-only`: 100% lines, regions and functions;
  branch coverage not available/claimed.
- `cargo deny --locked check`: advisories, bans, licenses and sources passed.
- Verified actionlint 1.7.12 archive checksum; `actionlint -shellcheck=` passed.
- Installed pre-commit and pre-push locally with the documented command.
- `pre_commit run --all-files --hook-stage pre-commit`: passed.

Tool packages were installed only under .venv and .tools. Rustup installed the
pinned compiler and llvm tools. cargo-deny's published tool lockfile emitted a
yanked sha2 0.11.2 warning during install; that package was not built in the active
host dependency graph. No third-party Rust application dependencies exist yet.

## Remaining gates

Remote matrix, coverage and supply-chain job results must be observed after the
quality-gates PR is pushed. Branch protection is not yet claimed configured;
apply only verified status names and document the sole-maintainer review limit.
CI files are not evidence that main has run them. Release publishing, DB smoke,
API drift, domain coverage and E2E are subsequent scoped tasks.
