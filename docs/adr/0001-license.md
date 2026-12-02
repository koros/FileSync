# 0001: Apache-2.0 licensing

- Status: Accepted by owner, 2 December 2026
- Owner: koros
- Issue: <https://github.com/koros/FileSync/issues/1>
- Evidence: Owner explicitly selected Apache-2.0 in the implementation chat.

## Context and options

The handoff requires genuine open-source, self-hostable software. It proposes
Apache-2.0 for adoption and private deployment, or AGPL-3.0 for reciprocity.
The decision belonged to the owner and was pending at initial inspection.

## Decision

Use Apache-2.0, as explicitly approved. LICENSE contains the unmodified official
[Apache text](https://www.apache.org/licenses/LICENSE-2.0.txt). NOTICE identifies
FileSync contributors. Authored source files use SPDX identifiers where applicable.
Cargo package metadata declares Apache-2.0; application packages are not yet
published to package registries.

## Consequences and security effects

Permissive reuse and private extensions are permitted under the license terms.
Dependency licenses and required notices must be reviewed when dependencies are
introduced. The owner has not selected a mandatory DCO or CLA. Licensing grants
no access to deployed users' data and does not replace security review.
