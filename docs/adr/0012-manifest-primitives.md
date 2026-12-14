# 0012: Bounded version-one manifest primitives

- Status: Accepted implementation; independent human review confirmed 6 December 2026
- Owner: FileSync maintainers
- Issue: [FS-013](https://github.com/koros/FileSync/issues/13)
- Builds on: ADR 0006; no storage or reuse authorization is introduced

## Decision

Schema version 1 uses SHA-256 over exact bytes and fixed 1,048,576-byte chunks.
The final chunk is positive and at most that size; all preceding chunks are full.
An empty file has zero chunks and SHA-256 of the empty byte sequence. Repeated
chunks remain repeated, ordered entries. File length determines the exact count
and every chunk length; unsupported versions/profiles fail closed.

The prototype bounds each manifest to 1024 chunks, a 1 GiB declared file and
256 KiB of JSON, including whitespace. These limits are an initial bounded
engineering budget, not evidence of production large-file support. Future limit
changes need compatibility review before endpoints or persisted revisions adopt
this format. Fixed chunks can all change after an insertion near the start;
no bandwidth ratio or transfer benchmark is claimed by this primitive.

Canonical output is compact UTF-8 JSON with this exact field order:
`schema_version`, `chunk_size`, `file_length`, `file_sha256`, `chunks`.
Chunk objects contain `sha256`, then `length`. Hashes are exactly 64 lowercase
ASCII hexadecimal characters; integers have their ordinary unsigned JSON form.
No trailing newline is emitted. Parsing accepts whitespace/key reordering and
normalizes output; it rejects unknown/duplicate fields, trailing input and
noncanonical hash strings. This is not RFC 8785/JCS or a signing format.

Use vetted RustCrypto SHA-2 0.11.3; hex 0.4.3 performs encoding only. Locked
versions, license/source policy and advisories are checked by the shared gates.
The property harness uses proptest 1.12.0 with only its std feature, 64 cases
per property and a fixed reproducible seed. It adds no runtime dependency.

## Integrity and resource boundaries

Validated fields are private. The bounded chunk deserializer never reserves a
client-supplied count. JSON input is size checked before parsing; Serde's default
recursion limit stays enabled. Streaming scanning keeps one MiB of content plus
bounded descriptors, fills short reads, retries at most eight consecutive
interruptions and rejects a reader that reports more bytes than its buffer.
At the chunk limit, it reads at most one extra byte to distinguish EOF/oversize.
Reader errors never produce a partial-success manifest or retain raw content.
Blocking reader deadlines and cancellation remain the caller's responsibility.

Structural validation cannot prove the whole-file hash or availability of unseen
chunks. `Chunk::verify` checks supplied bytes; `Manifest::verify_reader` checks a
complete stream's ordered chunk descriptors, length and whole-file hash. Storage
must verify before immutable finalization/metadata commit in later issues. No
filesystem traversal, concurrent mutation detection, persistence, reconstruction
writes, global chunk lookup, reuse oracle or authorization capability exists here.
Hashes identify bytes and never authorize access.

## Evidence and merge gate

Tests cover empty, repeated, boundary and maximum-count synthetic fixtures;
malformed/oversized structures; short/interrupted/failing readers; corruption;
stream limit detection; round trips and hostile-input properties. Maximum-count
metadata tests do not claim a 1 GiB transfer. A reduced private chunk budget tests
the production oversize branch without hashing a GiB merely for coverage.
The runtime module joins the enforced 90% critical-module line gate; test code
lives in a separate file. Record executed evidence in the issue/PR before closure.
Independent human review is required before merge by AGENTS.md and handoff 13.1.

## Acceptance record

On 6 December 2026 the owner explicitly confirmed in the implementation chat:
“Yes, I independently reviewed all three” when asked about security/migration
review of PRs #80, #81 and #82. The acceptance audit is recorded in issues
FS-010, FS-011 and FS-013 with executed evidence and seven passing CI jobs on their exact
PR heads and combined main `d9cb363`. This is explicit human confirmation,
not an inferred review from a merge or a fabricated GitHub review. Earlier
pending-review statements above describe the state before that confirmation.
