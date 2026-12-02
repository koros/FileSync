# FileSync

An early-stage, self-hosted file synchronization project. File integrity,
explicit authorization and recoverable revisions are the design priorities.

**Status:** M0 foundation in progress. There is no usable file synchronization,
authentication, HTTP server or deployment release yet. Do not use with real data.

## Development

Install Rust through [rustup](https://rustup.rs/). The repository pins Rust
1.100.1; rustup installs the requested toolchain when Cargo is invoked.

```sh
cargo build --workspace --locked
cargo run --locked -p filesync-server -- --version
python3 -m unittest discover -s tests/planning -v
```

The skeleton only reports its version. No network listener is started.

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

[Apache License 2.0](LICENSE). See [NOTICE](NOTICE).
