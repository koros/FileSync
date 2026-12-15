# 0015: Private chunk ingestion before revision integration

- Status: Implemented proposal; independent security review pending
- Issue: [FS-014](https://github.com/koros/FileSync/issues/14)
- Builds on: ADRs 0008, 0012 and 0014

## Decision and scope

Add a transport-independent, write-only local storage crate. It accepts a reader,
declared nonzero chunk length up to one MiB and expected SHA-256. An eight-KiB
buffer streams exact bytes into an exclusive, owner-only staging file. Read one
extra byte to detect excess input; reject short streams, wrong hashes and I/O
errors. At most eight consecutive interrupted reads are retried. The caller must
bound blocking reader duration, concurrent requests and logical storage quotas.

Sync the verified file, atomically hard-link it to a fresh random object identity
without replacing any destination, then sync the containing directory before
returning a receipt. UUID object identities are independent of hashes. Identical
content receives separate objects: ingestion exposes no physical reuse signal.
The root must reside on a local filesystem supporting hard links and directory
sync. Filesystem/hardware durability guarantees remain an operator prerequisite;
this implementation does not establish power-loss behavior on every filesystem.

Staging removal is best effort after the operation. A crash before publication
can leave a private staging file. Failure after publication can leave an
unreferenced complete object; an error must never authorize a revision commit.
Do not scan staging files into metadata, promote them during recovery, or infer
successful metadata commits from directory contents. No garbage collection or
automatic recovery deletion is enabled. Operators need capacity monitoring;
repeated failures can consume disk until reviewed recovery tooling arrives.

## Filesystem trust and portability

Only Unix is currently implemented. Opening other platforms fails closed pending
native ACL and durability tests. The operator provisions an absolute, owner-only
root outside synced workspaces and durably creates its parents. Symlink components,
parent traversal, non-directories and group/other permissions on the root are
rejected. Staging creation is exclusive and never follows a final symlink.

The root and its ancestors are trusted operator configuration and must not be
renamed or mutated by other processes during operation. Path checks are not a
capability-based defense against hostile same-user directory replacement. This
adapter must never be pointed at client-controlled workspace trees. Capability
relative traversal and cross-platform ACL support require separate implementation
and tests before broadening that boundary. Private files are not encryption at rest.

## Retrieval and integration gate

There is no read, existence, listing or HTTP API. A receipt exposes only an opaque
object ID and cannot grant content access. Future revision persistence must bind
object references to trusted resource/revision metadata, and content retrieval
must use the common current-policy evaluator before touching storage. No hash
endpoint or metadata migration is introduced. Empty files use zero manifest
chunks and need no zero-length blob.

This slice does not complete FS-014: authorized revision retrieval, disk-full and
sync/publication fault injection, crashes at each finalization boundary, restart
recovery policy and Linux filesystem evidence remain required. Independent human
review is required before merging this new storage boundary. FS-012 consuming
storage permission tests remain pending until a real retrieval boundary exists.

## Evidence

Unit tests use isolated synthetic roots and check exact maximum-size bytes,
owner-only modes, length/hash rejection, failed/interrupted readers, concurrent
identical uploads, unsafe roots and symlink ancestors. A subprocess exits during
streaming and demonstrates private uncommitted staging plus a successful subsequent
ingestion. This is process-death evidence during staging, not a power-loss test.
Executed commands and remaining validation limits are recorded in the session note.
