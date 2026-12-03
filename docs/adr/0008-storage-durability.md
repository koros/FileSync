# 0008: Private immutable local blob storage

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-014](https://github.com/koros/FileSync/issues/14)

## Context

Acknowledgement must survive ordinary process failure, and resource authorization must protect retrieval and reuse even when hashes are known.

## Proposed decision

Start with a private local filesystem adapter behind a small storage interface. Stream bounded writes to private staging, verify supplied length/hash, flush and atomically finalize immutable content before metadata commit. Resolve all reads through an authorized resource/revision context. Disable committed-content GC initially.

## Alternatives and consequences

Direct unauthenticated hash/object URLs and mutable shared blobs are rejected. S3-compatible storage is an optional later adapter with the same contract tests, not a mandatory hosted dependency.

## Deferred choices and limits

Review durable file and directory sync/finalization semantics on each supported OS, concurrent identical writes, storage-key layout, staging expiry and error recovery before FS-014. Do not equate hidden files with encryption at rest.

## Security effects and acceptance evidence

Fault tests must cover partial/corrupt writes, interrupted finalization, disk full and concurrent identical content. GC needs reachability over revisions/conflicts/uploads/backups, dry-run and a safety delay before it may be enabled.
