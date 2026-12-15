"""Test storage on disposable Linux filesystems, including real ENOSPC.

Only synthetic fixtures enter container-owned tmpfs roots. No repository or
operator storage root is writable from the container.
SPDX-License-Identifier: Apache-2.0
"""

import shutil
import subprocess
import tempfile
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
IMAGE = (
    "rust:1.100.1-slim-bookworm@sha256:"
    "e7e97f5b70b6b2ddad4aa07a235d2cf56863618ea254483aebf9e93fbac6f3bc"
)


def main():
    container = "filesync-storage-test-" + uuid.uuid4().hex[:16]
    with tempfile.TemporaryDirectory(prefix="filesync-storage-linux-") as directory:
        snapshot = Path(directory)
        for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]:
            shutil.copy2(ROOT / name, snapshot / name)
        for name in ["crates", "apps", "migrations"]:
            shutil.copytree(ROOT / name, snapshot / name, symlinks=True)
        try:
            subprocess.run(
                [
                    "docker",
                    "run",
                    "--rm",
                    "--name",
                    container,
                    "--memory",
                    "3g",
                    "--cpus",
                    "2",
                    "--mount",
                    f"type=bind,src={snapshot},dst=/work,readonly",
                    "--tmpfs",
                    "/scratch:rw,exec,size=1536m",
                    "--tmpfs",
                    "/full:rw,size=64k,mode=0700",
                    "-e",
                    "CARGO_HOME=/scratch/cargo",
                    "-e",
                    "CARGO_TARGET_DIR=/scratch/target",
                    "-e",
                    "FILESYNC_TEST_DISK_FULL_ROOT=/full",
                    "-w",
                    "/work",
                    IMAGE,
                    "cargo",
                    "test",
                    "-p",
                    "filesync-storage",
                    "--locked",
                ],
                check=True,
                timeout=600,
            )
        finally:
            subprocess.run(
                ["docker", "rm", "--force", container],
                check=False,
                capture_output=True,
                timeout=30,
            )
    print("PASS: Linux storage faults, real tmpfs ENOSPC and process crashes; snapshot removed.")


if __name__ == "__main__":
    main()
