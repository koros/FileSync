"""Generate M0 Rust DTOs from OpenAPI. SPDX-License-Identifier: Apache-2.0"""

import argparse
import re
import subprocess
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "apps/server/src/generated.rs"


def generate(contract):
    lines = [
        "//! Generated from api/openapi.yaml; do not edit by hand.",
        "// SPDX-License-Identifier: Apache-2.0",
        "",
        "use serde::{Deserialize, Serialize};",
        "",
    ]
    for path, methods in contract["paths"].items():
        for method, operation in methods.items():
            if method not in {"get", "post", "delete"}:
                raise ValueError("Review generator extensions before adding HTTP methods")
            ident = operation["operationId"]
            if not re.fullmatch(r"[a-z_]+", ident) or not re.fullmatch(
                r"/api/v1/(?:[a-z_]+|\{[a-z_]+\})(?:/(?:[a-z_]+|\{[a-z_]+\}))*", path
            ):
                raise ValueError("Invalid operation identifier/path")
            lines.extend(
                [f"/// Route for {ident}.", f'pub const {ident.upper()}_PATH: &str = "{path}";', ""]
            )
            names = re.findall(r"\{([a-z_]+)\}", path)
            parameters = operation.get("parameters", [])
            if names:
                if len(names) != 1 or len(parameters) != 1:
                    raise ValueError("Only a single reviewed UUID path parameter is supported")
                parameter = parameters[0]
                schema = parameter.get("schema", {})
                if (
                    parameter.get("name") != names[0]
                    or parameter.get("in") != "path"
                    or parameter.get("required") is not True
                    or schema.get("type") != "string"
                    or schema.get("format") != "uuid"
                    or schema.get("maxLength") != 36
                ):
                    raise ValueError("Path parameter must be a bounded required UUID")
            elif parameters:
                raise ValueError("Undeclared path parameters")
            permissions = operation["x-permissions"]
            if not isinstance(permissions, list) or any(
                not isinstance(p, str) or not re.fullmatch(r"[a-z_]+(?:[.-][a-z_]+)*", p)
                for p in permissions
            ):
                raise ValueError("Invalid permission declaration")
            values = ", ".join(f'"{p}"' for p in permissions)
            lines.extend(
                [
                    f"/// Required actions for {ident}.",
                    f"pub const {ident.upper()}_PERMISSIONS: &[&str] = &[{values}];",
                    "",
                ]
            )

    for name, schema in contract["components"]["schemas"].items():
        if not re.fullmatch(r"[A-Z][A-Za-z0-9]+", name):
            raise ValueError("Invalid schema identifier")
        if schema["type"] != "object" or schema.get("additionalProperties") is not False:
            raise ValueError("M0 generator supports only closed object schemas")
        if schema.get("x-sensitive"):
            lines.extend(
                [
                    f"/// {schema['description']}",
                    "///",
                    "/// ```compile_fail",
                    "/// fn require_debug<T: std::fmt::Debug>() {}",
                    f"/// require_debug::<filesync_server::generated::{name}>();",
                    "/// ```",
                ]
            )
        lines.extend(
            [
                f"/// {schema['description']}",
                "#[derive(Deserialize, Serialize)]"
                if schema.get("x-sensitive")
                else "#[derive(Debug, Deserialize, Serialize)]",
                "#[serde(deny_unknown_fields)]",
                f"pub struct {name} {{",
            ]
        )
        for field, definition in schema["properties"].items():
            if not re.fullmatch(r"[a-z_]+", field) or field not in schema["required"]:
                raise ValueError("Optional/complex fields require a reviewed generator extension")
            rust_type = {"string": "String", "integer": "u16"}[definition["type"]]
            if rust_type == "u16" and not (
                definition.get("minimum", -1) >= 0 and definition.get("maximum", 65536) <= 65535
            ):
                raise ValueError("Integer schema exceeds u16")
            rust_field = "r#type" if field == "type" else field
            lines.extend(
                [f"    /// {definition['description']}", f"    pub {rust_field}: {rust_type},"]
            )
        lines.extend(["}", ""])
    return subprocess.run(
        ["rustfmt", "--edition", "2024"],
        input="\n".join(lines),
        text=True,
        capture_output=True,
        check=True,
    ).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    source = generate(yaml.safe_load((ROOT / "api/openapi.yaml").read_text()))
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text() != source:
            raise SystemExit(
                "API DTO drift: run python scripts/generate_api.py and review the diff"
            )
    else:
        OUTPUT.write_text(source)


if __name__ == "__main__":
    main()
