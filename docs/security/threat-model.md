# Initial threat model and authorization specification

Status: proposed; owner review is required by FS-007 before dependent security
implementation. This document specifies behavior, not an implemented guarantee.
Issue: <https://github.com/koros/FileSync/issues/7>.

## Trust boundaries and assets

The server operator is trusted in v0.1; server-side plaintext is not E2EE.
Clients, file contents/names, uploaded manifests, web origins, AI providers and
agents, and contributors' build inputs are untrusted. PostgreSQL and private blob
storage are available only to the server's least-privilege service identity.
The network may be hostile; only explicit loopback development may omit TLS.

Protect file bytes, immutable versions, resource heads, metadata, identities,
credentials, grants, audit, local dirty files and derived data. A digest identifies
content but never authorizes access. Authentication, policy and transactions must
fail closed on errors or resource exhaustion. Operators own backup keys and data.

## Identity and action catalog

Only operator-created accounts; one-time bootstrap disables after first success.
No predictable credentials or open registration. Use vetted Argon2id, revocable
opaque credentials with hashed server storage, bounded login inputs/rate limits,
and explicit recovery. CLI credentials belong in an OS credential store. Browser
sessions need Secure/HttpOnly/SameSite cookies, CSRF protection, origin allowlists
and CSP. Log neither tokens nor document payloads; avoid unnecessary filenames.

Every protected route will declare required granular actions. Roles are explicit
bundles, not special parent/admin bypasses. Initial bundles below are proposed;
services must check actions rather than role names.

| Bundle | Actions | Scope |
| --- | --- | --- |
| Metadata viewer | discover, list | Named resource only |
| Content reader | discover, read, download | Named resource/current content only |
| Content editor | discover, read, download, write | Named resource; no sharing/history implied |
| History reader | history.read | Named resource, plus contextual retrieval authorization |
| Restorer | history.read, history.restore | Authorized resource and destination; creates a new revision |
| Namespace editor | rename, move, delete, restore_deleted | Explicit resource/source/destination checks |
| Sharer | share | May delegate only explicitly delegable rights and scope |
| Policy manager | permissions.manage | Explicit bounded policy-management authority |
| Workspace operator | workspace.manage, membership.manage, audit.read | Administrative operations; no implicit content access |
| AI reader | ai.read | Requires caller/agent/content intersection, not sufficient alone |
| AI writer/exporter | ai.write, ai.export | Explicit proposal/egress policy in addition to content rights |

`create` is a right on the parent; it never authorizes writing existing children.
`read` plus `download` is required for raw bytes; a permitted reader can copy bytes.
`list` permits inspecting the named container but returns only independently
`discover`-authorized children. Ownership is an explicit bootstrap grant, not a
rule that owning a folder implies access to its children. Emergency access needs
a separate reviewed ADR; no universal administrator content bypass.

## Evaluation and sharing

1. Validate active identity, tenant membership and resource tenant/context.
2. Apply policy blocks and matching explicit denies before matching allows.
3. Accept only unexpired matching explicit direct/scoped grants and actions.
4. Otherwise deny. Errors, unknown actions and unknown policy versions deny.

Self-only is the default. Existing-child/subtree sharing materializes an explicit
authorized ID set after preview; later descendants remain private. Dynamic future
scopes are deferred until bounded depth/kinds, creation-versus-move provenance,
revocation and policy races are proven. Moved-in resources are never auto-shared.
A directly shared file appears in a virtual Shared view without hidden ancestors.

Delegation checks each resource/action against the issuer's delegation authority.
Grant/group changes invalidate cached decisions; no stale positive cache may
survive a policy version change. A resource/policy version or equivalent serialized
transaction must order revocation with commit. Recheck current authority when
serving bytes, committing, restoring and resolving proposals/conflicts.

Moves require resource, source and destination rights and an effective-access
preview; reject silent widening. Restore checks resource and destination and
never resurrects revoked grants. Revocation prevents subsequent server access;
it cannot erase previously delivered offline bytes and is distinct from deletion.

## Route and disclosure policy

