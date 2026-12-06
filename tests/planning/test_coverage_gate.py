"""Threshold/missing-report regression fixtures. SPDX-License-Identifier: Apache-2.0"""

import importlib.util
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("coverage_gate", ROOT / "scripts/coverage_gate.py")
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class CoverageGateTests(unittest.TestCase):
    def test_ninety_percent_is_required_for_each_module(self):
        passing = "SF:/repo/auth.rs\n" + "\n".join(f"DA:{n},{int(n <= 9)}" for n in range(1, 11))
        report = gate.check_lcov(passing, ["auth.rs"])
        self.assertEqual(report["auth.rs"]["line_percentage"], 90)
        with self.assertRaises(ValueError):
            gate.check_lcov(passing.replace("DA:9,1", "DA:9,0"), ["auth.rs"])

    def test_missing_ambiguous_and_empty_instrumentation_fail(self):
        for data in ["", "SF:/repo/auth.rs\n", "SF:/a/auth.rs\nDA:1,1\nSF:/b/auth.rs\nDA:1,1\n"]:
            with self.assertRaises(ValueError):
                gate.check_lcov(data, ["auth.rs"])


if __name__ == "__main__":
    unittest.main()
