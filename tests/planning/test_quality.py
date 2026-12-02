"""Failing-fixture coverage for contributor gates. SPDX-License-Identifier: Apache-2.0"""

import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("quality", ROOT / "scripts/quality.py")
quality = importlib.util.module_from_spec(spec)
spec.loader.exec_module(quality)


class QualityTests(unittest.TestCase):
    def test_whitespace_eof_and_merge_markers(self):
        self.assertTrue(quality.validate_file("file.rs", b"line \n"))
        self.assertTrue(quality.validate_file("file.rs", b"line"))
        self.assertTrue(quality.validate_file("file.rs", b"line\n\n"))
        self.assertTrue(quality.validate_file("file.rs", b"<<<<<<< branch\n"))
        self.assertFalse(quality.validate_file("doc.md", b"Markdown break  \n"))

    def test_malformed_configs_and_duplicate_keys(self):
        for name, data in [
            ("a.json", b"{\n"),
            ("a.toml", b"x = [\n"),
            ("a.yml", b"x: [\n"),
            ("a.yml", b"x: 1\nx: 2\n"),
        ]:
            with self.subTest(name=name, data=data):
                self.assertTrue(quality.validate_file(name, data))

    def test_workflow_sha_and_privilege_guards(self):
        self.assertTrue(quality.validate_workflow("ci.yml", b"uses: actions/checkout@main\n"))
        self.assertTrue(quality.validate_workflow("ci.yml", b"on: pull_request_target\n"))
        self.assertFalse(
            quality.validate_workflow("ci.yml", b"uses: actions/checkout@" + b"a" * 40 + b"\n")
        )

    def test_lint_format_markdown_and_secret_tools_reject_fixtures(self):
        with tempfile.TemporaryDirectory(prefix="filesync-gate-") as directory:
            base = Path(directory)
            cases = [
                ("lint.py", "import os\n", [sys.executable, "-m", "ruff", "check"]),
                ("format.rs", 'fn main(){println!("hello");}\n', ["rustfmt", "--check"]),
                (
                    "doc.md",
                    "# Title\n\n### Skipped level\n",
                    [sys.executable, "-m", "pymarkdown", "scan"],
                ),
                (
                    "credentials.cfg",
                    'token = "' + "ghp_" + "0123456789abcdef" * 2 + 'abcd"\n',
                    [
                        sys.executable,
                        "-m",
                        "detect_secrets.pre_commit_hook",
                        "--no-verify",
                        "--disable-plugin",
                        "HexHighEntropyString",
                    ],
                ),
            ]
            for name, text, command in cases:
                with self.subTest(tool=name):
                    path = base / name
                    path.write_text(text)
                    result = subprocess.run([*command, str(path)], capture_output=True, check=False)
                    self.assertNotEqual(result.returncode, 0, name)


if __name__ == "__main__":
    unittest.main()
