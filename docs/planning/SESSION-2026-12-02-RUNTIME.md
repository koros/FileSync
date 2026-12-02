# Development stack, API governance and harness — 2 December 2026

Related issues: FS-005, FS-006, FS-008. This slice is based on the quality-gates
branch; licensing/Rust foundation is PR #69 and shared checks/CI are PR #70.
Authorization design is separately proposed in PR #71; owner review is pending.

## Scope

- M0-only public status API, explicit migration command and bounded secret-file
  configuration. No identity, resource, blob, sync or web implementation.
- Contract-first OpenAPI 3.1; generated Rust DTOs/routes; schema/examples/live
  response validation; Oasdiff release/immutable-base compatibility checks.
- Digest-pinned PostgreSQL 18.7, Rust builder and Debian runtime Compose stack;
  random file secrets, private DB, loopback ingress, persistent metadata volume,
  non-root read-only server and real health checks.
- Disposable PostgreSQL/process smoke and coverage; separate fresh Compose test
  with owned cleanup. No user database/container is reused or removed.

## Executed evidence

- `python scripts/check all`: passed, including locked build, Clippy, rustdoc,
  formatting, secret/config/Markdown checks, Rust tests and 17 Python tests.
- `python scripts/integration.py`: passed with PostgreSQL 18.7; migration on an
  empty DB, idempotence, schema constraints, binary migration and live HTTP.
- `python scripts/check coverage`: passed the 80% Rust line gate with the real
  DB/process tests; no source or generated-code exclusions configured.
- `python scripts/api_check.py`: OpenAPI, examples and generated DTO drift passed;
  live health/readiness/error response report validated with JSON Schema.
- `python scripts/api_compat.py --self-test`: unchanged baseline passed; removing
  an endpoint was rejected. Oasdiff 1.41.0 release checksum verified locally.
- `actionlint -shellcheck=`: passed.
- `cargo deny --locked check`: advisories, source, license and ban gates passed.
  Duplicate-version warnings remain for upstream getrandom/hashbrown/syn/windows-sys;
  no insecure version override or suppression was added.
- Local `filesync-m0` Compose project built and both services became healthy.
  Private setup/metadata are retained; stop the development project without
  deleting its volume or rotating its associated credentials.

The license gate initially rejected new transitive licenses; the reviewed policy
now allows the actually observed Apache/MIT/BSD-3-Clause/ISC/Unicode-3.0/Zlib terms.
Native certificate roots replace a bundled WebPKI-root dataset and support private
CAs. Production trust-store setup and complete release notice/SBOM packaging remain
later explicit gates; no release artifact has been published.

## Review and limitations

Fresh disposable Compose smoke and remote runtime CI results are recorded in the
PR once observed; configuration alone is not evidence. Basic main protection is
active, but required status contexts wait until the reviewed workflow is on main.
All five initial quality-gate jobs passed in run 46915626303. Do not claim a main
workflow run, production TLS, offline/backup/upgrade safety or AT-01–16 from this
scaffold. No prior released migration exists for upgrade testing yet.

No issue or milestone is closed. M0 still needs acceptance/review/merge evidence;
FS-007 explicitly requires owner review. Authentication and protected data work
must wait for its security design gate, and migrations/security code need actual
independent human review. The next implementation scope after these gates is
FS-010 operator bootstrap and revocable sessions.
