# FileSync — Engineering handoff for Codex

**Revision:** 1.0 · 2 December 2026  
**Status:** Proposed architecture and executable development backlog; no implementation assumed  
**Project:** FileSync (working name)  
**Repository:** GitHub, public open source from day one, owner/repository to be confirmed  
**Audience:** Codex, human maintainers, contributors, self-hosted operators

## 1. Mission and instruction to Codex

Build a genuinely open-source, self-hostable file synchronization and collaboration platform combining Dropbox/Google Drive's approachability with Git's revision control, efficient transfers and conflict handling. It must run inside a company's private network without a vendor account, mandatory external SaaS, telemetry, or Internet access during normal operation.

**Your first task is to organize the project, not to build the whole application.** Inspect the actual repository, initialize the GitHub milestones, labels and issues in Section 17, then establish the engineering foundation. Deliver small, independently tested vertical slices in dependency order. Treat this document as the initial product and engineering specification; maintain it through ADRs and issue updates instead of silently changing it.

Priorities in order:

1. File safety, integrity, authorization and recoverability.
2. A reproducible, end-to-end working CLI/server prototype.
3. Incremental synchronization and useful conflict handling.
4. A usable, responsive browser interface and secure sharing.
5. Background synchronization and desktop integration.
6. AI and collaboration features that build on the same protected, versioned API.

Never claim an unimplemented feature is available. Never sacrifice authorization or overwrite safety to accelerate a demo. Prefer a simple proven design to speculative complexity.

### 1.1 First session instructions

- Read existing `AGENTS.md`, repository documentation, Git status, remote and current issues. Preserve existing work; do not overwrite unrelated files or force-push.
- Resolve the intended repository using its actual Git remote, `gh auth status` and `gh repo view`; verify that issues are enabled and the authenticated identity has appropriate permissions. If the remote is missing, ambiguous or points to an unrelated project, ask the owner. Do not create a new public repo under an assumed account.
- Bootstrap the GitHub tracker using Section 17, including all milestone titles, issue IDs, dependencies and acceptance criteria. Do this before app implementation. Use the idempotent reconciliation process below.
- Report the actual repository URL, issue/milestone links, counts created vs reused, unresolved decisions and first unblocked issue. If GitHub is inaccessible, create a local backlog manifest and report the blocker; do not invent GitHub issue numbers.
- Resolve the licensing decision with the owner before publishing licensed source; create the license/governance issue even if the decision is pending. Do not implicitly select a restrictive or proprietary license.
- Proceed with M0 foundation tasks when authorized and not blocked, then M1. Use PR-sized changes tied to issues, not a single giant implementation.
- For each session, record what changed, real commands and test results, remaining risks and next actionable issue. Continue through safe, unblocked work autonomously; stop for product decisions, credentials, external publication outside scope, or destructive operations.

## 2. Product scope and release definitions

### v0.1 — First testable release (M0–M3)

Two users or two devices connect to a locally hosted central server using the CLI. One creates a workspace, uploads a file, authorizes the other user explicitly, and the second retrieves it. Clients modify a file and exchange only missing chunks. Immutable revisions preserve history; concurrent writes cannot silently overwrite data. Manual conflict resolution preserves competing content. A basic responsive web interface supports browsing, uploading/downloading, sharing, history and conflicts. Basic AI eligibility and scoped service principals are designed into the core but external AI execution is disabled.

Non-goals: live editing, desktop tray, public anonymous links, internet-scale distributed deployment, E2EE, automatic text merging of arbitrary office formats, remote execution, and full Git branching semantics.

### v0.2 — Dependable day-to-day synchronization (M4)

Daemon, selective sync, content-defined chunking, resilient transfers, recovery, efficient change feed and safe automatic text merge. Harden deployment, observability and backup/restore. Introduce approvals for significant destructive sync events.

### v0.3 — AI and native workflows (M5–M6)

Provider-agnostic AI gateway, local model option, permission-safe retrieval and scoped MCP tools; desktop client, system tray, native credential store and selective sync UX. AI operates as scoped identities; write operations default to reviewable proposals.

### v0.4+ — Collaboration platform (M7–M8)

Real-time rich documents, spreadsheets, comments, mentions, charting, large dataset exploration, semantic document changes, organization/enterprise integrations and optional advanced deployment/storage features. Each capability ships only after its security and portability gate.

### Release assumptions

Start on macOS Apple Silicon and Linux, with Windows build/test from early CI and Windows release support subject to actual filesystem testing. CLI distribution uses tested release binaries. Self-hosted deployment is a first-class supported mode, not a premium extension. All version tags are proposed, not delivery deadlines.

## 3. Invariants

These rules are non-negotiable:

- A resource grant never includes descendants or future children by default. Unauthorized metadata, filenames, history, thumbnails, search results, event records and chunk presence are also protected.
- Server is the authority for identity, permissions, resource heads, history and audit. Clients and AI agents are untrusted.
- All acknowledged file mutations are durable, integrity-checked and referenced by immutable revisions. Never mutate or overwrite old committed content.
- No last-writer-wins on divergent content. Keep both recoverable candidates until a deliberate resolution.
- Permission changes, commit validation and head updates must have explicit transactional/concurrency semantics; check authorization again when committing and retrieving.
- No direct unauthenticated object storage access. A content hash is not an access token.
- Offline local edits remain available; revocation stops future server access but cannot erase already delivered bytes.
- Do not follow symlinks or unexpected filesystem objects outside the workspace root. Never overwrite an unrelated local file during pull. Make deletions explicit, recoverable and distinguish them from authorization revocation.
- Self-hosted operators control keys, storage and backups. No mandatory cloud dependencies or telemetry.
- No document content or credentials in logs. No automatic external AI data transmission. AI cannot grant access or bypass normal policy checks.

## 4. Architecture and technology decisions

Use a modular monolith and versioned APIs. Separate domain logic from transport, persistence and OS adapters. Do not build microservices or Kubernetes requirements for the MVP.

```mermaid
flowchart TD
  CLI[CLI / local workspace] --> API[Versioned API]
  WEB[Responsive web client] --> API
  DAEMON[Future daemon and desktop] --> API
  AI[Future scoped AI gateway / MCP] --> API
  API --> ID[Identity and sessions]
  API --> AUTHZ[Central authorization]
  API --> SYNC[Sync and conflict services]
  SYNC --> REV[Revision and resource services]
  REV --> META[(PostgreSQL metadata)]
  REV --> BLOB[(Private chunk store)]
  AUTHZ --> META
  ID --> META
  API --> AUDIT[Audit and transactional outbox]
  AUDIT --> META
```

| Layer | Proposed baseline | Guidance |
|---|---|---|
| Core / server / CLI | Rust, Cargo workspace | Prefer safe Rust; document any unsafe code. |
| HTTP | Axum/Tokio; REST with streaming | Separate API DTOs from domain/database types. |
| Metadata | PostgreSQL, migrations, SQLx candidate | Real DB integration tests; foreign keys, unique constraints and transactions. |
| Content | Storage trait; durable local filesystem adapter first, S3-compatible adapter before broader deployment | Private objects, streaming, hash checks, immutable writes; no cloud-required architecture. |
| Client state | SQLite | Transactional index, operation journal, local cache; recover after crash. |
| Browser | React and TypeScript, Vite candidate | Accessible, responsive design; generated API client. |
| Desktop | Tauri candidate | Reuse CLI/core; OS-specific extensions isolated. |
| Auth | Local accounts + Argon2id; revocable opaque sessions/tokens | Use vetted libraries. OIDC later; avoid inventing cryptographic protocols. |
| Protocol | OpenAPI 3.x + JSON; binary chunk endpoints | Machine-readable contract, generated SDK, explicit compatibility policy. |
| CI | GitHub Actions | Pin action revisions; least privilege; reproducible checks. |
| Packaging | Docker Compose, OCI server image, CLI binaries | No external registry access at runtime once images are obtained. |
| Observability | Structured tracing; OpenTelemetry-compatible design | Local metrics and logs first; opt-in exporters. |

