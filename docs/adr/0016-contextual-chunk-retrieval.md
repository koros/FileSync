# 0016: Contextual verified chunk retrieval

- Status: Implemented storage primitive; database adapter pending; independent review required
- Issue: [FS-014](https://github.com/koros/FileSync/issues/14)
- Builds on: ADRs 0012, 0014 and 0015

## Decision

Read a chunk only through an exact tenant/resource/revision/object binding loaded
from trusted immutable metadata. A digest or object UUID alone cannot request a
read. The storage adapter checks binding scope and the common policy evaluator
before touching the filesystem. Explicit revision bytes require `read`, `download`
and `history.read` together. No current-head selector exists yet, so there is no
shortcut based on an asserted current revision. Ownership, parent access and
administration still confer no content rights.

The storage primitive accepts only trusted current identity/resource/grant state
and trusted time. These types are not client DTOs, session authentication or a
revocation cache. A consuming service must load them while holding current-policy
locks, resolve the requested reference from authoritative metadata, retain the
transaction through byte materialization and recheck expiry before releasing bytes.
The primitive alone does not establish those database/session preconditions.

Open only a private regular final object using no-follow/nonblocking Unix flags.
The operator-controlled root and ancestor assumptions in ADR 0015 remain required.
Reject special files, nonprivate modes and unexpected length. Read at most declared
length plus one byte, retry at most eight consecutive interruptions, and verify the
complete chunk digest before returning any bytes. No file handle or path escapes.
Return a bounded, non-Debug, zeroizing buffer; errors retain no content, paths,
digests or object IDs. Bytes already delivered cannot be retracted by revocation.

## Integration plan and limits

The next deliverable is an immutable, bounded read catalog and database-backed
reader using the shared locked loader. It will authenticate the current session,
authorize before catalog/storage lookup, and recheck session/grant expiry after
I/O. The catalog is a resource/revision-to-manifest/object mapping, not the FS-016
head/CAS/commit protocol. No upload, publication or global hash API is introduced.
Future publication must establish complete durable content before committing a
catalog row, and whole-file integrity before acknowledging a revision.

This checkpoint adds no HTTP endpoint and does not claim end-to-end session or
catalog authorization until that consuming adapter exists. Independent human
review is required before merging the storage boundary and any migration.

## Verification

Tests cover the conjunction of permissions, every catalog action alone, inactive
and foreign context, nil references, malformed lengths, corruption/truncation,
extra bytes, private modes, symlinks, directories, FIFOs, short reads, interrupted
and failed I/O. A maximum-sized chunk returns exact bytes. A compile-fail doctest
prevents Debug on verified content. Session notes record executed gates.
