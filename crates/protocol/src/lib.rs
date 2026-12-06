//! Bounded version-one manifests and streaming SHA-256 chunking.
//!
//! Digests identify bytes; they never grant access or prove possession. Parsing
//! validates structure, not availability or the whole-file digest of unseen data.
// SPDX-License-Identifier: Apache-2.0

use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, SeqAccess, Visitor},
};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    io::{self, Read},
};

/// Fixed chunk size of schema version one.
pub const CHUNK_SIZE: usize = 1_048_576;
/// Prototype maximum chunks per manifest.
pub const MAX_CHUNKS: usize = 1024;
/// Prototype maximum file length (one GiB).
pub const MAX_FILE_LENGTH: u64 = CHUNK_SIZE as u64 * MAX_CHUNKS as u64;
/// Maximum accepted JSON bytes, including whitespace.
pub const MAX_MANIFEST_BYTES: usize = 262_144;

/// SHA-256 content identifier. It carries no authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Hash exact bytes without normalization.
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
    /// Return the canonical lowercase hexadecimal representation.
    pub fn to_hex(self) -> String {
        hex::encode(self.0)
    }
}

impl Serialize for ContentHash {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct HashVisitor;
        impl Visitor<'_> for HashVisitor {
            type Value = ContentHash;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("64 lowercase hexadecimal characters")
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if value.len() != 64
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                {
                    return Err(E::custom("invalid content hash"));
                }
                let mut bytes = [0; 32];
                hex::decode_to_slice(value, &mut bytes)
                    .map_err(|_| E::custom("invalid content hash"))?;
                Ok(ContentHash(bytes))
            }
        }
        deserializer.deserialize_str(HashVisitor)
    }
}

/// One immutable, ordered chunk descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chunk {
    sha256: ContentHash,
    length: u32,
}

impl Chunk {
    /// Expected digest of the chunk's exact bytes.
    pub fn sha256(&self) -> ContentHash {
        self.sha256
    }
    /// Expected chunk byte count.
    pub fn length(&self) -> u32 {
        self.length
    }
    /// Verify supplied bytes before ingestion; this does not authorize ingestion.
    pub fn verify(&self, bytes: &[u8]) -> Result<(), ManifestError> {
        if self.length == 0
            || self.length as usize > CHUNK_SIZE
            || bytes.len() != self.length as usize
            || ContentHash::of(bytes) != self.sha256
        {
            return Err(ManifestError::Integrity);
        }
        Ok(())
    }
}

/// Structurally validated manifest with deterministic JSON serialization.
///
/// Fields cannot be changed after validation. Whole-file integrity must still be
/// checked against the complete assembled byte stream before committing a revision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Manifest {
    schema_version: u16,
    chunk_size: u32,
    file_length: u64,
    file_sha256: ContentHash,
    chunks: Vec<Chunk>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireManifest {
    schema_version: u16,
    chunk_size: u32,
    file_length: u64,
    file_sha256: ContentHash,
    #[serde(deserialize_with = "bounded_chunks")]
    chunks: Vec<Chunk>,
}

fn bounded_chunks<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Chunk>, D::Error> {
    struct ChunksVisitor;
    impl<'de> Visitor<'de> for ChunksVisitor {
        type Value = Vec<Chunk>;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("at most 1024 chunk descriptors")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut chunks = Vec::new();
            while let Some(chunk) = seq.next_element()? {
                if chunks.len() == MAX_CHUNKS {
                    return Err(de::Error::custom("too many chunks"));
                }
                chunks.push(chunk);
            }
            Ok(chunks)
        }
    }
    deserializer.deserialize_seq(ChunksVisitor)
}

/// Field-free failure, safe to classify without echoing manifest content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// Encoded size, file length or chunk count exceeds prototype limits.
    Limit,
    /// JSON, field set or canonical hash syntax is invalid.
    Encoding,
    /// Version or fixed chunk profile is unsupported.
    Unsupported,
    /// Ordered chunk lengths/count do not describe the declared file.
    Structure,
    /// Exact bytes do not match their declared integrity information.
    Integrity,
    /// A reader failed; no path or source contents are retained.
    Read(io::ErrorKind),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("manifest operation failed")
    }
}
impl std::error::Error for ManifestError {}

