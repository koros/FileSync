# 0006: Versioned fixed chunks and authorized reuse

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-013](https://github.com/koros/FileSync/issues/13)

## Context

Incremental transfer must preserve exact bytes without creating a content-existence oracle. Fixed chunks have known front-insertion limitations.

## Proposed decision

Begin with versioned fixed 1 MiB chunks and SHA-256 digests as the handoff baseline. A canonical manifest includes schema version, total length, whole-file hash and ordered chunk hashes/lengths. Empty files are explicit. Reuse requires proof of authorized contextual access; physical existence alone never authorizes a skip or retrieval.

## Alternatives and consequences

Content-defined chunking may improve insertion workloads after benchmarks. Git packfile compatibility and arbitrary binary patching are not promised. Cross-tenant/global existence negotiation is rejected.

## Deferred choices and limits

Specify canonical serialization, count/size bounds, maximum object sizes and the initial narrow reuse domain before adoption. Confirm hash library/version/advisories in FS-013; CDC is a separately versioned M4 change.

## Security effects and acceptance evidence

Test empty/repeated chunks, ordering, totals, malformed/oversized manifests, corruption and assembly hash checks with property tests. Record actual missing-byte measurements and front-insertion bandwidth limitations; never fabricate ratios.
