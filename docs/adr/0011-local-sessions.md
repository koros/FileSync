# 0011: Operator bootstrap and revocable local sessions

- Status: Accepted implementation; independent human review confirmed 6 December 2026
- Owner: FileSync maintainers
- Issue: [FS-010](https://github.com/koros/FileSync/issues/10)
- Builds on: owner-approved authorization ADR 0003 and identity proposal ADR 0005

## Context

The first authenticated slice needs no default credentials, public registration,
external identity provider or mandatory egress. A successful identity check grants
no resource/tenant rights; those arrive through FS-011/012's explicit policy model.

## Decision

Use RustCrypto Argon2 0.6.0 with Argon2id v19, 64 MiB, three passes, one lane and a
32-byte output. The vetted library generates a fresh cryptographic salt. New
passwords have 15–256 Unicode scalar values and at most 1024 UTF-8 bytes; passwords
are neither truncated nor normalized. Stored PHC hashes must match the reviewed
profile before verification; malformed or excessive parameters fail closed.

Operator bootstrap is a local command reading a private bounded JSON file. It
creates one canonical ASCII username and random UUID, then commits the account and
singleton bootstrap marker together under a PostgreSQL transaction advisory lock.
A competing bootstrap rolls back. There is no HTTP bootstrap/registration endpoint.
No account recovery/reset or additional-user command is implemented in this slice.

Issue 32 random bytes as an unpadded canonical URL-safe bearer value. PostgreSQL
stores only its SHA-256 verifier, user ID, UTC issuance/expiry and revocation state.
Sessions last at most one hour. Each identity read checks current expiry,
revocation and user activation in the DB. After password verification, a user-row
lock rechecks active state and the verified password hash before session commit,
serializing issuance with account changes. Expired/revoked cleanup is bounded to
100 locked rows and skips other transactions' rows; live sessions are untouched.
Logout is idempotent for a canonical presented value and reveals no session presence.

## Resource and privacy bounds

Persistent fixed-window limits allow 30 login attempts/minute globally and five
per canonical username, including successes. Global/account rows lock in a fixed
order; old account buckets expire after ten minutes. Limits survive process restart.
Two password workers per process retain their slots until actual blocking work
ends, even if the request is cancelled. Identity routes admit 32 concurrent
requests, at most 8 KiB JSON and a ten-second deadline; issuance row locks time out
at five seconds. This deliberately conservative prototype budget can deny legitimate
traffic under attack; scaling needs measured, reviewed policy changes.

Secrets use field-free errors, explicit DTO projections and no Debug on credential
or token responses. Compile-fail doctests enforce that boundary. Error bodies never
include parser input. Responses are no-store/no-cache; bearer values are accepted
only in one Authorization header, never as cookies/query credentials. Test artifacts
contain outcomes and public status responses, not passwords or issued tokens.
Owned password work buffers are zeroized; complete removal of every network/runtime
copy from memory is not claimed. SQL statement logging stays disabled.

## Alternatives and consequences

Unrevocable self-contained tokens, public registration, default accounts and
plaintext verifier storage are rejected. No cookies/browser session flow, MFA,
refresh, password reset or tenant/content authorization is implied by this change.
The server and its operator remain trusted. External deployment needs TLS/private-CA
provisioning; the documented stack is explicitly local development only.

## Evidence required before completion

Real DB tests cover bootstrap races/rollback, salted hashing, wrong/unknown user
responses, session verifier storage, logout/revocation, expiry, activation changes,
issuance/account-update ordering, restart-persistent rate limits and fail-closed DB
errors. CLI/HTTP tests cover private files, body limits, redaction and absent
registration. Critical runtime modules require at least 90% line coverage each;
unit tests are in separate files and cannot inflate those module percentages.
Independent human security/migration review remains required before merge.

## Sources

- [RustCrypto Argon2 API](https://docs.rs/argon2/0.6.0/argon2/)
- [Argon2 specification](https://www.rfc-editor.org/rfc/rfc9106.html)
- [OWASP password storage guidance](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
- [NIST password guidance](https://pages.nist.gov/800-63-4/sp800-63b.html)

The selected memory/work limits are an implementation baseline for this prototype,
not a claim of conformance to every requirement in the reference standards.

## Acceptance record

On 6 December 2026 the owner explicitly confirmed in the implementation chat:
“Yes, I independently reviewed all three” when asked about security/migration
review of PRs #80, #81 and #82. The acceptance audit is recorded in issues
FS-010, FS-011 and FS-013 with executed evidence and seven passing CI jobs on their exact
PR heads and combined main `d9cb363`. This is explicit human confirmation,
not an inferred review from a merge or a fabricated GitHub review. Earlier
pending-review statements above describe the state before that confirmation.
