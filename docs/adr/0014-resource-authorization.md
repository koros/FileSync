# 0014: Current-policy resource metadata boundary

- Status: Implemented proposal; independent security review pending
- Issue: [FS-012](https://github.com/koros/FileSync/issues/12)
- Builds on: accepted authorization ADR 0003 and implementation ADRs 0011–0013

## Scope and disclosure

Introduce one real protected baseline: GET `/api/v1/resources/{resource_id}`,
requiring explicit `discover` on the named resource. It returns only canonical
resource ID, display name and kind. No owner, parent, tenant, workspace, policy
state, grant count, storage presence or digest is projected. Ownership and folder
access are not implicit rights. A directly shared child needs no ancestor access;
its parent is not disclosed. There is no listing, provisioning or grant-write API.

Current bearer authentication is required. Cookies/query tokens are ignored.
Unknown, malformed, nil/noncanonical UUIDs and unauthorized IDs share the same
field-free 404 problem. Missing/invalid sessions use 401, and DB failure uses a
static 503. Decoder/SQL errors and names never enter errors or logs. Sensitive
metadata DTOs cannot implement Debug, enforced by a compile-fail doctest. Sensitive
responses are no-store/no-cache; unknown routes are also no-store. Implicit HEAD
uses the same GET handler/authorization and returns no body. Unsupported methods
reveal only the public route template, never resource existence.

## Trusted current-state loader

Client data never supplies principal kind, identity activation, tenant membership,
authorization grants or time. Resolve the session verifier, active user, actual
resource tenant, active membership and active human principal from PostgreSQL.
The service-principal model cannot authenticate through a human session or inherit
its sponsor's permissions. All positive decisions call the existing pure evaluator.
Unknown action/version/scope, malformed or excessive matching grants deny.

A READ COMMITTED transaction takes shared row locks on session, user, membership,
principal and resource. Current values are checked after lock waits. Grant/action
mutations already update that resource's policy epoch in their transaction, so
those mutations cannot commit past its held shared lock. The authorized projection
is materialized while locks are held, then the read transaction commits. No positive
cache or separately accepted stale policy epoch exists. Resource lookup before
membership checks is internal to the trusted service and produces no metadata on
denial. Writers must preserve this resource-epoch serialization; future write
boundaries must acquire/check authorization in their own commit transaction.

The final decision rechecks session expiry and time against the database clock,
not transaction-start time or client timestamps. Stored finite grant expiry is
rounded down to UTC seconds for the pure model; this can deny up to one second
early and never extends a grant. Infinite/negative expiry values deny. Identity and
membership are checked independently of resource epoch. A read already ordered
before a revocation can arrive later over the network; revocation cannot retract
an in-flight response or erase delivered bytes. Requests after completed revocation
load current state and cannot use an earlier positive decision.

The loader is shared through a crate-private read transaction and locked resource
context. It is never serialized or supplied by clients. The caller owns the
transaction through materialization and commit, and can recheck session/grant
expiry against the database clock before releasing a longer-lived projection.
The metadata route still explicitly requires discover and returns the same fields
and generic errors. This refactor alone adds no storage read or public API.

## Bounds and errors

The shared sensitive-request gate admits 32 requests with a ten-second deadline.
Resource paths over 128 encoded bytes are rejected before extraction. UUIDs are
exactly 36 lowercase canonical characters. DB statements and lock waits are each
bounded to two seconds. At most 4097 grants are fetched to detect the 4096-grant
limit; each action array is capped at 21 to reject more than twenty. Empty grants
also deny. No unbounded group/ancestor traversal occurs. Operators must prune or
compact expired/revoked rows before the limit; overflow fails closed. The DB pool
remains bounded. Metadata is at most 2 KiB under existing DB byte/name constraints.
Deadlock, timeout, cancelled work and I/O failure do not return partial metadata.

## Contract and executed permission matrix

OpenAPI gains the closed metadata DTO and bounded required UUID path parameter.
The reviewed generator accepts that narrow path shape and emits route/action
constants. A GET-only typed registry builds the actual resource router and exports
its declarations. Its actions are passed directly into the common evaluator.
Integration writes that actual registry and outcome codes, not filenames/tokens,
as a test artifact. The API check requires its exact agreement with all protected
contract operations and rejects missing guards, absent bearer security, changed
permissions and duplicate entries. Reserved resource/storage route families cannot
be added to OpenAPI without that guard declaration. Tests exercise implicit HEAD
alongside the explicit GET matrix.

Tests cover every action against the real endpoint, generic ID/hash probing,
self-only/ancestor isolation, direct child sharing, foreign tenants/principals,
missing membership/principal, allow/deny, expiry/revocation, inactive user/member/
principal, blocked/deleted resources, limits, DB errors and canonical headers.
Deterministic PG lock barriers hold a policy/user/membership mutation before
starting a reader, observe that reader waiting, then commit and verify denial.
A real lock-timeout test verifies static errors and subsequent successful reads.

## Deferred storage boundaries and review gate

No file/chunk/history/upload implementation exists here, and no global hash
endpoint is added. Hash probes hit the generic unknown-route response without
consulting storage. This is not evidence of an implemented durable blob adapter,
contextual revision byte serving or complete transfer authorization. FS-014 and
subsequent revision/upload work must bind private storage reads to authorized
resource/revision context and reuse current-policy/transaction ordering; a hash
alone must never mint access. FS-012 stays open for review and those consuming
boundary tests as the baseline grows. Independent human review of this new
security boundary is required before merge; earlier implementation approvals do
not approve it automatically.

## Dependency audit follow-up — 12 December 2026

The fresh audit rejected serde_json 1.0.154 for published advisories
[RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html),
[RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) and
[RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html).
Pin serde_json 1.0.157, the first patch satisfying all three. The audit also found
serde/core/derive 1.0.229 yanked; move that family to the first non-yanked stable
patch, 1.0.230 (MSRV 1.71, below this workspace's pinned toolchain). No advisory
exception or threshold reduction is added. Only those four locked packages change;
all other existing pins are preserved. Run the full gates against the patched set.