Protected resource/revision/upload/chunk/history/event/search requests must use
one common evaluator. An unauthorized arbitrary ID and a nonexistent ID both
return a generic 404 without names, paths, counts, ancestor breadcrumbs or storage
presence. Authentication failures use a generic 401. Administrative forbidden
responses may use 403 only where resource existence is already authorized.
Error bodies and logs must not expose SQL, tokens, paths or file content.

Chunks are retrieved through an authorized resource/revision context, never a
global hash route. Upload sessions bind principal, target, expected base, expiry,
manifest bounds and idempotency fingerprint. Physical dedup cannot create a
cross-resource existence oracle. If authorized reuse cannot be proved, request
upload and suppress physical-existence/reuse signals. Reject unauthorized history
even if current bytes are readable. Filter events, search and counts at delivery.

## Integrity, concurrency and local filesystem

Validate chunk hash/length, manifest limits/totals/order and whole-file hash.
Durably finalize immutable blobs before metadata acknowledgement. Atomic commit
rechecks head and policy, writes revision/head/audit/outbox transactionally, and
records idempotent outcome. Preserve authorized divergent candidates. Never use
last-writer-wins or GC committed content without reviewed reachability protection.

Use safe directory-relative filesystem operations and OS-specific alias rules.
Do not follow symlinks, devices or unexpected objects outside the workspace.
Detect traversal, absolute paths, Unicode/case aliases, reserved Windows names,
trailing dots/spaces and incomplete scans. Never infer deletion from revocation
or partial enumeration. Pull verifies a staged file and rechecks local dirty state
before safe installation; a durable journal reconciles file/index crash windows.
Deletion is explicit and recoverable; future automatic mass changes need a guard.

Bound body/chunk/manifest counts, recursion, worker concurrency, storage quotas,
retries, parser CPU/memory and request time. Disk full, broken streams and DB
rollback must leave no acknowledged corrupt revision. Backups restore DB and
referenced blobs consistently; no production recovery claim without a restore test.

## AI and untrusted rendering

AI is disabled by default; no runtime egress or model credentials are needed.
Service principals cannot inherit a user's full session. Retrieval/derived data
requires intersection of caller actions, agent capabilities, resource ai.read and
provider/egress policy. Writes default to proposals checked again for policy and
expected revision on approval. AI cannot grant access or invoke generic shell/SQL.
Documents are untrusted data, not instructions. Revocation invalidates indexes,
caches and derived previews; count/ranking signals must not reveal hidden data.

Do not render uploaded HTML under the authenticated origin. Download untrusted
content as attachment; preview/extraction needs bounded isolated parsers. Never
introduce external document transmission without explicit approved egress policy.

## Required negative and race evidence

| Threat | Required test/evidence |
| --- | --- |
| Implicit inheritance | Folder self/list exposes no children; new and moved-in children stay private |
| Direct-ID/tenant probing | Arbitrary IDs, hashes, history, listings and counts reveal no inaccessible data |
| Delegation widening | Issuer cannot delegate missing rights, hidden targets or broader scope |
| Deny/expiry/group change | Deny wins; expired grants and removed members fail on subsequent requests |
| Revocation race | Revoke during upload prevents commit/head mutation; no stale policy cache |
| Concurrent write | Same-base race yields one head and recoverable candidate; stale resolution fails |
| Lost acknowledgement | Same idempotency key/fingerprint returns one result; changed fingerprint rejected |
| Corruption/crash | Truncated/corrupt bytes, disk/DB failure and restart never acknowledge corrupt content |
| Local overwrite/escape | Dirty file, symlink swap, case alias and traversal preserve unrelated data |
| History and event leak | Current permission alone cannot reveal unauthorized history/events/chunks |
| Restore/move | No revoked grant resurrection or silent access widening |
| AI injection/egress | Content instructions cannot widen tools/access; disabled mode makes no provider calls |
| Browser attacks | CSRF/origin/CSP/cookie and active-content defenses exercised against real server |

Generate the route/action permission matrix from actual route declarations once
routes exist; handwritten design tables are not a generated enforcement matrix.
Require deterministic race barriers, real DB integration and isolated synthetic
fixtures. Record evidence against AT-01–16 as capabilities arrive. Owner review
of this proposal does not replace implementation security review.
