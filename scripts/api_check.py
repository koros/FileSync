"""Validate the OpenAPI source, examples and generated DTO drift.

SPDX-License-Identifier: Apache-2.0
"""

import json
import subprocess
import sys
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator, FormatChecker
from openapi_spec_validator import validate

ROOT = Path(__file__).resolve().parents[1]


def schema_for(contract, response):
    schema = response["schema"]
    if "$ref" in schema:
        return contract["components"]["schemas"][schema["$ref"].split("/")[-1]]
    return schema


def validate_report(contract, reports):
    for result in reports:
        if result["status"] in [404, 405]:
            schema = contract["components"]["schemas"]["Problem"]
        else:
            operation = contract["paths"][result["path"]][result["method"]]
            content = operation["responses"][str(result["status"])]["content"]
            schema = schema_for(contract, content[result["content_type"]])
        Draft202012Validator(schema, format_checker=FormatChecker()).validate(result["body"])
        if result["status"] >= 400:
            if result["content_type"] != "application/problem+json":
                raise ValueError("Problem response has wrong content type")
            if result["body"]["status"] != result["status"]:
                raise ValueError("Problem status differs from HTTP status")


def resource_declarations(contract):
    expected = {}
    protected = (
        "resources",
        "uploads",
        "revisions",
        "chunks",
        "workspaces",
        "grants",
        "sync",
        "conflicts",
        "audit",
    )
    for path, methods in contract["paths"].items():
        for method, operation in methods.items():
            domain = path.removeprefix("/api/v1/").split("/")[0]
            flag = operation.get("x-resource-authorization")
            if domain in protected and flag is not True:
                raise ValueError("Resource routes require an actual common-guard declaration")
            if flag:
                if not operation["x-permissions"] or operation.get("security") != [
                    {"bearerSession": []}
                ]:
                    raise ValueError(
                        "Resource routes require explicit actions and bearer authentication"
                    )
                expected[(method, path)] = operation["x-permissions"]
    return expected


def validate_permission_matrix(contract, report):
    actual = {(r["method"], r["path"]): r["permissions"] for r in report["routes"]}
    if len(actual) != len(report["routes"]) or actual != resource_declarations(contract):
        raise ValueError("Actual guarded route registry differs from OpenAPI")
    if not report["cases"] or any(
        value not in [200, 401, 404, 503] for value in report["cases"].values()
    ):
        raise ValueError("Missing or invalid executed permission cases")


def main():
    contract = yaml.safe_load((ROOT / "api/openapi.yaml").read_text())
    validate(contract)
    resource_declarations(contract)
    for methods in contract["paths"].values():
        for operation in methods.values():
            if "x-permissions" not in operation or "x-rate-limit" not in operation:
                raise ValueError("Every operation requires explicit permissions and rate policy")
            for content in operation.get("requestBody", {}).get("content", {}).values():
                Draft202012Validator(
                    schema_for(contract, content), format_checker=FormatChecker()
                ).validate(content["example"])
            for response in operation["responses"].values():
                for content in response.get("content", {}).values():
                    Draft202012Validator(
                        schema_for(contract, content), format_checker=FormatChecker()
                    ).validate(content["example"])
    subprocess.run([sys.executable, "scripts/generate_api.py", "--check"], cwd=ROOT, check=True)
    if len(sys.argv) > 1:
        validate_report(contract, json.loads(Path(sys.argv[1]).read_text()))
    if len(sys.argv) > 2:
        validate_permission_matrix(contract, json.loads(Path(sys.argv[2]).read_text()))
    print("OpenAPI, response examples and generated DTOs validated.")


if __name__ == "__main__":
    main()
