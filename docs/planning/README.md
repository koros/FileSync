# Backlog reconciliation

`FILESYNC_CODEX_HANDOFF.md` is the original specification, preserved byte-for-byte.
`backlog.json` is the versioned seed: 68 stable planning IDs, 9 milestones and
29 labels. Planning IDs are independent of GitHub issue numbers.

The approved repository is <https://github.com/koros/FileSync>. Use the authenticated
Git credential helper for github.com (or configure Git authentication first).
Python 3.11+, Git and curl are prerequisites. Credentials travel to curl on stdin,
never in command arguments, logs or committed files. TLS verification stays on.

```sh
python3 scripts/seed_backlog.py --repo koros/FileSync
python3 scripts/seed_backlog.py --repo koros/FileSync --apply
python3 -m unittest discover -s tests/planning -v
```

Dry-run is the default. It inventories every page including closed issues and
milestones and ignores PRs. It aborts for duplicate/ambiguous IDs, invalid plan
references or wrong targets. Apply creates only missing entries, preserves human
label/milestone edits and closed states, and manages only marked dependency text.
Run only one reconciler at a time; do not edit dependency blocks during apply.

Each API failure restarts from a fresh inventory with bounded backoff, so a lost
create acknowledgement is discovered before another create. Repeated failure
stops safely; rerun after fixing access/rate limits. Writes are paced. Human
metadata differences are reported, not silently overwritten. Inspect the generated
`tracker-reconciliation.json` mapping and discrepancies after apply.

[Bug](../../.github/ISSUE_TEMPLATE/bug.yml),
[feature](../../.github/ISSUE_TEMPLATE/feature.yml) and
[RFC](../../.github/ISSUE_TEMPLATE/rfc.yml) templates and the
[PR checklist](../../.github/pull_request_template.md) govern follow-up work.
Tests cover repeat apply, human edits, closed issues, pagination, duplicate IDs,
invalid references, cycles and interrupted issue creation.