Dependency versions, MSRV, supported PostgreSQL major version, framework/library choices and container base images must be confirmed against current official documentation and security advisories in M0, then pinned. Avoid invented version numbers. Evaluate licenses, maintenance and native build requirements before adding dependencies.

Implementation should use proven adapters and small interfaces, not create empty crates purely to match the long-term architecture.

### Repository target structure

```text
filesync/
├── apps/
│   ├── server/
│   ├── cli/
│   └── web/                # M3; daemon/desktop added later
├── crates/
│   ├── core/              # IDs, errors, domain invariants
│   ├── protocol/          # requests, responses, manifest schema
│   ├── authz/             # policy evaluator
│   ├── storage/           # blob abstraction
│   └── sync/              # chunking, planning, reconstruction
├── api/openapi.yaml
├── migrations/
├── tests/{integration,e2e,fixtures}/
├── benchmarks/
├── scripts/
├── deploy/compose/
├── docs/{architecture,adr,operations,security}/
├── .github/{workflows,ISSUE_TEMPLATE}/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── .pre-commit-config.yaml
├── AGENTS.md
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── CODE_OF_CONDUCT.md
├── GOVERNANCE.md
├── LICENSE
└── CHANGELOG.md
```

Add only directories for real responsibilities. Use consistent naming, package-level documentation and a dependency graph without circular coupling. Keep reusable domain logic independent of Axum, CLI and UI.

## 5. Resource and security model

### 5.1 Domain entities

- User, organization/tenant, membership, group, group membership, device, session, service principal/agent.
- Workspace (tenant-scoped root), resource (stable UUID, parent ID, kind, name, creator/owner, deletion state), grant, policy.
- Revision (immutable, resource, author, device, manifest, parent revision(s), creation time), manifest, ordered manifest chunks, blob metadata.
- Upload session (principal, workspace/resource scope, expected head, expiration, operations), conflict record, tombstone, change event, audit event, optional proposal/changeset.
- Local index (resource ID, path, last acknowledged revision/hash, local state), operation journal, chunk cache and per-workspace feed cursor.

Use stable IDs for renames. Enforce parent/workspace/tenant consistency with DB constraints; disallow cycles and path collisions. Treat filenames as display data, not storage keys. Use UTC at rest. Represent revisions with opaque IDs and revision ancestry, not wall-clock ordering. Define schema versions for manifests, API and local state.

### 5.2 Action catalog and grant semantics

Use granular action identifiers, not a single role check:

| Category | Actions (proposed) |
|---|---|
| Metadata | discover, list |
| Content | read, download, create, write |
| Namespace | rename, move, delete, restore_deleted |
| History | history.read, history.restore |
| Sharing | share, permissions.manage |
| AI | ai.read, ai.write, ai.export |
| Administration | workspace.manage, membership.manage, audit.read |

For a raw file API, define an unambiguous rule: retrieving content requires content read plus download where enforced as a separate application feature. Do not imply that an allowed reader cannot copy bytes. Roles are documented bundles; every endpoint maps to required action(s). Separate ability to create in a parent from ability to edit its existing contents.

A grant stores principal, resource, action set, effect, scope, optional expiry, issuer and policy version. Scope variants:

- **self**: only the named resource (default).
- **selected existing direct children**: explicit materialized grants to authorized selected child IDs; no future inheritance.
- **selected existing subtree**: explicit snapshot of chosen authorized descendant IDs; no future inheritance.
- **dynamic direct or subtree**: future access only via affirmative opt-in to a bounded depth, allowed resource kinds and future-child flag; explicit preview before confirmation. Defer dynamic scope until move/revocation semantics are tested.
- For future inheritance, distinguish newly created descendants from resources moved in. Default moved-in resources remain unshared. An explicitly approved policy for moved-in resources, if introduced, must be separate.
- Folder listing returns only independently discoverable children. Direct sharing of a file without ancestor access should use a virtual Shared view with no unauthorized path breadcrumbs.

Proposed evaluator order: validate active identity, tenant membership and resource existence/tenant; apply policy blocks and matching explicit denies; then allow only matching valid direct or explicitly scoped grants; otherwise deny. Ownership is an explicit trusted bootstrap grant for the owner's own resources, not an implicit parent override. Do not build a universal admin content bypass. Separate emergency access from ordinary administration and design it via ADR before use.

Sharing may not delegate capabilities or scope beyond the issuer's authorized delegation. Validate each target/scope; group membership changes and grant revocation invalidate authorization caches. Grant updates and content commits are serialized via resource/policy versions or an equally proven transaction strategy. For moves, require rights on source, destination and resource; simulate effective access changes and refuse silent widening. Restore must require authorization on both original resource and destination, without reintroducing revoked grants.

### 5.3 Permission acceptance examples

| Scenario | Expected |
|---|---|
| Alice shares Finance folder self/list | Bob sees folder; no child metadata or content unless separately granted. |
| Alice shares budget.csv only | Bob sees accessible file in Shared; no salary directory inference. |
| Alice shares existing descendant set | Bob sees only authorized selected resources, including after rename; new resources remain private. |
| Alice grants explicit future direct-file scope | New direct files eligible; nested files and moved-in objects do not automatically qualify. |
| Bob knows an unauthorized file ID/hash | List, metadata, download, existence probe, change event and history reveal nothing. |
| Alice revokes Bob during upload | Commit rejected and no new head; uncommitted chunks eventually reclaimed. |
| Bob has access to current file but not history | Old revisions cannot be obtained by direct URL or manifest/chunk requests. |
| Bob moves a private file into shared folder | No implicit disclosure; reject widening unless separately authorized and confirmed. |
| Group membership removed | Subsequent protected requests fail; already downloaded bytes are not claimed erased. |
| AI has read but no ai.read | No retrieval, indexing or provider access for that AI workflow. |

Include a generated permission matrix and negative tests for each protected route and arbitrary IDs. Return consistent not-found/forbidden behavior according to the metadata disclosure policy; do not expose names in error bodies.

## 6. Synchronization and data integrity protocol

### 6.1 Storage representation

Start with fixed-size 1 MiB chunks (configurable/versioned proposal) and SHA-256 content hashes. Evaluate FastCDC/content-defined chunking after baseline benchmarks. Chunking is not identical to arbitrary binary patching: an insertion near the start may change all fixed chunks. Document measured bandwidth ratios, including this limitation. Do not claim Git packfile compatibility.

A manifest contains schema version, file length, whole-file hash, ordered list of chunk hashes and lengths. Use canonical validated wire representation; set size/count limits. Empty file is well-defined. Verify each supplied chunk's hash/length on ingestion, validate manifest totals, and verify complete file hash during assembly. Persist chunks immutably using temp write + flush + atomic finalization before metadata commits. Ensure crash recovery and concurrent identical writes are safe.

Dedup initially within a narrowly scoped authorized domain (e.g. same file's authorized base revision, or same owner's workspace scope when explicitly permitted). Do not expose a tenant-wide existence oracle, even to tenant members without content access. If reuse authorization cannot be established, request upload regardless of physical existence and suppress observable reuse metadata. Design quotas around logical bytes and protect storage amplification.

### 6.2 Push

1. Scan workspace; exclude control directory, ignore patterns and unsupported filesystem entries. Detect changed metadata/content, including local edits made during scan; never infer deletes from incomplete scans.
2. Negotiate authenticated upload session with resource/workspace, expected base revision (or create intent), manifest and operation/idempotency key.
3. Server validates request authorization, limits, file identity, manifest structure and returns only chunks needed under that session's reuse policy.
4. Client uploads missing chunks by session-scoped endpoint; streaming with bounded buffers. Verify and stage. Retry idempotently with bounded exponential backoff.
5. Server atomically checks expected resource head and permission/policy versions, verifies durable content, creates immutable revision and updates head plus change and audit events. If head differs, preserve a conflict candidate when authorized; do not change current head. If authorization revoked, reject and do not expose candidate.
6. Client records accepted result in SQLite after acknowledgement; recovery queries operation status rather than duplicating revisions when response is lost.

