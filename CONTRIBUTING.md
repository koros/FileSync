# Contributing

Start with an [issue](https://github.com/koros/FileSync/issues). Read the
[architecture](docs/architecture/README.md), [AGENTS.md](AGENTS.md) and the issue's
acceptance criteria. Discuss significant scope changes through an RFC and ADR.

Use short-lived branches such as `fs-002/architecture`. Submit small pull requests
linked to the issue, with tests, documentation, actual commands/results and
remaining risks. Conventional Commit subjects are recommended (`docs:`, `feat:`,
`fix:`, `test:`, `ci:`). Keep dependency and lockfile changes reviewable.

Run the commands in the README. Do not commit secrets or real user/corporate data.
Use synthetic fixtures and isolated temporary roots. File security reports
privately as described in SECURITY.md, never as actionable public bug reports.

Contributions are under Apache-2.0. No CLA or mandatory DCO has been selected;
changes to contribution terms require the owner's explicit decision.

All behavior changes require review. Security-sensitive code, permissions,
cryptography, synchronization safety, migrations and releases need independent
human review. The current automation cannot supply that review. A single owner
must document unavailable independent review rather than claim it happened.

Keep `main` buildable. Maintainers squash approved PRs after required checks.
Never force-push `main` or bypass review to satisfy an issue count.
