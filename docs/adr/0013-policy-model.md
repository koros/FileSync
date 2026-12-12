# 0013: Explicit tenant-scoped policy model

- Status: Accepted implementation; independent human review confirmed 6 December 2026
- Issue: [FS-011](https://github.com/koros/FileSync/issues/11)
- Builds on: owner-approved ADR 0003 and owner-merged identity PR #80

## Context

Identity alone grants no content access. FS-011 needs constrained tenant/workspace
metadata and a reusable default-deny decision before FS-012 adds protected routes.
The owner merged PR #80; no separate independent review record is available in
GitHub. This record does not invent such a review or close FS-010.

## Decision

Use stable UUIDs, explicit tenant membership and tenant-local principal IDs.
Human principals bind one tenant membership; service principals bind a sponsor's
membership and remain disabled. User activation, membership activation and
principal activation are separate current-state checks, all required for access.
Service execution, agent credentials, groups and external identity are absent.

Workspaces reference a mandatory folder root through a deferred composite foreign
key; creation requires one transaction. Resources have stable IDs, explicit owner,
kind, optional parent, recoverable deletion and a policy block/version/epoch.
Composite keys enforce tenant/workspace/parent/owner consistency. Parent resources
must already exist and be folders. Root identity, resource identity, parent edges,
kinds and ownership are immutable in this first model. This prevents cycles by
construction, including concurrent inserts; it does not implement moves. Enabling
moves/ownership transfer needs a reviewed serialized operation and migration.
Names are display metadata with bounded UTF-8 bytes and exact C-collated sibling
uniqueness, never storage paths. Cross-platform alias/name validation remains a
client/filesystem boundary requirement before installing files; this model does
not promise Unicode/case equivalence or filesystem safety from a name constraint.
Hard resource deletion is rejected; future deletion uses recoverable state.

Grants contain explicit tenant, workspace, resource, principal, issuer, effect,
self-only scope, version, optional expiry and revocation. Actions are separate
unique rows constrained to the twenty documented identifiers, including AI actions. No implicit owner grant, parent grant,
future-child scope, administrator bypass or role shortcut is generated. Owner
bootstrap must explicitly insert the intended grants in its authorized transaction.
FKs enforce issuer context; delegation authority is a consuming-service check,
not something the existence of an issuer FK proves.

Grant/action mutations bump the resource policy epoch transactionally. Grant
context cannot be retargeted; block/deletion changes also advance the epoch and
it cannot decrease. Rollback includes the epoch update. Membership/identity changes
must still be rechecked independently: an unchanged resource epoch is insufficient.

## Pure decision boundary

The policy crate depends only on UUID types. It accepts trusted current principal,
resource and grant snapshots, no HTTP or client claims. It requires active human
identity/membership/principal, matching non-nil tenant/IDs, known version, live
resource, nonempty unique requested actions and at most 4096 grants. Each grant
has at most twenty unique actions. Matching unrevoked, unexpired denies override
allows independently of order. Every requested action needs an explicit allow.
No parent traversal or positive cache exists. Raw byte serving requires both
read and download; history, sharing and AI need their additional contextual checks.

Deleted resources deny all operations in this baseline, including restore actions;
a later restore workflow must explicitly model its separate authorization context.
Unknown actions/versions and malformed matching grants deny. A field-free boolean
cannot expose denial reasons or resource metadata. It is not a route guard by
itself: FS-012 must load current trusted state, bound queries and keep authorization
ordered with protected reads/writes. No protected resource route exists yet.
AI actions are vocabulary only; there is no provider, execution or egress path.

## Alternatives and consequences

Dynamic scopes, folder inheritance, administrator content bypass and implicit
owner authorization conflict with the approved design. Mutable parent graphs
without serialized validation allow cycles; those are deferred rather than
presenting an unsafe move interface. No production tenant/workspace provisioning
or sharing interface is introduced by these tables or pure functions.

## Evidence and review

Pure tests cover the complete action catalog and pairwise isolation, self-only
matching, tenant/principal/resource boundaries, no admin/history/AI shortcuts,
deny order, inactive state, exact expiry, revocation, unknown versions, disabled
services and bounded/malformed snapshots. The runtime joins the 90% module gate.
Real PostgreSQL tests cover empty migration through shared integration, upgrade
from identity with hash preservation, idempotence, cross-tenant constraints,
roots/parents/cycles, rename identity, concurrent sibling collisions, service
activation rejection, explicit grants/catalog, epoch rollback and revocation.
Record executed results before claiming acceptance. Independent human security
and migration review remains required before merge or issue closure.

## Acceptance record

On 6 December 2026 the owner explicitly confirmed in the implementation chat:
“Yes, I independently reviewed all three” when asked about security/migration
review of PRs #80, #81 and #82. The acceptance audit is recorded in issues
FS-010, FS-011 and FS-013 with executed evidence and seven passing CI jobs on their exact
PR heads and combined main `d9cb363`. This is explicit human confirmation,
not an inferred review from a merge or a fabricated GitHub review. Earlier
pending-review statements above describe the state before that confirmation.
