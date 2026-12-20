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

## Checkpoint 2: Policy-checked verified storage reads

Checkpoint 1 was committed and pushed as `a1e913e` with both publication hooks
passing. Added the bounded storage read primitive described by ADR 0016. It
requires trusted policy and exact resource/revision/object binding context; all
three read/download/history rights are required before any object lookup. No
session, metadata loader or HTTP authorization is claimed by this primitive alone.
The next checkpoint supplies those database preconditions.

The reader rejects nonprivate/symlink/special objects, checks exact length/hash
and returns only a complete zeroizing, non-Debug chunk buffer. It reads at most
declared length plus one byte with bounded interruption retries. Tests exercise
missing rights, each catalog action alone, foreign/nil/inactive contexts, malformed
lengths, corrupt/partial/excess bytes, symlinks, FIFOs, errors and maximum-sized
chunks. Existing policy/zeroize dependencies are reused at their locked versions.

`cargo test -p filesync-storage --offline` passed 21 macOS unit tests and the new
sensitive-buffer compile-fail doctest. Final coverage results are recorded below.

`PATH="$PWD/.venv/bin:$PWD/.tools/bin:$PATH" python scripts/check coverage` passed
all 66 Rust tests with isolated PostgreSQL, actual metadata permission tests,
the workspace 80% gate and all eleven critical-module 90% gates. Retrieval is
74/74 lines (100%); this does not prove every branch or database precondition.
`.venv/bin/python scripts/storage_linux.py` passed 22 Linux storage tests,
including real ENOSPC/crashes, reader negatives and the compile-fail doctest.
`PATH="$PWD/.venv/bin:$PWD/.tools/bin:$PATH" python scripts/check all` also passed
the locked build, formatting, warnings-denied Clippy, unit/process/doctests,
rustdoc, API/source/security checks and 21 Python tests. No public route or
external dependency version changed. Commit/push hooks remain enabled.
