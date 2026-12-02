"""Fast repository validation shared by hooks and CI.

SPDX-License-Identifier: Apache-2.0
"""

import hashlib
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
ORIGINAL = "docs/planning/FILESYNC_CODEX_HANDOFF.md"


class UniqueLoader(yaml.SafeLoader):
    """Reject duplicate YAML keys instead of silently selecting one."""


def unique_mapping(loader, node):
    result = {}
    for key_node, value_node in node.value:
        key = loader.construct_object(key_node)
        if key in result:
            raise ValueError(f"Duplicate YAML key: {key}")
        result[key] = loader.construct_object(value_node)
    return result


UniqueLoader.add_constructor(yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, unique_mapping)


def tracked_files():
    result = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT,
        capture_output=True,
        check=True,
    )
    return sorted(set(path.decode() for path in result.stdout.split(b"\0") if path))


def validate_file(name, data):
    """Return actionable structural errors without including file contents."""
    errors = []
    if b"\0" in data:
        return errors
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        return [f"{name}: text must be UTF-8"]
    if text and not text.endswith("\n"):
        errors.append(f"{name}: missing final newline")
    if text.endswith("\n\n"):
        errors.append(f"{name}: extra final blank line")
    for number, line in enumerate(text.splitlines(), 1):
        if re.match(r"^(<{7}|={7}|>{7})(?: |$)", line):
            errors.append(f"{name}:{number}: merge conflict marker")
        if line.rstrip() != line and not (
            name.endswith(".md") and line.endswith("  ") and line.rstrip(" ") == line[:-2]
        ):
            errors.append(f"{name}:{number}: trailing whitespace")
    try:
        if name.endswith(".json"):
            json.loads(text)
        elif name.endswith(".toml"):
            tomllib.loads(text)
        elif name.endswith((".yml", ".yaml")):
            list(yaml.load_all(text, Loader=UniqueLoader))
    except (ValueError, yaml.YAMLError) as error:
        errors.append(f"{name}: invalid configuration ({type(error).__name__})")
    return errors


def validate_workflow(name, data):
    errors = []
    text = data.decode()
    for action in re.findall(r"uses:\s*([^\s#]+)", text):
        if not action.startswith("./") and not re.fullmatch(r"[^@]+@[a-f0-9]{40}", action):
            errors.append(f"{name}: external action must use a full commit SHA")
    if "pull_request_target" in text:
        errors.append(f"{name}: privileged pull_request_target is forbidden")
    return errors


def main():
    files = tracked_files()
    errors = []
    for name in files:
        path = ROOT / name
        if not path.is_file():
            continue
        data = path.read_bytes()
        errors.extend(validate_file(name, data))
        if name.startswith(".github/workflows/"):
            errors.extend(validate_workflow(name, data))
    manifest = json.loads((ROOT / "docs/planning/backlog.json").read_text())
    if hashlib.sha256((ROOT / ORIGINAL).read_bytes()).hexdigest() != manifest["source_sha256"]:
        errors.append("Original specification checksum changed; preserve the original artifact")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
