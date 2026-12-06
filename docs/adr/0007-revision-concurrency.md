# 0007: Immutable revisions and serialized commit authority

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-016](https://github.com/koros/FileSync/issues/16)

## Context

Concurrent writes and revocation must never silently overwrite data or acknowledge a revision whose bytes are not durable.

## Proposed decision

Treat the resource head as an optimistic compare-and-swap pointer to immutable revisions with real parent links. Commit only after verified durable blobs; recheck identity, current policy and expected head in an explicit transaction that also records audit/change/outbox and idempotent outcome. Preserve an authorized divergent candidate without moving the head.

## Alternatives and consequences

Last-writer-wins and mutable old versions violate recoverability. Full Git branching and atomic multi-file commits are future feasibility work, not prerequisites for a file revision graph.

## Deferred choices and limits

Select and review exact resource/policy lock ordering and transaction/isolation strategy before implementing FS-016. Define fingerprint/idempotency retention, lost-ack status lookup and conflict state transitions. Do not claim an ancestry merge that did not happen.

## Security effects and acceptance evidence

Use deterministic barriers for concurrent pushes and revocation races. Demonstrate one head winner, preserved candidate, rejected stale resolution, safe retry after lost acknowledgement and no acknowledged corrupt head under storage/DB failure.