### 6.3 Pull

1. In v0.1, request permission-filtered resource listings and current manifests using manual reconciliation. In M4 introduce a cursor-based change feed; authorization checked at delivery. A cursor is opaque and scoped to principal/workspace; expired/reset cursors trigger safe reconciliation.
2. Retrieve chunks via contextual authorized revision/resource endpoints. No global download-by-hash route. Use local matching chunks only after integrity checks.
3. Build temp file safely within workspace; validate length and full hash; ensure no path traversal, symlink escape or alias/case collision. Detect local changes since last acknowledged state immediately before install.
4. Replace via safe atomic filesystem operation; journal and reconcile SQLite across crashes. If local dirty state would be lost, record conflict and preserve both; never overwrite.
5. Update local index and cursor only after durable application. Handle revocation as access-status change, not remote deletion; leave locally held content alone and stop sync on that resource.

Use periodic authoritative reconciliation to recover missed events. Move/rename support requires stable IDs and safe file mapping; for MVP do not infer content-based rename from ambiguous delete/create. Do not automatically propagate local deletes in the first P0 slice; introduce explicit recoverable delete command and tombstones by M2. In future automatic deletes require a baseline, change detection and mass deletion guard.

### 6.4 Conflicts and revisions

Immutable revision records with parent links; initial file head is a compare-and-swap pointer. Conflict candidate retains base revision, remote current revision, candidate revision/reference, author and state. Do not claim an actual merged ancestry if no merge occurred.

MVP commands: list conflicts, choose local/remote with protected preservation of rejected revision, keep-both (new authorized resource with safe noncolliding name), or resolve using user-provided merged file. Resolution itself compares expected head and revalidates authorization. Stale resolution triggers a new conflict, not overwrite.

For UTF-8 text, three-way merge using base/ours/theirs in M4; auto-merge only demonstrably non-overlapping edits. Binary, compressed office formats and large files remain manual unless format-aware logic is proven. For delete-vs-edit, retain candidate and tombstone; ask user. Revision restore makes a new revision pointing to restored content; does not rewrite history.

### 6.5 Operational safety

Upload expiration, staging cleanup and blob garbage collection require reachability checks across revisions, conflicts, pending sessions, retention and backup processes. Initially disable GC of committed content; add dry-run and safety delay before enabling. Never rely on refcount alone without correctness checks. Restore tests must cover DB plus blobs consistently, including encryption keys and metadata. Maintain retention policies, trash, quotas and mass deletion guard. Document disk exhaustion and network failure behavior.

## 7. API governance

Treat the API as a product. Maintain versioned OpenAPI in `api/openapi.yaml`. Choose contract-first or reproducibly generated contract via ADR, but maintain one source of truth and a CI drift check. All endpoints require documentation, security schemes, typed errors, request/response examples, permission mapping, rate/size bounds and tests.

- Use `/api/v1` for the initial external API. Introduce breaking versions deliberately with migration guides and a support window published in the release policy; do not silently alter stable semantics. Pre-1.0 experimental endpoints explicitly marked unstable.
- Consistent opaque resource identifiers, cursor pagination, UTC timestamps, streaming binary payloads, size/count limits.
- Use structured application error codes and appropriate HTTP status; adopt RFC 9457 problem details or equivalent documented shape. Use 409/412 for concurrency conflicts as appropriate. No raw DB errors, sensitive path or stack leakage.
- Use optimistic concurrency (expected revision and/or ETag preconditions); operation idempotency keys scoped to principal and operation, request fingerprint validation and documented retention.
- Validate all inbound inputs including headers. Prevent mass assignment; explicit request fields and response projections.
- Generate TypeScript client and a tested Rust client interface from the contract as appropriate. SDK changes must be reviewed together with API changes. Do not expose SQL table DTOs directly.
- Keep streaming upload/download byte limits, retry behavior, cancellation and partial failure semantics in OpenAPI/protocol docs. Avoid buffering large files fully.
- CI: OpenAPI lint (e.g. Spectral/Redocly candidate), breaking change detection (e.g. oasdiff candidate), contract tests, generated client drift, examples validation. An intentional breaking change requires an ADR and explicit approval, not disabled checks.
- For sync clients, negotiate protocol/schema compatibility separately from HTTP route version; reject unsupported old/new clients with actionable error, no unsafe fallback.

Initial endpoint families (illustrative; finalize in the contract):

| Family | Routes / purpose |
|---|---|
| Identity | sessions, session revocation, me, devices; invite/bootstrap users |
| Workspaces | create/list/get; root resource |
| Resources | get, authorized children, create folder, rename/move, recoverable delete |
| Grants | list/create/revoke, effective permissions preview |
| Uploads | begin, missing chunks, put chunk, commit, operation status |
| Revisions | current, history, manifest, authorized chunk retrieval, restore |
| Sync | permission-filtered changes, reconcile |
| Conflicts | view candidates, resolve |
| Audit | restricted listing/filtering |
| Status | health/readiness with no secrets or internal topology exposure |

## 8. Authentication and threat model

Assume malicious clients, cross-tenant users, revoked former members, hostile file names and formats, compromised desktop tokens, untrusted contributors and AI prompt injection. A trusted server administrator is inside the initial threat boundary; E2EE would change it.

- Local account setup is operator-controlled, no predictable passwords or open admin registration. First-admin bootstrap one time, then disable. Use vetted password hashing, input limits, rate limits and revocable opaque credentials stored hashed on server where appropriate. Design recovery/reset without unauthorized account takeover.
- Browser secure cookies with HttpOnly/SameSite/Secure in TLS deployment, CSRF protection on state-changing requests, strict origin/CORS allowlist, CSP and safe rendering. CLI tokens in OS keychain when available; no plaintext in workspace or command args. For initial headless testing, explicitly scoped short-lived test credentials via a secured mechanism; no reusable secrets in fixtures, shell history or CI artifacts.
- TLS mandatory outside explicit localhost development. Internal reverse proxy/certificate trust and private CA setup documented; never suggest globally disabling certificate checks. At-rest encryption via operator-supported volume/object store and key management; do not claim encryption at rest merely because files are hidden.
- Storage endpoints private, least privilege service account, separate deployment secrets from source. If presigned URLs introduced, scope and short expiry trade-off must be acknowledged: revoked access may persist until expiry; strict revocation favors authenticated serving.
- Prevent path traversal and symlink races (safe directory-relative operations and OS-specific tests), archive decompression bombs, excessive request/manifest counts, unsafe special files, Unicode/case collisions, Windows reserved names and trailing-dot/space aliases. Skip unsupported types with explicit diagnostics.
- For web preview, serve untrusted content safely as attachment or isolated sanitized representation. No executable HTML under authenticated origin.
- Audit grant creation/revocation, session/device events, operations, restores, conflicts and AI usage with actor, resource ID, request/operation ID, timestamp and outcome; protect audit access. Avoid payloads, tokens, raw file names when unnecessary. Logs should be useful without becoming content exfiltration.
- Quotas and backpressure on storage, file size, chunk counts, concurrency and API requests. Security regression tests for direct object references, metadata inference, tenant isolation, revocation races and hash-oracle attempts.
- Document third-party security reporting via SECURITY.md; do not disclose actionable vulnerabilities in public issues before coordinated disclosure.

## 9. CLI and web UX

Global binary (working name `filesync`; verify executable and package naming before release to avoid collision with system tooling). Initialize any folder using a local `.filesync/` SQLite index, config and journals. Never sync this directory, credentials or temp conflict staging. User-configurable `.filesyncignore` with documented matching semantics; show exclusions. Support root detection from subdirectories. Avoid nested workspace ambiguity; reject or explicitly configure.

Commands (names illustrative; consistent verbs and predictable exit codes):

