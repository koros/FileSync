# 0002: Minimal Rust modular monolith foundation

- Status: Accepted baseline; platform CI verification pending
- Owner: FileSync maintainers
- Issue: <https://github.com/koros/FileSync/issues/2>
- Date: 2 December 2026

## Context and options

The handoff proposes Rust, a modular monolith and independently testable adapters.
An empty architecture-wide collection of crates would add maintenance without
behavior. Microservices and mandatory Kubernetes add operational complexity.

## Decision

Start with a single unpublished `filesync-server` Cargo workspace member. It only
reports its version and rejects unsupported invocation; it is not an HTTP server.
Add crates only when responsibilities and tests justify them. Keep domain logic
independent from HTTP, persistence and OS adapters as they arrive.

Pin toolchain and initial MSRV to Rust 1.100.1, edition 2024, resolver 3, with
rustfmt and Clippy. The official Rust stable manifest fetched on 2 December 2026
reports 1.100.1, dated 27 November 2026. Local `rustc +1.100.1 --version` confirms
installation. Commit Cargo.lock and build with `--locked`. Forbid unsafe code;
require public API docs and deny unwrap/expect/panic through workspace lints.

Axum 0.8.9, Tokio 1.54.1, SQLx 0.9.1 and PostgreSQL 18 are candidates for the
next foundation slices, not dependencies of this skeleton. Registry metadata
confirms SQLx 0.9.1 requires Rust 1.94.0. Recheck advisories, licenses, native
requirements and compatibility before adoption. Do not infer runtime validation
from documentation research.

## Consequences

The minimal version command is buildable without third-party Rust dependencies.
Linux/macOS/Windows are intended CI platforms; actual results must be recorded.
There are no domain, CLI sync, DB, storage or browser guarantees yet.

## Security effects

No listener, credentials, file mutation or network egress exists in the skeleton.
This narrow scope cannot prove later authentication or file-safety properties.

## Sources

- <https://static.rust-lang.org/dist/channel-rust-stable.toml>
- <https://doc.rust-lang.org/cargo/reference/workspaces.html>
- <https://docs.rs/axum/0.8.9/axum/>
- <https://docs.rs/sqlx/0.9.1/sqlx/>
- <https://www.postgresql.org/support/versioning/>
