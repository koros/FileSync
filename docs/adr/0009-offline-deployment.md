# 0009: Self-hosted offline-runtime boundary

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-035](https://github.com/koros/FileSync/issues/35)

## Context

Companies must operate on a private network without vendor identity, telemetry, external AI or mandatory runtime SaaS. Installation may obtain artifacts in advance.

## Proposed decision

Serve application assets locally and default to no telemetry, provider calls or automatic update checks. Operators own DB/blob volumes, credentials, trust roots and backups. Compose is the initial deployment path; no Kubernetes requirement. The current loopback-only development stack is not production deployment evidence.

## Alternatives and consequences

Mandatory cloud databases, external object registries at runtime, CDN assets and vendor-account bootstrap are rejected. Optional exporters/integrations require explicit opt-in and must not break local operation.

## Deferred choices and limits

Specify production TLS/private CA provisioning, least-privilege DB roles, resource limits, trust-store image contents and artifact/import/SBOM procedures in FS-035. Define backup/restore/upgrade recovery in FS-036 before a release.

## Security effects and acceptance evidence

Test egress-denied normal operation after artifacts are obtained, locally served assets, clean install and restore of consistent DB plus blobs and permissions. Record actual keys/recovery requirements and supported OS/architecture evidence.
