# 0003: Explicit authorization and trusted-server boundary

- Status: Accepted by owner, 2 December 2026
- Owner: koros / designated independent security reviewer
- Issue: <https://github.com/koros/FileSync/issues/7>
- Review evidence: Owner explicitly approved PR #71's proposed design in the implementation chat on 2 December 2026. This is design review, not implementation security review.

## Context and options

File synchronization leaks information through metadata and dedup as well as raw
bytes. Implicit folder inheritance, universal admin content access and global
hash retrieval would widen the boundary beyond the handoff's explicit grants.

## Decision

Adopt [the initial authorization specification](../security/threat-model.md):
self-only grants, deny precedence, explicit existing-resource snapshots, no
moved-in default access, trusted v0.1 server operator, generic resource 404s,
contextual blob/history authorization, current policy checks at commit/retrieval,
and scoped AI actions disabled by default. Dynamic inheritance and emergency
access remain deferred design gates.

## Consequences

Sharing and listing require per-resource decisions; no cheap implicit recursive
role shortcut. Policy versions and transactions must serialize commits/revocation.
Already delivered offline bytes cannot be revoked. The server can read plaintext;
E2EE needs a separate future design. Implementation requires the documented
positive/negative/race matrix and independent review.

## Security effects

The proposal limits unauthorized content, metadata and hash-oracle disclosure.
It does not prove enforcement. The owner has reviewed and approved this ADR and specification. FS-007 remains
open pending integration of the reviewed documentation; subsequent security
implementation still requires its own tests and independent review.
