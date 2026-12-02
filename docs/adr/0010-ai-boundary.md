# 0010: Disabled-by-default scoped AI boundary

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-046](https://github.com/koros/FileSync/issues/46)

## Context

Files may contain malicious instructions; models/providers and agents are untrusted and derived data can leak permissions. Ordinary synchronization must need no model.

## Proposed decision

Keep external AI execution disabled. Model service principals and granular ai.read/ai.write/ai.export in the protected core. Future access intersects caller permissions, agent capability, resource AI action and provider/egress policy at retrieval and commit. Treat file text as data; writes default to human-reviewable versioned proposals with current-policy and stale-head guards.

## Alternatives and consequences

A privileged universal assistant, generic shell/SQL/filesystem tools, implicit external transmission and access-grant tools are rejected. Local providers are an optional later adapter, not a requirement to sync or resolve conflicts.

## Deferred choices and limits

Provider credentials, parser sandboxing, egress consent/allowlists, quota limits, MCP surfaces and derived-index invalidation remain M5 design gates. This record creates no gateway, provider integration or claim of prompt-injection immunity.

## Security effects and acceptance evidence

Prove disabled mode makes no external calls; test tenant/resource leakage, revoked derived data, adversarial document instructions, caller/agent scope intersection and stale/revoked proposal approval. Audit without logging sensitive prompts or content.
