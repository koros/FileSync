# Development and quality gates

## Install tools

Use Python 3.11+ and rustup. The Rust toolchain is pinned by rust-toolchain.toml.
Create a repository-local virtual environment; no global package installation is
required. On Windows replace `.venv/bin/activate` with `.venv/Scripts/activate`.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install --require-hashes -r requirements/dev.txt
python -m pre_commit install --hook-type pre-commit --hook-type pre-push
python scripts/check fast
python scripts/check all
```

Keep the virtual environment activated when committing/pushing. Hook definitions
are repository-local and versioned; their engines and transitive dependencies
are pinned with hashes in requirements/dev.txt. CI invokes the same commands
without requiring installed Git hooks, then checks hook equivalence.

To deliberately update tooling, edit requirements/dev.in, compile a new hashed
lockfile using `uv pip compile requirements/dev.in --generate-hashes -o
requirements/dev.txt`, review the diff, and run the checks. Never auto-update tools
inside the check commands.

## Applicable commands

- `python scripts/check fast`: whitespace/EOF/merge markers, UTF-8, JSON/YAML/TOML
  parsing, YAML duplicate keys, workflow action pinning and privilege guards,
  Ruff lint/format, Markdown lint, offline secret detection and rustfmt.
- `python scripts/check all`: fast checks, locked workspace build, Clippy with
  warnings denied, unit/process tests, rustdoc and contributor-tool safety tests.
- `python scripts/check coverage`: cargo-llvm-cov with an 80% Rust line gate and
  local LCOV output; install the pinned tool first (below).
- `cargo deny --locked check`: advisory, source and license policy.
- `python scripts/storage_linux.py`: Docker-isolated Linux chunk storage tests,
  real ENOSPC in a dedicated 64-KiB tmpfs, injected I/O faults and process crashes.
- `actionlint -shellcheck=`: workflow lint (shellcheck integration is not yet
  configured; workflow command tests remain authoritative).

`python scripts/check test-integration` runs the real temporary PostgreSQL and
live status-process smoke. `python scripts/check dev-up` builds the local stack
after explicit credential setup. Coverage also uses the real integration harness.
See [stack instructions](../operations/development-stack.md). Sync E2E and
benchmarks will be added with real behavior rather than placeholder passing checks.

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version 0.9.2 --locked --root .tools
cargo install cargo-deny --version 0.22.2 --locked --root .tools
export PATH="$PWD/.tools/bin:$PATH"
python scripts/check coverage
cargo deny --locked check
```

## Scope and limitations

The original handoff is immutable evidence and excluded only from Markdown lint;
its SHA-256 is checked on every fast run. Markdown line-length lint is disabled
because tables and links have no useful fixed width. All other Markdown rules
remain active. Two trailing Markdown spaces are intentional hard line breaks.

Secret scanning uses detect-secrets with provider/key/private-key/keyword and
Base64 entropy detectors. Network verification is disabled so candidates never
leave the machine. Hex entropy detection is disabled because content hashes,
lockfile checksums and pinned SHAs are fundamental tracked data. This is a
heuristic screen, not proof that a commit has no secret. Synthetic failing-token
fixtures are generated only in temporary directories; no baseline suppressions
are maintained.

Ruff and structural validators have failing fixtures. The test suite verifies
secret detection, Markdown heading errors and Rust formatting errors are rejected.
Only reviewed generated code may receive a future coverage exclusion. Security runtime modules (identity primitives, session service, identity transport
and private-file input) require 90% line coverage each through coverage_gate.py.
Test-only modules live in separate files and cannot inflate these percentages.
Private chunk ingestion and offline storage inspection also require 90% line coverage. Other critical domain modules will get the same gate as they arrive;
changed-line tooling and branch coverage are not claimed implemented yet.