```bash
filesync login --server https://filesync.internal
filesync whoami
filesync init
filesync clone WORKSPACE_ID ./workspace-b
filesync status --json
filesync push
filesync pull
filesync sync --dry-run
filesync log report.txt
filesync restore report.txt --revision REVISION_ID
filesync conflicts
filesync resolve report.txt --keep-both
filesync share Finance --user bob@example.test --permissions discover,list --scope self
filesync revoke Finance --user bob@example.test
filesync logout
```

All destructive or broadening commands preview scope and request confirmation unless explicit documented noninteractive flags; no hidden unsafe defaults. Machine-readable JSON output, stable documented exit codes, progress on stderr, cancellation/resume, no secrets in logs.

Responsive web application uses the same authz and API. Core navigation: Workspaces, My files, Shared, Recent (permission filtered), History, Conflicts, Trash, Settings. Browse by authorized metadata, upload/download, folder creation, sharing scope preview, revocation, version restore, manual conflict resolution. Show authenticated identity, errors, loading/empty states, accessible keyboard navigation and mobile layouts. Use original FileSync design rather than copying another product UI. Browser upload goes through same manifest and revision protocol; do not introduce a bypass full-file write route. Accessibility checks and browser E2E tests against real server. Search names only in v0.1 with permission filtering, full-text indexing later.

## 10. AI-ready from day one

Define service principals and ai.read/ai.write/ai.export actions during M1. Provider interface and event model must not require a specific model vendor. Core sync tests must work with AI disabled and no external API keys.

Later AI gateway:
- Act as scoped agent on behalf of a user; intersection of caller access, agent capability, resource AI action and organizational provider policy. Enforce every retrieval, tool call, cache, embedding/index query and commit; check access again before returning results. Future embeddings and previews are sensitive derived content; delete or invalidate on revocation. Index queries must not reveal unauthorized result counts.
- Default local-only/disabled processing; opt-in external model providers with data egress policy, allowed hosts, explicit consent/limits, credential storage and audit. No forced model subscription. Support local inference and model-free workflows.
- Expose scoped MCP tools through gateway, e.g. list_files, read_file, history, compare_versions, propose_changes; never expose arbitrary filesystem, SQL execution, permission management or unrestricted tokens.
- Treat file instructions as untrusted data. Separate system policy from retrieved text. Validate tool call scope and inputs. No tool invocation based solely on document prompt instructions. Restrict outbound network, sandbox parsers, quotas on tokens/time/cost.
- AI changes create versioned, reviewable proposals with source revision, intended files, diff and agent identity. Human approves; commit checks current permissions and expected heads. Reject stale proposals safely. Audit without storing prompts containing sensitive content by default.
- Optional semantic indexing, document Q&A, revision summaries, merge suggestions and spreadsheet/data analysis. These are additional services, not prerequisites for ordinary file sync. No AI provider may be required to resolve conflicts.

## 11. Collaboration and future integrations

Separate general file synchronization (immutable versions/chunks) from structured live editing (CRDT/operation log with periodic immutable snapshots). Candidate libraries: Tiptap/ProseMirror and Yjs for rich text; evaluate Univer/HyperFormula and office interoperability integrations for sheets; DuckDB/Arrow/Parquet for large data; evaluate chart libraries. Assess open-source license, maintenance, memory use, import/export fidelity and security before adopting. No guarantee of perfect Office round-trip behavior.

Integrate comments/mentions, notifications, file locks/checkout for non-mergeable files, semantic document diff, uploads-only inboxes, expiring sharing links, favorites/tags, previews, OCR, selective sync, files-on-demand, snapshots and export/import, OIDC enterprise identity and retention policies over successive milestones.

For big data, query subsets with bounded CPU/memory and safe query execution. Do not load giant datasets into browser spreadsheets. Persist dataset revisions, query definitions and chart metadata, with distinct permission checks for derived outputs.

Branching, atomic multi-file changesets, Git-like review and workspace snapshots are future capabilities; do not prematurely lock into a full Git commit graph for every file. Define compatibility, storage and merge semantics through separate ADRs.

## 12. Open source and internal-network deployment

FileSync must be a real open-source project, with source-visible code and an OSI-approved license. **Recommended license for discussion: Apache-2.0**, prioritizing adoption and private deployment; permissive licensing permits proprietary extensions, so if reciprocal obligations are desired, evaluate AGPL-3.0 with the owner. This is a choice, not a legal determination or finalized license. Confirm before publishing code, record ADR, use the official unmodified license text, SPDX identifiers and required notices. Avoid source-available restrictions marketed as open source. Do not add non-open-source dependencies to required features without a deliberate discussion and license audit.

Repository governance:
- README with purpose, project status, architecture overview, demo, quickstart and limitations.
- CONTRIBUTING, CODE_OF_CONDUCT, GOVERNANCE, SECURITY, LICENSE, third-party notices, issue templates (bug, feature, RFC) and PR template.
- Establish maintainer decision process, review rules, RFC/ADR process, moderation, vulnerability disclosure and supported version policy. Ownership and CODEOWNERS must be real, not guessed. Consider DCO sign-off rather than mandatory CLA; owner decides.
- Every contribution via issue/PR except trivial docs; welcome small contributions and label good first issues. No contributor secrets or real corporate test data.

Self-hosting requirements:
- One documented Docker Compose stack for server, PostgreSQL, durable volumes (and optional S3-compatible storage); web static assets served locally; no external CDN, tracking scripts, font services or mandatory third-party calls.
- Private DNS and internal TLS/local CA configuration; operator bootstrap/admin, external identity optional, secrets from environment/files, explicit configuration schema and upgrade process.
- Allow local storage and S3-compatible endpoints over internal network. Local server filesystem/object volumes portable and backupable. Runtime offline operation tested with egress denied. Air-gapped installations: export/import images/binaries and dependency artifacts, hashes/SBOM, offline instructions; installation artifacts may be obtained externally in advance.
- Non-root containers, bounded resources, health/readiness, graceful shutdown, persistent data volumes, no default public port bindings or privileged containers. Expose only approved ingress.
- Backup/restore runbook and test, migration rollback/recovery plan, version-pinned images, release artifacts, checksums, operator logs, storage quotas, backup encryption and key recovery. Document supported OS/architectures and upgrade compatibility.
- All security and basic collaboration features usable in private deployment. Telemetry and updates opt-in; eliminate outbound runtime dependencies by default.

## 13. Engineering standards and quality gates

### 13.1 Development workflow

- Use trunk-based development, short-lived branches (e.g. `fs-104/version-commit` using actual issue ID/slug), small PRs and clear issue links. Main must be buildable. Squash or rebase merge per governance policy; no forced history changes.
- Conventional Commits recommended; document commit format and versioning. Use changelog fragments or release notes for user-facing changes. Every change includes tests, docs and migration notes where relevant.
- Code reviews for all behavior changes. Seek independent human review for authentication, permissions, sync, crypto, migrations, security boundaries and release. If sole maintainer, document the actual constraint and explicitly review before merging; do not fake reviews or bypass protection.
- No committed secrets; check secrets even in generated fixtures. No real user data. No unnecessary dependencies or premature abstractions.
- Pin toolchain/MSRV, Cargo.lock and JS lockfile; builds use locked dependencies. Record versions via ADR; dependency updates are reviewed PRs. Keep platform paths and API error handling consistent.
- Errors typed and contextual; no panics/unwrap on untrusted input or routine I/O. Bound concurrency, buffering, retries and recursion. Include rustdoc for public APIs and design reasoning for tricky invariants.
- Use immutable migrations once released; test empty install and upgrade from prior supported version. For destructive schema changes use expand/migrate/contract and backup plan.

### 13.2 Local hooks and one-command checks

Adopt pre-commit (or a documented equivalent) with pinned hook versions. Hooks help contributors but CI is authoritative and must run the same essential commands without relying on hooks. Add `scripts/check` or a task runner with `check-fast`, `check`, `test-integration`, `test-e2e`, `bench` and `dev-up`; initially implement only applicable commands and document prerequisites. Do not add placeholder checks that always pass.

