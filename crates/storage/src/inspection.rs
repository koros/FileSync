//! Bounded offline operator inspection; never grants access or removes entries.
// SPDX-License-Identifier: Apache-2.0

use crate::{BlobStore, StorageError};
use filesync_protocol::CHUNK_SIZE;
use std::{fs, io};
use uuid::Uuid;

/// Maximum directory entries inspected before failing without a partial report.
pub const MAX_INSPECTION_ENTRIES: usize = 100_000;

/// Aggregate directory-entry counts for offline operator triage.
///
/// This is not a reachability report or a deletion plan. Hard-linked staging and
/// blob names count separately, including their bytes. No content is read or
/// verified and no IDs, digests, paths or names are included.
pub struct Inspection {
    /// Number of private canonical staging entries, including zero-length staging.
    pub staging_entries: u64,
    /// Number of private canonical nonempty blob entries.
    pub blob_entries: u64,
    /// Sum of entry lengths; may count hard-linked bytes twice, not physical usage.
    pub entry_bytes: u64,
}

impl BlobStore {
    /// Inspect an offline private root without reading content or following links.
    ///
    /// Stop all writers and keep the operator-controlled root unchanged throughout
    /// the call: this is not a concurrent snapshot. Unknown/noncanonical entries,
    /// symlinks, directories, nonprivate modes, invalid lengths, enumeration errors
    /// and entry-limit overflow fail without returning any partial counts.
    /// Never use this aggregate report to delete blobs or staging files.
    pub fn inspect(&self) -> Result<Inspection, StorageError> {
        self.inspect_entries(fs::read_dir(&self.root)?, MAX_INSPECTION_ENTRIES)
    }

    fn inspect_entries<I>(&self, entries: I, limit: usize) -> Result<Inspection, StorageError>
    where
        I: IntoIterator<Item = io::Result<fs::DirEntry>>,
    {
        let mut report = Inspection {
            staging_entries: 0,
            blob_entries: 0,
            entry_bytes: 0,
        };
        for (index, entry) in entries.into_iter().enumerate() {
            if index >= limit {
                return Err(StorageError::Limit);
            }
            let entry = entry?;
            let name = entry.file_name();
            let (id, kind) = name
                .to_str()
                .and_then(|name| name.rsplit_once('.'))
                .ok_or(StorageError::Configuration)?;
            let id_parsed = Uuid::parse_str(id).map_err(|_| StorageError::Configuration)?;
            if id_parsed.is_nil() || id_parsed.to_string() != id {
                return Err(StorageError::Configuration);
            }
            let staging = match kind {
                "stage" => true,
                "blob" => false,
                _ => return Err(StorageError::Configuration),
            };
            let metadata = fs::symlink_metadata(entry.path())?;
            if !metadata.is_file()
                || metadata.len() > CHUNK_SIZE as u64
                || (!staging && metadata.len() == 0)
            {
                return Err(StorageError::Configuration);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if metadata.permissions().mode() & 0o077 != 0 {
                    return Err(StorageError::Configuration);
                }
            }
            if staging {
                report.staging_entries += 1;
            } else {
                report.blob_entries += 1;
            }
            // The fixed entry and chunk bounds keep the sum below 100 GiB.
            report.entry_bytes += metadata.len();
        }
        Ok(report)
    }
}

#[cfg(all(test, unix))]
mod tests;
