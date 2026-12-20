//! Contextual reads; trusted callers must hold current-policy/catalog authority.
// SPDX-License-Identifier: Apache-2.0
use crate::BlobStore;
use filesync_policy::{Action, Grant, Principal, Resource, permits};
use filesync_protocol::{CHUNK_SIZE, Chunk};
use std::{
    fs::OpenOptions,
    io::{self, Read},
};
use uuid::Uuid;
use zeroize::Zeroizing;

/// Explicit revision bytes require all three rights; no current-head shortcut exists.
pub const REVISION_READ_ACTIONS: &[Action] = &[Action::Read, Action::Download, Action::HistoryRead];

/// Trusted current policy, loaded while identity and resource policy locks are held.
///
/// Never construct this from client claims or a positive cache. The caller must
/// retain its transaction through reading and recheck expiry before releasing bytes.
pub struct ReadPolicy<'a> {
    /// Database-authoritative current identity/membership/principal activation.
    pub principal: Principal,
    /// Actual resource and tenant, with current blocked/deleted/policy state.
    pub resource: Resource,
    /// Bounded current self-only grants for that principal and resource.
    pub grants: &'a [Grant],
    /// Current trusted clock, never supplied by the requesting client.
    pub now: u64,
}

/// An immutable resource/revision/object association loaded from trusted storage.
/// It is not an access token and has no deserialization or Debug implementation.
pub struct ReadBinding {
    tenant: Uuid,
    resource: Uuid,
    revision: Uuid,
    object: Uuid,
    chunk: Chunk,
}
impl ReadBinding {
    /// Construct only from an authoritative immutable catalog and validated manifest.
    /// Never accept client object IDs, digests or asserted resource associations.
    pub fn from_trusted_catalog(
        tenant: Uuid,
        resource: Uuid,
        revision: Uuid,
        object: Uuid,
        chunk: Chunk,
    ) -> Self {
        Self {
            tenant,
            resource,
            revision,
            object,
            chunk,
        }
    }
}

/// Field-free failure; no object/storage-presence details or content are retained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetrievalError {
    /// Context is invalid or policy does not permit all required actions.
    NotFound,
    /// Authorized bytes could not be verified/read; no partial result is returned.
    Unavailable,
}
impl std::fmt::Display for RetrievalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Chunk unavailable")
    }
}
impl std::error::Error for RetrievalError {}

/// A complete verified chunk, bounded to one MiB and zeroized when dropped.
///
/// No file handle, path or reusable authorization decision escapes the reader.
/// ```compile_fail
/// fn debug<T: std::fmt::Debug>() {}
/// debug::<filesync_storage::VerifiedChunk>();
/// ```
pub struct VerifiedChunk(Zeroizing<Vec<u8>>);
impl VerifiedChunk {
    /// Borrow exact verified bytes; delivery cannot be retracted by later revocation.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl BlobStore {
    /// Check trusted current policy and exact binding scope before touching storage.
    ///
    /// Reads only a private regular final object, rejects symlinks and verifies
    /// exact length/hash before returning any bytes. The trusted root/ancestor
    /// assumptions of `open` still apply. This function does not authenticate a
    /// session or load policy: a consuming service must do both transactionally.
    pub fn read_authorized(
        &self,
        policy: ReadPolicy<'_>,
        binding: &ReadBinding,
    ) -> Result<VerifiedChunk, RetrievalError> {
        if binding.tenant != policy.resource.tenant_id
            || binding.resource != policy.resource.resource_id
            || binding.revision.is_nil()
            || binding.object.is_nil()
            || binding.chunk.length() == 0
            || binding.chunk.length() as usize > CHUNK_SIZE
            || !permits(
                policy.principal,
                policy.resource,
                REVISION_READ_ACTIONS,
                policy.grants,
                policy.now,
            )
        {
            return Err(RetrievalError::NotFound);
        }
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC);
        }
        let file = options
            .open(self.root.join(format!("{}.blob", binding.object)))
            .map_err(|_| RetrievalError::Unavailable)?;
        let metadata = file.metadata().map_err(|_| RetrievalError::Unavailable)?;
        if !metadata.is_file() || metadata.len() != u64::from(binding.chunk.length()) {
            return Err(RetrievalError::Unavailable);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(RetrievalError::Unavailable);
            }
        }
        read_verified(file, &binding.chunk)
    }
}

fn read_verified<R: Read>(mut reader: R, chunk: &Chunk) -> Result<VerifiedChunk, RetrievalError> {
    let mut bytes = Zeroizing::new(vec![0; chunk.length() as usize + 1]);
    let mut filled = 0;
    let mut interruptions = 0;
    while filled < bytes.len() {
        match reader.read(&mut bytes[filled..]) {
            Ok(0) => break,
            Ok(count) => {
                filled += count;
                interruptions = 0;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted && interruptions < 8 => {
                interruptions += 1;
            }
            Err(_) => return Err(RetrievalError::Unavailable),
        }
    }
    chunk
        .verify(&bytes[..filled])
        .map_err(|_| RetrievalError::Unavailable)?;
    bytes.truncate(filled);
    Ok(VerifiedChunk(bytes))
}

#[cfg(all(test, unix))]
mod tests;
