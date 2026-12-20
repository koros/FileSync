//! Private chunk ingestion and offline aggregate inspection.
//! No digest or receipt grants retrieval.
//!
//! The root and its ancestors must be operator-controlled, outside all synced
//! workspaces, and must not be renamed or modified by other processes while open.
//! Hostile same-user filesystem mutation is outside this adapter's trust boundary.
// SPDX-License-Identifier: Apache-2.0

use filesync_protocol::{CHUNK_SIZE, ContentHash};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

mod inspection;
pub use inspection::{Inspection, MAX_INSPECTION_ENTRIES};
mod retrieval;
pub use retrieval::{
    REVISION_READ_ACTIONS, ReadBinding, ReadPolicy, RetrievalError, VerifiedChunk,
};

/// Field-free storage failure; paths and content are never retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageError {
    /// The configured root is unsafe or this platform is unsupported.
    Configuration,
    /// A chunk length or inspection entry count exceeds its fixed bound.
    Limit,
    /// The complete stream differs from its declared length or digest.
    Integrity,
    /// An I/O operation failed. Publication may have occurred; do not commit metadata.
    Io(io::ErrorKind),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("private storage operation failed")
    }
}
impl std::error::Error for StorageError {}
impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

/// Durable object identity for later transactional metadata integration.
///
/// Deliberately has no serialization, Debug, path accessor or retrieval API.
/// Neither possession of this value nor knowledge of the digest authorizes reads.
pub struct StoredChunk {
    object: Uuid,
}

impl StoredChunk {
    /// Opaque object identity, independent of content hash. Not an access token.
    pub fn object_id(&self) -> Uuid {
        self.object
    }
}

/// Private, flat, immutable object directory. No physical reuse is exposed.
pub struct BlobStore {
    root: PathBuf,
    directory: File,
}

// Keep filesystem effects injectable without exposing fault controls to callers.
// Tests delegate to the real temporary filesystem except at the selected fault.
trait StorageIo {
    fn write(&mut self, file: &mut File, bytes: &[u8]) -> io::Result<()>;
    fn sync_file(&mut self, file: &File) -> io::Result<()>;
    fn publish(&mut self, staging: &Path, destination: &Path) -> io::Result<()>;
    fn sync_directory(&mut self, directory: &File) -> io::Result<()>;
}

struct LocalIo;
impl StorageIo for LocalIo {
    fn write(&mut self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }
    fn sync_file(&mut self, file: &File) -> io::Result<()> {
        file.sync_all()
    }
    fn publish(&mut self, staging: &Path, destination: &Path) -> io::Result<()> {
        fs::hard_link(staging, destination)
    }
    fn sync_directory(&mut self, directory: &File) -> io::Result<()> {
        directory.sync_all()
    }
}

impl BlobStore {
    /// Open an existing private root without following symlink components.
    ///
    /// The operator creates and durably provisions this absolute directory first.
    /// Unix owner-only permissions are required. Other platforms fail closed until
    /// ACL and directory durability semantics have been implemented and tested.
    pub fn open(root: &Path) -> Result<Self, StorageError> {
        #[cfg(not(unix))]
        {
            let _ = root;
            Err(StorageError::Configuration)
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            if !root.is_absolute() {
                return Err(StorageError::Configuration);
            }
            let mut checked = PathBuf::new();
            for component in root.components() {
                if matches!(component, std::path::Component::ParentDir) {
                    return Err(StorageError::Configuration);
                }
                checked.push(component);
                if !fs::symlink_metadata(&checked)?.is_dir() {
                    return Err(StorageError::Configuration);
                }
            }
            let directory = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(root)?;
            if directory.metadata()?.permissions().mode() & 0o077 != 0 {
                return Err(StorageError::Configuration);
            }
            Ok(Self {
                root: root.to_owned(),
                directory,
            })
        }
    }

    /// Stream one nonempty chunk, verify exact length/hash, and durably publish it.
    ///
    /// Uses an 8 KiB buffer and reads at most declared length plus one byte.
    /// Interrupted reads retry at most eight times consecutively. Callers own
    /// reader deadlines, cancellation, concurrency admission and logical quotas.
    /// A receipt is returned only after file sync and publication directory sync.
    /// Failed/interrupted operations may leave private unreferenced objects;
    /// they never grant access. No cleanup of committed objects is performed.
    pub fn put<R: Read>(
        &self,
        reader: R,
        length: u32,
        expected: ContentHash,
    ) -> Result<StoredChunk, StorageError> {
        self.put_with_io(reader, length, expected, &mut LocalIo)
    }

    fn put_with_io<R: Read, I: StorageIo>(
        &self,
        mut reader: R,
        length: u32,
        expected: ContentHash,
        storage_io: &mut I,
    ) -> Result<StoredChunk, StorageError> {
        if length == 0 || length as usize > CHUNK_SIZE {
            return Err(StorageError::Limit);
        }
        let object = Uuid::new_v4();
        let staging = self.root.join(format!("{object}.stage"));
        let final_path = self.root.join(format!("{object}.blob"));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
        }
        let mut file = options.open(&staging)?;
        let result = (|| {
            let mut hash = Sha256::new();
            let mut remaining = u64::from(length);
            let mut buffer = [0; 8192];
            let mut interrupted = 0;
            loop {
                let capacity = buffer.len().min((remaining + 1) as usize);
                let count = match reader.read(&mut buffer[..capacity]) {
                    Ok(count) => {
                        interrupted = 0;
                        count
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted && interrupted < 8 => {
                        interrupted += 1;
                        continue;
                    }
                    Err(error) => return Err(StorageError::from(error)),
                };
                if count == 0 {
                    break;
                }
                if count as u64 > remaining {
                    return Err(StorageError::Integrity);
                }
                storage_io.write(&mut file, &buffer[..count])?;
                hash.update(&buffer[..count]);
                remaining -= count as u64;
            }
            if remaining != 0 || hex::encode(hash.finalize()) != expected.to_hex() {
                return Err(StorageError::Integrity);
            }
            storage_io.sync_file(&file)?;
            // Hard-link publication is atomic and cannot replace an existing object.
            storage_io.publish(&staging, &final_path)?;
            storage_io.sync_directory(&self.directory)?;
            Ok(StoredChunk { object })
        })();
        drop(file);
        // Cleanup is best effort. An orphan is private and never a committed revision.
        if fs::remove_file(staging).is_ok() {
            let _ = self.directory.sync_all();
        }
        result
    }
}

#[cfg(all(test, unix))]
mod tests;