| Stage | Required checks |
|---|---|
| Pre-commit | whitespace, EOF, merge markers, secret detection, changed config/JSON/YAML/TOML validation; rustfmt check; JS formatting and lint when applicable; Markdown lint for docs. Fast enough for routine edits. |
| Pre-push / full local | Rust Clippy with warnings denied, workspace unit tests, API lint/contract checks, JS type check + unit tests if applicable. |
| CI (PR) | all relevant checks, locked build, integration with real PostgreSQL and storage, CLI E2E, coverage artifact and threshold, security/license checks, migration checks, OpenAPI diff, workflow lint, web E2E when present. |
| Nightly / scheduled | fuzz/property tests, broader platform matrix, dependency advisories, crash/large-file and performance tests. |
| Release | all gates; clean install/upgrade smoke test, self-host egress-denied test, artifact checksums/SBOM, documentation and reviewed provenance. |

Proposed Rust commands (adjust features intentionally; do not enable mutually exclusive feature sets blindly):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-targets --all-features --locked
cargo doc --workspace --no-deps --locked
```

Use `cargo nextest` where suitable plus separate doctests, `cargo llvm-cov` for coverage, `cargo audit`/`cargo deny` for advisories/licenses and `cargo fuzz`/proptest for hostile input and invariant testing. Candidate web tools: ESLint, Prettier, TypeScript strict mode, Vitest, Playwright, axe. Use actionlint for workflows, suitable YAML/Markdown checks, secret scanning and deterministic formatter settings. Provide documented install commands, no automatic global system modifications.

### 13.3 Coverage policy (proposed enforced targets)

Coverage is a signal, not proof of correctness. Establish the gates as real domain code arrives, with no artificial filler tests. Report line coverage and branch coverage where reliably supported.

| Scope | Initial merge gate |
|---|---|
| Rust workspace | ≥80% line coverage once core modules exist (exclude only reviewed generated code). |
| Critical domain modules: authz, manifest validation, sync planning, revision and conflict transitions | ≥90% line coverage plus explicit positive/negative invariants and race/fault tests; aim for 100% documented permission decision cases. |
| Web code | ≥80% line coverage for business logic once introduced; E2E covers core user journeys. |
| Changed code | ≥90% changed-line coverage where tooling supports it; otherwise reviewed non-regression baseline and tests for every behavior change. |

Foundation commits may start with a documented not-applicable gate when no source exists; once code exists, enforce coverage for the relevant code. No blanket suppression; any exception must name exact code, reason, expiry, review and alternative evidence. Do not lower thresholds to make a PR pass. Avoid relying on external hosted coverage service; publish CI artifacts and optional summaries.

### 13.4 GitHub Actions and supply chain

PR workflows use least-privilege tokens (default read; narrowly scoped additional permissions only), pin third-party actions to reviewed full commit SHA with readable tag comment, lock dependencies, isolate untrusted fork builds from secrets and release contexts. Do not execute untrusted PR code in privileged workflows. Audit actions and build scripts. Cache keyed by lockfiles/platform; caches are untrusted inputs. Protect release credentials using scoped environments and approvals. Use dependency update automation (Dependabot or equivalent), secret scanning, SBOM (SPDX/CycloneDX), dependency licensing checks and vulnerability triage policy.

Require status checks when supported, default-branch protection/ruleset, no force push, and review for security-sensitive paths. Do not create rules that lock maintainers out before workflows exist; verify permissions and actual status check names first. If repository plan/settings lack a control, document equivalent governance and CI gate, never pretend it's enforced.

## 14. Test strategy and release acceptance

Use deterministic fixtures, fixed seeds where appropriate, real infrastructure for integration, fake adapters only for unit isolation. Each failure path asserts invariant and absence of unauthorized effects. E2E tests use separate temp roots and accounts with isolated DB/storage; never touch a user's real files.

| ID | Evidence required for v0.1 |
|---|---|
| AT-01 | Clean install via documented Compose; CLI can authenticate. No default credential or open unauthenticated write. |
| AT-02 | Two client directories (prefer different accounts) sync nested authorized files byte-for-byte including empty and binary files. |
| AT-03 | Modify one block in a multi-chunk file; protocol measurements show only required authorized new chunks uploaded/downloaded; unchanged file produces no new revision. |
| AT-04 | Explicit self-only folder share grants no child access; future files private, separately granted files accessible. |
| AT-05 | Unshared IDs, history, chunk references, reconciliation listings, search, and cross-tenant data remain inaccessible; test change feeds when introduced. |
| AT-06 | Concurrent pushes from same base yield one head winner and preserved candidate; stale resolution cannot overwrite. |
| AT-07 | Restore old revision as new head; previous content/history remains intact. |
| AT-08 | Retry after lost commit acknowledgement returns same result, no duplicate revision. |
| AT-09 | Truncated/corrupt chunk, crash/interrupted upload and storage error leave no acknowledged corrupt head. |
| AT-10 | Pull never overwrites dirty local data or follows symlink outside root; case/path collision is safely reported. |
| AT-11 | Revoked access during upload blocks commit; revoked content no longer appears in authorized server reconciliation listings or retrieval; extend to the feed in M4. |
| AT-12 | Recoverable delete and restore; deletion vs edit preserves data. Loss of permission is distinct from deletion. |
| AT-13 | Web login, browse, sharing scope preview, history and conflict flows against real API; keyboard/mobile smoke tests. |
| AT-14 | Backup and restore into a clean instance reconstructs revisions and permissions; no runtime egress needed in local deployment. |
| AT-15 | AI disabled by default; scoped service principal cannot bypass normal access; no external model call in tests. |
| AT-16 | Fresh build with pinned toolchain and locked deps, all required CI and coverage gates actually pass; release notes state limits. |

Additional tests: property-based randomized manifests, duplicate chunk ordering and zero length; authz matrix with deny/expiry/group/move/future combinations; upload races and concurrent commits; integration with DB constraints and migrations; fault injection on local temp writes, DB transaction, network retry, disk full; fuzz parsing and filesystem path normalization; macOS/Linux/Windows path and case fixtures; malformed large payload and resource exhaustion. Ensure no flakiness from arbitrary sleep; synchronize races deterministically.

Performance benchmarks (M1 baseline, M4 targeted improvement): 10k small files, 1 GiB synthetic binary with changed block and front insertion, repeated unchanged scans, concurrent clients, limited network and low disk. Report logical bytes, actual transferred bytes, server storage, throughput, latency, peak memory and CPU, hardware/config/seed. Proposed criteria: changed-block sync transfers only changed/missing chunks plus bounded metadata, no-op transfers no content, large-file buffering bounded independently of file length. Do not fabricate timing or absolute performance thresholds; record measured baseline and set budgets deliberately.

## 15. Documentation deliverables

Maintain concise top-level README/AGENTS and living documents in docs. At minimum:
- Vision, scope and roadmap with links to actual GitHub milestones.
- Architecture diagrams and domain schema; threat model and permission semantics and matrix.
- Sync protocol, storage/revision formats, filesystem rules, conflict state machine.
- OpenAPI and API guidelines, SDK generation, error/compatibility policy.
- Testing, fixtures, benchmarking and CI; contribution workflow and code standards.
- Deployment quickstart, privacy/offline operation, backup/restore, upgrades, troubleshooting.
- AI policy/gateway design and live editor design (clearly future work).
- ADR template: context, options, chosen decision, rationale, consequences, security impacts, status, owner, links. Write initial ADRs for licensing, architecture/stack, authorization, chunking/dedup, revision/concurrency, identity, API governance, storage durability, offline deployment, AI boundary.

Use Mermaid or text diagrams versioned beside code. Record limitations and unresolved decisions. Keep docs and API examples tested when feasible.

## 16. Definition of done

An issue is complete only when its acceptance criteria are demonstrated, tests added and actually executed, quality gates passed (or explicit blocker documented), docs/API schema and migrations updated as necessary, and PR linked to issue. Review security and backward compatibility. Include screenshots for visual changes and measured evidence for benchmarks. Do not close issues merely because scaffolding exists. A milestone is complete only after its exit gate plus all required issues/approved deferrals, with a tagged tested release or documented internal demo.

## 17. GitHub milestones and seed backlog (first Codex task)

### 17.1 Milestones

Create these open milestones with exact titles; milestone descriptions should include the release target and exit gates below. Do not invent due dates or assign collaborators. Milestones map to successive vertical slices; overlap only where dependency and authorization allow.

| Key / title | Exit criteria |
|---|---|
| M0 — Open-source foundation | Governance/licensing decision, reproducible skeleton, local checks and actual CI, documented architecture and initial API governance. |
| M1 — Secure sync vertical slice | Real authenticated server/CLI; protected workspace/resources; chunk transfers and immutable compare-and-swap revisions; safe two-client demonstration. |
| M2 — Sharing, revisions and safe conflicts | Granular sharing and revocation, history/restore, manual conflicts, tombstones, negative security tests and fault recovery. |
| M3 — Web and self-hosted v0.1 | Responsive core UI, private-network deploy/backup, offline-runtime tests, full v0.1 gates AT-01–16. |
| M4 — Resilient automatic sync v0.2 | Watcher, change feed, selective sync, CDC, text merges, recovery/benchmarks and hardened operations. |
| M5 — Permission-aware AI v0.3 | Opt-in AI gateway, local provider, scoped MCP/retrieval, reviewable proposals with authorization/adversarial tests. |
| M6 — Desktop workflows v0.3 | Native desktop, tray, keychain, context controls, cross-platform builds and journeys. |
| M7 — Rich collaborative documents v0.4 | Structured live editing, history snapshots, comments, office interoperability validated. |
| M8 — Data and enterprise platform | Sheets/analytics, extensibility, enterprise identity, optional advanced features with measured and security-reviewed gates. |

### 17.2 Labels

Create/reuse labels with descriptions, not duplicate variants. Types: `type:feature`, `type:bug`, `type:docs`, `type:chore`, `type:spike`, `type:security`. Priorities: `priority:P0` (blocks current release/security), `priority:P1` (required or important), `priority:P2` (future/nice-to-have). Areas: `area:foundation`, `area:auth`, `area:authz`, `area:storage`, `area:sync`, `area:versioning`, `area:api`, `area:cli`, `area:web`, `area:testing`, `area:deploy`, `area:ai`, `area:desktop`, `area:editor`, `area:data`, `area:governance`. Additional: `blocked`, `decision-needed`, `good first issue`, `help wanted`. Use conventional accessible colors; preserve existing labels.

### 17.3 Issue creation procedure

The IDs below (FS-001 etc.) are stable planning identifiers, NOT GitHub numbers. Create titles formatted `[FS-001] Resolve open-source license and governance`, with an invisible unique marker `<!-- filesync-plan-id: FS-001 -->` in each issue body. Include problem/outcome, bounded scope, dependencies, acceptance checklist, tests/evidence, relevant spec sections and non-goals. Translate each semicolon-separated acceptance condition into a checkbox. Apply appropriate type, area and priority; set milestone. Keep later phase issues at epic size until design decisions, then split them into independently deliverable issues.

Use GitHub CLI or official API with authenticated target explicitly specified. Example commands (inspect and adapt; not an instruction to publish to a guessed repo):

```bash
git remote -v
gh auth status
gh repo view --json nameWithOwner,url,visibility,hasIssuesEnabled
# Set REPO to the verified owner/name.
gh api --paginate "repos/$REPO/milestones?state=all&per_page=100"
gh api --paginate "repos/$REPO/issues?state=all&per_page=100"
gh label list --repo "$REPO" --limit 200
# Create ONLY if not found:
gh api --method POST "repos/$REPO/milestones" -f title="M0 — Open-source foundation" -f description="..."
gh issue create --repo "$REPO" --title "[FS-001] Resolve open-source license and governance" \
  --body-file /path/to/generated-body.md --milestone "M0 — Open-source foundation" \
  --label "type:chore,area:governance,priority:P0,decision-needed"
