"""Run smoke/coverage with a disposable PostgreSQL instance and private temp roots.

SPDX-License-Identifier: Apache-2.0
"""

import argparse
import json
import os
import secrets
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
IMAGE = (
    "postgres:18.7-bookworm@sha256:e742a2668255221388004f3a42b6150a2103f5054ab3a4a93ae9e4f01e551c35"
)


def docker(*arguments, env=None, check=True):
    result = subprocess.run(
        ["docker", *arguments], capture_output=True, text=True, env=env, check=False, timeout=120
    )
    if check and result.returncode:
        raise RuntimeError(
            "Disposable PostgreSQL operation failed; inspect Docker locally (output redacted)"
        )
    return result.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--coverage", action="store_true")
    args = parser.parse_args()
    name = "filesync-test-" + uuid.uuid4().hex[:16]
    password = secrets.token_hex(32)
    with tempfile.TemporaryDirectory(prefix="filesync-test-") as directory:
        base = Path(directory)
        try:
            docker(
                "run",
                "--rm",
                "-d",
                "--name",
                name,
                "--memory",
                "256m",
                "--cpus",
                "2",
                "--tmpfs",
                "/var/lib/postgresql:rw,size=256m",
                "-e",
                "POSTGRES_PASSWORD",
                "-e",
                "POSTGRES_USER=filesync_test",
                "-e",
                "POSTGRES_DB=filesync_test",
                "-p",
                "127.0.0.1::5432",
                "--health-cmd",
                "pg_isready -U filesync_test -d filesync_test",
                "--health-interval",
                "1s",
                "--health-timeout",
                "2s",
                "--health-retries",
                "60",
                IMAGE,
                "-c",
                "shared_buffers=16MB",
                "-c",
                "max_connections=20",
                env={**os.environ, "POSTGRES_PASSWORD": password},
            )
            deadline = time.monotonic() + 60
            while True:
                state = json.loads(docker("inspect", "--format", "{{json .State}}", name))
                if state.get("Health", {}).get("Status") == "healthy":
                    break
                if state["Status"] in ["exited", "dead"] or time.monotonic() >= deadline:
                    raise RuntimeError("Disposable PostgreSQL did not become healthy")
                time.sleep(0.5)
            port = int(docker("port", name, "5432/tcp").rsplit(":", 1)[1])
            secret_file = base / "database-url"
            secret_file.write_text(
                f"postgresql://filesync_test:{password}@127.0.0.1:{port}/filesync_test?sslmode=disable\n"
            )
            secret_file.chmod(0o600)
            reports = ROOT / "target/test-reports"
            reports.mkdir(parents=True, exist_ok=True)
            report = reports / "status-contract.json"
            report.unlink(missing_ok=True)
            policy_report = reports / "resource-permissions.json"
            policy_report.unlink(missing_ok=True)
            env = {
                **os.environ,
                "FILESYNC_TEST_DATABASE_URL_FILE": str(secret_file),
                "FILESYNC_TEST_CONTRACT_REPORT": str(report),
                "FILESYNC_TEST_POLICY_REPORT": str(policy_report),
                "FILESYNC_TEST_AUTH_REPORT": str(reports / "authentication.json"),
            }
            if args.coverage:
                (ROOT / "target/coverage").mkdir(parents=True, exist_ok=True)
                command = [
                    "cargo",
                    "llvm-cov",
                    "--workspace",
                    "--all-targets",
                    "--locked",
                    "--fail-under-lines",
                    "80",
                    "--lcov",
                    "--output-path",
                    "target/coverage/lcov.info",
                ]
            else:
                command = [
                    "cargo",
                    "test",
                    "--workspace",
                    "--all-targets",
                    "--all-features",
                    "--locked",
                ]
            subprocess.run([*command, "--", "--include-ignored"], cwd=ROOT, env=env, check=True)
            if args.coverage:
                subprocess.run(
                    [sys.executable, "scripts/coverage_gate.py", "target/coverage/lcov.info"],
                    cwd=ROOT,
                    check=True,
                )
            subprocess.run(
                [sys.executable, "scripts/api_check.py", str(report), str(policy_report)],
                cwd=ROOT,
                check=True,
            )
            print(
                "PASS: isolated PostgreSQL 18.7, empty migration/idempotence/constraints, live status contract; temporary container and credentials cleaned."
            )
        finally:
            docker("rm", "-f", name, check=False)


if __name__ == "__main__":
    main()
