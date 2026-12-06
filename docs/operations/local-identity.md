# Local operator identity prototype

FS-010 adds operator bootstrap and revocable bearer sessions. Use synthetic local
development identities while the security/migration implementation is under review.
There is no public registration, account reset, multi-user operator command,
browser cookie flow, resource/tenant authorization or file synchronization yet.

## Bootstrap the local Compose stack

Follow [development stack setup](development-stack.md). Startup applies embedded
migrations. Create a private JSON credentials file using an interactive password
prompt; the password must never appear in command arguments or shell history.
This example refuses to overwrite an existing credentials file.

```sh
python3 - <<'PY'
import getpass, json, os
from pathlib import Path
path = Path('.dev/operator.json')
username = input('Local username: ')
password = getpass.getpass('Unique operator password (15–256 characters): ')
with os.fdopen(os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), 'w') as f:
    json.dump({'username': username, 'password': password}, f)
PY
docker compose --env-file .dev/compose.env -f deploy/compose/compose.yaml -p filesync-dev run --rm --no-deps --entrypoint filesync-server -v "$PWD/.dev/operator.json:/run/secrets/operator:ro" server bootstrap --credentials-file /run/secrets/operator
```

A successful command prints only `Operator bootstrap completed`. Repeat bootstrap
fails without changing accounts. The account and marker commit atomically; no
unacknowledged second account survives a race. Keep the file private and manage its
retention deliberately; the command does not delete operator files for you.
Use a trusted private parent directory. Unix rejects final-entry symlinks, non-regular files and group/other-readable secret files,
and reads at most 8 KiB from the validated descriptor. Windows builds are tested,
but operators must supply secure file ACLs; native credential-vault support is later.

## Identity API

- `POST /api/v1/sessions` accepts only username/password JSON and returns one
  opaque token plus `expires_in_seconds: 3600`. The contract's empty-password
  example is intentionally invalid and cannot authenticate a provisioned account.
- `GET /api/v1/me` requires one `Authorization: Bearer …` header and returns only
  the current local user ID/username. It checks the authoritative DB every time.
- `DELETE /api/v1/sessions/current` revokes the presented canonical credential.
  Repeating it returns 204 without disclosing whether a verifier existed. Later
  identity reads fail. Invalid/missing header syntax returns generic 401.

Do not put credentials/tokens in URLs, command arguments, logs or artifacts.
Clients must keep the returned token in a protected store; the CLI credential-vault
adapter is FS-018. The current API sets no cookies and all identity responses are
no-store/no-cache. Unknown users and wrong passwords have the same public failure
shape and perform the same configured password verification work.

The API is intended for loopback development here. Use TLS outside explicit local
development, including verified operator CA trust, before transmitting passwords
across a network. The current Compose stack does not provide a production TLS or
recovery configuration.

## Limits and tests

Canonical usernames start with an ASCII letter, then contain ASCII letters,
digits, underscore or hyphen, at most 64 characters; case is folded to lowercase.
Password input remains exact. New passwords require 15–256 Unicode scalar values
and no more than 1024 UTF-8 bytes. There are no predictable account defaults.

Login has persistent fixed-window limits of 30 attempts/minute overall and five
per username. Both valid and invalid attempts consume budget. Restarting the
service cannot reset those DB budgets; a 429 has Retry-After 60. Password work is
limited to two blocking workers, with cancellation retaining the slot until work
actually ends. Identity request bodies/concurrency/deadlines are bounded too.

```sh
python scripts/check all
python scripts/check test-integration
python scripts/check coverage
```

The isolated PostgreSQL tests generate fresh private test credentials and validate
bootstrap, revocation/expiry, account-change races, persistent limits and generic
failures. Public status contract reports and outcome-only authentication reports
are CI artifacts; sensitive request/response bodies are never recorded there.