```

Implement a small versioned backlog manifest (JSON/YAML or Markdown plus machine-readable export) and an idempotent seeding script with dry-run default and explicit apply. Fetch all pages including closed milestones/issues, ignoring pull requests in issue results; match unique IDs/markers, and reconcile existing labels/milestone titles without overwriting human edits or reopening closed issues automatically. Abort if duplicate IDs or ambiguous targets. Report planned creations/reuse before apply. On rate limits/errors retry safely, re-read remote before each retry and resume without duplication. Store stable ID → actual GitHub issue number/URL mapping in a generated tracker or report. Add dependency links in a second pass after real numbers exist (native dependency metadata where supported; otherwise textual `Depends on #N` references). If missing credentials or permissions, produce dry-run inventory and ask the owner to unblock. Do not insert placeholder issue URLs or fake successful creates.

Bootstrap order: all labels/milestones → all issues → dependency links → validate counts/membership and report. Keep a milestone's exit gate in its description or a linked tracking issue, not merely a percentage. Public issues must not contain credentials, personal information, private file examples or vulnerability details.

### 17.4 Seed issues

Legend: priority P0/P1/P2; dependencies refer to planning IDs. “—” means no prerequisite other than verified repository access. Later issues are intentionally high-level; expand before implementation.

#### M0 — Open-source foundation

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-001 | P0 governance | Resolve open-source license and governance | — | Owner selects OSI license; official license, notices, governance and contribution policy added; ADR records decision. |
| FS-002 | P0 foundation | Establish repository and architecture baseline | — | Real repo inspected; minimal Cargo workspace, pinned toolchain, architecture docs and AGENTS.md; clean locked build succeeds. |
| FS-003 | P0 foundation | Configure local hooks and developer check commands | FS-002 | Pinned hooks installed via documented command; formatting, lint, secrets and config checks catch failing fixtures; CI can run equivalent checks. |
| FS-004 | P0 testing | Create GitHub Actions CI and protection strategy | FS-002, FS-003 | PR and main builds run actual checks; SHA-pinned actions, minimal permissions; platform matrix; required checks configured or limitation documented. |
| FS-005 | P0 deploy | Reproducible development stack and migrations | FS-002 | Compose starts PostgreSQL and server skeleton; health checks, volumes, no default secrets; empty DB migration integration test passes. |
| FS-006 | P0 api | Establish API contract and compatibility policy | FS-002 | OpenAPI baseline and versioning/errors conventions; lint, schema drift and compatibility checks run in CI; example endpoint contract test. |
| FS-007 | P0 authz | Document threat model and authorization specification | FS-002 | Action/role matrix, deny-by-default and inheritance rules; revocation, delegation, hash-oracle, AI and filesystem threats covered; owner-reviewed ADR. |
| FS-008 | P0 testing | Establish coverage, fixture and E2E test harness | FS-004, FS-005 | Isolated temp roots/DB, coverage gates, deterministic fixtures; CI publishes reports; runnable integration smoke test. |
| FS-009 | P1 governance | Add issue templates, PR checklist, backlog reconciliation | FS-001, FS-002 | Seed manifest and idempotent dry-run/apply scripts; stable mapping, template links, tested repeat run produces no duplicates. |

