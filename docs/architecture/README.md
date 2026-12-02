# Architecture baseline

FileSync will be a self-hosted modular monolith. The server is authoritative for
identity, policy, immutable history and resource heads; clients are untrusted.
The only current Rust code is the server version-command skeleton.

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
Implement and test these invariants before claiming they hold. Initial API,
threat-model, concurrency, storage and offline ADRs remain future foundation work.
