# Third-party dependencies and notices

FileSync itself is Apache-2.0. Dependencies retain their own copyrights and license
terms; the FileSync license does not replace them. This repository does not vendor
third-party source or publish release binaries/images yet.

Direct Rust runtime dependencies: Axum (MIT), Tokio (MIT), Serde (MIT OR Apache-2.0)
and SQLx (MIT OR Apache-2.0). Cargo.lock pins the full resolved graph. Test-only
HTTP body utilities, Tower and serde_json use MIT and/or Apache-2.0.

The identity slice adds RustCrypto Argon2/SHA-256, getrandom, Base64, zeroize, UUID
and Unix libc constants under MIT and/or Apache-2.0. Exact versions are in the
workspace package manifests and lockfile; no custom password hashing is used.

The reviewed Rust policy additionally permits BSD-3-Clause (including matchit and
subtle), ISC (including ring and rustls-webpki), Unicode-3.0 (ICU/Unicode data and
code) and Zlib (foldhash). Conjunctive requirements remain conjunctive. Native
certificate roots are selected for private CA integration. No proprietary runtime
license or copyleft-only Rust dependency is accepted by this allowlist.

Use `cargo metadata --locked --format-version 1` and `cargo deny --locked check`
for the actual graph/policy. For every binary/image release, bundle upstream
copyright, license and NOTICE texts for the distributed dependencies plus the
base operating system's notices, and produce an SBOM. That release gate is not
satisfied by this inventory or by a passing SPDX policy check alone.

Python tooling is development-only, hashed in requirements/dev.txt. Go/cargo
checkers are pinned development tools; no cloud service is required at runtime.
Full packaging/notice/SBOM automation belongs to the release gates before any
public artifact distribution.

Manifest primitives use RustCrypto sha2 (MIT OR Apache-2.0), hex (MIT OR
Apache-2.0), Serde and serde_json (MIT OR Apache-2.0). The development-only
proptest property harness is MIT OR Apache-2.0; Cargo.lock records its dependencies.
