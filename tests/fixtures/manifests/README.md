# Synthetic manifest fixtures

`empty-v1.json` is canonical output with one repository-required final newline.
The wire serializer omits that newline. No fixture contains real user content.

`crates/protocol/src/tests.rs` builds repeated-chunk and boundary fixtures from
synthetic repeated bytes and builds the maximum 1024-entry fixture from repeated
synthetic descriptors. The latter is structural metadata, not a real GiB file or
an upload/benchmark claim. Malformed fixtures mutate known-valid structures;
fixed-seed property tests add arbitrary bytes and inconsistent declared lengths.