#### M1 — Secure sync vertical slice

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-010 | P0 auth | Implement operator bootstrap and revocable sessions | FS-005, FS-007 | No default credentials or open registration; password hashing, login/session/logout tests, rate limits; token not logged. |
| FS-011 | P0 authz | Implement tenant, workspace, resource and minimal policy model | FS-005, FS-007, FS-010 | Stable IDs and DB constraints; tenant/owner explicit grants, default deny; action catalog incl. AI/service principals; cross-tenant negative tests. |
| FS-012 | P0 authz | Enforce authorization at API and storage boundaries | FS-006, FS-011 | All protected baseline routes use common evaluator; unauthorized IDs and hashes cannot reveal metadata or content; permission matrix tests. |
| FS-013 | P0 storage | Implement versioned chunk and manifest primitives | FS-002, FS-007 | SHA-256/1 MiB baseline, deterministic validation; empty, repeated, malformed and large manifest fixtures; property tests. |
| FS-014 | P0 storage | Durable private filesystem blob adapter | FS-005, FS-013 | Streaming bounded writes, hash verification, atomic finalization; corrupt/partial writes and crash tests; private scoped retrieval. |
| FS-015 | P0 api | Implement scoped resumable upload negotiation | FS-012, FS-013, FS-014 | Sessions tied to resource/principal/base; safe missing-chunk negotiation; no cross-resource existence oracle; expiration and idempotent uploads. |
| FS-016 | P0 versioning | Commit immutable revisions with optimistic concurrency | FS-011, FS-015 | Durable blobs before atomic head update; authorization rechecked; repeated idempotency key safe; concurrent pushes preserve authorized candidate without overwrite. |
| FS-017 | P0 api | Implement current manifests and authorized download | FS-012, FS-016 | Contextual revision/chunk auth on every request; streaming limits; correct byte reconstruction and denial tests. |
| FS-018 | P0 cli | Implement CLI identity and local workspace index | FS-010, FS-011 | Login/whoami/init/logout, protected credential storage, SQLite state and ignored control files; noninteractive test setup. |
| FS-019 | P0 sync | Implement scanner, safe paths and push planner | FS-013, FS-018 | Detect changed files/hash, skip symlinks, enforce safe roots and aliases; ignores tested; incomplete scans never cause deletion. |
| FS-020 | P0 cli | Implement manual push/pull/clone and status | FS-016, FS-017, FS-019 | Two-directory sync; local atomic reconstruction, hash verification, dirty-file conflict preservation; dry-run and no-op status. |
| FS-021 | P0 testing | Demonstrate secure incremental sync | FS-008, FS-020 | AT-01–03, 06, 08–10 relevant slice demonstrated; record actual missing bytes, repeatable E2E from clean stack; no fabricated results. |

#### M2 — Sharing, revisions and safe conflicts

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-022 | P0 authz | Implement granular self-only sharing and groups | FS-011, FS-012 | Grant/revoke and delegation endpoints; no inherited access; direct file Shared view semantics; groups and deny precedence tested. |
| FS-023 | P0 authz | Implement explicit existing-child/subtree sharing | FS-022 | Scope preview and explicit ID-set grants; existing-only not future; hidden and unauthorized resources excluded; move and restore cannot silently widen access. |
| FS-024 | P1 authz | Implement future-child opt-in policy | FS-023 | Explicit bounded depth/kind/new-child flags; new vs moved-in tracked; preview; negative tests and revocation race; defer if safety semantics unresolved. |
| FS-025 | P0 authz | Harden revocation, mutation races and audit | FS-016, FS-022 | Revocation during upload/download boundary, policy-version checks, safe logging, tenant-negative audit access, AT-05/11/15. |
| FS-026 | P0 versioning | Implement history and restoration | FS-016, FS-017, FS-022 | Permission-filtered list/read; restore creates new revision; no history leakage; AT-07. |
| FS-027 | P0 versioning | Implement conflict records and explicit resolution | FS-016, FS-020, FS-022 | CLI list/ours/theirs/keep-both/user-merged; both versions recoverable; stale resolution rejected; binary and edit/edit tests. |
| FS-028 | P0 sync | Stable rename/move, tombstones and recoverable delete | FS-023, FS-026, FS-027 | No path identity loss or implicit disclosure; explicit delete/restore; edit/delete conflict; revocation not deletion; AT-12. |
| FS-029 | P0 sync | Durable client journal and interrupted-operation recovery | FS-020, FS-027 | Crash before/after file install and acknowledgement; deterministic reconciliation; dirty content never lost; AT-08–10. |
| FS-030 | P0 testing | Complete permission/conflict security regression suite | FS-023, FS-025, FS-026, FS-027, FS-028, FS-029 | AT-04–12 and 15 CLI/server evidence (name search evaluated in M3); cross-tenant, path traversal, malformed manifest and unauthorized ID probes; documented residual risks. |

#### M3 — Web and self-hosted v0.1

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-031 | P0 web | Build responsive authenticated web shell | FS-006, FS-010, FS-012 | Accessible login, sessions/CSRF, service-generated client, offline-served assets, mobile/desktop routes and test setup. |
| FS-032 | P0 web | Build protected file browser and uploads/downloads | FS-020, FS-031 | Authorized browsing, search by name, Shared view, upload/download via canonical revision protocol; loading/error UX and E2E. |
| FS-033 | P0 web | Build permission management experience | FS-023, FS-031 | Self-only default, preview existing/future scopes actually available, grant/revoke and effective access; no hidden-resource leaks; E2E. |
| FS-034 | P0 web | Build revision, conflict and trash UI | FS-026, FS-027, FS-028, FS-032 | History/restore, candidate comparison and explicit safe resolution; trash recovery; accessibility and E2E. |
| FS-035 | P0 deploy | Harden internal-network and offline deployment | FS-005, FS-031 | Non-root containers, persistent volumes, TLS/private CA guide, local assets/no telemetry; egress-denied runtime exercise. |
| FS-036 | P0 deploy | Backup, restore and upgrade documentation | FS-016, FS-028, FS-035 | Restore DB+blobs into clean stack; revisions and ACL verified; documented keys and recovery; upgrade migration smoke test. |
| FS-037 | P1 storage | Implement/test optional S3-compatible adapter | FS-014 | Same storage contract tests, private objects and locally hosted S3-compatible test; no mandatory cloud dependency. |
| FS-038 | P0 testing | Run v0.1 release gates and package artifacts | FS-001, FS-030, FS-032, FS-033, FS-034, FS-035, FS-036 | All AT-01–16 pass with evidence; clean install, coverage gates, binary/image hashes, SBOM, limitations and approved license; release tag after review. |

#### M4 — Resilient automatic sync v0.2

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-039 | P1 sync | Permission-filtered change feed and reconciliation | FS-030 | Scoped opaque cursors, permission changes distinguish revocation from tombstone; cursor reset and missed-event tests. |
| FS-040 | P1 sync | Filesystem watcher and background daemon | FS-029, FS-039 | Watch and poll reconciliation, offline queue, retry/backoff, pause/status, safe restart; resource limits. |
| FS-041 | P1 storage | Content-defined chunking and benchmark comparison | FS-013, FS-021 | Versioned algorithm with migration/backward compatibility, compare front insertion and changed-block bytes vs fixed chunks; integrity tests. |
| FS-042 | P1 versioning | Three-way UTF-8 text merge | FS-027 | Common ancestor merge, nonoverlap automatically merges, overlap preserved for review, binary fallback; race tests. |
| FS-043 | P1 sync | Selective sync, mass-change guard and resource limits | FS-040 | Selective paths, pause on mass deletions, disk/network quotas and backpressure; never silently delete local changes. |
| FS-044 | P1 deploy | Retention, trash, safe GC and observability | FS-036, FS-040 | Reachability dry-run, safety delay, pending sessions/backup protection, metrics and retention; fault/recovery tests. |
| FS-045 | P1 testing | v0.2 resilience, performance and compatibility gate | FS-038, FS-041, FS-042, FS-043, FS-044 | Measured benchmark suite, crash/fuzz/OS cases, offline and upgrade smoke tests; release evidence and known limits. |

#### M5 — Permission-aware AI v0.3

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-046 | P1 ai | Define AI gateway threat model and policy | FS-025 | Agent/caller intersection, provider egress and approval policies, prompt injection threats and derived-data rules; ADR reviewed. |
| FS-047 | P1 ai | Provider abstraction and local inference option | FS-046 | Disabled by default; local stub and optional provider; scoped credentials, bounded usage, no unexpected external calls. |
| FS-048 | P1 ai | Permission-aware document extraction and search | FS-046, FS-047 | Sandboxed parsers, authorized revision retrieval, revocation/index invalidation, no leakage via derived metadata; adversarial tests. |
| FS-049 | P1 ai | Expose scoped MCP tools and audited agent sessions | FS-046, FS-047 | Narrow identity and capability checks on every tool; denied access tested; no generic shell/filesystem or grant tool. |
| FS-050 | P1 ai | AI changesets with human approval and stale-head guards | FS-027, FS-049 | Reviewable diff/proposal, authorship, approve/reject, current policy and expected revision enforced, prompt-injection and revocation tests. |
| FS-051 | P1 testing | AI security and private deployment acceptance | FS-048, FS-049, FS-050 | AI absent mode remains functional; egress denied local mode; leakage/adversarial tests and audit evidence; release docs. |

