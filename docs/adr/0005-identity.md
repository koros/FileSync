# 0005: Operator-controlled local identity

- Status: Proposed baseline from the approved handoff; implementation choices pending
- Owner: FileSync maintainers; independent security review required before implementation merge
- Issue: [FS-010](https://github.com/koros/FileSync/issues/10)

## Context

Local operation must work without a vendor account, Internet access, open registration or default credentials.

## Proposed decision

Use operator-created local accounts, vetted Argon2id password hashing and revocable opaque sessions/tokens. Store server token verifiers rather than reusable plaintext credentials. Make first-operator bootstrap one-time and disable it atomically after success. Model users, devices and scoped service principals without coupling to a future external IdP.

## Alternatives and consequences

Open registration or long-lived unrevocable JWTs simplify demos but conflict with controlled bootstrap/revocation. External OIDC remains optional later.

## Deferred choices and limits

Choose vetted library/version, measured password cost, input/rate bounds, recovery flow, bootstrap concurrency and secret-store adapters in FS-010. Browser CSRF/cookie policy and CLI OS vault integration need their consuming-client tests. No credentials or identity implementation exists yet.

## Security effects and acceptance evidence

Positive/negative login, bootstrap race, logout/revocation, rate limits, token redaction and no default-account tests are required. Password reset must not bypass account control.

## Implementation follow-up

The FS-010 implementation proposal and exact parameters are recorded in
[ADR 0011](0011-local-sessions.md). That code remains subject to independent
security/migration review; this initial baseline is not a release guarantee.
