"""Compare API against the release baseline and immutable PR/push base.

SPDX-License-Identifier: Apache-2.0
"""

import argparse
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]


def compare(old, new, check=True):
    return subprocess.run(
        ["oasdiff", "breaking", str(old), str(new), "--fail-on", "ERR"],
        cwd=ROOT,
        check=check,
        capture_output=not check,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    contract = ROOT / "api/openapi.yaml"
    baseline = ROOT / "api/baselines/v1.yaml"
    compare(baseline, contract)
    event_path = os.environ.get("GITHUB_EVENT_PATH")
    if event_path:
        event = json.loads(Path(event_path).read_text())
        base = event.get("pull_request", {}).get("base", {}).get("sha") or event.get("before")
        if base and base != "0" * 40:
            if not re.fullmatch(r"[a-f0-9]{40}", base):
                raise ValueError("Invalid base commit")
            subprocess.run(["git", "cat-file", "-e", base], cwd=ROOT, check=True)
            files = subprocess.run(
                ["git", "ls-tree", "--name-only", base, "api/openapi.yaml"],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=True,
            )
            if files.stdout.strip():
                old = subprocess.run(
                    ["git", "show", base + ":api/openapi.yaml"],
                    cwd=ROOT,
                    capture_output=True,
                    check=True,
                ).stdout
                with tempfile.TemporaryDirectory(prefix="filesync-api-base-") as directory:
                    path = Path(directory) / "base.yaml"
                    path.write_bytes(old)
                    compare(path, contract)
            else:
                print(
                    "First contract introduction: base commit has no API; release baseline check still enforced."
                )
    if args.self_test:
        changed = yaml.safe_load(contract.read_text())
        del changed["paths"]["/api/v1/health"]
        with tempfile.TemporaryDirectory(prefix="filesync-api-negative-") as directory:
            path = Path(directory) / "breaking.yaml"
            path.write_text(yaml.safe_dump(changed))
            if compare(contract, path, check=False).returncode == 0:
                raise ValueError("Breaking endpoint removal was not detected")
        print("PASS: breaking endpoint-removal fixture rejected.")


if __name__ == "__main__":
    main()
