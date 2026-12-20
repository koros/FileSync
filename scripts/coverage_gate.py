"""Enforce per-module security coverage from real LCOV data. SPDX-License-Identifier: Apache-2.0"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRITICAL = [
    "crates/storage/src/retrieval.rs",
    "crates/storage/src/inspection.rs",
    "crates/storage/src/lib.rs",
    "apps/server/src/resource_access.rs",
    "apps/server/src/resource_http.rs",
    "crates/policy/src/lib.rs",
    "crates/protocol/src/lib.rs",
    "crates/identity/src/lib.rs",
    "apps/server/src/auth.rs",
    "apps/server/src/auth_http.rs",
    "apps/server/src/secrets.rs",
]


def check_lcov(text, critical=CRITICAL):
    sources = {}
    current = None
    for line in text.splitlines():
        if line.startswith("SF:"):
            current = line[3:].replace("\\", "/")
            sources.setdefault(current, {})
        elif line.startswith("DA:") and current is not None:
            number, hits, *_ = line[3:].split(",")
            entries = sources[current]
            entries[int(number)] = max(entries.get(int(number), 0), int(hits))
    report = {}
    for relative in critical:
        records = [
            values
            for name, values in sources.items()
            if name == relative or name.endswith("/" + relative)
        ]
        if len(records) != 1 or not records[0]:
            raise ValueError("Missing or ambiguous critical-module instrumentation: " + relative)
        values = records[0]
        hit = sum(value > 0 for value in values.values())
        percentage = 100 * hit / len(values)
        report[relative] = {"covered": hit, "lines": len(values), "line_percentage": percentage}
        if percentage < 90:
            raise ValueError(f"Critical coverage below 90%: {relative} ({percentage:.2f}%)")
    return report


def main():
    report = check_lcov(Path(sys.argv[1]).read_text())
    destination = ROOT / "target/test-reports/critical-coverage.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
