# M0 acceptance audit — 3 December 2026

## Verified integration and tests

Owner koros merged PRs #69 (license/repository/tracker), #70 (hooks/CI),
PR #71 (owner-approved authorization design) and #72 (development runtime/API/harness).
Merged main commit: `da30c5198d91e709952c55693b2d8ce8260c7d86`.
All seven jobs passed in [main run 46932783006](https://github.com/koros/FileSync/actions/runs/46932783006):
Linux/macOS/Windows checks, coverage, supply-chain, API and Compose.
Actual CI artifact publication and live DB/contract/Compose checks passed.

The existing local evidence includes 17 Python tests and 8 Rust tests including
the isolated PostgreSQL process smoke; 95.48% Rust line coverage of 177 lines,
without configured source exclusions. The same mandatory checks passed on main.
The initial status skeleton has no critical authz/sync/revision module yet;
90% critical-module gates become applicable when those modules are introduced.
Branch and changed-line coverage tooling remain explicitly unclaimed.

The owner explicitly approved the authorization design on 2 December; ADR 0003
records that review. The GitHub review list is empty; owner merges are recorded
as integration/acceptance evidence, not fabricated formal independent reviews.
Future security implementations and migrations retain their human-review gate.

## Integration correction

PR #73 merged proposed ADRs 0005–0010 into fs-005/dev-stack after #72 had already
merged. Those documents were therefore absent from main. This correction copies
the exact owner-merged proposals into main's next PR and rebuilds the ADR index
without losing accepted authorization ADR 0003. It changes no executable source.
The proposals remain Proposed; only the authorization design was expressly approved.

## Tracker acceptance mapping

| Issue | Acceptance evidence |
| --- | --- |
| FS-001 | Owner Apache-2.0 choice; official unmodified LICENSE, NOTICE, governance/contribution policy and ADR 0001 in merged #69; license copy comparison passed. |
| FS-002 | Verified real repository/access; minimal locked Rust workspace, pinned toolchain, architecture docs/AGENTS; locked build and platform checks pass. Initial decision records now reconciled. |
| FS-003 | Hash-pinned dev tools, installed pre-commit/pre-push, shared fast/full commands; negative formatting/lint/secret/config fixtures pass in local and CI checks. |
| FS-004 | Actual PR/main CI, SHA-pinned actions, read-only token, platform matrix and supply-chain checks; verified required check names bound to GitHub Actions; sole-owner review limitation documented. |
| FS-005 | Digest-pinned Compose, private random file credentials, PostgreSQL/server health, persistent metadata and non-root server; empty migration/idempotence/constraints/live process and fresh Compose tests pass. |
| FS-006 | Contract-first OpenAPI, generated DTO/routes and drift checks, RFC 9457 conventions, examples/live schema validation and baseline/PR-base breaking detection; endpoint-removal fixture rejected. |
| FS-007 | Action/role matrix, explicit scopes/denies/delegation/revocation, hash-oracle/AI/filesystem threats; ADR 0003 explicitly owner-approved and merged. |
| FS-008 | Isolated temporary roots/DB and deterministic status examples, real 80% line gate with current coverage above it, published reports and runnable DB/process smoke; no application sync E2E is claimed. |
| FS-009 | Seed manifest/stable real mapping, dry-run default/apply, issue/PR templates, duplicate/closed/human-edit/lost-ack tests; full second remote apply reused 29 labels/9 milestones/68 issues with zero creations. |

Close issues/milestone only after this final documentation integration and its
required checks pass. M0's internal demonstration is the clean local status stack,
real DB/migration and live API smoke; no application release tag is created.

## Next scope

FS-010: operator-only bootstrap and revocable sessions. No open registration,
default credentials, plaintext server tokens or secret logging. Authentication
will be a separate tested PR requiring security review before merge. File sync,
permissions enforcement, backup/offline release and production support remain
unimplemented. No feature claims are inferred from the foundation milestone.
