# 0004: M0 status runtime and migration baseline

- Status: Proposed implementation; migration/behavior review pending
- Owner: FileSync maintainers
- Issues: [FS-005](https://github.com/koros/FileSync/issues/5), [FS-006](https://github.com/koros/FileSync/issues/6), [FS-008](https://github.com/koros/FileSync/issues/8)

## Context and options

M0 needs independently testable HTTP, database, contract and deployment scaffolds
before identity or file mutations. A version-only binary cannot exercise those
boundaries. Adding an empty multi-crate domain graph would not help validation.

## Decision

Extend the existing server crate with Axum 0.8.9, Tokio 1.54.1, Serde 1.0.229 and
SQLx 0.9.1 using PostgreSQL and rustls/ring with native certificate roots. Exact
direct versions and Cargo.lock are pinned. SQLx needs Rust 1.94.0; the established
1.100.1 toolchain satisfies that. SQLx migrations are embedded and run explicitly;
query logs are disabled. The initial table is a constrained schema marker only.
PostgreSQL 18.7 is the verified supported-major/minor baseline.

Use contract-first OpenAPI 3.1 with generated Rust DTOs/routes, schema/example/live
response validation and Oasdiff comparisons. Error responses follow RFC 9457.
No protected application endpoint exists; authentication is not scaffolded falsely.

Pin Rust builder, Debian runtime and PostgreSQL images by verified registry digest.
Use random file-based dev secrets, host loopback ingress and real health probes.
Use isolated temporary DB/container roots for integration/coverage; never reuse a
user's database. Docker builds need external downloads initially; runtime offline
and production TLS/backup claims require their later measured gates.

## Consequences and security effects

M0 now exercises real DB/migration/HTTP processes and an 80% Rust line gate; critical
authz/sync/revision modules will need 90% and explicit race/fault invariants when
introduced. No generated-code exclusions are used. Use native trust roots for
private CAs, not a required bundled WebPKI root dataset. Container production CA
provisioning remains unfinished and must not be bypassed.

License audit permits Apache-2.0, MIT, BSD-3-Clause, ISC, Unicode-3.0 and Zlib for the
observed dependency graph, including conjunctive license obligations. No proprietary
runtime dependency is added. Review a license inventory and upstream notices for
release distributions; the initial source-only scaffold does not publish binaries.

Sources: [SQLx documentation](https://docs.rs/sqlx/0.9.1/sqlx/),
[PostgreSQL version policy](https://www.postgresql.org/support/versioning/),
[Unicode-3.0 approval](https://opensource.org/license/Unicode-3.0).
