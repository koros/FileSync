# Architecture baseline

FileSync will be a self-hosted modular monolith. The server is authoritative for
identity, policy, immutable history and resource heads; clients are untrusted.
The current Rust scaffold has version, migration and status-server commands.
The identity slice adds a reusable transport/storage-independent crypto crate,
operator-only bootstrap and database-authoritative sessions. HTTP identity DTOs
and adapters remain separate from those primitives. The accepted policy crate and
migration constrain tenant/workspace/resource context and implement pure self-only
decisions ([ADR 0013](../adr/0013-policy-model.md)). FS-012 proposes a current-state
metadata boundary in [ADR 0014](../adr/0014-resource-authorization.md). File transfer,
provisioning and policy-management APIs are not implemented.

The accepted protocol crate implements bounded SHA-256/1 MiB manifests independently
of identity, HTTP and storage. It validates structure, exact chunk bytes and complete
stream integrity, and creates no revision or access capability. See
[ADR 0012](../adr/0012-manifest-primitives.md).

The storage crate adds write-only, bounded verified chunk ingestion, file/directory
sync and immutable publication without physical reuse. It has no content-serving
HTTP integration. Its Unix-only filesystem trust assumptions and remaining
FS-014 gates are in [ADR 0015](../adr/0015-private-chunk-ingestion.md).
The contextual chunk-read primitive checks trusted policy and verifies complete
bytes; its database/session adapter is pending in [ADR 0016](../adr/0016-contextual-chunk-retrieval.md).
An offline operator command can inspect bounded aggregate entry counts without
reading content or modifying storage; it is not a reachability or integrity check.

```mermaid
flowchart LR
  Clients[CLI and future browser] --> API[Versioned API]
  API --> Policy[Central authorization]
  API --> Domain[Revision and sync domain]
  Policy --> DB[(PostgreSQL)]
  Domain --> DB
  Domain --> Blobs[Private immutable blob adapter]
```

This diagram is the target, not deployed functionality. Separate domain types,
transport DTOs, persistence and OS adapters. Avoid circular dependencies and
unneeded abstraction crates. PostgreSQL will hold transactional metadata; private
local filesystem chunks precede any optional S3 adapter. Client SQLite and the
web client arrive only in their dependent milestones.

## Invariants

- Self-only grants by default; no metadata, history or hash-existence leakage.
- Authorization checked at every protected boundary and again at commit.
- Durable, verified blobs before immutable revision and atomic head commit.
- Divergent writes preserve candidates; never overwrite dirty local data.
- Revocation stops future access and is not deletion of local copies.
- No symlink escape, mandatory cloud dependency, telemetry or external AI.

[The handoff](../planning/FILESYNC_CODEX_HANDOFF.md) specifies the detailed model.
Implement and test these invariants before claiming they hold. API/development choices are recorded in ADR 0004. The authorization design in
[PR #71](https://github.com/koros/FileSync/pull/71) was explicitly approved by the
owner; implementation security reviews remain separate gates.
Concurrency, storage-durability and offline-release decisions remain future work.
