# FileSync

An early-stage, self-hosted file synchronization project. File integrity,
explicit authorization and recoverable revisions are the design priorities.

**Status:** M0 foundation is complete. The owner merged M1 local identity/sessions
in PR #80; separate implementation review evidence is not recorded in GitHub.
M1 chunk/manifest primitives are implemented for review.
File synchronization and supported deployment releases are not available; use
synthetic development data.

## Development

Install Rust through [rustup](https://rustup.rs/). The repository pins Rust
1.100.1; rustup installs the requested toolchain when Cargo is invoked.
Install the pinned Python tools and hooks from the
[development guide](docs/engineering/development.md) before running contributor tests.

```sh
cargo build --workspace --locked
cargo run --locked -p filesync-server -- --version
python3 -m unittest discover -s tests/planning -v
```

The binary also has an explicit development status server and migration runner.
See [local stack setup](docs/operations/development-stack.md) and
[API governance](docs/api/governance.md). See [local operator bootstrap and identity](docs/operations/local-identity.md).
File and tenant/resource permission endpoints are not implemented.

## Roadmap and design

- [Milestones](https://github.com/koros/FileSync/milestones)
- [Initial product specification](docs/planning/FILESYNC_CODEX_HANDOFF.md)
- [Backlog manifest](docs/planning/backlog.json)
- [Architecture](docs/architecture/README.md)
- [Decisions](docs/adr/README.md)
- [Development checks](docs/engineering/development.md) and [CI policy](docs/engineering/ci.md)
- [Contributing](CONTRIBUTING.md) and [security reporting](SECURITY.md)

Planned architecture: Rust modular monolith, PostgreSQL metadata, private
immutable blob storage, a CLI with SQLite local state, and a later web client.
Normal self-hosted operation must require no vendor account, telemetry or
outbound Internet access. These are requirements, not implemented guarantees.

## License

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE) and
[third-party notices](THIRD_PARTY_NOTICES.md).
