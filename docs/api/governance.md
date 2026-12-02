# API governance and compatibility

OpenAPI 3.1 in `api/openapi.yaml` is the source of truth. M0 exposes only public
`GET /api/v1/health` and `GET /api/v1/ready`. It has no identity, file, sharing or
upload endpoints and no external AI. Both status responses omit secrets/topology.
Readiness uses a bounded schema/version query; unavailable dependencies return
RFC 9457 `application/problem+json` with a stable code and generic message.
Unknown paths and unsupported methods return generic 404/405 problems.

Each new operation must declare security, actions, limits, errors, examples and
tests. Protected routes require a common evaluator, generic disclosure semantics
and a generated route/action matrix as they arrive. Never expose persistence DTOs.
No unversioned write bypass or download-by-hash endpoint is permitted.

## Contract checks

```sh
python scripts/generate_api.py
python scripts/api_check.py
python scripts/api_compat.py --self-test
python scripts/check test-integration
```

The generator produces versioned Rust DTOs and route constants; CI rejects drift.
It deliberately rejects unsupported schema/method extensions until reviewed rather
than guessing conversions. It is not a general OpenAPI SDK generator. Concrete
Rust sync and TypeScript HTTP clients arrive with their consuming CLI/web issues;
then client generation/drift and request-side schema tests become required too.

openapi-spec-validator checks the contract; JSON Schema checks every response
example and the actual live process responses recorded by the integration harness.
Oasdiff 1.41.0 checks both `api/baselines/v1.yaml` and the immutable PR/push base
commit. A tested endpoint-removal fixture must fail compatibility checking.
The first API introduction may have no base contract; the checked-in baseline
still applies. Updating the baseline cannot bypass comparison with the PR base.

## Compatibility and errors

The initial API is experimental pre-1.0. No stable support window or release
exists yet. Before the first release publish a concrete supported-client window
and migration policy. Even now, breaking changes require an ADR, explicit owner
approval and a migration guide; do not disable the diff gate. Error codes and
permission/disclosure semantics are part of compatibility, not just field types.

Future operations use opaque stable IDs, UTC timestamps, scoped opaque cursors,
explicit projections, bounded payload/chunk counts, streaming and cancellation.
Revision preconditions and policy versions protect commits; scoped idempotency
keys must reject changed request fingerprints and document retention. Separate
manifest/protocol/local-state negotiation rejects unsupported schema versions.
These requirements are not implemented by the current status API.
