# Offline private storage inspection

Status: FS-014 operator triage only, pending independent review. This is not a
repair command, integrity check, reachability report or garbage collection plan.

Stop every process that can write to the private blob root before inspecting it.
Keep its operator-controlled ancestors unchanged. Use an existing absolute Unix
root with owner-only permissions, outside synced workspaces. The command needs
OS access to that private root; it has no HTTP route or tenant-facing counterpart.
It needs no database connection and does not provision a directory.

```sh
cargo run --locked -p filesync-server -- storage-inspect --root /absolute/private/blob-root
```

Successful stdout is one JSON object followed by a newline, for example:

```json
{"blob_entries":1,"dry_run":true,"entry_bytes":9,"schema_version":1,"staging_entries":1}
```

The report contains aggregate directory-entry counts only. No names, IDs, hashes,
paths or file content are emitted. `entry_bytes` sums entry lengths: a staging
name and blob name for the same hard-linked inode count twice. It is not physical
disk usage. A zero-length staging file is valid interrupted-upload evidence;
zero-length blobs are rejected. File contents and digests are not checked.

The command reads metadata for at most 100,000 entries. Unknown names, nil or
noncanonical object IDs, unexpected extensions, symlinks, subdirectories, special
files, group/other permission bits, oversized entries and zero-length blobs fail
the whole inspection. Enumeration/metadata failures and exceeding the entry limit
also fail: no partial JSON is emitted, stderr contains only a static error and the
exit code is 1. Invalid command syntax exits 2. Native non-Unix roots are unsupported
and fail closed. The command does not follow links, recurse or read content.

No snapshot lock exists: stopping writers is an operator prerequisite. Ignoring
that prerequisite can produce inconsistent counts or a failed scan. An incomplete
scan is never a deletion signal. Neither success nor failure changes any entry.
There is no `--apply`, automatic cleanup, promotion, import or delete operation.

Retain staging and unreferenced blobs pending a future recovery procedure that
can check trusted revision/upload/backup reachability and active uploads. This
inspection cannot distinguish committed blobs from orphaned complete objects.
Do not remove content based on age, filenames, link counts or these aggregates.
Back up the root and associated metadata consistently before recovery work.