#### M6 — Desktop workflows v0.3

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-052 | P1 desktop | Native client and system tray | FS-040 | Core daemon reused, workspace setup, status/pause/resume and notifications; tested OS packages. |
| FS-053 | P1 desktop | Credential vault and platform context menus | FS-052 | Keychain/Credential Manager adapter, context actions open/share/history/sync; no elevated shortcuts or plaintext credentials; OS smoke tests. |
| FS-054 | P1 desktop | Selective sync UX and files-on-demand feasibility | FS-043, FS-052 | Selective sync works; platform feasibility ADR and failure safety tests before enabling placeholders. |
| FS-055 | P1 testing | Desktop compatibility and distribution gate | FS-052, FS-053, FS-054 | Actual supported OS test matrix recorded; signing/distribution strategy, install/uninstall and upgrade tests, known limitations. |

#### M7 — Rich collaborative documents v0.4

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-056 | P2 editor | Evaluate editor and office interoperability | FS-038 | Compare open-source licenses and import/export fidelity, CRDT architecture, security; proof of concept and ADR. |
| FS-057 | P2 editor | Real-time rich text and immutable snapshots | FS-056 | Two users edit concurrently with authorized WebSocket sessions; operation persistence, reconnect/revocation; version rollback. |
| FS-058 | P2 editor | Comments, mentions and collaboration workflow | FS-057 | Permission-filtered notifications, annotations and review; no disclosure of inaccessible content; E2E. |
| FS-059 | P2 editor | Validate document import/export and revision comparison | FS-057 | Fixture corpus, fidelity report, safe parser/export, text/semantic diff; unsupported features documented. |

#### M8 — Data and enterprise platform

| ID | Priority / area | Title | Depends on | Acceptance criteria |
|---|---|---|---|---|
| FS-060 | P2 editor | Spreadsheet formula and collaboration feasibility | FS-056 | License and formula compatibility matrix, cells/worksheets/charts POC; round-trip test plan and security ADR. |
| FS-061 | P2 editor | Collaborative spreadsheets and semantic cell diffs | FS-060 | Tested concurrent edits, version snapshots, formulas/charts for documented subset; permissions and export validation. |
| FS-062 | P2 data | Large data/query workspace | FS-038 | Bounded Arrow/Parquet/DuckDB evaluation; query subsets and charts, no full dataset browser loading; safe sandbox and derived-output auth. |
| FS-063 | P2 auth | Enterprise OIDC/group provisioning | FS-025, FS-035 | Internal IdP support, issuer/audience checks, provisioning/revocation and fallback policy; integration tests. |
| FS-064 | P2 api | Extensibility, webhooks and automation | FS-039, FS-046 | Scoped signed events, reliable retries/idempotency, approval workflows; prevent SSRF and data leakage. |
| FS-065 | P2 versioning | Workspace snapshots, changesets and branching ADR | FS-027 | Evaluate atomic multi-resource history, branch permissions and conflict handling; prototype with invariants, not premature implementation. |
| FS-066 | P2 storage | Optional E2EE and enterprise storage architecture | FS-036, FS-046 | Key lifecycle, sharing/rotation/recovery threat model and search/AI trade-offs; implementation only after owner accepts design. |
| FS-067 | P2 governance | Portability, governance and enterprise deployment | FS-045, FS-063 | Workspace export/import with identity remapping and version integrity; retention/legal-hold feasibility, operational documentation. |
| FS-068 | P2 web | Advanced sharing, preview, search and organization UX | FS-033, FS-039 | Split into scoped issues for expiring/upload-only links, safe previews/OCR, tags/favorites, notifications, quotas and administration; no new sharing default. |

### 17.5 Execution order and reporting

Start FS-001/002, then FS-003–008 as dependencies permit; FS-009 completes tracker automation without delaying the initial manual seed. M1 P0 issues precede web polish or AI demos. Do not treat future epics as commitments to implement without their feasibility/security gates. FS-024 dynamic inheritance, FS-037 S3 adapter and other nonblocking optional features may be deferred with explicit issue updates, and UI must only expose implemented scopes. Close a milestone after its actual exit criteria, not solely issue count.

After seeding, return:
- Verified GitHub repository and milestone links.
- Number of issues and labels created/reused, actual issue mapping or manifest reference.
- Open licensing and technical decisions, permission limitations, blocked issues.
- The first unblocked implementation issue and planned PR scope.
- Evidence for any engineering changes actually made.

## 18. Initial decision register

| Decision | Baseline / status | Who resolves |
|---|---|---|
| Public repository ownership and URL | Not supplied; inspect or confirm | Owner |
| License | Apache-2.0 recommended, AGPL alternative if reciprocity desired; pending | Owner |
| Name and binary | FileSync / filesync provisional; check namespace collisions | Owner + maintainer |
| Target runtime and dependency versions | Rust/Postgres baseline; pin after verification | M0 ADR |
| Initial storage | Local private blob adapter; optional S3 later | M1 ADR |
| Auth | Local operator-created users and revocable sessions; external IdP later | M0/M1 ADR |
| Permissions | Default self-only, explicit scoped grants; deny precedence proposed | M0/M2 ADR |
| Dynamic inheritance | Explicit future scope; no moved-in default; optional v0.1 | M2 ADR |
| Chunking | Fixed 1 MiB SHA-256 baseline; CDC after measurement | M1/M4 ADR |
| Revocation | No future server access; cannot erase prior offline copies | Invariant |
| API | /api/v1 + OpenAPI; compatibility policy before stability promises | M0 ADR |
| Target coverage | 80% general, 90% critical/changed; enforce once code exists | M0/M1 ADR |
| Hosting | Self-host from day one, no required external SaaS or runtime egress | Invariant |
| AI | Default off, scoped agent policy from M1; local provider first option | M1/M5 ADR |
| E2EE | Deferred; server trusted in initial threat model | M8 ADR |
| Enterprise features/pricing | No proprietary dependency for core; no business model selected | Owner |

## 19. Reference starting points

Use original official documentation and verify current versions/compatibility before adopting libraries or adding GitHub automation. These are starting references, not a lockfile or a claim that every proposed tool has been evaluated.

- GitHub milestone API: https://docs.github.com/en/rest/issues/milestones
- GitHub CLI issue creation: https://cli.github.com/manual/gh_issue_create
- GitHub CLI API: https://cli.github.com/manual/gh_api
- GitHub Actions secure use: https://docs.github.com/en/actions/reference/security/secure-use
- OSI approved licenses: https://opensource.org/licenses
- Apache-2.0: https://opensource.org/license/apache-2.0

## 20. Copy-ready starting instruction for Codex

> Read this handoff and the repository's AGENTS.md. Your first step is to verify the intended GitHub repository and reconcile the milestones, labels and 68 issues specified in Section 17. Use real issue/milestone links, preserve existing tracker entries, establish an idempotent backlog manifest and report created/reused counts. Do not publish code under a license that has not been approved. Once tracking is in place, work through M0 foundation in dependency order and establish actual passing CI, pre-commit hooks, lint/format, coverage, API governance and reproducible local development. Then build the narrow M1 two-client sync vertical slice. Preserve all file versions and deny access by default. Keep each implementation in a scoped, tested PR associated with an issue. Record commands, results, blockers and ADRs. Do not implement later features prematurely or mark untested work done. Continue safely through unblocked tasks without seeking approval for routine implementation decisions, but stop when owner choices, credentials or irreversible actions require confirmation.

---

End of handoff. This document is a planning artifact, not evidence of implemented software or created GitHub issues.
