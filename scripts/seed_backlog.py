#!/usr/bin/env python3
"""Reconcile the FileSync plan; read-only unless --apply is explicit.

SPDX-License-Identifier: Apache-2.0
"""

import argparse
import json
import os
import re
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEPENDENCY_START = "<!-- filesync-dependencies:start -->"
DEPENDENCY_END = "<!-- filesync-dependencies:end -->"


class ApiError(RuntimeError):
    """A request failed; its outcome may be ambiguous."""


class GitHub:
    """Use OS-backed Git credentials without putting tokens in argv or files."""

    def __init__(self):
        result = subprocess.run(
            ["git", "credential", "fill"],
            input="protocol=https\nhost=github.com\n\n",
            text=True,
            capture_output=True,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0"},
            cwd=ROOT,
            check=False,
        )
        credentials = dict(line.split("=", 1) for line in result.stdout.splitlines() if "=" in line)
        self.token = credentials.get("password")
        self.last_mutation = 0.0
        if result.returncode or not self.token:
            raise ApiError("Authenticate Git for github.com before reconciling.")
        if any(char in self.token for char in '\r\n"\\'):
            raise ApiError("Unsupported credential encoding")

    def request(self, path, method="GET", data=None):
        if method != "GET":
            time.sleep(max(0.0, 1.1 - (time.monotonic() - self.last_mutation)))
            self.last_mutation = time.monotonic()
        config = (
            f'header = "Authorization: Bearer {self.token}"\n'
            'header = "Accept: application/vnd.github+json"\n'
            'header = "X-GitHub-Api-Version: 2022-11-28"\n'
        )
        if data is not None:
            config += 'header = "Content-Type: application/json"\n'
            config += "data = " + json.dumps(json.dumps(data)) + "\n"
        result = subprocess.run(
            [
                "curl",
                "--silent",
                "--show-error",
                "--max-time",
                "45",
                "--request",
                method,
                "--config",
                "-",
                "--write-out",
                "\n%{http_code}",
                "https://api.github.com/" + path,
            ],
            input=config,
            text=True,
            capture_output=True,
            check=False,
        )
        body, _, status = result.stdout.rpartition("\n")
        if result.returncode or not status.isdigit() or int(status) >= 300:
            # Do not print raw responses, headers, credentials or private errors.
            raise ApiError(f"GitHub {method} {path}: HTTP {status or 'unknown'}")
        return json.loads(body) if body else None


def validate_manifest(manifest):
    """Reject incomplete references, duplicate identities and dependency cycles."""
    issues = manifest["issues"]
    ids = [issue["id"] for issue in issues]
    if len(ids) != len(set(ids)):
        raise ValueError("Duplicate planning IDs")
    for field, key in [("labels", "name"), ("milestones", "title")]:
        names = [item[key].casefold() for item in manifest[field]]
        if len(names) != len(set(names)):
            raise ValueError(f"Ambiguous {field}")
    labels = {label["name"] for label in manifest["labels"]}
    milestones = {milestone["title"] for milestone in manifest["milestones"]}
    by_id = {issue["id"]: issue for issue in issues}
    done = set()

    def visit(ident, active):
        if ident in active:
            raise ValueError("Dependency cycle: " + ident)
        if ident in done:
            return
        if ident not in by_id:
            raise ValueError("Unknown dependency: " + ident)
        issue = by_id[ident]
        if issue["milestone"] not in milestones or not set(issue["labels"]) <= labels:
            raise ValueError("Invalid milestone/labels: " + ident)
        for dep in issue["depends_on"]:
            visit(dep, active | {ident})
        done.add(ident)

    for ident in ids:
        visit(ident, set())


def paginate(api, repo, endpoint):
    result = []
    separator = "&" if "?" in endpoint else "?"
    for page in range(1, 10001):
        batch = api.request(f"repos/{repo}/{endpoint}{separator}per_page=100&page={page}")
        result.extend(batch)
        if len(batch) < 100:
            return result
    raise ValueError("Pagination safety limit reached")


def inventory(api, repo):
    labels = paginate(api, repo, "labels")
    milestones = paginate(api, repo, "milestones?state=all")
    issues = paginate(api, repo, "issues?state=all")
    mapped = {}
    for issue in issues:
        if "pull_request" in issue:
            continue
        ids = set(re.findall(r"<!-- filesync-plan-id: (FS-\d{3}) -->", issue.get("body") or ""))
        title = re.match(r"^\[(FS-\d{3})\]", issue["title"])
        if title:
            ids.add(title[1])
        if len(ids) > 1:
            raise ValueError("Conflicting issue identities")
        for ident in ids:
            if ident in mapped:
                raise ValueError("Duplicate remote ID: " + ident)
            mapped[ident] = issue
    for values, key in [(labels, "name"), (milestones, "title")]:
        names = [item[key].casefold() for item in values]
        if len(names) != len(set(names)):
            raise ValueError("Ambiguous remote " + key)
    return (
        {item["name"].casefold(): item for item in labels},
        {item["title"]: item for item in milestones},
        mapped,
    )


