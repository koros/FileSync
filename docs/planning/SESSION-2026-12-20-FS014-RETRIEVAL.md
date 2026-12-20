# FS-014 authorized retrieval — 20 December 2026

## Checkpoint 1: Shared locked authorization loader

Started from clean `fc9e163` on `codex/fs-014/blob-ingestion`, targeting the verified
`koros/FileSync` origin. Read contributor instructions, README, architecture,
current FS-014 acceptance criteria and relevant storage/policy/revision ADRs.
The user explicitly requested authorized retrieval and commit/push per change.

Extracted the existing metadata reader's trusted session/resource loader into
crate-private transaction and locked-resource contexts. The same queries, shared
row locks, row bounds, default-deny evaluator and database-clock expiry check are
retained. Contexts have no serialization or Debug and cannot come from client
claims. Metadata still requires discover; response fields and errors are unchanged.
No storage read or migration is introduced by this checkpoint.

`cargo test -p filesync-server --lib --locked` passed all seven unit tests.
`PATH="$PWD/.venv/bin:$PWD/.tools/bin:$PATH" python scripts/check coverage` passed
all 60 Rust tests with isolated PostgreSQL, the actual metadata route/action
matrix and all ten critical-module gates. Resource access is 178/179 lines
(99.44%). Deterministic policy/user/membership lock-barrier tests and generic
metadata/hash probe tests still pass. The harness cleaned its credentials and
owned container. Required fast/full commit/push hooks run at publication.
