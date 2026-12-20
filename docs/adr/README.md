# Architecture decision records

ADRs are append-only decisions with explicit status. Amend a proposal during
review; supersede accepted decisions with a new ADR rather than silently changing
security or product semantics. Link the real issue and review evidence.

- [0001: Apache-2.0 licensing](0001-license.md)
- [0002: Minimal Rust modular monolith foundation](0002-foundation.md)
- [0003: Explicit authorization and trusted-server boundary](0003-authorization.md)
- [0004: M0 status runtime and migration baseline](0004-development-runtime.md)
- [0005: Operator-controlled local identity](0005-identity.md)
- [0006: Versioned fixed chunks and authorized reuse](0006-chunking-dedup.md)
- [0007: Immutable revisions and serialized commit authority](0007-revision-concurrency.md)
- [0008: Private immutable local blob storage](0008-storage-durability.md)
- [0009: Self-hosted offline-runtime boundary](0009-offline-deployment.md)
- [0010: Disabled-by-default scoped AI boundary](0010-ai-boundary.md)
- [0011: Local bootstrap and sessions](0011-local-sessions.md)
- [0012: Bounded manifest primitives](0012-manifest-primitives.md)
- [0013: Explicit tenant-scoped policy model](0013-policy-model.md)
- [0014: Current-policy resource metadata boundary](0014-resource-authorization.md)
- [0015: Private chunk ingestion before revision integration](0015-private-chunk-ingestion.md)
- [0016: Contextual verified chunk retrieval](0016-contextual-chunk-retrieval.md)
- [Template](template.md)
