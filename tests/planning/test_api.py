"""Contract/generation safety fixtures. SPDX-License-Identifier: Apache-2.0"""

import copy
import importlib.util
import unittest
from pathlib import Path

import yaml
from jsonschema import ValidationError

ROOT = Path(__file__).resolve().parents[2]


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


generator = load("generate_api")
checker = load("api_check")


class ApiTests(unittest.TestCase):
    def setUp(self):
        self.contract = yaml.safe_load((ROOT / "api/openapi.yaml").read_text())

    def test_checked_in_dtos_match_contract(self):
        self.assertEqual(generator.generate(self.contract), generator.OUTPUT.read_text())

    def test_unsupported_generator_extensions_fail_closed(self):
        changed = copy.deepcopy(self.contract)
        changed["paths"]["/api/v1/health"]["patch"] = changed["paths"]["/api/v1/health"]["get"]
        with self.assertRaises(ValueError):
            generator.generate(changed)
        changed = copy.deepcopy(self.contract)
        changed["components"]["schemas"]["Health"]["additionalProperties"] = True
        with self.assertRaises(ValueError):
            generator.generate(changed)

    def test_actual_response_schema_rejects_extra_fields_and_wrong_status(self):
        result = {
            "path": "/api/v1/health",
            "method": "get",
            "status": 200,
            "content_type": "application/json",
            "body": {"status": "ok"},
        }
        checker.validate_report(self.contract, [result])
        result["body"]["private_metadata"] = "synthetic"
        with self.assertRaises(ValidationError):
            checker.validate_report(self.contract, [result])
        result["body"] = {"status": "wrong"}
        with self.assertRaises(ValidationError):
            checker.validate_report(self.contract, [result])


if __name__ == "__main__":
    unittest.main()