impl Manifest {
    /// Parse a bounded JSON document and validate its complete structure.
    ///
    /// Whitespace and object key order are accepted then normalized by
    /// [`Self::canonical_bytes`]. Unknown/duplicate fields and noncanonical hashes
    /// are rejected. This is not a general JSON canonicalization/signing scheme.
    pub fn parse(bytes: &[u8]) -> Result<Self, ManifestError> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(ManifestError::Limit);
        }
        let wire: WireManifest =
            serde_json::from_slice(bytes).map_err(|_| ManifestError::Encoding)?;
        if wire.schema_version != 1 || wire.chunk_size as usize != CHUNK_SIZE {
            return Err(ManifestError::Unsupported);
        }
        if wire.file_length > MAX_FILE_LENGTH {
            return Err(ManifestError::Limit);
        }
        let count = wire.file_length.div_ceil(CHUNK_SIZE as u64) as usize;
        if count != wire.chunks.len() {
            return Err(ManifestError::Structure);
        }
        for (index, chunk) in wire.chunks.iter().enumerate() {
            let remaining = wire.file_length - index as u64 * CHUNK_SIZE as u64;
            if u64::from(chunk.length) != remaining.min(CHUNK_SIZE as u64) {
                return Err(ManifestError::Structure);
            }
        }
        if wire.file_length == 0 && wire.file_sha256 != ContentHash::of(&[]) {
            return Err(ManifestError::Integrity);
        }
        Ok(Self {
            schema_version: 1,
            chunk_size: CHUNK_SIZE as u32,
            file_length: wire.file_length,
            file_sha256: wire.file_sha256,
            chunks: wire.chunks,
        })
    }

    /// Produce compact JSON in fixed field order with lowercase hashes, no newline.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, ManifestError> {
        serde_json::to_vec(self).map_err(|_| ManifestError::Encoding)
    }
    /// Declared exact file length.
    pub fn file_length(&self) -> u64 {
        self.file_length
    }
    /// Digest that reconstruction must verify over the complete ordered file.
    pub fn file_sha256(&self) -> ContentHash {
        self.file_sha256
    }
    /// Ordered chunk descriptors, including repetitions.
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// Verify ordered chunks and the whole-file digest over a complete stream.
    ///
    /// No bytes are persisted and no access rights are granted.
    pub fn verify_reader<R: Read>(&self, reader: R) -> Result<(), ManifestError> {
        if Self::scan_reader(reader)? != *self {
            return Err(ManifestError::Integrity);
        }
        Ok(())
    }

    /// Read one bounded stream using a single one-MiB content buffer.
    ///
    /// Short reads are filled correctly. At most eight consecutive interruptions
    /// are retried; other errors abort without returning an incomplete manifest.
    /// Reads one extra byte to detect an oversized stream. A blocking reader needs
    /// caller-owned cancellation/deadlines. Workspace traversal and concurrent file
    /// mutation detection belong to the filesystem scanner, not this primitive.
    pub fn scan_reader<R: Read>(reader: R) -> Result<Self, ManifestError> {
        Self::scan_reader_bounded(reader, MAX_CHUNKS)
    }

    fn scan_reader_bounded<R: Read>(
        mut reader: R,
        chunk_limit: usize,
    ) -> Result<Self, ManifestError> {
        let mut buffer = vec![0; CHUNK_SIZE];
        let mut whole = Sha256::new();
        let mut chunks = Vec::new();
        let mut file_length = 0;
        loop {
            let mut filled = 0;
            let mut interruptions = 0;
            let capacity = if chunks.len() == chunk_limit {
                1
            } else {
                CHUNK_SIZE
            };
            while filled < capacity {
                match reader.read(&mut buffer[filled..capacity]) {
                    Ok(0) => break,
                    Ok(count) if count <= capacity - filled => {
                        filled += count;
                        interruptions = 0;
                    }
                    Ok(_) => return Err(ManifestError::Read(io::ErrorKind::InvalidData)),
                    Err(error)
                        if error.kind() == io::ErrorKind::Interrupted && interruptions < 8 =>
                    {
                        interruptions += 1
                    }
                    Err(error) => return Err(ManifestError::Read(error.kind())),
                }
            }
            if filled == 0 {
                break;
            }
            if chunks.len() == chunk_limit {
                return Err(ManifestError::Limit);
            }
            let bytes = &buffer[..filled];
            whole.update(bytes);
            chunks.push(Chunk {
                sha256: ContentHash::of(bytes),
                length: filled as u32,
            });
            file_length += filled as u64;
            if filled < CHUNK_SIZE {
                break;
            }
        }
        Ok(Self {
            schema_version: 1,
            chunk_size: CHUNK_SIZE as u32,
            file_length,
            file_sha256: ContentHash(whole.finalize().into()),
            chunks,
        })
    }
}

#[cfg(test)]
mod tests;
