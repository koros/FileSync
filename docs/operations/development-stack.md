# Local development stack

Status: M0 status/migration skeleton only. This is not a production or sync
quickstart. Prerequisites: non-root macOS/Linux user, Docker Engine with Compose
v2, and the pinned development tools. Windows Rust checks run in CI; Windows
Compose secret ACL behavior is not yet supported or claimed.

```sh
python scripts/dev_setup.py
python scripts/check dev-up
curl --fail http://127.0.0.1:8080/api/v1/health
curl --fail http://127.0.0.1:8080/api/v1/ready
```

Setup creates a private `.dev` directory (0700) with fresh random DB credentials
and configuration files (0600). It refuses to overwrite an existing directory.
Keep that configuration for the associated database volume; regenerating a
password does not rotate a persisted database role. No secret values are printed,
passed in command arguments or copied into the image/build context.

The Compose stack binds the server only to host loopback. PostgreSQL has no host
port mapping. Its metadata volume is persistent; the server is non-root,
read-only with dropped capabilities. Dev user IDs match the owner of secret files
so Compose file mounts preserve access safely. Both services have actual readiness
health checks; server stop uses SIGINT for graceful shutdown. Startup explicitly
runs embedded migrations before serving. The initial migration is only a schema
marker, not the future domain model.

```sh
docker compose --env-file .dev/compose.env -f deploy/compose/compose.yaml -p filesync-dev ps
docker compose --env-file .dev/compose.env -f deploy/compose/compose.yaml -p filesync-dev down
```

`down` preserves metadata. Never delete volumes or `.dev` as routine troubleshooting.
Disposable smoke tests own and remove only their randomly named test projects.
No other Docker containers, volumes or user files are touched by the harness.

## Configuration and transport

The binary supports `--version`, `migrate` and `serve`. DB credentials are read from
`FILESYNC_DATABASE_URL_FILE`, bounded to 8 KiB; Unix permissions must exclude group
and other access. Windows requires an operator-secured ACL. `FILESYNC_BIND` defaults
to `127.0.0.1:8080`. Non-loopback HTTP requires explicit `FILESYNC_DEV_HTTP=1`.
Compose uses that exception only inside its local development network and still
publishes on host loopback. The DB URL explicitly disables TLS only in this dev
stack. Never use that setting as production TLS guidance.

Outside explicit local development, a TLS/private-CA deployment and verified DB
transport are required before use. SQLx uses native certificate roots to support
operator CAs; the minimal image does not include a production trust-store setup.
TLS provisioning, least-privilege production DB roles, persistent blob storage,
backup/restore, egress-denied runtime and upgrade recovery are future FS-035/036
gates. Do not claim them from this development scaffold.

## Independent tests

```sh
python scripts/check test-integration
python scripts/compose_smoke.py
python scripts/check coverage
```

The integration harness generates fresh credentials in an isolated temp root,
launches a digest-pinned PostgreSQL 18.7 container with temporary storage and an
OS-assigned loopback port, runs real migrations/constraints/live HTTP tests, checks
responses against OpenAPI and cleans up its container/configuration. Coverage
runs those same real tests and enforces 80% Rust lines without source exclusions.

The Compose smoke builds a fresh project, checks both health probes, validates the
live readiness response and non-root server identity, then removes only its own
test project and volume. These are M0 process/DB smoke tests, not AT-01–16 sync,
permission, backup or offline-release evidence. The current baseline has no prior
released migration to upgrade from.
