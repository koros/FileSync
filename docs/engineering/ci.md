# CI, review and supply chain

PRs and pushes to main run shared checks on Ubuntu 24.04, macOS 15 and Windows
2025. Separate Linux jobs enforce Rust coverage and cargo-deny policy and lint
workflows. Reports are GitHub artifacts, with no external coverage SaaS. Action
references use verified full commit SHAs with tag comments. Tokens have only
contents:read; checkout does not persist credentials. Fork code never receives
release credentials or runs in pull_request_target. Jobs have bounded timeouts.

The initial workflow deliberately has no deployment or release publisher. A
release needs reviewed security gates, clean install/upgrade, offline runtime
verification, hashes/SBOM and approved provenance. A manually approved release
pipeline will be added with actual packages rather than a placeholder uploader.

Dependabot covers Cargo, Actions and Python tools. A weekly advisory workflow is
versioned but scheduling becomes active only after it exists on the default
branch. No nightly fuzz/performance suite is claimed before those harnesses exist.

## Protection rollout

All seven checks passed on merged main commit `da30c51` in
[run 46932783006](https://github.com/koros/FileSync/actions/runs/46932783006).
Required main contexts are `checks (ubuntu-24.04)`, `checks (macos-15)`,
`checks (windows-2025)`, `coverage`, `supply-chain`, `api` and `compose`, bound to
the verified GitHub Actions app. Strict up-to-date branches, admin enforcement,
no force pushes/deletions and resolved conversations are enforced. No formal
GitHub approval count is required: the sole owner cannot approve their own PR.
Human review of security boundaries/migrations/releases remains a process gate;
no independent review record is fabricated from a merge.

Coverage runs real isolated PostgreSQL/process tests and publishes LCOV and
live response reports. API validation compares both the release baseline and
immutable PR/push base; Compose runs a clean non-root build/readiness smoke.

One verified owner exists. No independent reviewer is fabricated. Governance
requires human review for behavior and independent review for security boundaries,
migrations and releases. Those gates remain pending where no reviewer is available.
Do not close issues because a workflow file or scaffold merely exists.

## Dependencies

The status server uses the pinned Axum/Tokio/Serde/SQLx stack. cargo-deny
runs actual advisory/license/source checks; it is not a substitute for human
review. See THIRD_PARTY_NOTICES.md for the reviewed license inventory. New dependencies require license, maintenance, native-build, MSRV and
advisory review, exact direct version decisions and a committed Cargo.lock.

Python dev tools are development-only; hashed pins are reviewed separately from
runtime distribution. See requirements/dev.in and the lockfile for exact versions.