def dependency_body(body, issue, mapping):
    """Change only our managed block; preserve human text and checkboxes."""
    dependencies = (
        "\n".join(f"Depends on #{mapping[dep]['number']} ({dep})" for dep in issue["depends_on"])
        or "None beyond verified repository access."
    )
    block = f"{DEPENDENCY_START}\n{dependencies}\n{DEPENDENCY_END}"
    if DEPENDENCY_START in body or DEPENDENCY_END in body:
        if body.count(DEPENDENCY_START) != 1 or body.count(DEPENDENCY_END) != 1:
            raise ValueError("Ambiguous dependency block")
        if body.index(DEPENDENCY_START) > body.index(DEPENDENCY_END):
            raise ValueError("Reversed dependency block")
        return re.sub(
            re.escape(DEPENDENCY_START) + r".*?" + re.escape(DEPENDENCY_END),
            lambda _: block,
            body,
            flags=re.S,
        )
    if body == issue["body"]:
        old = ", ".join(issue["depends_on"]) or "None beyond verified repository access."
        return body.replace("## Dependencies\n\n" + old, "## Dependencies\n\n" + block)
    return body + "\n\n## Tracked dependencies\n\n" + block + "\n"


def reconcile(api, manifest, repo, apply=False):
    validate_manifest(manifest)
    target = api.request("repos/" + repo)
    if target["full_name"].casefold() != repo.casefold() or not target["has_issues"]:
        raise ValueError("Repository mismatch or issues disabled")
    if apply and not target.get("permissions", {}).get("push"):
        raise ValueError("Write access not verified")
    labels, milestones, issues = inventory(api, repo)
    plan = {}
    for kind, expected, existing, key in [
        ("labels", manifest["labels"], labels, lambda x: x["name"].casefold()),
        ("milestones", manifest["milestones"], milestones, lambda x: x["title"]),
        ("issues", manifest["issues"], issues, lambda x: x["id"]),
    ]:
        reuse = sum(key(item) in existing for item in expected)
        plan[kind] = {"create": len(expected) - reuse, "reuse": reuse}
    print(json.dumps({"apply": apply, "plan": plan}), flush=True)
    if not apply:
        return {"plan": plan}
    for label in manifest["labels"]:
        if label["name"].casefold() not in labels:
            api.request(f"repos/{repo}/labels", "POST", label)
    for milestone in manifest["milestones"]:
        if milestone["title"] not in milestones:
            milestones[milestone["title"]] = api.request(
                f"repos/{repo}/milestones",
                "POST",
                {
                    "title": milestone["title"],
                    "state": "open",
                    "description": f"Release target: {milestone['title']}\n\nExit gate: {milestone['exit_criteria']}",
                },
            )
    for issue in manifest["issues"]:
        if issue["id"] not in issues:
            issues[issue["id"]] = api.request(
                f"repos/{repo}/issues",
                "POST",
                {
                    "title": issue["title"],
                    "body": issue["body"],
                    "labels": issue["labels"],
                    "milestone": milestones[issue["milestone"]]["number"],
                },
            )
    for issue in manifest["issues"]:
        path = f"repos/{repo}/issues/{issues[issue['id']]['number']}"
        remote = api.request(path)
        body = remote.get("body") or ""
        updated = dependency_body(body, issue, issues)
        if updated != body:
            api.request(path, "PATCH", {"body": updated})
    _, milestones, issues = inventory(api, repo)
    discrepancies = []
    for issue in manifest["issues"]:
        remote = issues[issue["id"]]
        if (remote.get("milestone") or {}).get("title") != issue["milestone"]:
            discrepancies.append(issue["id"] + ": milestone differs (preserved)")
        if not set(issue["labels"]) <= {label["name"] for label in remote["labels"]}:
            discrepancies.append(issue["id"] + ": labels differ (preserved)")
        if dependency_body(remote.get("body") or "", issue, issues) != remote.get("body"):
            raise ValueError("Dependency verification failed")
    return {
        "repository": target["html_url"],
        "plan": plan,
        "issues": {
            issue["id"]: {
                "number": issues[issue["id"]]["number"],
                "url": issues[issue["id"]]["html_url"],
            }
            for issue in manifest["issues"]
        },
        "milestones": {
            m["title"]: milestones[m["title"]]["html_url"] for m in manifest["milestones"]
        },
        "discrepancies": discrepancies,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", required=True, help="Verified GitHub owner/name")
    parser.add_argument("--apply", action="store_true", help="Perform remote writes")
    args = parser.parse_args()
    manifest = json.loads((ROOT / "docs/planning/backlog.json").read_text())
    if manifest["repository"] != "https://github.com/" + args.repo:
        parser.error("Repository must match the owner-approved manifest URL")
    api = GitHub()
    for attempt in range(3):
        try:
            report = reconcile(api, manifest, args.repo, args.apply)
            if args.apply:
                (ROOT / "docs/planning/tracker-reconciliation.json").write_text(
                    json.dumps(report, indent=2, ensure_ascii=False) + "\n"
                )
            return
        except ApiError as error:
            if attempt == 2:
                raise SystemExit(str(error)) from None
            print(f"{error}; retrying from a fresh inventory", flush=True)
            time.sleep(10 * (attempt + 1))


if __name__ == "__main__":
    main()
