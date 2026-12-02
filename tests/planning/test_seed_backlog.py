"""Tracker safety regression tests. SPDX-License-Identifier: Apache-2.0"""

import copy
import importlib.util
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("seed", ROOT / "scripts/seed_backlog.py")
seed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(seed)


class FakeGitHub:
    def __init__(self):
        self.labels = []
        self.milestones = []
        self.issues = []
        self.writes = 0
        self.fail_after_create = False
        self.fail_kind = None

    def request(self, path, method="GET", data=None):
        if path == "repos/koros/FileSync":
            return {
                "full_name": "koros/FileSync",
                "has_issues": True,
                "permissions": {"push": True},
                "html_url": "https://github.com/koros/FileSync",
            }
        endpoint = path.split("/", 3)[3]
        kind = endpoint.split("?")[0].split("/")[0]
        collection = getattr(self, kind)
        if method == "GET":
            if "/" in endpoint.split("?")[0]:
                number = int(endpoint.split("/")[1])
                return copy.deepcopy(next(x for x in collection if x["number"] == number))
            page = int(endpoint.split("page=")[-1])
            return copy.deepcopy(collection[(page - 1) * 100 : page * 100])
        self.writes += 1
        if method == "POST":
            item = copy.deepcopy(data)
            item["number"] = len(collection) + 1
            item["html_url"] = f"https://github.com/koros/FileSync/{kind}/{item['number']}"
            if kind == "issues":
                item["labels"] = [{"name": label} for label in data["labels"]]
                item["milestone"] = next(
                    m for m in self.milestones if m["number"] == data["milestone"]
                )
                item["state"] = "open"
            collection.append(item)
            if self.fail_after_create and (self.fail_kind is None or self.fail_kind == kind):
                self.fail_after_create = False
                raise seed.ApiError("Simulated lost creation acknowledgement")
            return copy.deepcopy(item)
        number = int(endpoint.split("/")[1])
        item = next(x for x in collection if x["number"] == number)
        item.update(data)
        return copy.deepcopy(item)


class TrackerTests(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "docs/planning/backlog.json").read_text())
        self.api = FakeGitHub()

    def test_complete_plan_and_acyclic_dependencies(self):
        seed.validate_manifest(self.manifest)
        self.assertEqual(len(self.manifest["issues"]), 68)
        self.assertEqual(len(self.manifest["milestones"]), 9)
        self.assertEqual(len(self.manifest["labels"]), 29)

    def test_dry_run_has_no_writes(self):
        result = seed.reconcile(self.api, self.manifest, "koros/FileSync")
        self.assertEqual(result["plan"]["issues"]["create"], 68)
        self.assertEqual(self.api.writes, 0)

    def test_apply_twice_is_idempotent_and_preserves_human_edits_and_closed_state(self):
        seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.api.issues[0]["body"] += "\nHuman note: decision approved.\n"
        self.api.issues[0]["state"] = "closed"
        writes = self.api.writes
        result = seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.assertEqual(self.api.writes, writes)
        self.assertEqual(len(self.api.issues), 68)
        self.assertEqual(self.api.issues[0]["state"], "closed")
        self.assertIn("Human note", self.api.issues[0]["body"])
        self.assertFalse(result["discrepancies"])

    def test_lost_acknowledgement_resumes_without_duplicate(self):
        self.api.fail_after_create = True
        self.api.fail_kind = "issues"
        with self.assertRaises(seed.ApiError):
            seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.assertEqual(len(self.api.labels), 29)
        self.assertEqual(len(self.api.issues), 68)

    def test_changed_human_body_is_preserved_on_first_reconciliation(self):
        seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.api.issues[0]["body"] = "Maintainer replacement body\n- [x] Reviewed"
        seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        body = self.api.issues[0]["body"]
        self.assertTrue(body.startswith("Maintainer replacement body\n- [x] Reviewed"))
        self.assertIn(seed.DEPENDENCY_START, body)

    def test_human_label_and_milestone_changes_reported_without_overwrite(self):
        seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.api.issues[0]["labels"] = []
        self.api.issues[0]["milestone"] = None
        result = seed.reconcile(self.api, self.manifest, "koros/FileSync", True)
        self.assertEqual(len(result["discrepancies"]), 2)
        self.assertEqual(self.api.issues[0]["labels"], [])
        self.assertIsNone(self.api.issues[0]["milestone"])

    def test_all_pages_and_pull_requests_ignored(self):
        self.api.issues = [{"title": f"PR {n}", "pull_request": {}, "body": ""} for n in range(101)]
        self.assertEqual(len(seed.paginate(self.api, "koros/FileSync", "issues?state=all")), 101)
        self.assertEqual(seed.inventory(self.api, "koros/FileSync")[2], {})

    def test_duplicate_or_conflicting_remote_ids_abort(self):
        self.api.issues = [
            {"title": "[FS-001] A", "body": ""},
            {"title": "[FS-001] B", "body": ""},
        ]
        with self.assertRaises(ValueError):
            seed.inventory(self.api, "koros/FileSync")
        self.api.issues = [{"title": "[FS-001] A", "body": "<!-- filesync-plan-id: FS-002 -->"}]
        with self.assertRaises(ValueError):
            seed.inventory(self.api, "koros/FileSync")

    def test_dependency_cycles_and_missing_references_abort(self):
        self.manifest["issues"][0]["depends_on"] = ["FS-001"]
        with self.assertRaises(ValueError):
            seed.validate_manifest(self.manifest)
        self.manifest["issues"][0]["depends_on"] = ["FS-999"]
        with self.assertRaises(ValueError):
            seed.validate_manifest(self.manifest)

    def test_ambiguous_dependency_block_aborts(self):
        with self.assertRaises(ValueError):
            seed.dependency_body(seed.DEPENDENCY_START, self.manifest["issues"][0], {})


if __name__ == "__main__":
    unittest.main()
