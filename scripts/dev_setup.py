"""Create private local development credentials without defaults or overwrites.

SPDX-License-Identifier: Apache-2.0
"""

import argparse
import os
import secrets
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def create_config(directory, port):
    """Create new private configuration; never reuse or replace existing files."""
    if not 0 <= port <= 65535:
        raise ValueError("Port must be between 0 and 65535")
    if os.name != "posix" or os.getuid() == 0:
        raise ValueError(
            "Compose setup currently requires a non-root macOS/Linux user; Windows builds are tested separately"
        )
    directory.mkdir(mode=0o700, exist_ok=False)
    password = secrets.token_hex(32)
    values = {
        "postgres-password": password + "\n",
        "database-url": f"postgresql://filesync_dev:{password}@postgres:5432/filesync_dev?sslmode=disable\n",
        "compose.env": f"FILESYNC_UID={os.getuid()}\nFILESYNC_GID={os.getgid()}\nFILESYNC_PORT={port}\n",
    }
    for name, contents in values.items():
        descriptor = os.open(directory / name, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        with os.fdopen(descriptor, "w") as stream:
            stream.write(contents)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8080)
    args = parser.parse_args()
    create_config(ROOT / ".dev", args.port)
    print(
        "Created private .dev configuration; no secret values printed. Reuse it with the existing database volume."
    )


if __name__ == "__main__":
    main()
