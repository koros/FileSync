# PR #82 conflict reconciliation — 6 December 2026

## Resolution

Merged main commit `bc256ba` into `codex/fs-011/policy-model` without rewriting
history. Main includes owner-merged PR #81's FS-013 manifest primitives; this
branch adds FS-011 policy primitives. No issue closure or main-branch merge is
part of this reconciliation.

Eight overlapping files were reconciled: Cargo workspace/lockfile, Dockerfile,
critical coverage list, README, changelog, ADR index and architecture overview.
Both crates, both Docker build inputs, both coverage gates and both ADR entries
are retained. The lockfile differs from main only by the internal policy package
and its server test dependency; external pins were not updated. Policy/server
code and migration are unchanged from the original PR head; protocol source
matches main. Documentation reflects the combined implementation status without
claiming resource routes or file synchronization are available.

## Executed evidence

- `cargo metadata --locked --no-deps --format-version 1` passed for all four members.
- `python scripts/check all` passed locked builds, Clippy with warnings denied,
  formatting, lint/secret/config/API checks, Rust tests, compile-fail doctests,
  rustdoc and 19 Python infrastructure tests.
- `python scripts/check coverage` passed all 38 Rust tests, including real
  isolated PostgreSQL migration/upgrade, policy and identity integration tests.
  All six critical runtime modules exceed 90%, and workspace coverage exceeds
  80%. Policy is 58/58 lines (100%); protocol is 152/159 (95.60%). Test modules
  remain separate from runtime files. Temporary DB credentials/container cleaned.
- `cargo deny --locked check --hide-inclusion-graph` passed advisories, licenses,
  source and dependency-ban policy.

- `python scripts/compose_smoke.py` passed the fresh locked non-root build,
  migrations, PostgreSQL/server health and live readiness, then cleaned only its
  own temporary project/volume.

CI outcomes for the pushed head are recorded in the PR after they finish.
Independent review requirements for the original security/migration work remain
unchanged; a conflict-resolution merge does not supply that review.
