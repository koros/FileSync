"""Build/test a fresh Compose project with private secrets and owned cleanup.

SPDX-License-Identifier: Apache-2.0
"""

import json
import os
import subprocess
import tempfile
import time
import urllib.request
import uuid
from pathlib import Path

from dev_setup import create_config

ROOT = Path(__file__).resolve().parents[1]


def main():
    project = "filesync-smoke-" + uuid.uuid4().hex[:12]
    with tempfile.TemporaryDirectory(prefix="filesync-compose-") as directory:
        secrets = Path(directory) / "secrets"
        create_config(secrets, 0)
        env = {**os.environ, "FILESYNC_SECRET_DIR": str(secrets), "FILESYNC_IMAGE_TAG": project}
        command = [
            "docker",
            "compose",
            "--env-file",
            str(secrets / "compose.env"),
            "-f",
            str(ROOT / "deploy/compose/compose.yaml"),
            "-p",
            project,
        ]
        try:
            subprocess.run([*command, "up", "--build", "-d"], cwd=ROOT, env=env, check=True)
            deadline = time.monotonic() + 90
            while True:
                container = subprocess.run(
                    [*command, "ps", "-q", "server"],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout.strip()
                state = subprocess.run(
                    ["docker", "inspect", "--format", "{{json .State}}", container],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                data = json.loads(state.stdout)
                if data.get("Health", {}).get("Status") == "healthy":
                    break
                if data["Status"] in ["exited", "dead"] or time.monotonic() >= deadline:
                    raise RuntimeError(
                        "Compose status server did not become healthy; inspect locally without printing secrets"
                    )
                time.sleep(1)
            port = subprocess.run(
                [*command, "port", "server", "8080"],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                check=True,
            ).stdout.strip()
            with urllib.request.urlopen("http://" + port + "/api/v1/ready", timeout=5) as response:
                if json.load(response) != {"status": "ready"}:
                    raise ValueError("Unexpected readiness response")
            identity = subprocess.run(
                [*command, "exec", "-T", "server", "id", "-u"],
                cwd=ROOT,
                env=env,
                capture_output=True,
                text=True,
                check=True,
            ).stdout.strip()
            if identity == "0":
                raise ValueError("Server runs as root")
            print(
                "PASS: fresh Compose build/migration, PostgreSQL/server health, live readiness and non-root server."
            )
        finally:
            # Only this invocation's randomly named project/volume is removed.
            subprocess.run(
                [*command, "down", "--volumes", "--remove-orphans"], cwd=ROOT, env=env, check=True
            )


if __name__ == "__main__":
    main()
