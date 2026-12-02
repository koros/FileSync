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

First observe successful real job names, then require them for main. Intended
contexts: `checks (ubuntu-24.04)`, `checks (macos-15)`, `checks (windows-2025)`,
`coverage` and `supply-chain`. Do not add a nonexistent status gate or lock out the
sole maintainer. Enforce no force pushes/deletions and resolve conversations.
Record actual settings/API limitations in the session evidence before claiming
protection. The licensing/Rust foundation reached main through PR #69; remaining M0 PRs
must be reviewed in dependency order. Basic protection is active: no force
push/deletion, admin enforcement and conversation resolution. Required status
contexts are not yet active because the workflow has not reached main. All five
initial jobs passed in [the actual CI run](https://github.com/koros/FileSync/actions/runs/46915626303).
The runtime slice adds `api` and `compose` jobs; observe those results before
requiring them. The coverage job now runs real isolated PostgreSQL/process tests
and publishes both LCOV and live contract reports.

One verified owner exists. No independent reviewer is fabricated. Governance
requires human review for behavior and independent review for security boundaries,
migrations and releases. Those gates remain pending where no reviewer is available.
Do not close issues because a workflow file or scaffold merely exists.

## Dependencies

The initial Rust application has no third-party dependencies. cargo-deny still
runs actual advisory/license/source checks; it is not a substitute for human
review. New dependencies require license, maintenance, native-build, MSRV and
advisory review, exact direct version decisions and a committed Cargo.lock.

Python dev tools are development-only; hashed pins are reviewed separately from
runtime distribution. See requirements/dev.in and the lockfile for exact versions.
