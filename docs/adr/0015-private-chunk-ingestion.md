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

There is no tenant-facing content read, existence or listing/HTTP API. The
contextual storage-read primitive and its consuming-adapter requirements are
specified in [ADR 0016](0016-contextual-chunk-retrieval.md). An offline
operator inspection command emits only bounded aggregate entry counts, as described
below. A receipt exposes only an opaque
object ID and cannot grant content access. Future revision persistence must bind
object references to trusted resource/revision metadata, and content retrieval
must use the common current-policy evaluator before touching storage. No hash
endpoint or metadata migration is introduced. Empty files use zero manifest
chunks and need no zero-length blob.

This slice does not complete FS-014: authorized revision retrieval, operator
recovery tooling, native Windows support and broader filesystem/power-loss
evidence remain outstanding. Independent human
review is required before merging this new storage boundary. FS-012 consuming
storage permission tests remain pending until a real retrieval boundary exists.

## Evidence

Unit tests use isolated synthetic roots and check exact maximum-size bytes,
owner-only modes, length/hash rejection, failed/interrupted readers, concurrent
identical uploads, unsafe roots and symlink ancestors. A subprocess exits during
streaming and demonstrates private uncommitted staging plus a successful subsequent
ingestion. Additional subprocesses exit immediately after writing, syncing the
file, publishing the link and syncing the directory. Reopening never promotes
staging or imports orphaned objects into metadata. Injected partial-write ENOSPC,
file-sync, publication and directory-sync errors return no receipt and preserve
existing content. A real hard-link collision test verifies no replacement.

`python scripts/storage_linux.py` runs these tests in a pinned disposable Linux
container. A dedicated 64-KiB tmpfs exercises a real kernel ENOSPC during a one-MiB
write, verifies no receipt or new blob, preserves prior content and permits a
subsequent small write after staging cleanup. The source snapshot is read-only;
only container-owned temporary filesystems receive fixtures. Cleanup targets only
the invocation's randomly named container, including on timeout. CI runs this
harness after PostgreSQL coverage. These are process-death and I/O fault tests,
not power-loss tests or proof of a transactional revision implementation.
Executed commands and remaining validation limits are recorded in the session note.

## Offline operator inspection — 20 December 2026

Add `filesync-server storage-inspect --root DIRECTORY` for read-only recovery
triage, independent of database credentials. OS access to the existing private
root is the operator boundary; no HTTP or grant bypass is introduced. Writers
must be stopped and the trusted root kept unchanged; enumeration is not a locked
snapshot. Return only staging/blob entry counts and their summed lengths, never
paths, names, object identities or content. Hard links count separately and the
length sum is not physical storage usage.

Inspect at most 100,000 flat entries. Noncanonical/nil object names, unexpected
extensions, symlinks, directories, special files, nonprivate modes, invalid lengths
and any enumeration/metadata error reject the entire report. Staging may be empty;
blobs must be nonempty and all entries must fit the fixed chunk limit. Incomplete
scans return no counts. The command never deletes, promotes, repairs or marks an
object reachable. A successful report does not establish integrity or safe cleanup.
The [operator procedure](../operations/storage-inspection.md) documents these limits.
